//! Nominations and votes. The app counts, and what follows is up to the
//! storyteller.

use uuid::Uuid;

use super::traits::counts;
use super::{Aim, Game, MOST_SEATS, Nomination, Outcome, Table, VoteKind, VoteState};
use crate::command::Rejection;
use crate::content::{Content, DeadVotes, Ties};

const MOST_VOTES: usize = 300;

impl Nomination {
    /// The votes, each as much as it counts for.
    pub fn total(&self) -> i32 {
        self.sum(self.voters.iter())
    }

    /// Whether there are as many votes as it takes.
    pub fn passes(&self) -> bool {
        self.aim != Aim::None && i64::from(self.total()) >= i64::from(self.required)
    }

    /// Whether the nominee was to be executed until a later vote had as many.
    fn leads(&self) -> bool {
        self.aim != Aim::None
            && i64::from(self.total()) >= i64::from(self.tie.unwrap_or(self.required))
    }
}

/// How many votes a nomination needs.
struct Needed {
    required: u32,
    tie: Option<u32>,
    aim: Aim,
}

impl Game {
    fn required(&self, content: &Content, kind: VoteKind) -> u32 {
        let living = self.seats.iter().filter(|seat| !seat.dead).count() as u32;
        let rule = match kind {
            VoteKind::Execution => content.votes.execution,
            VoteKind::Exile => content.votes.exile,
        };
        rule.required(living, self.seats.len() as u32)
    }

    /// The pack's share, or more than the highest vote of the day. If a tie means
    /// that nobody is executed, there is no tying with that one anymore after one.
    /// If the last of them is, as many votes are enough.
    fn needed(&self, content: &Content, day: u32, kind: VoteKind) -> Needed {
        let majority = self.required(content, kind);
        let today = self.nominations.iter().filter(|vote| {
            // A secret vote's count would show in what the next one needs. The
            // storyteller can set that by hand.
            vote.day == day
                && vote.kind == kind
                && vote.state == VoteState::Closed
                && !vote.secret
                && vote.leads()
        });
        // Only a vote that passed leads, so its count is at least the majority.
        let totals: Vec<u32> = today.map(|vote| vote.total().max(0) as u32).collect();
        let highest = totals.iter().max().filter(|_| kind == VoteKind::Execution);
        match highest {
            Some(highest) if *highest >= majority => {
                let tied = totals.iter().filter(|total| *total == highest).count() > 1;
                let ties = content.votes.ties;
                Needed {
                    required: match ties {
                        Ties::Nobody | Ties::First => highest + 1,
                        Ties::Last => *highest,
                    },
                    tie: (ties == Ties::Nobody && !tied).then_some(*highest),
                    aim: Aim::Highest,
                }
            }
            _ => Needed {
                required: majority,
                tie: None,
                aim: Aim::Majority,
            },
        }
    }

    /// Ends a vote where it is. Only hands that the pointer has passed count, and
    /// an execution vote spends the final votes of the dead among them.
    pub(super) fn close(&mut self, content: &Content, nomination: Uuid) {
        let mut votes = self.nominations.iter_mut();
        let Some(vote) = votes.find(|vote| vote.id == nomination) else {
            return;
        };
        vote.state = VoteState::Closed;
        if let Some(pointer) = &vote.pointer {
            vote.voters.retain(|seat| pointer.is_locked(*seat));
        } else {
            // Without the pointer, hands count as the tokens are now.
            let counts = counts(content);
            let voters = self
                .seats
                .iter()
                .filter(|seat| vote.voters.contains(&seat.id));
            let weighed: Vec<_> = voters
                .map(|seat| (seat.id, vote.weigh(seat, &counts)))
                .collect();
            for (seat, weighed) in weighed {
                vote.keep(seat, weighed);
            }
        }
        let spends = vote.kind == VoteKind::Execution && !vote.only_dead;
        if spends && content.votes.dead == DeadVotes::Once {
            for seat in &mut self.seats {
                if seat.dead && vote.voters.contains(&seat.id) && !vote.free.contains(&seat.id) {
                    seat.final_vote_spent = true;
                    seat.spent_in_secret = vote.secret;
                }
            }
        }
    }
}

