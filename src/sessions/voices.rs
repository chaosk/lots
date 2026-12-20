//! Which of a session's pages is connected to which conversation. The session
//! decides, the voice server follows, and browsers are told where to go.

use std::collections::{BTreeMap, BTreeSet, HashMap};

use jiff::{SignedDuration, Timestamp};
use lots_core::session::Session;
use lots_core::talk::{Room, Sends};
use lots_types::sessions::{Entry, Told, VoiceSaid, VoiceState};
use tokio::sync::watch;
use uuid::Uuid;

use super::live::Window;
use hmac::{Hmac, KeyInit, Mac};
use sha2::Sha256;

use crate::serve::Web;
use crate::voice::{Conversation, Line, PASS_SECONDS, Person, Report, Voice, Wanted};

pub struct Voices {
    web: Web,
    voice: Voice,
    line: Line,
    session: Uuid,
    /// What conversations are called at the voice server. Each has a name that
    /// nobody could guess, and which any server that runs the session gives it.
    names: BTreeMap<Room, Name>,
    /// Goes up with everything that a page says.
    count: u64,
    /// The passes that could still be used: when the last one for each
    /// conversation and person was made.
    passes: BTreeMap<String, BTreeMap<Uuid, Timestamp>>,
}

struct Name {
    name: String,
    again: u32,
}

/// Who someone is while they only look at the circle from elsewhere. Not who
/// they are, so that this never stands in the way of their own connection there.
/// Nobody else sees it: such passes are hidden.
fn watcher(who: Uuid) -> Uuid {
    Uuid::from_u128(who.as_u128() ^ 0x5eed_0000_0000_0000_0000_0000_0000_0001)
}

/// What a page has to do with sound.
#[derive(Default)]
pub struct Page {
    /// When it last wanted the person's sound. Higher is later.
    wanted: Option<u64>,
    /// What it was last told.
    told: Option<Place>,
    /// Where it says it is connected.
    arrived: BTreeMap<String, u64>,
    /// How often it lost its connection to each. One says nothing about the others.
    lost: BTreeMap<String, u32>,
}

#[derive(Clone, Debug, PartialEq, Eq)]
struct Place {
    state: VoiceState,
    here: Option<Visit>,
    aside: Option<Visit>,
    /// By day, away from the circle: its cameras, to look at only.
    watch: Option<Visit>,
}

/// One connection. If any of this changes, it takes another.
#[derive(Clone, Debug, PartialEq, Eq)]
struct Visit {
    name: String,
    shown: bool,
    /// How often the page had lost a connection by then.
    lost: u32,
}

impl Place {
    fn visits(&self) -> impl Iterator<Item = &Visit> {
        self.here.iter().chain(&self.aside).chain(&self.watch)
    }
}

/// What a conversation is called at the voice server: the same on every server,
/// and nothing that can be guessed without the secret. Day and night chats each
/// have an ID of their own.
fn name_of(web: &Web, session: Uuid, room: Room) -> String {
    let room = match room {
        Room::Circle => "circle".to_string(),
        Room::Place(id) => format!("place {id}"),
        Room::Night(id) => format!("night {id}"),
    };
    let secret = web
        .config
        .voice
        .as_ref()
        .map(|voice| voice.secret.as_bytes());
    let mut mac = Hmac::<Sha256>::new_from_slice(secret.unwrap_or(b"lots"))
        .expect("HMAC takes a key of any length");
    mac.update(format!("lots conversation {session} {room}").as_bytes());
    let made = mac.finalize().into_bytes();
    made[..16]
        .iter()
        .map(|byte| format!("{byte:02x}"))
        .collect()
}

impl Voices {
    pub fn new(web: &Web, session: Uuid) -> Option<Self> {
        let voice = web.voice.clone()?;
        Some(Self {
            line: Line::new(voice.clone(), web.clock.clone()),
            web: web.clone(),
            voice,
            session,
            names: BTreeMap::new(),
            count: 0,
            passes: BTreeMap::new(),
        })
    }

    pub fn reports(&self) -> watch::Receiver<Report> {
        self.line.reports()
    }

