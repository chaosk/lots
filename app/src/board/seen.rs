//! Who is looking at a session, and the board as far as they know it. Players and
//! spectators never receive the storyteller's board. What they do receive is
//! put in the same shape, so that every screen is drawn by the same code.

use std::collections::{BTreeMap, BTreeSet};
use std::sync::Arc;

use lots_types::sessions::game::{Held, Reminder, Seat};
use lots_types::sessions::messages::Received;
use lots_types::sessions::session::{Fellow, Screen};
use lots_types::sessions::view::{Board, Public, RevealView, Sitter, Teller, View};

/// What someone is in this session.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Kind {
    Storyteller,
    /// A spectator who was let in on the board.
    Watcher,
    Player,
    Spectator,
}

/// What only this person has.
#[derive(Clone, Debug, PartialEq)]
pub struct You {
    pub kind: Kind,
    /// A player's own screen.
    pub own: Option<Screen>,
    /// Everyone else who plays.
    pub fellows: Vec<Fellow>,
    /// The names of those who run the game, for a player to write to.
    pub storytellers: Vec<Teller>,
    /// What storytellers sent this player tonight.
    pub messages: Vec<Received>,
    /// Asked to become a storyteller.
    pub invited: bool,
    /// Asked to see the board, without an answer yet.
    pub asking: bool,
    /// Saw the board in this game, so can't sit down.
    pub has_seen_the_board: bool,
}

#[derive(Clone)]
pub struct Seen {
    pub board: Arc<Board>,
    pub you: Arc<You>,
}

impl From<View> for Seen {
    fn from(view: View) -> Self {
        let mut you = You {
            kind: Kind::Storyteller,
            own: None,
            fellows: Vec::new(),
            storytellers: Vec::new(),
            messages: Vec::new(),
            invited: false,
            asking: false,
            has_seen_the_board: false,
        };
        let board = match view {
            View::Storyteller(board) => {
                if board.managing.is_none() {
                    you.kind = Kind::Watcher;
                    you.has_seen_the_board = true;
                }
                you.invited = board.invited;
                *board
            }
            View::Player(view) => {
                you.storytellers = view.public.storytellers.clone();
                let board = known(view.public, Some(&view.own));
                you.kind = Kind::Player;
                you.invited = view.invited;
                you.own = Some(view.own);
                you.fellows = view.fellows;
                you.messages = view.messages;
                board
            }
            View::Spectator(view) => {
                you.kind = Kind::Spectator;
                you.invited = view.invited;
                you.asking = view.asking;
                you.has_seen_the_board = view.has_seen_the_board;
                known(view.public, None)
            }
        };
        Self {
            board: Arc::new(board),
            you: Arc::new(you),
        }
    }
}

/// A board with what everyone knows, and what one player believes.
fn known(public: Public, own: Option<&Screen>) -> Board {
    let reveal = public.reveal.map(|reveal| RevealView {
        winner: reveal.winner,
        seats: reveal.seats,
    });
    let (mut sitters, mut pronouns) = (BTreeMap::new(), BTreeMap::new());
    let mut played_as = BTreeMap::new();
    let mut public_reminders = BTreeSet::new();
    let seats = public.seats.into_iter().map(|seat| {
        public_reminders.extend(seat.reminders.iter().map(|one| one.id));
        if seat.sitter != Sitter::Nobody {
            sitters.insert(seat.id, seat.sitter);
        }
        played_as.extend(seat.played_as.map(|played| (seat.id, played)));
        pronouns.extend(seat.pronouns.map(|theirs| (seat.id, theirs)));
        // What everyone has been shown needs no guessing.
        let shown = reveal
            .as_ref()
            .is_some_and(|reveal| reveal.seats.contains(&seat.id));
        let guess = own.and_then(|own| own.suspicions.get(&seat.id));
        // Notes stay, whatever they were about.
        let notes = guess.into_iter().flat_map(|guess| &guess.notes);
        let notes = notes.map(|note| Reminder {
            id: note.id,
            says: note.says.clone(),
            turned: note.turned,
            cause: false,
            placed: 0,
        });
        let (own, guess) = (own.filter(|_| !shown), guess.filter(|_| !shown));
        let (character, alignment) = match own {
            Some(own) if own.seat == seat.id => (own.character.clone(), own.alignment),
            _ => guess.map_or((None, None), |guess| {
                (guess.character.clone(), guess.alignment)
            }),
        };
        Seat {
            id: seat.id,
            name: seat.name,
            traveller: seat.traveller,
            dealt: None,
            // A player's note can say another traveller.
            character: character.or(seat.character),
            alignment: seat.alignment.or(alignment),
            dead: seat.dead,
            unannounced: None,
            final_vote_spent: seat.final_vote_spent,
            spent_in_secret: false,
            // The storytellers' that everyone sees, and then their own.
            reminders: seat.reminders.into_iter().chain(notes).collect(),
        }
    });
    let seats = seats.collect();
    Board {
        phase: public.phase,
        before: public.before,
        since: public.since,
        seats,
        gone: public.gone,
        mutators: public.mutators,
        chosen: Vec::new(),
        may_assign: false,
        assigned: BTreeMap::new(),
        players: public.players,
        size: public.size,
        usual: public.usual,
        bluffs: own.map(|own| own.bluffs.clone()).unwrap_or_default(),
        bluffs_wanted: public.bluffs_wanted,
        votes: public.votes,
        pointing: public.pointing,
        pointed: Vec::new(),
        marked: public.marked,
        hands: public.hands,
        signs: public.signs,
        timer: public.timer,
        reveal,
        played_as,
        public_reminders,
        hidden_by: own.and_then(|own| own.hidden_by.clone()),
        way_back: None,
        number: public.number,
        unsent: Vec::new(),
        messages: Vec::new(),
        earlier_messages: 0,
        sitters,
        pronouns,
        spectators: public.spectators,
        held: own
            .map(|own| {
                let tellers = public.storytellers.iter();
                tellers
                    .filter_map(|teller| {
                        let guess = own.suspicions.get(&teller.id)?;
                        let reminders = guess.notes.iter().map(|note| Reminder {
                            id: note.id,
                            says: note.says.clone(),
                            turned: note.turned,
                            cause: false,
                            placed: 0,
                        });
                        let held = Held {
                            character: guess.character.clone(),
                            reminders: reminders.collect(),
                        };
                        Some((teller.id, held))
                    })
                    .collect()
            })
            .unwrap_or_default(),
        storytellers: public.storytellers,
        ends_at: public.ends_at,
        managing: None,
        invited: false,
        talking: public.talking,
    }
}
