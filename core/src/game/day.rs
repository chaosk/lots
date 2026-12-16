//! Nominations and votes. The app counts, and what follows is up to the
//! storyteller.

use uuid::Uuid;

use super::{Game, Nomination, Outcome, Table, VoteKind, VoteState};
use crate::command::{Rejection, Warning};
use crate::content::Content;

const MOST_VOTES: usize = 300;

impl Nomination {
    pub fn total(&self) -> u32 {
        self.voters.len() as u32
    }

    /// Whether there are as many votes as it takes.
    pub fn passes(&self) -> bool {
        self.total() >= self.required
    }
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

    /// Ends a vote as it stands. An execution vote spends the final votes of the
    /// dead who took part.
    pub(super) fn close(&mut self, nomination: Uuid) {
        let mut votes = self.nominations.iter_mut();
        let Some(vote) = votes.find(|vote| vote.id == nomination) else {
            return;
        };
        vote.state = VoteState::Closed;
        if vote.kind == VoteKind::Execution {
            for seat in &mut self.seats {
                if seat.dead && vote.voters.contains(&seat.id) {
                    seat.final_vote_spent = true;
                }
            }
        }
    }
}

impl Table<'_, '_> {
    /// An open vote needs what the players now in the circle make it need.
    pub(super) fn follow_the_open_vote(&mut self) {
        let Some(kind) = self.game.open_vote().map(|vote| vote.kind) else {
            return;
        };
        let required = self.game.required(self.content, kind);
        for vote in &mut self.game.nominations {
            if vote.state == VoteState::Open {
                vote.required = required;
            }
        }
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
        let nominator_dead = self.seat(nominator)?.dead;
        let kind = if self.seat(nominee)?.traveller {
            VoteKind::Exile
        } else {
            VoteKind::Execution
        };
        if self.game.nominations.len() >= MOST_VOTES {
            return Err(Rejection::TooManyVotes);
        }
        if kind == VoteKind::Execution {
            if nominator_dead {
                self.warnings
                    .push(Warning::DeadNominator { seat: nominator });
            }
            let mut today = self.game.nominations.iter().filter(|vote| {
                vote.day == day
                    && vote.kind == VoteKind::Execution
                    && vote.state != VoteState::Cancelled
            });
            if today.clone().any(|vote| vote.nominator == nominator) {
                self.warnings
                    .push(Warning::HasNominated { seat: nominator });
            }
            if today.any(|vote| vote.nominee == nominee) {
                self.warnings.push(Warning::WasNominated { seat: nominee });
            }
        }
        let vote = Nomination {
            id: self.new_id(),
            day,
            at: self.given.now,
            nominator,
            nominee,
            kind,
            voters: Vec::new(),
            required: self.game.required(self.content, kind),
            state: VoteState::Open,
            pointer: None,
        };
        self.game.nominations.push(vote);
        Ok(())
    }

    pub(super) fn set_voter(&mut self, nomination: Uuid, seat: Uuid, voted: bool) -> Outcome {
        let voter = self.seat(seat)?;
        let out_of_votes = voter.dead && voter.final_vote_spent;
        let vote = self.open(nomination)?;
        let execution = vote.kind == VoteKind::Execution;
        let already = vote.voters.contains(&seat);
        vote.voters.retain(|voter| *voter != seat);
        if voted {
            vote.voters.push(seat);
        }
        if voted && !already && execution && out_of_votes {
            self.warnings.push(Warning::FinalVoteSpent { seat });
        }
        Ok(())
    }

    pub(super) fn close_vote(&mut self, nomination: Uuid) -> Outcome {
        self.open(nomination)?;
        self.game.close(nomination);
        Ok(())
    }
}