    /// Takes note of what a page says.
    pub fn hear(&mut self, page: &mut Page, said: VoiceSaid) {
        self.count += 1;
        let visits = |page: &Page, name: &str| {
            let mut visits = page.told.iter().flat_map(Place::visits);
            visits.any(|visit| visit.name == name)
        };
        match said {
            VoiceSaid::Here => {
                page.wanted = Some(self.count);
                page.told = None;
                page.arrived.clear();
            }
            VoiceSaid::Arrived { conversation } if visits(page, &conversation) => {
                // Saying it twice must not lead to another order: at night, others
                // could tell.
                page.arrived.entry(conversation).or_insert(self.count);
            }
            VoiceSaid::Lost { conversation } if visits(page, &conversation) => {
                page.arrived.remove(&conversation);
                *page.lost.entry(conversation.clone()).or_default() += 1;
                // Maybe the voice server forgot it.
                let mut names = self.names.values_mut();
                if let Some(name) = names.find(|one| one.name == conversation) {
                    name.again += 1;
                }
            }
            // It is about a place they have just left.
            VoiceSaid::Arrived { .. } | VoiceSaid::Lost { .. } => {}
        }
    }

    /// Whether this change ends a night that had conversations.
    pub fn ends_night(before: &Session, after: &Session) -> bool {
        !before.talks.nights.is_empty() && !after.game.is_night()
    }

    /// Closes the night's conversations, before anyone is told it is day.
    pub async fn close_nights(&self) {
        let nights = self.names.iter();
        let nights = nights.filter(|(room, _)| matches!(room, Room::Night(_)));
        let nights: BTreeSet<String> = nights.map(|(_, one)| one.name.clone()).collect();
        self.line.close_first(&nights).await;
    }

    /// Makes the voice server follow the session, and tells pages where to go.
    pub fn follow(&mut self, session: &Session, windows: &mut HashMap<u64, Window>) {
        // The page that wanted it last has someone's sound.
        let mut holders: BTreeMap<Uuid, (u64, u64)> = BTreeMap::new();
        for (id, window) in windows.iter() {
            if let Some(wanted) = window.voice.wanted {
                let holder = holders.entry(window.viewer.account).or_default();
                *holder = (*holder).max((wanted, *id));
            }
        }
        let mut rooms = session.rooms();
        for people in rooms.values_mut() {
            people.retain(|who, _| holders.contains_key(who));
        }
        // They look, so the circle is there for them, but they are in it as nobody.
        let watching = session.watching();
        let watching: BTreeSet<Uuid> = watching
            .into_iter()
            .filter(|who| holders.contains_key(who))
            .collect();
        if let Some(circle) = rooms.get_mut(&Room::Circle) {
            for who in &watching {
                circle.insert(watcher(*who), Sends::default());
            }
        }
        rooms.retain(|_, people| !people.is_empty());
        self.names.retain(|room, _| rooms.contains_key(room));
        for room in rooms.keys() {
            self.names.entry(*room).or_insert_with(|| Name {
                name: name_of(&self.web, self.session, *room),
                again: 0,
            });
        }

        let report = self.line.report();
        let now = self.web.clock.now();
        let mut made = Vec::new();
        for (id, window) in windows.iter_mut() {
            if window.voice.wanted.is_none() {
                continue;
            }
            let who = window.viewer.account;
            let place = if holders.get(&who).is_some_and(|(_, holder)| holder == id) {
                let mut there: Vec<_> = Vec::new();
                for (room, people) in &rooms {
                    there.extend(people.get(&who).map(|sends| (*room, sends.shown)));
                }
                self.place(&report, &there, &window.voice)
            } else {
                Some(Place {
                    state: VoiceState::Elsewhere,
                    here: None,
                    aside: None,
                    watch: None,
                })
            };
            // Until it is open, they stay where they are.
            let Some(mut place) = place else { continue };
            if place.state != VoiceState::Elsewhere && watching.contains(&who) {
                place.watch = self.watch(&report, &window.voice);
            }
            if window.voice.told.as_ref() == Some(&place) {
                continue;
            }
            let before: Vec<Visit> = window
                .voice
                .told
                .iter()
                .flat_map(Place::visits)
                .cloned()
                .collect();
            let stays = |name: &String| {
                let mut visits = place.visits();
                visits.any(|visit| visit.name == *name && before.contains(visit))
            };
            window.voice.arrived.retain(|name, _| stays(name));
            let mut entry = |visit: &Visit, who: Uuid| {
                made.push((visit.name.clone(), who));
                self.entry(visit, who, now)
            };
            let told = Told::Voice {
                state: place.state,
                here: place.here.as_ref().map(|visit| entry(visit, who)),
                aside: place.aside.as_ref().map(|visit| entry(visit, who)),
                watch: place.watch.as_ref().map(|visit| entry(visit, watcher(who))),
            };
            if window.tell(&told) {
                window.voice.told = Some(place);
            }
        }

        for (name, who) in made {
            self.passes.entry(name).or_default().insert(who, now);
        }
        let used_until = now - SignedDuration::from_secs(PASS_SECONDS);
        for passes in self.passes.values_mut() {
            passes.retain(|_, made| *made >= used_until);
        }
        self.passes.retain(|_, passes| !passes.is_empty());

        let conversations = rooms.into_iter().filter_map(|(room, people)| {
            let name = self.names.get(&room)?;
            let people = people.into_iter().map(|(who, sends)| {
                // A watcher's page is their own.
                let own = if room == Room::Circle && !session.people.contains_key(&who) {
                    watcher(who)
                } else {
                    who
                };
                let holder = holders.get(&own).and_then(|(_, id)| windows.get(id));
                let arrived = holder.and_then(|one| one.voice.arrived.get(&name.name));
                let arrived = arrived.copied();
                (who, Person { sends, arrived })
            });
            let conversation = Conversation {
                again: name.again,
                people: people.collect(),
            };
            Some((name.name.clone(), conversation))
        });
        self.line.want(Wanted {
            conversations: conversations.collect(),
            known: session
                .people
                .keys()
                .flat_map(|who| [*who, watcher(*who)])
                .collect(),
            passes: self.passes.clone(),
        });
    }

