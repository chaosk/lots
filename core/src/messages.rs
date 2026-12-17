//! What storytellers and players send each other at night. A message is a row of
//! blocks. See `specs/004-night-communication`.

use serde::{Deserialize, Serialize};
use uuid::Uuid;

use crate::command::{Rejection, Says};
use crate::content::{Content, Side};
use crate::game::{Game, Seat};

pub const MOST_BLOCKS: usize = 12;
pub const LONGEST_TEXT: usize = 500;
pub const HIGHEST_NUMBER: u32 = 99;
/// How many players, characters or seats one block can name.
const MOST_NAMED: usize = 20;
const MOST_MARKERS: usize = 20;
const LONGEST_NAME: usize = 40;

#[derive(Clone, Debug, PartialEq, Eq, Serialize, Deserialize)]
#[serde(tag = "type", rename_all = "camelCase")]
pub enum Block {
    Text {
        text: String,
    },
    Side {
        side: Side,
    },
    YesNo {
        yes: bool,
    },
    /// An acknowledgement.
    Understood,
    Number {
        number: u32,
    },
    Players {
        seats: Vec<Uuid>,
    },
    Characters {
        characters: Vec<String>,
    },
    Board {
        board: BoardCopy,
    },
}

/// The circle as a storyteller chose to show it. It says only what is in it, and
/// nothing about the board it was made from.
#[derive(Clone, Debug, Default, PartialEq, Eq, Serialize, Deserialize)]
pub struct BoardCopy {
    pub seats: Vec<CopiedSeat>,
    pub mutators: Vec<String>,
}

#[derive(Clone, Debug, Default, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct CopiedSeat {
    pub name: String,
    pub character: Option<String>,
    pub alignment: Option<Side>,
    pub dead: bool,
    pub final_vote_spent: bool,
    pub markers: Vec<Says>,
}

/// A message, as storytellers see it.
#[derive(Clone, Debug, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct Message {
    pub id: Uuid,
    pub night: u32,
    /// The name of the storyteller who sent it.
    pub sender: String,
    pub sender_id: Uuid,
    pub at: i64,
    pub blocks: Vec<Block>,
    pub deliveries: Vec<Delivery>,
}

/// A message on its way to one person, with their answers.
#[derive(Clone, Debug, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct Delivery {
    /// The only ID that its recipient sees.
    pub id: Uuid,
    pub person: Uuid,
    pub seat: Uuid,
    /// What they were called.
    pub name: String,
    pub opened_at: Option<i64>,
    pub replies: Vec<Reply>,
}

#[derive(Clone, Debug, PartialEq, Eq, Serialize, Deserialize)]
pub struct Reply {
    pub at: i64,
    pub blocks: Vec<Block>,
}

/// A message, as its recipient sees it. Nothing here says who sent it or whether
/// others got it too.
#[derive(Clone, Debug, PartialEq, Eq, Serialize, Deserialize)]
pub struct Received {
    pub id: Uuid,
    pub blocks: Vec<Block>,
    pub opened: bool,
    pub replies: Vec<Vec<Block>>,
}

impl From<&Delivery> for Received {
    fn from(delivery: &Delivery) -> Self {
        let replies = delivery.replies.iter();
        Self {
            id: delivery.id,
            blocks: Vec::new(),
            opened: delivery.opened_at.is_some(),
            replies: replies.map(|reply| reply.blocks.clone()).collect(),
        }
    }
}

/// A block that a storyteller may still have to fill in.
#[derive(Clone, Debug, PartialEq, Eq)]
pub enum Blank {
    Text(String),
    Side(Option<Side>),
    YesNo(Option<bool>),
    Understood,
    Number(Option<u32>),
    Players(Vec<Uuid>),
    Characters(Vec<String>),
    Board(BoardCopy),
}

impl Blank {
    /// What can be sent, or nothing while there is a gap.
    pub fn finish(&self) -> Option<Block> {
        Some(match self.clone() {
            Self::Text(text) => {
                let text = text.trim().to_string();
                (!text.is_empty()).then_some(Block::Text { text })?
            }
            Self::Side(side) => Block::Side { side: side? },
            Self::YesNo(yes) => Block::YesNo { yes: yes? },
            Self::Understood => Block::Understood,
            Self::Number(number) => Block::Number { number: number? },
            Self::Players(seats) => (!seats.is_empty()).then_some(Block::Players { seats })?,
            Self::Characters(characters) => {
                (!characters.is_empty()).then_some(Block::Characters { characters })?
            }
            Self::Board(board) => Block::Board { board },
        })
    }
}

impl BoardCopy {
    /// The board as it is now.
    pub fn of(seats: &[Seat], mutators: &[String]) -> Self {
        let seats = seats.iter().map(|seat| CopiedSeat {
            name: seat.name.clone(),
            character: seat.character.clone(),
            alignment: seat.alignment,
            dead: seat.dead,
            final_vote_spent: seat.final_vote_spent,
            markers: seat
                .markers
                .iter()
                .map(|marker| marker.says.clone())
                .collect(),
        });
        Self {
            seats: seats.collect(),
            mutators: mutators.to_vec(),
        }
    }

    fn is_good(&self, content: &Content) -> bool {
        let known = |character: &String| content.character(character).is_some();
        let seat = |seat: &CopiedSeat| {
            (1..=LONGEST_NAME).contains(&seat.name.chars().count())
                && seat.character.iter().all(known)
                && seat.markers.len() <= MOST_MARKERS
                && seat
                    .markers
                    .iter()
                    .all(|says| says.checked(content).is_ok())
        };
        (1..=MOST_NAMED).contains(&self.seats.len())
            && self.seats.iter().all(seat)
            && self.mutators.len() <= MOST_NAMED
            && self.mutators.iter().all(known)
    }
}

/// Who writes: the two can't use the same blocks.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Writer {
    Storyteller,
    Player,
}

/// Looks at everything in a message or reply.
pub(crate) fn check(
    blocks: &[Block],
    writer: Writer,
    content: &Content,
    game: &Game,
) -> Result<(), Rejection> {
    let some = |count: usize| (1..=MOST_NAMED).contains(&count);
    let teller = writer == Writer::Storyteller;
    let is_good = |block: &Block| match block {
        Block::Text { text } => {
            !text.trim().is_empty()
                && text.chars().count() <= LONGEST_TEXT
                && !text.chars().any(char::is_control)
        }
        Block::YesNo { .. } | Block::Understood => true,
        Block::Players { seats } => {
            some(seats.len()) && seats.iter().all(|seat| game.seat(*seat).is_some())
        }
        Block::Characters { characters } => {
            some(characters.len()) && characters.iter().all(|id| content.character(id).is_some())
        }
        Block::Side { .. } => teller,
        Block::Number { number } => teller && *number <= HIGHEST_NUMBER,
        Block::Board { board } => teller && board.is_good(content),
    };
    let boards = blocks
        .iter()
        .filter(|block| matches!(block, Block::Board { .. }));
    let good = (1..=MOST_BLOCKS).contains(&blocks.len())
        && blocks.iter().all(is_good)
        && boards.count() <= 1;
    good.then_some(()).ok_or(Rejection::BadMessage)
}
