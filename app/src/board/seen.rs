//! Who is looking at a session, and the board as far as they know it. Players and
//! spectators never receive the storyteller's board. What they do receive is
//! put in the same shape, so that every screen is drawn by the same code.

use std::collections::BTreeMap;
use std::sync::Arc;

use lots_types::sessions::game::{Marker, Seat};
use lots_types::sessions::session::{Beside, Screen};
use lots_types::sessions::view::{Board, Public, RevealView, Sitter, View};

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
    /// The players beside this one.
    pub beside: Vec<Beside>,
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
            beside: Vec::new(),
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
                let board = known(view.public, Some(&view.own));
                you.kind = Kind::Player;
                you.invited = view.invited;
                you.own = Some(view.own);
                you.beside = view.beside;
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
    let mut sitters = BTreeMap::new();
    let seats = public.seats.into_iter().map(|seat| {
        if seat.sitter != Sitter::Nobody {
            sitters.insert(seat.id, seat.sitter);
        }
        // What everyone has been shown needs no guessing.
        let shown = reveal
            .as_ref()
            .is_some_and(|reveal| reveal.seats.contains(&seat.id));
        let guess = own.and_then(|own| own.suspicions.get(&seat.id));
        // Notes stay, whatever they were about.
        let notes = guess.into_iter().flat_map(|guess| &guess.notes);
        let notes = notes.map(|note| Marker {
            id: note.id,
            says: note.says.clone(),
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
            character: seat.character.or(character),
            alignment: seat.alignment.or(alignment),
            dead: seat.dead,
            unannounced: None,
            final_vote_spent: seat.final_vote_spent,
            markers: notes.collect(),
        }
    });
    let seats = seats.collect();
    Board {
        phase: public.phase,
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
        night: Vec::new(),
        votes: public.votes,
        timer: public.timer,
        reveal,
        way_back: None,
        number: public.number,
        sent: false,
        sitters,
        spectators: public.spectators,
        ends_at: public.ends_at,
        managing: None,
        invited: false,
    }
}