    /// Where someone's page belongs, or `None` while that isn't ready.
    fn place(&self, report: &Report, there: &[(Room, bool)], page: &Page) -> Option<Place> {
        let mut place = Place {
            state: VoiceState::Working,
            here: None,
            aside: None,
            watch: None,
        };
        for (room, shown) in there {
            let name = self.names.get(room)?;
            let visit = Visit {
                name: name.name.clone(),
                shown: *shown,
                lost: page.lost.get(&name.name).copied().unwrap_or_default(),
            };
            // Someone else losing their connection says nothing about theirs.
            let mut visits = page.told.iter().flat_map(Place::visits);
            let stays = visits.any(|one| *one == visit);
            if !stays && report.open.get(&name.name) != Some(&name.again) {
                if report.failing {
                    place.state = VoiceState::Missing;
                    continue;
                }
                return None;
            }
            match room {
                Room::Night(_) => place.aside = Some(visit),
                Room::Circle | Room::Place(_) => place.here = Some(visit),
            }
        }
        Some(place)
    }

    /// The circle to look at, once it is open. Nothing else waits for it.
    fn watch(&self, report: &Report, page: &Page) -> Option<Visit> {
        let name = self.names.get(&Room::Circle)?;
        let visit = Visit {
            name: name.name.clone(),
            shown: false,
            lost: page.lost.get(&name.name).copied().unwrap_or_default(),
        };
        let mut visits = page.told.iter().flat_map(Place::visits);
        let stays = visits.any(|one| *one == visit);
        (stays || report.open.get(&name.name) == Some(&name.again)).then_some(visit)
    }

    fn entry(&self, visit: &Visit, who: Uuid, now: Timestamp) -> Entry {
        Entry {
            conversation: visit.name.clone(),
            url: self.voice.url(),
            pass: self.voice.pass(&visit.name, who, visit.shown, now),
            shown: visit.shown,
        }
    }
}
