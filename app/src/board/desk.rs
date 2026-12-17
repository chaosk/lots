//! What every part of the board shares.

use std::sync::Arc;

use leptos::prelude::*;
use leptos::task::spawn_local;
use lots_types::sessions::VoteSettings;
use lots_types::sessions::command::Command;
use lots_types::sessions::content::{Character, Content, Side, TeamKind};
use lots_types::sessions::game::{Before, Nomination, Phase, Seat, VoteState};
use lots_types::sessions::session::SEAT_KEPT_MS;
use lots_types::sessions::view::{Board, Sitter};
use uuid::Uuid;

use super::chat::Texts;
use super::link::{Link, State};
use super::night::Letters;
use super::pointer::{self, Pointing};
use super::reminders::{Opened, Reminding};
use super::seen::{Kind, Seen, You};
use super::sheets::Sheets;
use crate::api;

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Tab {
    Circle,
    Game,
    Mutators,
    /// Choosing and assigning them, which is only possible while setting up.
    Characters,
}

/// What is being chosen in place of the circle.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Picking {
    /// Everyone's characters, while setting up.
    Characters,
    /// The bluff in this place, at any time as long as this game has bluffs.
    Bluff(usize),
}

#[derive(Clone, Copy)]
pub struct Desk {
    pub link: Link,
    /// Who is looking. Someone with another part gets another desk.
    pub kind: Kind,
    /// Where the pointer of a running vote is, and where its hand is drawn.
    pub pointing: Memo<Option<Pointing>>,
    pub swept: Memo<Option<f64>>,
    /// How this storyteller runs votes.
    pub pace: RwSignal<VoteSettings>,
    /// The open part of the controls, or nothing while they are hidden.
    pub tab: RwSignal<Option<Tab>>,
    /// The seat being looked at.
    pub chosen: RwSignal<Option<Uuid>>,
    /// What the storyteller last started to choose. `picks` has what is on the screen.
    pub picking: RwSignal<Option<Picking>>,
    /// Someone just marked dead, whose cause may be worth a marker.
    pub cause: RwSignal<Option<Uuid>>,
    /// Which reminder tokens are open.
    pub opened: Opened,
    /// What the dialog about a reminder token is for.
    pub reminding: RwSignal<Option<Reminding>>,
    /// Whose character is being chosen.
    pub changing: RwSignal<Option<Uuid>>,
    /// Whether keyboard shortcuts work, and whether their list is open.
    pub shortcuts: RwSignal<bool>,
    pub help: RwSignal<bool>,
    /// Whether the session's details are open.
    pub about: RwSignal<bool>,
    /// Whether the list of every nomination is open.
    pub history: RwSignal<bool>,
    /// Whether the question of who won is open.
    pub ending: RwSignal<bool>,
    /// Choosing someone for a private chat, after Enter.
    pub talking: RwSignal<bool>,
    /// How wide the circle's tokens are, for others of the same size.
    pub token: RwSignal<f64>,
    pub sheets: Sheets,
    /// What people write.
    pub texts: Texts,
    /// What storytellers and players send each other at night.
    pub letters: Letters,
}

impl Desk {
    pub fn new(link: Link, kind: Kind) -> Self {
        let pace = RwSignal::new(VoteSettings::default());
        if kind == Kind::Storyteller {
            spawn_local(async move {
                if let Ok(theirs) = api::vote_settings().await {
                    pace.try_set(theirs);
                }
            });
        }
        let texts = Texts::new(kind);
        let letters = Letters::new(link);
        let hand = pointer::follow(link);
        Self {
            link,
            kind,
            pointing: hand.pointing,
            swept: hand.swept,
            pace,
            tab: RwSignal::new(None),
            chosen: RwSignal::new(None),
            picking: RwSignal::new(None),
            cause: RwSignal::new(None),
            opened: Opened::new(),
            reminding: RwSignal::new(None),
            changing: RwSignal::new(None),
            shortcuts: RwSignal::new(super::keys::wanted()),
            help: RwSignal::new(false),
            about: RwSignal::new(false),
            history: RwSignal::new(false),
            ending: RwSignal::new(false),
            talking: RwSignal::new(false),
            token: RwSignal::new(0.0),
            sheets: Sheets::new(texts.open),
            texts,
            letters,
        }
    }

    /// The same for a copy of the board, which has nothing open and changes nothing
    /// on the real one.
    pub fn copy(self, board: Board, kind: Kind) -> Self {
        let you = You {
            kind,
            own: None,
            ..(*untrack(|| self.you())).clone()
        };
        let seen = Seen {
            board: Arc::new(board),
            you: Arc::new(you),
        };
        Self {
            link: self.link.copy(seen),
            kind,
            pointing: Memo::new(|_| None),
            swept: Memo::new(|_| None),
            tab: RwSignal::new(None),
            chosen: RwSignal::new(None),
            picking: RwSignal::new(None),
            cause: RwSignal::new(None),
            opened: Opened::new(),
            reminding: RwSignal::new(None),
            changing: RwSignal::new(None),
            talking: RwSignal::new(false),
            token: RwSignal::new(0.0),
            ..self
        }
    }

