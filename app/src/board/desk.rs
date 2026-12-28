//! What every part of the board shares.

use std::sync::Arc;

use leptos::prelude::*;
use leptos::task::spawn_local;
use lots_types::sessions::VoteSettings;
use lots_types::sessions::command::{Command, Sign};
use lots_types::sessions::content::{Character, CharacterType, Content, Side, Terms, TypeKind};
use lots_types::sessions::game::{Before, Held, Nomination, Phase, Reminder, Seat, VoteState};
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
use super::voice::Voice;
use crate::api;

#[derive(Clone, Copy, Debug, PartialEq, Eq, serde::Serialize, serde::Deserialize)]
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
    /// The seats whose popover has something in it for this person. Pressing the
    /// others' tokens opens nothing.
    pub offering: RwSignal<std::collections::BTreeSet<Uuid>>,
    pub link: Link,
    pub voice: Voice,
    /// Who is looking. It changes at the same desk, as people sit down, step down
    /// or take it on.
    kind: Signal<Kind>,
    /// How much of the board they see, and so what is around the circle: whether
    /// they run the game, only see the board, or play or watch. See `with_part`.
    pub sight: Memo<Kind>,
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
    /// Someone just marked dead, whose cause may be worth a reminder.
    pub cause: RwSignal<Option<Uuid>>,
    /// Which reminder tokens are open.
    pub opened: Opened,
    /// What the dialog about a reminder token is for.
    pub reminding: RwSignal<Option<Reminding>>,
    /// Whose character is being chosen.
    pub changing: RwSignal<Option<Uuid>>,
    /// Whether keyboard shortcuts work, and the keys chosen instead.
    pub shortcuts: RwSignal<bool>,
    /// Whether buttons show their keys.
    pub key_hints: RwSignal<bool>,
    /// How large the parts of the board are here, and in which colours.
    pub look: RwSignal<super::look::Look>,
    pub keys: RwSignal<super::keys::Chosen>,
    /// Whether storytellers see the night order beside each token.
    pub night_numbers: RwSignal<bool>,
    /// Whether a token placed again leaves the others where they are.
    pub duplicate_reminders: RwSignal<bool>,
    /// A player who wants a list of bluffs to note, whatever their character.
    pub show_bluffs: RwSignal<bool>,
    /// What this person's hand shows when they raise it. Only theirs until then.
    pub sign: RwSignal<Sign>,
    /// Whether the preferences are being saved, and whether to save again after.
    pub saving: StoredValue<(bool, bool)>,
    /// What is taken out of its place, and where it is.
    pub floats: super::floating::Floats,
    /// Which tab of the settings is open, if they are.
    pub settings: RwSignal<Option<super::settings::Pane>>,
    /// Whether the session's details are open.
    pub about: RwSignal<bool>,
    /// Whether the list of every nomination is open.
    pub history: RwSignal<bool>,
    /// Whether the question of who won is open.
    pub ending: RwSignal<bool>,
    /// Choosing someone for a private chat, after Enter.
    pub talking: RwSignal<bool>,
    /// The town square: every token turned over, showing only who lives and who
    /// still has a vote. Only in this browser.
    pub town: RwSignal<bool>,
    /// Another game is being set up over one that has ended.
    pub again: RwSignal<bool>,
    /// Whether this tab had the board open before, so that what was open is
    /// open again rather than what a new page starts with.
    pub kept: bool,
    /// When this player last set their own character, which then doesn't spin in.
    pub own_set: StoredValue<i64>,
    /// How wide the circle's tokens are, for others of the same size.
    pub token: RwSignal<f64>,
    pub sheets: Sheets,
    /// What people write.
    pub texts: Texts,
    /// What storytellers and players send each other at night.
    pub letters: Letters,
}

