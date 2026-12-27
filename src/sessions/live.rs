//! Sessions with someone connected. One task owns each: it alone changes the
//! session, saves it, and tells everyone in it.

use std::collections::{BTreeSet, HashMap};
use std::sync::atomic::{AtomicBool, Ordering};
use std::sync::{Arc, Mutex, MutexGuard, PoisonError};
use std::time::Duration;

use jiff::{SignedDuration, Timestamp};
use lots_core::command::{Refusal, Rejection};
use lots_core::game::Given;
use lots_core::part::Part;
use lots_core::session::{Around, Session};
use lots_core::view::View;
use lots_types::sessions::{Asked, CHAT_MAX, NewMessage, Told, VoiceSaid, closed};
use lots_types::{ErrorCode, changes};
use serde_json::Value;
use tokio::sync::{broadcast, mpsc, oneshot, watch};
use tokio::time::MissedTickBehavior;
use tracing::Instrument;
use uuid::Uuid;

use super::chat::{self, Note};
use super::store::{self, Saved};
use super::sweep;
use super::voices::{Page, Voices};
use crate::accounts::devices;
use crate::error::{Error, Result};
use crate::observe::metrics::{self, Outcome};
use crate::serve::Web;
use crate::voice::Report;
use lots_types::sessions::talk::chat::{Channel, Reader};

/// How often everyone's access is checked, in case a notice was missed.
/// People lose access within five seconds.
const CHECK_EVERY: Duration = Duration::from_secs(3);
/// How long someone who comes or goes waits for others to be shown with them,
/// so that a crowd coming back at once isn't shown everything once each.
const GATHER: Duration = Duration::from_millis(50);
/// Every this many checks, names and pictures are read again, in case a notice
/// was missed, and the session is held for longer.
const NOW_AND_THEN: u32 = 20;
/// How long a server holds a session without saying so again. A server that
/// stops without letting go is taken to have gone this long after.
const HELD_FOR: SignedDuration = SignedDuration::from_mins(2);
/// Commands remembered, so that one sent again has no second effect.
const REMEMBERED: usize = 200;
/// The most people in a session who aren't in a seat and don't run it.
const MOST_SPECTATORS: usize = 50;
/// How many windows one person can have a session open in.
const MOST_WINDOWS: usize = 5;
/// Messages to players and spectators are filled up to a multiple of this, so
/// that their length says less.
const EVEN_LENGTH: usize = 256;
/// What may wait for a slow browser before it has to connect again.
const WAITING: usize = 64;
/// Changes longer than this come as a whole view instead.
const MOST_CHANGES: usize = 16 * 1024;

/// The sessions that this server runs.
#[derive(Clone)]
pub struct Sessions(Arc<Inner>);

struct Inner {
    /// Tells this server's notices from those of others.
    server: Uuid,
    started_at: Timestamp,
    running: Mutex<HashMap<Uuid, mpsc::UnboundedSender<Request>>>,
    /// Devices that were just signed out.
    ended: broadcast::Sender<Uuid>,
}

/// Someone with a session open.
#[derive(Clone, Copy)]
pub struct Viewer {
    pub account: Uuid,
    pub device: Uuid,
}

/// What an open connection is sent.
pub enum Out {
    Text(String),
    /// The last thing, with one of the codes in [`closed`].
    Close(u16),
}

enum Request {
    Join {
        viewer: Viewer,
        joined: oneshot::Sender<Result<(u64, mpsc::Receiver<Out>)>>,
    },
    Leave(u64),
    /// Lets someone in who isn't in the session yet.
    Enter {
        account: Uuid,
        entered: oneshot::Sender<Result<()>>,
    },
    Say {
        connection: u64,
        message: NewMessage,
        done: oneshot::Sender<()>,
    },
    Voice {
        connection: u64,
        said: VoiceSaid,
    },
    /// Something about the session may have changed in the database.
    Look,
    /// The session has other files: everything is read again.
    Reload,
    /// Someone has another name or other pronouns.
    Renamed(Uuid),
    /// A chat message was written on another server.
    Written(Uuid),
    Do {
        connection: u64,
        asked: Asked,
        done: oneshot::Sender<()>,
    },
    /// Closes every connection with this code.
    Stop(u16),
}

/// An open connection's end of the line. Dropping it leaves the session.
pub struct Connection {
    id: u64,
    session: mpsc::UnboundedSender<Request>,
    pub out: mpsc::Receiver<Out>,
}

impl Connection {
    /// Waits until the command has been answered, so one browser can't pile up
    /// work.
    pub async fn ask(&self, asked: Asked) {
        self.request(|connection, done| Request::Do {
            connection,
            asked,
            done,
        })
        .await;
    }

    pub async fn say(&self, message: NewMessage) {
        self.request(|connection, done| Request::Say {
            connection,
            message,
            done,
        })
        .await;
    }

    pub fn voice(&self, said: VoiceSaid) {
        let connection = self.id;
        let _ = self.session.send(Request::Voice { connection, said });
    }

    async fn request(&self, request: impl FnOnce(u64, oneshot::Sender<()>) -> Request) {
        let (done, answered) = oneshot::channel();
        let request = request(self.id, done);
        if self.session.send(request).is_ok() {
            let _ = answered.await;
        }
    }
}