    pub fn send(self, command: Command) {
        self.link.send(command);
    }

    /// Whether they run the game, so can change everything on the board.
    pub fn runs(self) -> bool {
        self.kind == Kind::Storyteller
    }

    /// Whether they see everything on the board.
    pub fn sees_all(self) -> bool {
        matches!(self.kind, Kind::Storyteller | Kind::Watcher)
    }

    pub fn plays(self) -> bool {
        self.kind == Kind::Player
    }

    /// What only this person has.
    pub fn you(self) -> Arc<You> {
        self.link.seen.with(|seen| {
            let seen = seen.as_ref().expect("a session");
            seen.you.clone()
        })
    }

    /// A player's own seat.
    pub fn own_seat(self) -> Memo<Option<Uuid>> {
        Memo::new(move |_| self.you().own.as_ref().map(|own| own.seat))
    }

    /// Whether nobody sits there, or someone has been away for too long to
    /// keep the seat.
    pub fn is_free(self, seat: Uuid) -> bool {
        match self.board().sitters.get(&seat) {
            None | Some(Sitter::Nobody) => true,
            Some(Sitter::Here) => false,
            Some(Sitter::Away { since }) => self.link.now.get() - since >= SEAT_KEPT_MS,
        }
    }

    /// Whether there are bluffs to choose. A player has a list for them only
    /// while their own character is of a team that is told some.
    pub fn has_bluffs(self) -> bool {
        match self.kind {
            Kind::Storyteller | Kind::Watcher => has_bluffs(&self.board()),
            Kind::Spectator => false,
            Kind::Player => {
                let (you, content) = (self.you(), self.content());
                let own = you.own.as_ref();
                let character = own.and_then(|own| own.character.as_ref());
                let team = character.and_then(|character| content.team_of(character));
                self.board().bluffs_wanted > 0 && team.is_some_and(|team| team.sees_bluffs)
            }
        }
    }

    /// Opens a tab, and closes what was in front of it or of the circle.
    pub fn show(self, tab: Tab) {
        self.hide();
        self.tab.set(Some(tab));
    }

    /// Puts the controls away, with whatever was in front of them or of the circle.
    pub fn hide(self) {
        self.chosen.set(None);
        self.picking.set(None);
        self.cause.set(None);
        self.tab.set(None);
    }

    /// Opens a tab, or puts it away if it is what the controls show.
    pub fn toggle(self, tab: Tab) {
        if self.tab.get_untracked() == Some(tab) && self.chosen.get_untracked().is_none() {
            self.hide();
        } else {
            self.show(tab);
        }
    }

    /// Opens the controls where there is something to do: files come first, then
    /// people, then their characters.
    pub fn show_controls(self) {
        if !self.runs() {
            return;
        }
        let board = untrack(|| self.board());
        self.show(if self.content().is_none() || board.phase == Phase::Ended {
            Tab::Game
        } else if board.seats.is_empty() || board.phase != Phase::Setup {
            Tab::Circle
        } else {
            Tab::Characters
        });
    }

    /// Whose nomination the next token selected is for, if any.
    pub fn nominates(self) -> Option<Uuid> {
        let who = self.chosen.get().filter(|_| self.runs())?;
        let board = self.board();
        let possible =
            matches!(board.phase, Phase::Day { .. }) && !voting(&board) && !self.arranges();
        possible.then_some(who)
    }

    /// Whether the seats can be moved, named and removed.
    pub fn arranges(self) -> bool {
        self.tab.get() == Some(Tab::Circle) && !revealing(&self.board())
    }

    /// The phase before this one, while the server still lets a storyteller go back
    /// to it. How long that lasts isn't shown.
    pub fn way_back(self) -> Option<Phase> {
        let back = self.board().way_back?;
        (self.link.now.get() < back.until).then_some(back.phase)
    }

    /// Whether the game is over. It can still be looked at, but not changed.
    pub fn ended(self) -> bool {
        self.board().phase == Phase::Ended
    }

    /// What is being chosen on the screen, if anything.
    pub fn picks(self) -> Option<Picking> {
        let picking = self.picking.get()?;
        if self.chosen.get().is_some() || self.content().is_none() {
            return None;
        }
        let board = self.board();
        if revealing(&board) {
            return None;
        }
        let fits = match picking {
            Picking::Characters => {
                self.tab.get() == Some(Tab::Characters) && board.phase == Phase::Setup
            }
            Picking::Bluff(_) => self.has_bluffs(),
        };
        fits.then_some(picking)
    }

    pub fn live(self) -> bool {
        self.link.state.get() == State::Open
    }

    /// The newest board. Only used once there is one.
    pub fn board(self) -> Arc<Board> {
        self.link.seen.with(|seen| {
            let seen = seen.as_ref().expect("a session");
            seen.board.clone()
        })
    }

    /// Stays the same for as long as the board is there.
    pub fn content(self) -> Arc<Content> {
        self.link.content.get_untracked().expect("the game's files")
    }