impl Desk {
    pub fn new(link: Link, voice: Voice, kind: Signal<Kind>) -> Self {
        let pace = RwSignal::new(VoteSettings::default());
        spawn_local(async move {
            if let Ok(theirs) = api::vote_settings().await {
                pace.try_set(theirs);
            }
        });
        let chosen = super::settings::remembered();
        let texts = Texts::new(kind.get_untracked());
        let letters = Letters::new(link);
        let hand = pointer::follow(link);
        let desk = Self {
            link,
            voice,
            kind,
            sight: sight(kind),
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
            shortcuts: RwSignal::new(chosen.hotkeys),
            key_hints: RwSignal::new(chosen.key_hints),
            look: RwSignal::new(super::look::Look::read()),
            keys: RwSignal::new(super::keys::Chosen(chosen.keys)),
            saving: StoredValue::new((false, false)),
            floats: super::floating::Floats::new(),
            settings: RwSignal::new(None),
            offering: RwSignal::new(Default::default()),
            night_numbers: RwSignal::new(chosen.night_numbers),
            duplicate_reminders: RwSignal::new(chosen.duplicate_reminders),
            show_bluffs: RwSignal::new(chosen.show_bluffs),
            sign: RwSignal::new(Sign::Hand),
            about: RwSignal::new(false),
            history: RwSignal::new(false),
            ending: RwSignal::new(false),
            talking: RwSignal::new(false),
            town: RwSignal::new(false),
            again: RwSignal::new(false),
            kept: false,
            own_set: StoredValue::new(i64::MIN / 2),
            token: RwSignal::new(0.0),
            sheets: Sheets::new(texts.open),
            texts,
            letters,
        };
        let desk = Desk {
            kept: super::kept_open::keep(desk),
            ..desk
        };
        super::settings::fetch(desk);
        desk
    }