impl Drop for Connection {
    fn drop(&mut self) {
        crate::observe::metrics::window_closed();
        let _ = self.session.send(Request::Leave(self.id));
    }
}

impl Sessions {
    pub fn new(started_at: Timestamp) -> Self {
        Self(Arc::new(Inner {
            server: Uuid::new_v4(),
            started_at,
            running: Mutex::default(),
            ended: broadcast::Sender::new(1024),
        }))
    }

    pub fn started_at(&self) -> Timestamp {
        self.0.started_at
    }

    /// How many sessions this server is running.
    pub fn count(&self) -> usize {
        self.running().len()
    }

    fn running(&self) -> MutexGuard<'_, HashMap<Uuid, mpsc::UnboundedSender<Request>>> {
        self.0
            .running
            .lock()
            .unwrap_or_else(PoisonError::into_inner)
    }

    /// Closes the boards on a device that was signed out.
    pub fn device_signed_out(&self, device: Uuid) {
        let _ = self.0.ended.send(device);
    }

    /// Closes every connection to a session that was deleted, or has other files.
    pub fn stop(&self, session: Uuid, code: u16) {
        self.send(session, Request::Stop(code));
    }

    /// Shows someone's new name wherever they are.
    pub fn renamed(&self, account: Uuid) {
        for running in self.running().values() {
            let _ = running.send(Request::Renamed(account));
        }
    }

    /// Which server this is, among those that share the database.
    pub fn server(&self) -> Uuid {
        self.0.server
    }

    /// Passes on a chat message that another server kept.
    pub fn written(&self, session: Uuid, message: Uuid) {
        self.send(session, Request::Written(message));
    }

    /// Makes a session notice its new code.
    pub fn look(&self, session: Uuid) {
        self.send(session, Request::Look);
    }

    /// Makes a session read itself again, and show everyone its new files.
    pub fn reload(&self, session: Uuid) {
        self.send(session, Request::Reload);
    }

    fn send(&self, session: Uuid, request: Request) {
        if let Some(running) = self.running().get(&session) {
            let _ = running.send(request);
        }
    }

    /// Asks a session something, and opens it for that if it isn't yet.
    async fn request<T>(
        &self,
        web: &Web,
        session: Uuid,
        request: impl Fn(oneshot::Sender<Result<T>>) -> Request,
    ) -> Result<(T, mpsc::UnboundedSender<Request>)> {
        // A session that is just being put away doesn't answer. Asking again
        // opens it afresh.
        for _ in 0..10 {
            let (reply, answer) = oneshot::channel();
            let running = self.find_or_run(web, session);
            if running.send(request(reply)).is_ok()
                && let Ok(answer) = answer.await
            {
                return answer.map(|answer| (answer, running));
            }
        }
        Err(Error::Internal(format!("session {session} would not open")))
    }

    /// Connects someone who is in the session.
    pub async fn join(&self, web: &Web, session: Uuid, viewer: Viewer) -> Result<Connection> {
        let request = |joined| Request::Join { viewer, joined };
        let ((id, out), session) = self.request(web, session, request).await?;
        crate::observe::metrics::window_opened();
        Ok(Connection { id, session, out })
    }

    /// Lets someone in, unless a storyteller keeps them out.
    pub async fn enter(&self, web: &Web, session: Uuid, account: Uuid) -> Result<()> {
        let request = |entered| Request::Enter { account, entered };
        self.request(web, session, request).await.map(drop)
    }

    fn find_or_run(&self, web: &Web, session: Uuid) -> mpsc::UnboundedSender<Request> {
        let mut running = self.running();
        if let Some(found) = running.get(&session).filter(|found| !found.is_closed()) {
            return found.clone();
        }
        let (requests, waiting) = mpsc::unbounded_channel();
        running.insert(session, requests.clone());
        tokio::spawn(run(web.clone(), session, requests.clone(), waiting));
        requests
    }
}

async fn run(
    web: Web,
    id: Uuid,
    own: mpsc::UnboundedSender<Request>,
    mut requests: mpsc::UnboundedReceiver<Request>,
) {
    let ended = web.sessions.0.ended.subscribe();
    let loaded = async { store::load(&mut *web.db.get().await?, id).await }.await;
    let refusal = match loaded {
        Ok(Some(saved)) => {
            let live = Live {
                web: &web,
                saved,
                around: Around {
                    voice: web.voice.is_some(),
                    ..Around::default()
                },
                voices: Voices::new(&web, id),
                windows: HashMap::new(),
                next: 0,
                settled: false,
                gathering: None,
                checks: 0,
            };
            live.serve(&mut requests, ended).await;
            None
        }
        Ok(None) => Some(None),
        Err(err) => Some(Some(err.to_string())),
    };
    {
        let mut running = web.sessions.running();
        if running.get(&id).is_some_and(|one| one.same_channel(&own)) {
            running.remove(&id);
        }
        requests.close();
    }
    // Whoever asks from now on gets another task. Whoever asked in between is
    // told why this one couldn't help, or tries again.
    while let Ok(request) = requests.try_recv() {
        let Some(refusal) = &refusal else {
            continue;
        };
        let refusal = match refusal {
            None => ErrorCode::NotFound.into(),
            Some(why) => Error::Internal(why.clone()),
        };
        match request {
            Request::Join { joined, .. } => drop(joined.send(Err(refusal))),
            Request::Enter { entered, .. } => drop(entered.send(Err(refusal))),
            _ => {}
        }
    }
}

