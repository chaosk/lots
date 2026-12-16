//! Rooms with an open board. One task owns each: it alone changes the game in
//! it, saves it, and tells every open board.

use std::collections::HashMap;
use std::sync::{Arc, Mutex, MutexGuard, PoisonError};
use std::time::Duration;

use chrono::{DateTime, Utc};
use lots_core::command::{Refusal, Rejection};
use lots_core::game::Given;
use lots_core::part::Part;
use lots_core::view::View;
use lots_types::ErrorCode;
use lots_types::rooms::{Asked, Told, closed};
use tokio::sync::{broadcast, mpsc, oneshot};
use tokio::time::MissedTickBehavior;
use uuid::Uuid;

use super::store::{self, Saved};
use crate::accounts::sessions;
use crate::error::{Error, Result};
use crate::serve::Web;

/// How often an open board's access is checked, in case a notice was missed.
/// People lose access within five seconds.
const CHECK_EVERY: Duration = Duration::from_secs(3);
/// Commands remembered, so that one sent again has no second effect.
const REMEMBERED: usize = 200;
/// What may wait for a slow browser before it has to connect again.
const WAITING: usize = 64;

/// The rooms that this server runs.
#[derive(Clone)]
pub struct Rooms(Arc<Inner>);

struct Inner {
    started_at: DateTime<Utc>,
    running: Mutex<HashMap<Uuid, mpsc::UnboundedSender<Request>>>,
    /// Sessions that have just ended.
    ended: broadcast::Sender<Uuid>,
}

/// Someone with a board open.
#[derive(Clone, Copy)]
pub struct Viewer {
    pub account: Uuid,
    pub session: Uuid,
}

/// What an open board is sent.
pub enum Out {
    Told(Box<Told>),
    /// The last thing, with one of the codes in [`closed`].
    Close(u16),
}

enum Request {
    Join {
        viewer: Viewer,
        out: mpsc::Sender<Out>,
        joined: oneshot::Sender<Result<u64>>,
    },
    Leave(u64),
    Do {
        connection: u64,
        asked: Asked,
        done: oneshot::Sender<()>,
    },
    /// Closes every board with this code.
    Stop(u16),
}

/// An open board's end of the line. Dropping it leaves the room.
pub struct Connection {
    id: u64,
    room: mpsc::UnboundedSender<Request>,
    pub out: mpsc::Receiver<Out>,
}

impl Connection {
    /// Waits until the command has been answered, so one board can't pile up
    /// work.
    pub async fn ask(&self, asked: Asked) {
        let (done, answered) = oneshot::channel();
        let request = Request::Do {
            connection: self.id,
            asked,
            done,
        };
        if self.room.send(request).is_ok() {
            let _ = answered.await;
        }
    }
}

impl Drop for Connection {
    fn drop(&mut self) {
        let _ = self.room.send(Request::Leave(self.id));
    }
}

impl Rooms {
    pub fn new(started_at: DateTime<Utc>) -> Self {
        Self(Arc::new(Inner {
            started_at,
            running: Mutex::default(),
            ended: broadcast::Sender::new(1024),
        }))
    }

    pub fn started_at(&self) -> DateTime<Utc> {
        self.0.started_at
    }

    fn running(&self) -> MutexGuard<'_, HashMap<Uuid, mpsc::UnboundedSender<Request>>> {
        self.0
            .running
            .lock()
            .unwrap_or_else(PoisonError::into_inner)
    }

    /// Closes the boards of a session that has ended.
    pub fn session_ended(&self, session: Uuid) {
        let _ = self.0.ended.send(session);
    }

    /// Closes every board of a room that was deleted, or has other files.
    pub fn stop(&self, room: Uuid, code: u16) {
        if let Some(running) = self.running().get(&room) {
            let _ = running.send(Request::Stop(code));
        }
    }

    /// Opens a room's board.
    pub async fn join(&self, web: &Web, room: Uuid, viewer: Viewer) -> Result<Connection> {
        // A room that is just being put away doesn't answer. Asking again
        // opens it afresh.
        for _ in 0..10 {
            let (out, told) = mpsc::channel(WAITING);
            let (joined, answer) = oneshot::channel();
            let running = self.find_or_run(web, room);
            let request = Request::Join {
                viewer,
                out,
                joined,
            };
            if running.send(request).is_ok()
                && let Ok(answer) = answer.await
            {
                return answer.map(|id| Connection {
                    id,
                    room: running,
                    out: told,
                });
            }
        }
        Err(Error::Internal(format!("room {room} would not open")))
    }

    fn find_or_run(&self, web: &Web, room: Uuid) -> mpsc::UnboundedSender<Request> {
        let mut running = self.running();
        if let Some(found) = running.get(&room).filter(|found| !found.is_closed()) {
            return found.clone();
        }
        let (requests, waiting) = mpsc::unbounded_channel();
        running.insert(room, requests.clone());
        tokio::spawn(run(web.clone(), room, requests.clone(), waiting));
        requests
    }
}