    /// The same for a copy of the board, which has nothing open and changes nothing
    /// on the real one.
    pub fn copy(self, board: Board, kind: Kind) -> Self {
        // In a copy, every seat has its popover, as before.
        let offering = board.seats.iter().map(|seat| seat.id).collect();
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
            kind: Signal::stored(kind),
            sight: sight(Signal::stored(kind)),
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
            town: RwSignal::new(false),
            again: RwSignal::new(false),
            kept: false,
            token: RwSignal::new(0.0),
            offering: RwSignal::new(offering),
            ..self
        }
    }

    pub fn send(self, command: Command) {
        self.link.send(command);
    }

    /// What this person is here now. Followed wherever something reacts to
    /// it; read once where nothing does, such as when a button is pressed.
    pub fn kind(self) -> Kind {
        if leptos::reactive::graph::Observer::get().is_some() {
            self.kind.get()
        } else {
            self.kind.get_untracked()
        }
    }

    /// Whether they run the game, so can change everything on the board.
    pub fn runs(self) -> bool {
        self.kind() == Kind::Storyteller
    }

    /// Whether they see everything on the board.
    pub fn sees_all(self) -> bool {
        matches!(self.kind(), Kind::Storyteller | Kind::Watcher)
    }

    pub fn plays(self) -> bool {
        self.kind() == Kind::Player
    }

    /// Whether they could sit down: a spectator, also one who sees the board.
    pub fn stands(self) -> bool {
        matches!(self.kind(), Kind::Spectator | Kind::Watcher)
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

    /// What this person's hand is known by: a player's seat, or a storyteller's own id.
    pub fn own_hand(self) -> Option<Uuid> {
        if let Some(own) = self.you().own.as_ref() {
            return Some(own.seat);
        }
        let board = self.board();
        let managing = board.managing.as_ref()?;
        managing.people.iter().find(|one| one.you).map(|one| one.id)
    }

    /// Whether whoever sits there isn't connected now.
    pub fn is_away(self, seat: Uuid) -> bool {
        matches!(self.board().sitters.get(&seat), Some(Sitter::Away { .. }))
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

    /// Whether there are bluffs to choose. A player has a list for them only if
    /// they asked for one in their settings.
    pub fn has_bluffs(self) -> bool {
        match self.kind() {
            Kind::Storyteller | Kind::Watcher => has_bluffs(&self.board()),
            Kind::Spectator => false,
            Kind::Player => self.show_bluffs.get() && self.content().most_bluffs() > 0,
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
        self.runs() && self.tab.get() == Some(Tab::Circle) && !revealing(&self.board())
    }

    /// The phase before this one, while the server still lets a storyteller go back
    /// to it. How long that lasts isn't shown.
    pub fn way_back(self) -> Option<Phase> {
        let back = self.board().way_back?;
        (self.link.now.get() < back.until).then_some(back.phase)
    }

    /// Whether the game is over. It can still be looked at, and the next one set up.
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
            Picking::Characters => self.tab.get() == Some(Tab::Characters),
            Picking::Bluff(_) => self.has_bluffs(),
        };
        fits.then_some(picking)
    }

    pub fn live(self) -> bool {
        self.link.state.get() == State::Open
    }

    /// Whether the line broke, and not because the server asked to connect again.
    pub fn lost(self) -> bool {
        self.link.state.get() == State::Lost
    }

    /// The newest board. Only used once there is one.
    pub fn board(self) -> Arc<Board> {
        self.link.seen.with(|seen| {
            let seen = seen.as_ref().expect("a session");
            seen.board.clone()
        })
    }

    /// Stays the same for as long as the board is there.
    /// How wide a storyteller's place is: as a seat's token would be without
    /// the size chosen for tokens, with the one for pictures.
    pub fn teller_size(self) -> f64 {
        let scale = super::look::Look::scale;
        let (tokens, pictures) = self
            .look
            .with(|look| (scale(look.tokens), scale(look.pictures)));
        self.token.get() / tokens * pictures
    }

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
        self.part(is_night)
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

    /// What the pack calls some parts of the board, before any pack too.
    pub fn terms(self) -> Terms {
        let content = self.link.content.get_untracked();
        content
            .map(|content| content.terms.clone())
            .unwrap_or_default()
    }

    /// What the pack calls a side.
    pub fn side_name(self, side: Side) -> String {
        self.content().sides.name(side).to_string()
    }

    /// Characters of a kind, a character type at a time.
    pub fn character_types(self, kind: TypeKind) -> Vec<(String, Vec<Character>)> {
        self.character_types_where(|character_type| character_type.kind == kind)
    }

    /// The same for every character type on the Characters sheet, in the pack's order
    /// of kinds.
    pub fn listed_types(self) -> Vec<(String, Vec<Character>)> {
        [TypeKind::Player, TypeKind::Traveller, TypeKind::Mutator]
            .into_iter()
            .flat_map(|kind| {
                self.character_types_where(|character_type| {
                    character_type.kind == kind && character_type.listed()
                })
            })
            .collect()
    }

    fn character_types_where(
        self,
        keep: impl Fn(&CharacterType) -> bool,
    ) -> Vec<(String, Vec<Character>)> {
        let content = self.content();
        content
            .character_types
            .iter()
            .filter(|character_type| keep(character_type))
            .map(|character_type| {
                let characters = content
                    .characters
                    .iter()
                    .filter(|character| character.character_type == character_type.id);
                (character_type.name.clone(), characters.cloned().collect())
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

pub fn is_night(board: &Board) -> bool {
    match board.phase {
        Phase::Night { .. } => true,
        Phase::Setup => board.before == Before::Night,
        Phase::Day { .. } | Phase::Ended => false,
    }
}

pub fn find(board: &Board, id: Uuid) -> Option<&Seat> {
    board.seats.iter().find(|seat| seat.id == id)
}

pub fn name(board: &Board, id: Uuid) -> String {
    let teller = || board.storytellers.iter().find(|one| one.id == id);
    find(board, id)
        .map(|seat| seat.name.clone())
        .or_else(|| teller().map(|one| one.name.clone()))
        .or_else(|| board.gone.get(&id).cloned())
        .unwrap_or_else(|| "Someone".into())
}

/// A word from the pack as it goes in a sentence: "Circle" as "circle", but
/// "NPCs" as it is.
pub fn in_sentence(term: &str) -> String {
    let mut letters = term.chars();
    match letters.next() {
        Some(first) if !letters.clone().any(char::is_uppercase) => {
            first.to_lowercase().chain(letters).collect()
        }
        _ => term.to_string(),
    }
}

/// What a storyteller holds, as this desk knows it.
pub fn held(board: &Board, teller: Uuid) -> Option<&Held> {
    board.held.get(&teller)
}

/// The reminder tokens of a seat, or of a storyteller.
pub fn reminders(board: &Board, id: Uuid) -> Vec<Reminder> {
    find(board, id)
        .map(|seat| seat.reminders.clone())
        .or_else(|| held(board, id).map(|held| held.reminders.clone()))
        .unwrap_or_default()
}

/// Every character in play: with a player, beside the circle, or with a storyteller.
pub fn in_play(board: &Board) -> Vec<String> {
    let seats = board.seats.iter().filter_map(|seat| seat.character.clone());
    let held = board
        .held
        .values()
        .filter_map(|held| held.character.clone());
    seats
        .chain(board.mutators.iter().cloned())
        .chain(held)
        .collect()
}

pub fn phase_name(board: &Board) -> String {
    match board.phase {
        Phase::Setup if board.before == Before::Prepared => "Preparing night 1".into(),
        Phase::Setup => "Between games".into(),
        Phase::Night { number } => format!("Night {number}"),
        Phase::Day { number } => format!("Day {number}"),
        Phase::Ended => "In between games".into(),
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

/// Players and spectators see the same board; storytellers, and those let in on it,
/// see another.
fn sight(kind: Signal<Kind>) -> Memo<Kind> {
    Memo::new(move |_| match kind.get() {
        Kind::Spectator => Kind::Player,
        other => other,
    })
}