struct Live<'a> {
    web: &'a Web,
    saved: Saved,
    around: Around,
    /// `None` on a server without voice.
    voices: Option<Voices>,
    windows: HashMap<u64, Window>,
    next: u64,
    /// Whether everyone was just shown everything, so that it needn't be again.
    settled: bool,
    /// When to show who came and went, if nothing else shows it first.
    gathering: Option<tokio::time::Instant>,
    /// Checks since names were last read.
    checks: u32,
}

/// One connection. The same person can have several.
pub struct Window {
    pub viewer: Viewer,
    out: mpsc::Sender<Out>,
    /// Views and changes to them sent, and what the last one showed.
    sent: u64,
    last: Option<Shown>,
    /// Whether they see the board, whose messages needn't be the same length.
    storyteller: bool,
    /// Whose messages they were last sent: for whom, and of which game.
    chat: Option<(Reader, u32)>,
    pub voice: Page,
    /// Something couldn't be sent, so it has to start again with all of it.
    behind: AtomicBool,
}

/// What a window was last shown, which changes are sent to.
struct Shown {
    view: Arc<Value>,
    code: String,
    content: String,
}

impl Window {
    fn close(&self, code: u16) {
        // If there is no session, dropping this end closes it too.
        let _ = self.out.try_send(Out::Close(code));
    }

    /// False if the browser doesn't keep up. Then it is let go of, and comes
    /// back for everything, because what it missed may still matter.
    pub fn tell(&self, told: &Told) -> bool {
        match serde_json::to_string(told) {
            Ok(text) => self.send(text),
            Err(_) => false,
        }
    }

    fn send(&self, mut text: String) -> bool {
        if !self.storyteller {
            let length = text.len().next_multiple_of(EVEN_LENGTH);
            text.extend(std::iter::repeat_n(' ', length - text.len()));
        }
        let size = text.len();
        let sent = self.out.try_send(Out::Text(text)).is_ok();
        if sent {
            metrics::sent(size);
        } else if !self.behind.swap(true, Ordering::Relaxed) {
            metrics::fell_behind();
        }
        sent
    }

    fn is_behind(&self) -> bool {
        self.behind.load(Ordering::Relaxed)
    }
}

/// Everyone has to close, with this code.
struct Stopped(u16);

type Going = std::result::Result<(), Stopped>;