async fn run(
    web: Web,
    id: Uuid,
    own: mpsc::UnboundedSender<Request>,
    mut requests: mpsc::UnboundedReceiver<Request>,
) {
    let ended = web.rooms.0.ended.subscribe();
    let loaded = async { store::load(&mut *web.db.get().await?, id).await }.await;
    let refusal = match loaded {
        Ok(Some(saved)) => {
            let live = Live {
                web: &web,
                saved,
                boards: HashMap::new(),
                next: 0,
            };
            live.serve(&mut requests, ended).await;
            None
        }
        Ok(None) => Some(None),
        Err(err) => Some(Some(err.to_string())),
    };
    {
        let mut running = web.rooms.running();
        if running.get(&id).is_some_and(|one| one.same_channel(&own)) {
            running.remove(&id);
        }
        requests.close();
    }
    // Whoever asks from now on gets another task. Whoever asked in between is
    // told why this one couldn't help, or tries again.
    while let Ok(request) = requests.try_recv() {
        if let (Request::Join { joined, .. }, Some(refusal)) = (request, &refusal) {
            let _ = joined.send(Err(match refusal {
                None => ErrorCode::NotFound.into(),
                Some(why) => Error::Internal(why.clone()),
            }));
        }
    }
}

struct Live<'a> {
    web: &'a Web,
    saved: Saved,
    boards: HashMap<u64, Board>,
    next: u64,
}

struct Board {
    viewer: Viewer,
    out: mpsc::Sender<Out>,
    /// Views sent, and the last one.
    sent: u64,
    last: Option<View>,
}

impl Board {
    fn close(&self, code: u16) {
        // If there is no room, dropping this end closes it too.
        let _ = self.out.try_send(Out::Close(code));
    }
}

/// Every board has to close, with this code.
struct Stopped(u16);

