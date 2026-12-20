//! What one person may see. The server builds this for each of them and sends
//! nothing else.

mod board;
mod public;
mod talking;

use std::cell::OnceCell;

use serde::{Deserialize, Serialize};
use uuid::Uuid;

use crate::content::Content;
use crate::messages::Received;
use crate::part::Part;
use crate::session::{Access, Around, Fellow, Screen, Session};

pub use board::{BackTo, Board, Managing, PersonHere, RevealView};
pub use public::{Onlooker, Public, PublicReveal, PublicSeat, Sitter, Teller};
pub use talking::{Place, Talker, Talking, Yours};

#[derive(Clone, Debug, PartialEq, Eq, Serialize, Deserialize)]
#[serde(tag = "part", rename_all = "camelCase")]
pub enum View {
    /// Also for a spectator who was let in on it, but then without `managing`.
    Storyteller(Box<Board>),
    Player(Box<PlayerView>),
    Spectator(Box<SpectatorView>),
}

#[derive(Clone, Debug, PartialEq, Eq, Serialize, Deserialize)]
pub struct PlayerView {
    pub public: Public,
    pub own: Screen,
    /// Whom they can write to.
    pub fellows: Vec<Fellow>,
    /// What storytellers sent them tonight.
    pub messages: Vec<Received>,
    /// Asked to become a storyteller.
    pub invited: bool,
}

#[derive(Clone, Debug, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct SpectatorView {
    pub public: Public,
    pub invited: bool,
    /// Asked to see the board, without an answer yet.
    pub asking: bool,
}

impl Session {
    /// What `who` may see. Nothing, if they aren't in this session.
    pub fn view(&self, content: &Content, who: Uuid, around: &Around) -> Option<View> {
        self.views(content, around).of(who)
    }

    /// Everyone's views at this moment. What is the same for all of them is
    /// worked out once.
    pub fn views<'a>(&'a self, content: &'a Content, around: &'a Around) -> Views<'a> {
        Views {
            session: self,
            content,
            around,
            public: OnceCell::new(),
        }
    }
}

pub struct Views<'a> {
    session: &'a Session,
    content: &'a Content,
    around: &'a Around,
    public: OnceCell<Public>,
}

impl Views<'_> {
    /// What `who` may see. Nothing, if they aren't in this session.
    pub fn of(&self, who: Uuid) -> Option<View> {
        let (session, content, around) = (self.session, self.content, self.around);
        let public = || {
            let public = self.public.get_or_init(|| session.public(content, around));
            public.clone()
        };
        let mut view = session.view_of_the_game(content, who, around, public)?;
        let talking = match &mut view {
            View::Storyteller(board) => &mut board.talking,
            View::Player(view) => &mut view.public.talking,
            View::Spectator(view) => &mut view.public.talking,
        };
        *talking = session.talking(who, around);
        Some(view)
    }
}

impl Session {
    fn view_of_the_game(
        &self,
        content: &Content,
        who: Uuid,
        around: &Around,
        public: impl Fn() -> Public,
    ) -> Option<View> {
        let invited = self.invited.contains(&who);
        Some(match self.part_of(who)? {
            Part::Storyteller => {
                let managing = Some(self.managing(who, around));
                View::Storyteller(Box::new(self.board(content, around, managing)))
            }
            Part::Player { seat } => View::Player(Box::new(PlayerView {
                public: self.public_for(seat, public()),
                own: self.screen(who)?.clone(),
                fellows: self.fellows(who),
                messages: self.received(who),
                invited,
            })),
            Part::Spectator => {
                let access = self.board_access.get(&who);
                if access == Some(&Access::Granted) {
                    let mut board = self.board(content, around, None);
                    board.invited = invited;
                    return Some(View::Storyteller(Box::new(board)));
                }
                View::Spectator(Box::new(SpectatorView {
                    public: public(),
                    invited,
                    asking: access == Some(&Access::Asked),
                }))
            }
        })
    }
}