impl Live<'_> {
    async fn serve(
        mut self,
        requests: &mut mpsc::UnboundedReceiver<Request>,
        mut ended: broadcast::Receiver<Uuid>,
    ) {
        let now = self.now();
        let people = self.saved.session.people.keys();
        self.around.away = people.map(|person| (*person, now)).collect();
        let mut check = tokio::time::interval(CHECK_EVERY);
        check.set_missed_tick_behavior(MissedTickBehavior::Delay);
        check.reset();
        let mut reports = self.voices.as_ref().map(Voices::reports);
        self.hold(true).await;
        let mut going = match self.saved.session.reopen() {
            Some(session) => self.keep(session).await,
            None => Ok(()),
        };
        if going.is_ok() {
            going = self.learn_names().await;
        }
        loop {
            let unsettled = !std::mem::take(&mut self.settled);
            if going.is_ok() && unsettled && self.gathering.is_none() {
                going = self.settle().await;
            }
            if let Err(Stopped(code)) = going {
                for (_, window) in self.windows.drain() {
                    window.close(code);
                }
                return;
            }
            let wait = self.until_due();
            let made_way = self.until_made_way();
            let gathered = gathered(self.gathering);
            going = tokio::select! {
                () = gathered => {
                    self.gathering = None;
                    Ok(())
                }
                request = requests.recv() => match request {
                    Some(request) => self.answer(request).await,
                    None => break,
                },
                device = ended.recv() => match device {
                    Ok(device) => {
                        self.close_windows(|viewer| viewer.device == device);
                        Ok(())
                    }
                    // Some notices were lost, so look at everyone.
                    Err(_) => self.check().await,
                },
                () = wait => self.catch_up().await,
                () = made_way => self.make_way().await,
                () = another(&mut reports) => self.follow_voices(),
                _ = check.tick() => self.check().await,
            };
            // Dropping a window closes its connection, once what it has is sent.
            let before = self.windows.len();
            self.windows.retain(|_, window| !window.is_behind());
            if self.windows.len() != before {
                self.gather();
            }
            if self.windows.is_empty() {
                break;
            }
        }
        // The next task to open this session reads what this one wrote, so this
        // has to happen first.
        let _ = self.settle().await;
        self.hold(false).await;
    }

    fn now(&self) -> i64 {
        self.web.clock.now().as_millisecond()
    }

    /// Waits until a choice in a vote locks, or forever.
    fn until_due(&self) -> impl Future<Output = ()> + use<> {
        let wait = self.saved.session.due().map(|due| due - self.now());
        async move {
            match wait {
                Some(wait) => {
                    let wait = wait.max(0).unsigned_abs();
                    tokio::time::sleep(Duration::from_millis(wait)).await;
                }
                None => std::future::pending().await,
            }
        }
    }

    /// Waits until someone has been away too long to keep their place, or forever.
    fn until_made_way(&self) -> impl Future<Output = ()> + use<> {
        let at = self.saved.session.makes_way_at(&self.around);
        let wait = at.map(|at| at - self.now());
        async move {
            match wait {
                Some(wait) => {
                    let wait = wait.max(0).unsigned_abs();
                    tokio::time::sleep(Duration::from_millis(wait)).await;
                }
                None => std::future::pending().await,
            }
        }
    }

    /// Players and storytellers who have been away too long go to watch instead.
    async fn make_way(&mut self) -> Going {
        let Some(session) = self.saved.session.make_way(self.now(), &self.around) else {
            return Ok(());
        };
        // Whoever was let go is new if they come back, not away since before.
        let away = &mut self.around.away;
        away.retain(|person, _| session.people.contains_key(person));
        self.keep(session).await
    }

    async fn catch_up(&mut self) -> Going {
        match self.saved.session.catch_up(self.now()) {
            Some(session) => self.keep(session).await,
            None => Ok(()),
        }
    }

    /// Saves what happened by itself.
    async fn keep(&mut self, session: Session) -> Going {
        let recent = self.saved.recent.clone();
        match self.save(session, recent).await {
            Ok(()) => Ok(()),
            Err(unsaved) => Err(unsaved.stopped()),
        }
    }

    async fn save(
        &mut self,
        session: Session,
        recent: Vec<Uuid>,
    ) -> std::result::Result<(), Unsaved> {
        let mut conn = self.web.db.get().await.map_err(Error::from)?;
        self.save_on(&mut conn, session, recent).await
    }

    async fn save_on(
        &mut self,
        conn: &mut crate::store::Connection,
        mut session: Session,
        recent: Vec<Uuid>,
    ) -> std::result::Result<(), Unsaved> {
        let saved = &mut self.saved;
        let states = (&saved.session, &mut session);
        let started = std::time::Instant::now();
        let written = store::save(conn, saved.id, saved.version, states, &recent).await;
        metrics::saved(started.elapsed());
        if !written? {
            metrics::overtaken();
            return Err(Unsaved::Overtaken);
        }
        saved.version += 1;
        saved.session = session;
        saved.recent = recent;
        Ok(())
    }

    /// Follows whoever came and went, and shows everyone what changed.
    async fn settle(&mut self) -> Going {
        self.gathering = None;
        let now = self.web.clock.now();
        let here: BTreeSet<Uuid> = self.windows.values().map(|w| w.viewer.account).collect();
        // Someone who has gone is new when they come back, not away since before.
        let people = &self.saved.session.people;
        self.around
            .away
            .retain(|person, _| people.contains_key(person));
        for person in self.saved.session.people.keys() {
            if here.contains(person) {
                self.around.away.remove(person);
            } else {
                let away = self.around.away.entry(*person);
                away.or_insert(now.as_millisecond());
            }
        }
        let session = &self.saved.session;
        let running = here
            .iter()
            .any(|one| session.part_of(*one) == Some(Part::Storyteller));
        if running != self.saved.gone_since.is_none() {
            let noted = async {
                let mut conn = self.web.db.get().await?;
                if running {
                    store::storyteller_here(&mut conn, self.saved.id).await
                } else {
                    store::storyteller_gone(&mut conn, self.saved.id, now).await
                }
            };
            match noted.await {
                Ok(()) => self.saved.gone_since = (!running).then_some(now),
                // The next time tries again.
                Err(err) => tracing::warn!("a session's countdown could not change: {err}"),
            }
        }
        if !running && let Some(session) = self.saved.session.hold(now.as_millisecond()) {
            self.keep(session).await?;
        }
        let ends = self
            .saved
            .gone_since
            .map(|gone| sweep::deleted_at(self.web, gone));
        self.around.ends_at = ends.map(|ends| ends.as_millisecond());
        self.show();
        self.show_chat().await;
        if let Some(voices) = &mut self.voices {
            voices.follow(&self.saved.session, &mut self.windows);
        }
        Ok(())
    }

    /// Only where people talk changed: the voice server and their pages follow,
    /// and nothing else needs to be shown again.
    fn follow_voices(&mut self) -> Going {
        if let Some(voices) = &mut self.voices {
            voices.follow(&self.saved.session, &mut self.windows);
        }
        self.settled = true;
        Ok(())
    }

    fn reader(&self, account: Uuid) -> Option<Reader> {
        self.saved.session.part_of(account).map(Reader::from)
    }

    /// Sends what was written so far to whoever has just come or has another part.
    async fn show_chat(&mut self) {
        let game = self.saved.session.number;
        let mut new = Vec::new();
        for (id, window) in &self.windows {
            let chat = self.reader(window.viewer.account).map(|one| (one, game));
            if window.chat != chat {
                // Saving a new game removed all text, so there is nothing to read.
                let cleared = window.chat.is_some_and(|(_, was)| was != game);
                new.push((*id, window.viewer.account, chat, cleared));
            }
        }
        for (id, account, chat, cleared) in new {
            let history = async {
                let Some((reader, _)) = chat else {
                    return Ok(None);
                };
                if cleared {
                    return Ok(Some(Vec::new()));
                }
                let mut conn = self.web.db.get().await?;
                let now = self.web.clock.now();
                let messages =
                    chat::history(&mut conn, self.saved.id, account, reader, now).await?;
                Ok::<_, Error>(Some(messages))
            };
            let history = history.await;
            let Some(window) = self.windows.get_mut(&id) else {
                continue;
            };
            match history {
                Ok(messages) => {
                    // Nothing is said if there is nothing to take back.
                    let before = window.chat.is_some();
                    window.chat = chat;
                    if let Some(messages) = messages.filter(|all| before || !all.is_empty()) {
                        window.tell(&Told::Chat {
                            afresh: true,
                            messages,
                        });
                    }
                }
                Err(err) => tracing::warn!("a chat could not be read: {err}"),
            }
        }
    }

    async fn say(&mut self, connection: u64, message: NewMessage) {
        let Some(window) = self.windows.get(&connection) else {
            return;
        };
        let (viewer, command_id) = (window.viewer, message.id);
        let told = match self.try_to_say(viewer.account, message).await {
            Ok(None) => Told::Accepted { command_id },
            Ok(Some(reason)) => Told::Rejected {
                command_id,
                reason: reason.into(),
            },
            Err(err) => {
                tracing::error!("a message was not kept: {err}");
                Told::Rejected {
                    command_id,
                    reason: ErrorCode::ServerError.message().into(),
                }
            }
        };
        if let Some(window) = self.windows.get(&connection) {
            window.tell(&told);
        }
    }

    /// Passes a message on, or says why not.
    async fn try_to_say(&self, from: Uuid, new: NewMessage) -> Result<Option<&'static str>> {
        let channel = match Channel::of(&self.saved.session, from, new.to) {
            Ok(channel) => channel,
            Err(reason) => return Ok(Some(reason)),
        };
        let text = new.text.trim();
        let length = text.chars().count();
        if length == 0 || length > CHAT_MAX || text.chars().any(char::is_control) {
            return Ok(Some("Write 1 to 500 characters."));
        }
        let now = self.web.clock.now();
        let note = Note {
            id: new.id,
            channel,
            from,
            text: text.into(),
            at: now,
        };
        let mut conn = self.web.db.get().await?;
        if chat::too_fast(&mut conn, self.saved.id, from, now).await? {
            return Ok(Some("Wait a moment before writing more."));
        }
        if !chat::keep(&mut conn, self.saved.id, &note).await? {
            return Ok(None);
        }
        let server = self.web.sessions.server();
        // Others hear of it later, or not at all, if this fails.
        if let Err(err) = chat::tell_servers(&mut conn, server, self.saved.id, note.id).await {
            tracing::warn!("other servers weren't told of a message: {err}");
        }
        self.pass_on(&note);
        Ok(None)
    }

    /// Shows a message to whoever may read it here.
    fn pass_on(&self, note: &Note) {
        // Everyone sees that one was passed, but not what it says.
        let seat = |person| match self.saved.session.part_of(person) {
            Some(Part::Player { seat }) => Some(seat),
            _ => None,
        };
        let between = note.channel.between_players();
        let between = between.and_then(|to| Some((seat(note.from)?, seat(to)?)));
        let passed = between.map(|(from, to)| Told::Passed {
            from,
            to,
            length: note.text.chars().count() as u32,
        });
        for window in self.windows.values() {
            let who = window.viewer.account;
            let reader = self.reader(who);
            let message = reader.and_then(|one| note.seen_by(who, one, &self.around.names));
            if let Some(message) = message {
                window.tell(&Told::Chat {
                    afresh: false,
                    messages: vec![message],
                });
            }
            if let Some(passed) = &passed {
                window.tell(passed);
            }
        }
    }

    /// A message another server kept, for those here.
    async fn written(&mut self, message: Uuid) -> Going {
        let found = async {
            let mut conn = self.web.db.get().await?;
            chat::note(&mut conn, self.saved.id, message).await
        };
        match found.await {
            Ok(Some(note)) => self.pass_on(&note),
            // Cleared with its game already.
            Ok(None) => {}
            Err(err) => tracing::warn!("a message from another server could not be read: {err}"),
        }
        self.settled = true;
        Ok(())
    }

    async fn answer(&mut self, request: Request) -> Going {
        match request {
            Request::Join { viewer, joined } => {
                let _ = joined.send(self.join(viewer));
                self.gather();
                Ok(())
            }
            Request::Leave(connection) => {
                self.windows.remove(&connection);
                self.gather();
                Ok(())
            }
            Request::Enter { account, entered } => {
                let (answer, going) = self.enter(account).await;
                let _ = entered.send(answer);
                going
            }
            Request::Do {
                connection,
                asked,
                done,
            } => {
                let outcome = self.carry_out(connection, asked).await;
                let _ = done.send(());
                outcome
            }
            Request::Say {
                connection,
                message,
                done,
            } => {
                self.say(connection, message).await;
                let _ = done.send(());
                Ok(())
            }
            Request::Voice { connection, said } => {
                if let (Some(voices), Some(window)) =
                    (&mut self.voices, self.windows.get_mut(&connection))
                {
                    voices.hear(&mut window.voice, said);
                }
                self.follow_voices()
            }
            Request::Look => self.check().await,
            Request::Reload => self.reload().await,
            Request::Written(message) => self.written(message).await,
            Request::Renamed(account) if self.saved.session.people.contains_key(&account) => {
                self.learn_names().await
            }
            Request::Renamed(_) => Ok(()),
            Request::Stop(code) => Err(Stopped(code)),
        }
    }

    fn join(&mut self, viewer: Viewer) -> Result<(u64, mpsc::Receiver<Out>)> {
        if self.saved.session.part_of(viewer.account).is_none() {
            return Err(ErrorCode::NotFound.into());
        }
        let theirs = self.windows.iter();
        let theirs = theirs.filter(|(_, window)| window.viewer.account == viewer.account);
        let mut theirs: Vec<u64> = theirs.map(|(id, _)| *id).collect();
        theirs.sort();
        if theirs.len() >= MOST_WINDOWS
            && let Some(oldest) = self.windows.remove(&theirs[0])
        {
            oldest.close(closed::TOO_MANY);
        }
        let (out, told) = mpsc::channel(WAITING);
        self.next += 1;
        let window = Window {
            viewer,
            out,
            sent: 0,
            last: None,
            storyteller: false,
            chat: None,
            voice: Page::default(),
            behind: AtomicBool::new(false),
        };
        self.windows.insert(self.next, window);
        Ok((self.next, told))
    }

    async fn enter(&mut self, account: Uuid) -> (Result<()>, Going) {
        let session = &self.saved.session;
        let now = self.now();
        if session.part_of(account).is_some() {
            return (Ok(()), Ok(()));
        }
        if session.removed.contains(&account) {
            return (Err(ErrorCode::RemovedFromSession.into()), Ok(()));
        }
        // Someone who has left makes place for someone new.
        let spectators = session.people.iter();
        let spectators: Vec<Uuid> = spectators
            .filter(|(_, person)| person.part == Part::Spectator)
            .map(|(id, _)| *id)
            .collect();
        let mut session = session.clone();
        if spectators.len() >= MOST_SPECTATORS {
            let away = |id: &Uuid| Some((*self.around.away.get(id)?, *id));
            match spectators.iter().filter_map(away).min() {
                Some((_, longest)) => session = session.forget(longest, now),
                None => return (Err(ErrorCode::SessionFull.into()), Ok(())),
            }
        }
        let Some(session) = session.enter(account, now) else {
            return (Err(ErrorCode::RemovedFromSession.into()), Ok(()));
        };
        if let Err(stopped) = self.keep(session).await {
            let why = Error::Internal("someone could not be let in".into());
            return (Err(why), Err(stopped));
        }
        (Ok(()), self.learn_names().await)
    }

    /// What everyone is called now. Their seats follow.
    /// Says that this server runs the session, for a while, or no longer.
    async fn hold(&self, holds: bool) {
        let until = holds.then(|| self.web.clock.now() + HELD_FOR);
        let held = async {
            let mut conn = self.web.db.get().await?;
            store::hold(&mut conn, self.saved.id, until).await
        };
        if let Err(err) = held.await {
            tracing::warn!("a session could not be held: {err}");
        }
    }

    async fn learn_names(&mut self) -> Going {
        let session = &self.saved.session;
        let people: Vec<Uuid> = session
            .people
            .keys()
            .chain(&session.removed)
            .copied()
            .collect();
        let names = async {
            let mut conn = self.web.db.get().await?;
            let names = store::names(&mut conn, &people).await?;
            Ok::<_, Error>((names, store::pictures(&mut conn, &people).await?))
        };
        match names.await {
            Ok(((names, pronouns), pictures)) => {
                let before = std::mem::replace(&mut self.around.names, names);
                self.around.pronouns = pronouns;
                self.around.pictures = pictures;
                let renamed = before.into_iter().filter_map(|(who, old)| {
                    let new = self.around.names.get(&who).filter(|new| **new != old)?;
                    Some((who, old, new.clone()))
                });
                let renamed: Vec<_> = renamed.collect();
                if let Some(session) = self.saved.session.rename(&renamed) {
                    return self.keep(session).await;
                }
            }
            Err(err) => tracing::warn!("people's names could not be read: {err}"),
        }
        Ok(())
    }

    /// Sends everyone their view, if it changed.
    fn show(&mut self) {
        let started = std::time::Instant::now();
        self.show_now();
        metrics::shown(started.elapsed());
    }

    fn show_now(&mut self) {
        let now = self.now();
        let Self {
            saved,
            windows,
            around,
            ..
        } = self;
        // Someone's windows all see the same.
        let everyone = saved.session.views(&saved.content, around);
        let mut views: HashMap<Uuid, Option<(View, Arc<Value>)>> = HashMap::new();
        windows.retain(|_, window| {
            let account = window.viewer.account;
            let view = views.entry(account).or_insert_with(|| {
                let view = everyone.of(account)?;
                let value = serde_json::to_value(&view).unwrap_or_default();
                Some((view, Arc::new(value)))
            });
            let Some((view, value)) = view.as_ref() else {
                let removed = saved.session.removed.contains(&account);
                window.close(if removed {
                    closed::REMOVED
                } else {
                    closed::GONE
                });
                return false;
            };
            // Changes are to the last view, with the same code and files.
            let before = window
                .last
                .as_ref()
                .filter(|last| last.code == saved.code && last.content == saved.content_name);
            if before.is_some_and(|before| *before.view == **value) {
                return true;
            }
            window.sent += 1;
            let number = window.sent;
            let changes = before.and_then(|before| {
                let changes = changes::between(&before.view, value);
                let told = Told::Changes {
                    number,
                    now,
                    changes,
                };
                let text = serde_json::to_string(&told).ok()?;
                (text.len() <= MOST_CHANGES).then_some(text)
            });
            let text = changes.or_else(|| {
                let told = Told::View {
                    number,
                    now,
                    code: saved.code.clone(),
                    content: saved.content_name.clone(),
                    view: view.clone(),
                };
                serde_json::to_string(&told).ok()
            });
            window.last = Some(Shown {
                view: value.clone(),
                code: saved.code.clone(),
                content: saved.content_name.clone(),
            });
            window.storyteller = matches!(view, View::Storyteller(_));
            text.is_some_and(|text| window.send(text))
        });
    }

    fn close_windows(&mut self, which: impl Fn(&Viewer) -> bool) {
        self.windows.retain(|_, window| {
            let close = which(&window.viewer);
            if close {
                window.close(closed::SIGNED_OUT);
            }
            !close
        });
    }

    /// Shows who came and went soon, together with whoever else does.
    fn gather(&mut self) {
        let soon = tokio::time::Instant::now() + GATHER;
        self.gathering.get_or_insert(soon);
    }

    /// Takes the session as it is saved now, with its new files, and keeps
    /// everyone's connection. Their pages fetch the files when they see their
    /// new name.
    async fn reload(&mut self) -> Going {
        let loaded = async { store::load(&mut *self.web.db.get().await?, self.saved.id).await };
        match loaded.await {
            Ok(Some(saved)) => {
                if saved.version != self.saved.version {
                    self.saved = saved;
                }
                Ok(())
            }
            Ok(None) => Err(Stopped(closed::GONE)),
            // The next look notices that it changed, and starts again.
            Err(err) => {
                tracing::warn!("a session could not be read again: {err}");
                Ok(())
            }
        }
    }

    /// Looks whether everyone here still may be, and whether the session does.
    async fn check(&mut self) -> Going {
        let before = (self.windows.len(), self.saved.code.clone());
        let started = std::time::Instant::now();
        let going = self.look_around().await;
        metrics::checked(started.elapsed());
        // Most looks change nothing, and then nobody needs to be shown anything.
        // Reading names again may change what people are called.
        let quiet = self.windows.len() == before.0 && self.saved.code == before.1;
        if going.is_ok() && quiet && self.checks != 0 {
            self.settled = true;
        }
        going
    }

    async fn look_around(&mut self) -> Going {
        let looked = async {
            let mut conn = self.web.db.get().await?;
            let asked: Vec<Uuid> = self.windows.values().map(|w| w.viewer.device).collect();
            let good = devices::still_good(&mut conn, &asked, self.web.clock.now()).await?;
            let found = store::look(&mut conn, self.saved.id).await?;
            let counting = found.as_ref().is_some_and(|found| found.counting);
            if self.saved.gone_since.is_none() && counting {
                // Another server that starts thinks nobody is here.
                store::storyteller_here(&mut conn, self.saved.id).await?;
            }
            Ok::<_, Error>((good, found))
        };
        match looked.await {
            Ok((good, found)) => {
                self.close_windows(|viewer| !good.contains(&viewer.device));
                match found {
                    None => {
                        let late = self.around.ends_at.is_some_and(|ends| ends <= self.now());
                        Err(Stopped(if late {
                            closed::STORYTELLER_GONE
                        } else {
                            closed::GONE
                        }))
                    }
                    Some(found) if found.version != self.saved.version => {
                        metrics::overtaken();
                        Err(Stopped(closed::RECONNECT))
                    }
                    Some(found) => {
                        self.saved.code = found.code;
                        // Changed names are heard of at once, from every server.
                        self.checks += 1;
                        if self.checks < NOW_AND_THEN {
                            return Ok(());
                        }
                        self.checks = 0;
                        self.hold(true).await;
                        self.learn_names().await
                    }
                }
            }
            Err(err) => {
                tracing::warn!("open sessions could not be checked: {err}");
                Ok(())
            }
        }
    }

    async fn carry_out(&mut self, connection: u64, asked: Asked) -> Going {
        let Some(window) = self.windows.get(&connection) else {
            return Ok(());
        };
        let viewer = window.viewer;
        let command_id = asked.command_id;
        let kind = command_kind(&asked.command);
        let span = tracing::info_span!(
            "command",
            otel.name = format!("command {kind}"),
            command = kind.as_str(),
            outcome = tracing::field::Empty,
        );
        let started = std::time::Instant::now();
        let done = |outcome: Outcome| {
            span.record("outcome", outcome.name());
            metrics::command(&kind, outcome, started.elapsed());
        };
        let answer = match self.try_out(viewer, asked).instrument(span.clone()).await {
            Ok(Some(answer)) => answer,
            Ok(None) => {
                done(Outcome::Rejected);
                self.close_windows(|one| one.device == viewer.device);
                return Ok(());
            }
            Err(unsaved) => {
                done(Outcome::Failed);
                return Err(unsaved.stopped());
            }
        };
        // The change comes before its answer.
        let settled = self.settle().instrument(span.clone()).await;
        done(match &answer {
            _ if settled.is_err() => Outcome::Failed,
            Answer::Accepted => Outcome::Accepted,
            Answer::Refused(Refusal::Warned(_)) => Outcome::Warned,
            Answer::Refused(Refusal::Rejected(_)) => Outcome::Rejected,
        });
        settled?;
        self.settled = true;
        let told = match answer {
            Answer::Accepted => Told::Accepted { command_id },
            Answer::Refused(Refusal::Warned(warnings)) => Told::Warning {
                command_id,
                warnings,
            },
            Answer::Refused(Refusal::Rejected(rejection)) => Told::Rejected {
                command_id,
                reason: rejection.to_string(),
            },
        };
        if let Some(window) = self.windows.get(&connection) {
            window.tell(&told);
        }
        Ok(())
    }

    /// Does what was asked and saves it. `None` if their device was signed out,
    /// also when nobody was told: then nothing may happen.
    async fn try_out(
        &mut self,
        viewer: Viewer,
        asked: Asked,
    ) -> std::result::Result<Option<Answer>, Unsaved> {
        let now = self.web.clock.now();
        // One connection for the device and the save.
        let mut conn = self.web.db.get().await.map_err(Error::from)?;
        if devices::still_good(&mut conn, &[viewer.device], now)
            .await?
            .is_empty()
        {
            return Ok(None);
        }
        let saved = &self.saved;
        if saved.session.part_of(viewer.account).is_none() {
            return Ok(Some(Answer::Refused(Rejection::NotAllowed.into())));
        }
        if saved.recent.contains(&asked.command_id) {
            return Ok(Some(Answer::Accepted));
        }
        let changed = saved.session.handle(
            &saved.content,
            viewer.account,
            &asked.command,
            &asked.acknowledged,
            &mut Given {
                now: now.as_millisecond(),
                random: &mut rand::random,
                around: &self.around,
            },
        );
        let session = match changed {
            Ok(session) => session,
            Err(refusal) => return Ok(Some(Answer::Refused(refusal))),
        };
        let ends_night = Voices::ends_night(&saved.session, &session);
        let mut recent = saved.recent.clone();
        recent.push(asked.command_id);
        let extra = recent.len().saturating_sub(REMEMBERED);
        recent.drain(..extra);
        self.save_on(&mut conn, session, recent).await?;
        drop(conn);
        // Saved first, so that they don't close for a night that goes on. Nobody
        // is told before they are closed.
        if ends_night && let Some(voices) = &self.voices {
            voices.close_nights().await;
        }
        Ok(Some(Answer::Accepted))
    }
}