    /// One thing about the board, which only counts as changed when it is.
    pub fn part<T: Clone + PartialEq + Send + Sync + 'static>(
        self,
        of: impl Fn(&Board) -> T + Send + Sync + 'static,
    ) -> Memo<T> {
        Memo::new(move |_| of(&self.board()))
    }

    pub fn phase(self) -> Memo<Phase> {
        self.part(|board| board.phase)
    }

    /// Whether it is night, in a game or between two.
    pub fn night(self) -> Memo<bool> {
        self.part(|board| match board.phase {
            Phase::Night { .. } => true,
            Phase::Setup => board.before == Before::Night,
            Phase::Day { .. } | Phase::Ended => false,
        })
    }

    /// A seat, or nothing once it has left.
    pub fn seat(self, id: Uuid) -> Memo<Option<Seat>> {
        self.part(move |board| find(board, id).cloned())
    }

    /// A player's name, also after they have left.
    pub fn name(self, id: Uuid) -> String {
        name(&self.board(), id)
    }

    /// Everyone in the circle, with their names.
    pub fn people(self) -> Memo<Vec<(Uuid, String)>> {
        self.part(|board| {
            board
                .seats
                .iter()
                .map(|seat| (seat.id, seat.name.clone()))
                .collect()
        })
    }

    pub fn character_name(self, character: &str) -> String {
        self.content()
            .character(character)
            .map_or_else(|| character.to_string(), |character| character.name.clone())
    }

    /// What the pack calls a side.
    pub fn side_name(self, side: Side) -> String {
        self.content().sides.name(side).to_string()
    }

    /// Characters of a kind, a team at a time.
    pub fn teams(self, kind: TeamKind) -> Vec<(String, Vec<Character>)> {
        let content = self.content();
        content
            .teams
            .iter()
            .filter(|team| team.kind == kind)
            .map(|team| {
                let characters = content
                    .characters
                    .iter()
                    .filter(|character| character.team == team.id);
                (team.name.clone(), characters.cloned().collect())
            })
            .filter(|(_, characters): &(String, Vec<Character>)| !characters.is_empty())
            .collect()
    }
}

/// A list that is sent whole. Quick changes build on the last one sent, even
/// before the server has answered.
#[derive(Clone, Copy)]
pub struct Draft {
    link: Link,
    confirmed: Memo<Vec<String>>,
    sent: StoredValue<Option<Vec<String>>>,
}

impl Draft {
    pub fn of(desk: Desk, confirmed: Memo<Vec<String>>) -> Self {
        let sent = StoredValue::new(None);
        let link = desk.link;
        Effect::new(move |_| {
            link.refusals.track();
            sent.set_value(None);
        });
        Self {
            link,
            confirmed,
            sent,
        }
    }

    pub fn change(self, with: impl FnOnce(&mut Vec<String>)) -> Vec<String> {
        let sent = self.sent.get_value().filter(|_| !self.link.settled());
        let mut list = sent.unwrap_or_else(|| self.confirmed.get_untracked());
        with(&mut list);
        self.sent.set_value(Some(list.clone()));
        list
    }
}

pub fn find(board: &Board, id: Uuid) -> Option<&Seat> {
    board.seats.iter().find(|seat| seat.id == id)
}

pub fn name(board: &Board, id: Uuid) -> String {
    find(board, id)
        .map(|seat| seat.name.clone())
        .or_else(|| board.gone.get(&id).cloned())
        .unwrap_or_else(|| "Someone".into())
}

pub fn phase_name(board: &Board) -> String {
    match board.phase {
        Phase::Setup if board.before == Before::Prepared => "Preparing night 1".into(),
        Phase::Setup => "Between games".into(),
        Phase::Night { number } => format!("Night {number}"),
        Phase::Day { number } => format!("Day {number}"),
        Phase::Ended => "The game has ended".into(),
    }
}

/// Such as 15:49, where this browser is.
pub fn time(at: i64) -> String {
    let date = js_sys::Date::new(&(at as f64).into());
    format!("{:02}:{:02}", date.get_hours(), date.get_minutes())
}

pub fn side_value(side: Option<Side>) -> &'static str {
    match side {
        None => "",
        Some(Side::Good) => "good",
        Some(Side::Evil) => "evil",
    }
}

/// Only at some sizes, and only once it is known who has which character.
fn has_bluffs(board: &Board) -> bool {
    let mut players = board.seats.iter().filter(|seat| !seat.traveller);
    board.bluffs_wanted > 0 && players.any(|seat| seat.character.is_some())
}

/// Whether the final reveal has the screen to itself. Afterwards the board is
/// back, with every character on it.
pub fn revealing(board: &Board) -> bool {
    board.reveal.is_some() && board.phase != Phase::Ended
}

/// Whether a vote is open, which holds the phase and the circle as they are.
pub fn voting(board: &Board) -> bool {
    open_vote(board).is_some()
}

pub fn open_vote(board: &Board) -> Option<&Nomination> {
    board
        .votes
        .iter()
        .find(|vote| vote.state == VoteState::Open)
}