impl Table<'_, '_> {
    /// An open vote needs what the players now in the circle make it need.
    pub(super) fn follow_the_open_vote(&mut self) {
        let follows = |vote: &&Nomination| !matches!(vote.aim, Aim::Chosen | Aim::None);
        let Some(open) = self.game.open_vote().filter(follows) else {
            return;
        };
        let needed = self.game.needed(self.content, open.day, open.kind);
        for vote in &mut self.game.nominations {
            if vote.state == VoteState::Open {
                (vote.required, vote.tie, vote.aim) = (needed.required, needed.tie, needed.aim);
            }
        }
    }

    /// Without a number, the rules say how many it takes.
    pub(super) fn set_needed(&mut self, nomination: Uuid, votes: Option<u32>) -> Outcome {
        let vote = self.open(nomination)?;
        match votes {
            Some(votes) if (1..=MOST_SEATS as u32).contains(&votes) => {
                (vote.required, vote.tie, vote.aim) = (votes, None, Aim::Chosen);
            }
            Some(_) => return Err(Rejection::BadNumber),
            // The numbers follow after every command.
            None if vote.only_dead => vote.aim = Aim::None,
            None => vote.aim = Aim::Majority,
        }
        Ok(())
    }

    pub(super) fn open(&mut self, nomination: Uuid) -> Result<&mut Nomination, Rejection> {
        let vote = self
            .game
            .nominations
            .iter_mut()
            .find(|vote| vote.id == nomination)
            .ok_or(Rejection::NoSuchVote)?;
        if vote.state == VoteState::Open {
            Ok(vote)
        } else {
            Err(Rejection::VoteClosed)
        }
    }

    pub(super) fn nominate(&mut self, nominator: Uuid, nominee: Uuid) -> Outcome {
        let day = self.game.day()?;
        // The dead may nominate too, without being asked about it.
        self.seat(nominator)?;
        let kind = if self.seat(nominee)?.traveller {
            VoteKind::Exile
        } else {
            VoteKind::Execution
        };
        if self.game.nominations.len() >= MOST_VOTES {
            return Err(Rejection::TooManyVotes);
        }
        if self.game.pointing.is_some() {
            return Err(Rejection::PointingOpen);
        }
        // Who nominated or was nominated today already is the storyteller's to
        // know: the app doesn't ask.
        let needed = self.game.needed(self.content, day, kind);
        // Fixed as it opens, so tokens moved during it change nothing.
        let only_dead = kind == VoteKind::Execution
            && self
                .game
                .seats
                .iter()
                .any(|seat| seat.lets_only_the_dead_vote(self.content));
        let vote = Nomination {
            id: self.new_id(),
            day,
            at: self.given.now,
            nominator,
            nominee,
            kind,
            voters: Vec::new(),
            required: needed.required,
            tie: needed.tie,
            aim: if only_dead { Aim::None } else { needed.aim },
            state: VoteState::Open,
            pointer: None,
            secret: false,
            weights: Default::default(),
            hands: Default::default(),
            free: Vec::new(),
            only_dead,
        };
        self.game.nominations.push(vote);
        Ok(())
    }

    /// What hasn't started never happened.
    pub(super) fn close_vote(&mut self, nomination: Uuid) -> Outcome {
        let vote = self.open(nomination)?;
        if vote.pointer.is_none() {
            vote.state = VoteState::Cancelled;
        } else {
            self.game.close(self.content, nomination);
        }
        Ok(())
    }

    /// Whatever the count says, this is up to the storyteller.
    pub(super) fn mark_nominee(&mut self, nomination: Uuid) -> Outcome {
        let vote = self.open(nomination)?;
        if vote.kind != VoteKind::Execution {
            return Err(Rejection::OnlyExecutions);
        }
        // Before the pointer starts, or once it is done: not while it goes round.
        if vote.pointer.is_some() && !vote.is_over() {
            return Err(Rejection::NotDoneYet);
        }
        let nominee = vote.nominee;
        self.game.close(self.content, nomination);
        self.game.marked = Some(nominee);
        Ok(())
    }

    pub(super) fn remove_mark(&mut self) -> Outcome {
        let before = self.game.marked.take();
        before.map(drop).ok_or(Rejection::NobodyMarked)
    }
}