/// Waits until it is time to show who came and went, or forever.
async fn gathered(until: Option<tokio::time::Instant>) {
    match until {
        Some(until) => tokio::time::sleep_until(until).await,
        None => std::future::pending().await,
    }
}

/// Waits for the voice server's next report, or forever on a server without one.
async fn another(reports: &mut Option<watch::Receiver<Report>>) {
    if let Some(reports) = reports
        && reports.changed().await.is_ok()
    {
        return;
    }
    std::future::pending().await
}

enum Answer {
    Accepted,
    Refused(Refusal),
}

enum Unsaved {
    /// Another server or request changed the session first.
    Overtaken,
    Failed(Error),
}

impl Unsaved {
    /// Everyone connects again, reads what the database has, and repeats what
    /// wasn't confirmed.
    fn stopped(self) -> Stopped {
        if let Self::Failed(err) = self {
            // Whether it was saved is unknown.
            tracing::error!("a change to a session was not confirmed: {err}");
        }
        Stopped(closed::RECONNECT)
    }
}

impl From<Error> for Unsaved {
    fn from(err: Error) -> Self {
        Self::Failed(err)
    }
}

/// The name a command goes by in the protocol, such as `moveToken`.
fn command_kind(command: &lots_core::command::Command) -> String {
    serde_json::to_value(command)
        .ok()
        .and_then(|value| value.get("type")?.as_str().map(str::to_string))
        .unwrap_or_else(|| "unknown".into())
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn a_window_that_cant_keep_up_is_let_go_of() {
        let (out, mut told) = mpsc::channel(1);
        let window = Window {
            viewer: Viewer {
                account: Uuid::nil(),
                device: Uuid::nil(),
            },
            out,
            sent: 0,
            last: None,
            storyteller: false,
            chat: None,
            voice: Page::default(),
            behind: AtomicBool::new(false),
        };
        let pong = Told::Pong { ping: 1, now: 2 };
        assert!(window.tell(&pong));
        assert!(!window.is_behind());
        assert!(!window.tell(&pong));
        assert!(window.is_behind());
        // Even once there is room again, it has missed something.
        told.try_recv().unwrap();
        assert!(window.tell(&pong));
        assert!(window.is_behind());
    }
}
