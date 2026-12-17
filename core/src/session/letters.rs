//! Messages at night: who can send, read and answer them.

use uuid::Uuid;

use super::{Access, Outcome, Session};
use crate::command::{Command, Rejection, Warning};
use crate::content::Content;
use crate::game::{Given, Phase};
use crate::messages::{Block, Delivery, Message, Received, Reply, Writer, check};
use crate::part::Part;

const MOST_MESSAGES: usize = 500;
const MOST_REPLIES: usize = 20;

impl Session {
    fn tonight(&self) -> Option<u32> {
        match self.game.phase {
            Phase::Night { number } => Some(number),
            _ => None,
        }
    }

    pub(super) fn send_message(
        &mut self,
        content: &Content,
        who: Uuid,
        seats: &[Uuid],
        blocks: &[Block],
        given: &mut Given,
    ) -> Outcome {
        let night = self.tonight().ok_or(Rejection::OnlyAtNight)?;
        check(blocks, Writer::Storyteller, content, &self.game)?;
        if self.messages.len() >= MOST_MESSAGES {
            return Err(Rejection::TooManyMessages);
        }
        let mut deliveries: Vec<Delivery> = Vec::new();
        for seat in seats {
            let person = self.sitter(*seat).ok_or(Rejection::NobodyThere)?;
            if deliveries.iter().any(|one| one.person == person) {
                continue;
            }
            let name = self.game.seat(*seat).map(|seat| seat.name.clone());
            deliveries.push(Delivery {
                id: given.new_id(),
                person,
                seat: *seat,
                name: name.unwrap_or_default(),
                opened_at: None,
                replies: Vec::new(),
            });
        }
        if deliveries.is_empty() {
            return Err(Rejection::NobodyThere);
        }
        let sender = given.around.names.get(&who).cloned();
        self.messages.push(Message {
            id: given.new_id(),
            night,
            sender: sender.unwrap_or_default(),
            sender_id: who,
            at: given.now,
            blocks: blocks.to_vec(),
            deliveries,
        });
        Ok(())
    }

    /// What a player does with a message they have.
    pub(super) fn answer_message(
        &mut self,
        content: &Content,
        who: Uuid,
        command: &Command,
        now: i64,
    ) -> Outcome {
        let (Command::OpenMessage { message } | Command::ReplyToMessage { message, .. }) = command
        else {
            return Err(Rejection::NotAllowed);
        };
        // To everyone else, someone's message is one that doesn't exist.
        if !self.received(who).iter().any(|one| one.id == *message) {
            return Err(Rejection::NoSuchMessage);
        }
        if let Command::ReplyToMessage { blocks, .. } = command {
            check(blocks, Writer::Player, content, &self.game)?;
        }
        let deliveries = self.messages.iter_mut();
        let mut deliveries = deliveries.flat_map(|message| &mut message.deliveries);
        let delivery = deliveries
            .find(|one| one.id == *message)
            .ok_or(Rejection::NoSuchMessage)?;
        delivery.opened_at.get_or_insert(now);
        if let Command::ReplyToMessage { blocks, .. } = command {
            if delivery.replies.len() >= MOST_REPLIES {
                return Err(Rejection::TooManyMessages);
            }
            delivery.replies.push(Reply {
                at: now,
                blocks: blocks.clone(),
            });
        }
        Ok(())
    }

    /// Tonight's deliveries that are still with whoever they were for, each with
    /// its message.
    fn delivered(&self) -> impl Iterator<Item = (&Message, &Delivery)> {
        let tonight = self.tonight();
        let messages = self.messages.iter();
        let messages = messages.filter(move |message| Some(message.night) == tonight);
        messages
            .flat_map(|message| message.deliveries.iter().map(move |one| (message, one)))
            .filter(|(_, one)| self.part_of(one.person) == Some(Part::Player { seat: one.seat }))
    }

    /// What a player has from storytellers, until the night ends.
    pub(crate) fn received(&self, who: Uuid) -> Vec<Received> {
        self.delivered()
            .filter(|(_, delivery)| delivery.person == who)
            .map(|(message, delivery)| Received {
                blocks: message.blocks.clone(),
                ..Received::from(delivery)
            })
            .collect()
    }

    /// Whoever hasn't opened a message that will be gone by day, around the
    /// circle.
    pub(super) fn unopened(&self) -> Option<Warning> {
        let unopened: Vec<Uuid> = self
            .delivered()
            .filter(|(_, delivery)| delivery.opened_at.is_none())
            .map(|(_, delivery)| delivery.seat)
            .collect();
        let seats = self.game.seats.iter().map(|seat| seat.id);
        let seats: Vec<Uuid> = seats.filter(|seat| unopened.contains(seat)).collect();
        (!seats.is_empty()).then_some(Warning::UnopenedMessages { seats })
    }

    /// The last night that has any messages.
    pub(crate) fn newest_night(&self) -> Option<u32> {
        self.messages.iter().map(|message| message.night).max()
    }

    /// Everything from before the newest night with messages, for those who see
    /// the board.
    pub fn earlier_messages(&self, who: Uuid) -> Option<Vec<Message>> {
        let sees_the_board = match self.part_of(who)? {
            Part::Storyteller => true,
            Part::Player { .. } => false,
            Part::Spectator => self.board_access.get(&who) == Some(&Access::Granted),
        };
        let newest = self.newest_night();
        let earlier = self.messages.iter();
        let earlier = earlier.filter(|message| Some(message.night) != newest);
        sees_the_board.then(|| earlier.cloned().collect())
    }

    /// Takes away what was written to and by someone whose account is gone.
    pub(super) fn forget_messages(&mut self, who: Uuid) {
        for message in &mut self.messages {
            message.deliveries.retain(|one| one.person != who);
            if message.sender_id == who {
                message.sender.clear();
            }
        }
        self.messages
            .retain(|message| !message.deliveries.is_empty());
    }
}