impl Live<'_> {
    async fn serve(
        mut self,
        requests: &mut mpsc::UnboundedReceiver<Request>,
        mut ended: broadcast::Receiver<Uuid>,
    ) {
        let mut check = tokio::time::interval(CHECK_EVERY);
        check.set_missed_tick_behavior(MissedTickBehavior::Delay);
        check.reset();
        loop {
            let going = tokio::select! {
                request = requests.recv() => match request {
                    Some(request) => self.answer(request).await,
                    None => break,
                },
                session = ended.recv() => match session {
                    Ok(session) => {
                        self.close_boards(|viewer| viewer.session == session);
                        Ok(())
                    }
                    // Some notices were lost, so look at everyone.
                    Err(_) => self.check().await,
                },
                _ = check.tick() => self.check().await,
            };
            if let Err(Stopped(code)) = going {
                for (_, board) in self.boards.drain() {
                    board.close(code);
                }
            }
            if self.boards.is_empty() {
                break;
            }
        }
        // The next task to open this room reads what this one wrote, so this
        // has to happen first.
        let now = self.web.clock.now();
        let noted = async {
            store::storyteller_gone(&mut *self.web.db.get().await?, self.saved.id, now).await
        };
        if let Err(err) = noted.await {
            tracing::warn!("a room's countdown did not start: {err}");
        }
    }

    async fn answer(&mut self, request: Request) -> std::result::Result<(), Stopped> {
        match request {
            Request::Join {
                viewer,
                out,
                joined,
            } => {
                let answer = self.join(viewer, out).await;
                let _ = joined.send(answer);
                Ok(())
            }
            Request::Leave(connection) => {
                self.boards.remove(&connection);
                Ok(())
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
            Request::Stop(code) => Err(Stopped(code)),
        }
    }

    async fn join(&mut self, viewer: Viewer, out: mpsc::Sender<Out>) -> Result<u64> {
        if self.saved.game.part_of(viewer.account) != Some(Part::Storyteller) {
            return Err(ErrorCode::NotFound.into());
        }
        let here = store::storyteller_here(&mut *self.web.db.get().await?, self.saved.id).await?;
        if here.is_none() {
            return Err(ErrorCode::NotFound.into());
        }
        self.next += 1;
        self.boards.insert(
            self.next,
            Board {
                viewer,
                out,
                sent: 0,
                last: None,
            },
        );
        self.show();
        Ok(self.next)
    }

    /// Sends everyone their view, if it changed.
    fn show(&mut self) {
        let Self { saved, boards, .. } = self;
        let now = self.web.clock.now().timestamp_millis();
        boards.retain(|_, board| {
            let Some(view) = saved.game.view(&saved.content, board.viewer.account) else {
                board.close(closed::GONE);
                return false;
            };
            if board.last.as_ref() == Some(&view) {
                return true;
            }
            board.sent += 1;
            board.last = Some(view.clone());
            let told = Told::View {
                number: board.sent,
                now,
                content: saved.content_name.clone(),
                view,
            };
            board.out.try_send(Out::Told(Box::new(told))).is_ok()
        });
    }

    fn close_boards(&mut self, which: impl Fn(&Viewer) -> bool) {
        self.boards.retain(|_, board| {
            let close = which(&board.viewer);
            if close {
                board.close(closed::SIGNED_OUT);
            }
            !close
        });
    }

    /// Looks whether everyone here still may be, and whether the room does.
    async fn check(&mut self) -> std::result::Result<(), Stopped> {
        let looked = async {
            let mut conn = self.web.db.get().await?;
            let asked: Vec<Uuid> = self.boards.values().map(|b| b.viewer.session).collect();
            let good = sessions::still_good(&mut conn, &asked, self.web.clock.now()).await?;
            let version = store::storyteller_here(&mut conn, self.saved.id).await?;
            Ok::<_, Error>((good, version))
        };
        match looked.await {
            Ok((good, version)) => {
                self.close_boards(|viewer| !good.contains(&viewer.session));
                match version {
                    None => Err(Stopped(closed::GONE)),
                    Some(version) if version != self.saved.version => {
                        Err(Stopped(closed::RECONNECT))
                    }
                    Some(_) => Ok(()),
                }
            }
            Err(err) => {
                tracing::warn!("open boards could not be checked: {err}");
                Ok(())
            }
        }
    }

    async fn carry_out(
        &mut self,
        connection: u64,
        asked: Asked,
    ) -> std::result::Result<(), Stopped> {
        let Some(board) = self.boards.get(&connection) else {
            return Ok(());
        };
        let viewer = board.viewer;
        let command_id = asked.command_id;
        let answer = match self.try_out(viewer, asked).await {
            Ok(Some(answer)) => answer,
            Ok(None) => {
                self.close_boards(|one| one.session == viewer.session);
                return Ok(());
            }
            Err(Unsaved::Overtaken) => return Err(Stopped(closed::RECONNECT)),
            // Whether it was saved is unknown. Every board connects again,
            // reads what the database has, and repeats what wasn't confirmed.
            Err(Unsaved::Failed(err)) => {
                tracing::error!("a change to a game was not confirmed: {err}");
                return Err(Stopped(closed::RECONNECT));
            }
        };
        self.show();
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
        if let Some(board) = self.boards.get(&connection) {
            let _ = board.out.try_send(Out::Told(Box::new(told)));
        }
        Ok(())
    }

    /// Does what was asked and saves it. `None` if their session has ended.
    async fn try_out(
        &mut self,
        viewer: Viewer,
        asked: Asked,
    ) -> std::result::Result<Option<Answer>, Unsaved> {
        let mut conn = self.web.db.get().await.map_err(Error::from)?;
        let now = self.web.clock.now();
        let good = sessions::still_good(&mut conn, &[viewer.session], now).await?;
        if good.is_empty() {
            return Ok(None);
        }
        let saved = &mut self.saved;
        if saved.game.part_of(viewer.account).is_none() {
            return Ok(Some(Answer::Refused(Rejection::NotAllowed.into())));
        }
        if saved.recent.contains(&asked.command_id) {
            return Ok(Some(Answer::Accepted));
        }
        let changed = saved.game.handle(
            &saved.content,
            viewer.account,
            &asked.command,
            &asked.acknowledged,
            &mut Given {
                now: now.timestamp_millis(),
                random: &mut rand::random,
            },
        );
        let game = match changed {
            Ok(game) => game,
            Err(refusal) => return Ok(Some(Answer::Refused(refusal))),
        };
        let mut recent = saved.recent.clone();
        recent.push(asked.command_id);
        let extra = recent.len().saturating_sub(REMEMBERED);
        recent.drain(..extra);
        if !store::save(&mut conn, saved.id, saved.version, &game, &recent).await? {
            return Err(Unsaved::Overtaken);
        }
        saved.version += 1;
        saved.game = game;
        saved.recent = recent;
        Ok(Some(Answer::Accepted))
    }
}

enum Answer {
    Accepted,
    Refused(Refusal),
}

enum Unsaved {
    /// Another server or request changed the room first.
    Overtaken,
    Failed(Error),
}

impl From<Error> for Unsaved {
    fn from(err: Error) -> Self {
        Self::Failed(err)
    }
}
