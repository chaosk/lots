//! Votes changed by traits (007): secret votes (User Story 1, FR-010 to FR-013)
//! multipliers (User Story 2, FR-020 and FR-021), extra hands (User Story 9,
//! FR-080 to FR-082), and votes only for the dead (User Story 11, FR-100).

mod support;

use lots_core::command::{Command, Refusal, Rejection, Says};
use lots_core::game::{Aim, Nomination, VoteKind};
use support::Table;
use uuid::Uuid;

/// Five players in P1 to P5 by day, playing with the traits' characters.
struct Day {
    table: Table,
    people: Vec<Uuid>,
    spectator: Uuid,
}

impl Day {
    fn new() -> Self {
        let mut table = Table::by_day(5).traits();
        let people = (1..=5).map(|number| table.join_at(number, &format!("P{number}")));
        let people = people.collect();
        let spectator = table.join(9, "Watcher");
        Self {
            table,
            people,
            spectator,
        }
    }

    fn person(&self, seat: &str) -> Uuid {
        let number: usize = seat[1..].parse().unwrap();
        self.people[number - 1]
    }

    fn raise(&mut self, seat: &str) {
        let who = self.person(seat);
        self.table.tell_as(
            who,
            Command::RaiseHand {
                raised: true,
                hands: None,
                sign: Default::default(),
            },
        );
    }

    fn start(&mut self, nomination: Uuid) {
        self.table.tell(Command::StartPointer {
            nomination,
            per_seat_ms: 500,
            countdown: false,
        });
    }

    /// A face-up token of this character on the seat. Gives its id.
    fn token(&mut self, seat: &str, character: &str) -> Uuid {
        let seat = self.table.id(seat);
        let label = match character {
            "echo" => "Loud",
            "twin" => "Twice",
            "mirror" => "Backwards",
            "chorus" => "Has voice",
            "blight" => "Weakened",
            _ => "Silent",
        };
        self.table.tell(Command::AddReminder {
            seat,
            says: Says::Character {
                character: character.into(),
                label: label.into(),
            },
            cause: false,
            // Two of one token, to see that they multiply.
            duplicates: true,
        });
        let board = self.table.board();
        let sitting = board.seats.iter().find(|one| one.id == seat).unwrap();
        sitting.reminders.last().unwrap().id
    }

    /// A vote on P2, which the pointer begins at P3, with hands from these seats.
    fn vote(&mut self, hands: &[&str]) -> Uuid {
        let nomination = self.table.nominate("P1", "P2");
        self.start(nomination);
        for seat in hands {
            self.raise(seat);
        }
        self.table.finish();
        nomination
    }

    fn newest(&self) -> Nomination {
        self.table.board().votes.last().unwrap().clone()
    }

    /// The player in this seat puts a token of the extra hands on their own seat,
    /// in their notes. Gives its id.
    fn note(&mut self, seat: &str) -> Uuid {
        let (who, id) = (self.person(seat), self.table.id(seat));
        self.table.tell_as(
            who,
            Command::AddNote {
                seat: id,
                says: support::label("chorus", "Has voice"),
                duplicates: true,
            },
        );
        let screen = self.table.session.screen(who).unwrap();
        screen.suspicions[&id].notes.last().unwrap().id
    }

    fn hands(&mut self, seat: &str, hands: u8) -> Result<(), Rejection> {
        let who = self.person(seat);
        let command = Command::RaiseHand {
            raised: true,
            hands: Some(hands),
            sign: Default::default(),
        };
        match self.table.ask(who, &command, &[]) {
            Ok(session) => {
                self.table.session = session;
                Ok(())
            }
            Err(Refusal::Rejected(rejection)) => Err(rejection),
            Err(other) => panic!("{other:?}"),
        }
    }

    /// A dead P3 votes on P2 with these many hands, and the vote closes.
    fn dead_vote(&mut self, hands: u8) -> Nomination {
        let nomination = self.table.nominate("P1", "P2");
        self.start(nomination);
        self.hands("P3", hands).unwrap();
        self.table.finish();
        self.table.tell(Command::CloseVote { nomination });
        self.newest()
    }

    /// The newest vote as this person receives it.
    fn seen_by(&self, who: Uuid) -> Nomination {
        self.table.public(who).votes.last().unwrap().clone()
    }
}

#[test]
fn only_a_character_on_the_script_offers_a_secret_vote() {
    let mut table = Table::by_day(5);
    let nomination = table.nominate("P1", "P2");
    let refused = table.rejected(Command::SetSecret {
        nomination,
        secret: true,
    });
    assert_eq!(refused, Rejection::NoSuchTrait);
}

#[test]
fn a_vote_is_made_secret_before_it_starts() {
    let mut day = Day::new();
    let nomination = day.table.nominate("P1", "P2");
    day.table.tell(Command::SetSecret {
        nomination,
        secret: true,
    });
    day.start(nomination);
    let refused = day.table.rejected(Command::SetSecret {
        nomination,
        secret: false,
    });
    assert_eq!(refused, Rejection::PointerRuns);
    assert!(day.table.board().votes.last().unwrap().secret);
}

#[test]
fn in_a_secret_vote_players_and_spectators_see_only_their_own_hand() {
    let mut day = Day::new();
    let nomination = day.table.nominate("P1", "P2");
    day.table.tell(Command::SetSecret {
        nomination,
        secret: true,
    });
    day.start(nomination);
    day.raise("P3");
    day.raise("P4");
    let (p3, p4, p5) = (day.person("P3"), day.person("P4"), day.person("P5"));
    let ids = (day.table.id("P3"), day.table.id("P4"));

    let seen = day.seen_by(p3);
    assert!(seen.secret);
    assert_eq!(seen.voters, [ids.0]);
    assert_eq!(day.seen_by(p4).voters, [ids.1]);
    assert!(day.seen_by(p5).voters.is_empty());
    assert!(day.seen_by(day.spectator).voters.is_empty());
    // The majority is for everyone.
    assert_eq!(seen.required, day.table.board().votes[0].required);
    // The storyteller sees it all.
    assert_eq!(day.table.board().votes[0].voters, [ids.0, ids.1]);

    // Afterwards too.
    day.table.finish();
    day.table.tell(Command::CloseVote { nomination });
    assert!(day.seen_by(p5).voters.is_empty());
    assert_eq!(day.seen_by(p3).voters, [ids.0]);
    assert_eq!(day.table.board().votes[0].voters, [ids.0, ids.1]);
}

#[test]
fn hands_in_a_secret_vote_change_nothing_others_receive() {
    let mut day = Day::new();
    let nomination = day.table.nominate("P1", "P2");
    day.table.tell(Command::SetSecret {
        nomination,
        secret: true,
    });
    day.start(nomination);
    let (p5, spectator) = (day.person("P5"), day.spectator);
    let before = (day.table.see(p5), day.table.see(spectator));
    day.raise("P3");
    assert_eq!((day.table.see(p5), day.table.see(spectator)), before);
}

#[test]
fn a_final_vote_spent_in_secret_shows_only_to_its_player() {
    let mut day = Day::new();
    day.table.mark("P3");
    assert!(day.table.seat("P3").dead);
    let nomination = day.table.nominate("P1", "P2");
    day.table.tell(Command::SetSecret {
        nomination,
        secret: true,
    });
    day.start(nomination);
    day.raise("P3");
    day.table.finish();
    day.table.tell(Command::CloseVote { nomination });
    let p3 = day.table.id("P3");
    let seat_seen_by = |who: Uuid| {
        let public = day.table.public(who);
        public.seats.into_iter().find(|seat| seat.id == p3).unwrap()
    };
    assert!(seat_seen_by(day.person("P3")).final_vote_spent);
    assert!(!seat_seen_by(day.person("P4")).final_vote_spent);
    assert!(!seat_seen_by(day.spectator).final_vote_spent);
    assert!(day.table.seat("P3").final_vote_spent);
}

#[test]
fn a_secret_count_doesnt_raise_what_the_next_vote_needs() {
    let mut day = Day::new();
    let nomination = day.table.nominate("P1", "P2");
    day.table.tell(Command::SetSecret {
        nomination,
        secret: true,
    });
    day.start(nomination);
    for seat in ["P1", "P3", "P4", "P5"] {
        day.raise(seat);
    }
    day.table.finish();
    day.table.tell(Command::CloseVote { nomination });
    let next = day.table.nominate("P3", "P4");
    let board = day.table.board();
    let next = board.votes.iter().find(|vote| vote.id == next).unwrap();
    assert_eq!(next.required, 3, "the majority, as if no vote had been");
}

#[test]
fn a_multiplied_hand_moves_the_count_by_its_weight() {
    let mut day = Day::new();
    day.token("P1", "echo");
    day.vote(&["P4", "P5", "P1"]);
    let vote = day.newest();
    let p1 = day.table.id("P1");
    assert_eq!(vote.count_at(day.table.id("P5")), Some(2));
    assert_eq!(vote.count_at(p1), Some(5));
    assert_eq!(vote.total(), 5);
    assert_eq!(vote.counted(), (5, 0));
    // Everyone who sees the count sees the same.
    assert_eq!(day.seen_by(day.person("P3")).count_at(p1), Some(5));
    assert_eq!(day.seen_by(day.spectator).total(), 5);
}

#[test]
fn several_tokens_multiply_together() {
    let cases: [(&[&str], i32); 5] = [
        (&["echo"], 3),
        (&["twin", "twin"], 4),
        (&["twin", "echo"], 6),
        (&["twin", "mirror"], -2),
        (&["echo", "still"], 0),
    ];
    for (tokens, weight) in cases {
        let mut day = Day::new();
        for character in tokens {
            day.token("P1", character);
        }
        day.vote(&["P4", "P1"]);
        assert_eq!(day.newest().total(), 1 + weight, "{tokens:?}");
    }
}

#[test]
fn an_upside_down_token_doesnt_multiply() {
    let mut day = Day::new();
    let token = day.token("P1", "echo");
    day.table.tell(Command::TurnReminder {
        reminder: token,
        turned: true,
    });
    day.vote(&["P4", "P1"]);
    assert_eq!(day.newest().total(), 2);
}

#[test]
fn a_weight_is_fixed_when_the_pointer_passes() {
    let mut day = Day::new();
    let token = day.token("P1", "echo");
    let nomination = day.vote(&["P1", "P3"]);
    // Changing the tokens afterwards changes nothing that was counted.
    day.table.tell(Command::RemoveReminder { reminder: token });
    day.token("P3", "twin");
    assert_eq!(day.newest().total(), 4);
    day.table.tell(Command::CloseVote { nomination });
    assert_eq!(day.newest().total(), 4);
}

#[test]
fn an_execution_vote_passes_by_its_weighted_count() {
    let mut day = Day::new();
    day.token("P1", "echo");
    let nomination = day.vote(&["P1"]);
    day.table.tell(Command::CloseVote { nomination });
    let vote = day.newest();
    assert_eq!((vote.total(), vote.required), (3, 3));
    assert!(vote.passes());

    let mut day = Day::new();
    day.token("P1", "mirror");
    let nomination = day.vote(&["P1", "P3", "P4", "P5"]);
    day.table.tell(Command::CloseVote { nomination });
    let vote = day.newest();
    assert_eq!(vote.total(), 2);
    assert!(!vote.passes());
}

#[test]
fn in_a_secret_vote_only_storytellers_see_the_weights() {
    let mut day = Day::new();
    day.token("P1", "echo");
    let nomination = day.table.nominate("P1", "P2");
    day.table.tell(Command::SetSecret {
        nomination,
        secret: true,
    });
    day.start(nomination);
    day.raise("P1");
    day.table.finish();
    assert_eq!(day.newest().total(), 3);
    for who in [day.person("P3"), day.spectator] {
        let seen = day.seen_by(who);
        assert!(seen.weights.is_empty());
        assert_eq!(seen.total(), 0);
    }
}

#[test]
fn only_a_dead_player_with_the_note_raises_more_hands() {
    let mut day = Day::new();
    let nomination = day.table.nominate("P1", "P2");
    day.start(nomination);
    day.note("P3");
    assert_eq!(day.hands("P3", 2), Err(Rejection::TooManyHands), "alive");
    day.table.mark("P4");
    assert_eq!(day.hands("P4", 2), Err(Rejection::TooManyHands), "no note");
    day.table.mark("P3");
    assert_eq!(
        day.hands("P3", 3),
        Err(Rejection::TooManyHands),
        "above the value"
    );
    assert_eq!(day.hands("P3", 0), Err(Rejection::TooManyHands), "no hand");
    assert_eq!(day.hands("P3", 2), Ok(()));
}

#[test]
fn with_the_storytellers_token_each_hand_counts_and_no_final_vote_is_spent() {
    let mut day = Day::new();
    day.table.mark("P3");
    day.note("P3");
    day.token("P3", "chorus");
    let vote = day.dead_vote(2);
    assert_eq!(vote.total(), 2);
    assert!(!day.table.seat("P3").final_vote_spent);
}

#[test]
fn with_only_the_note_it_is_one_vote_and_spends_the_final_vote() {
    let mut day = Day::new();
    day.table.mark("P3");
    day.note("P3");
    let vote = day.dead_vote(2);
    assert_eq!(vote.total(), 1);
    assert!(day.table.seat("P3").final_vote_spent);
}

#[test]
fn with_only_the_storytellers_token_it_is_an_ordinary_dead_vote() {
    let mut day = Day::new();
    day.table.mark("P3");
    day.token("P3", "chorus");
    assert_eq!(day.hands("P3", 2), Err(Rejection::TooManyHands));
    let vote = day.dead_vote(1);
    assert_eq!(vote.total(), 1);
    assert!(day.table.seat("P3").final_vote_spent);
}

#[test]
fn an_upside_down_token_or_note_is_as_if_it_werent_there() {
    let mut day = Day::new();
    day.table.mark("P3");
    let note = day.note("P3");
    let who = day.person("P3");
    day.table
        .tell_as(who, Command::TurnNote { note, turned: true });
    assert_eq!(day.hands("P3", 2), Err(Rejection::TooManyHands));

    let mut day = Day::new();
    day.table.mark("P3");
    day.note("P3");
    let token = day.token("P3", "chorus");
    day.table.tell(Command::TurnReminder {
        reminder: token,
        turned: true,
    });
    let vote = day.dead_vote(2);
    assert_eq!(vote.total(), 1);
    assert!(day.table.seat("P3").final_vote_spent);
}

#[test]
fn hands_are_counted_first_and_then_multiplied() {
    let mut day = Day::new();
    day.table.mark("P3");
    day.note("P3");
    day.token("P3", "chorus");
    day.token("P3", "echo");
    assert_eq!(day.dead_vote(2).total(), 6);
}

#[test]
fn a_players_extra_hands_come_from_their_notes_only() {
    let mut day = Day::new();
    let who = day.person("P3");
    let content = day.table.content.clone();
    let extra = |day: &Day| day.table.session.screen(who).unwrap().extra_hands(&content);
    day.token("P3", "chorus");
    assert_eq!(extra(&day), None);
    day.note("P3");
    assert_eq!(extra(&day), Some(2));
    // Others don't learn of the hands, or of either token.
    day.table.mark("P3");
    let nomination = day.table.nominate("P1", "P2");
    day.start(nomination);
    day.hands("P3", 2).unwrap();
    let seen = day.seen_by(day.person("P4"));
    assert!(seen.hands.is_empty());
    assert_eq!(day.seen_by(who).hands.get(&day.table.id("P3")), Some(&2));
    day.table.finish();
    let seen = day.seen_by(day.person("P4"));
    assert!(seen.free.is_empty());
    assert_eq!(seen.total(), 2);
}

/// P4 holds the character with which only the dead vote.
fn with_the_elder() -> Day {
    let mut day = Day::new();
    day.table.deal_to("P4", "elder");
    day
}

#[test]
fn with_the_holder_alive_and_able_an_execution_vote_is_only_for_the_dead() {
    let mut day = with_the_elder();
    day.table.nominate("P1", "P2");
    let vote = day.newest();
    assert!(vote.only_dead);
    assert_eq!(vote.aim, Aim::None);
    // No count is enough: the storyteller decides.
    assert!(!vote.passes());
    // Everyone sees it.
    assert!(day.seen_by(day.person("P1")).only_dead);
}

#[test]
fn not_if_nobody_holds_it_the_holder_is_dead_or_weakened_or_it_is_an_exile() {
    let mut day = Day::new();
    day.table.nominate("P1", "P2");
    assert!(!day.newest().only_dead);

    let mut day = with_the_elder();
    day.table.mark("P4");
    day.table.nominate("P1", "P2");
    assert_eq!(
        (day.newest().only_dead, day.newest().aim),
        (false, Aim::Majority)
    );

    let mut day = with_the_elder();
    day.token("P4", "blight");
    day.table.nominate("P1", "P2");
    assert!(!day.newest().only_dead);
    // Upside down, the token takes nothing away.
    let reminder = day.table.seat("P4").reminders[0].id;
    day.table.tell(Command::TurnReminder {
        reminder,
        turned: true,
    });
    day.table.tell(Command::CloseVote {
        nomination: day.newest().id,
    });
    day.table.nominate("P1", "P3");
    assert!(day.newest().only_dead);

    let mut day = with_the_elder();
    day.table.add_traveller("Tess");
    day.table.nominate("P1", "Tess");
    assert_eq!(day.newest().kind, VoteKind::Exile);
    assert!(!day.newest().only_dead);
}

#[test]
fn only_the_dead_and_the_holder_raise_a_hand() {
    let mut day = with_the_elder();
    day.table.mark("P3");
    let nomination = day.table.nominate("P1", "P2");
    day.start(nomination);
    let p1 = day.person("P1");
    let raise = Command::RaiseHand {
        raised: true,
        hands: None,
        sign: Default::default(),
    };
    assert_eq!(day.table.rejected_as(p1, raise), Rejection::OnlyTheDead);
    day.raise("P3");
    day.raise("P4");
    day.table.finish();
    day.table.tell(Command::CloseVote { nomination });
    let ids = [day.table.id("P3"), day.table.id("P4")];
    assert_eq!(day.newest().voters, ids);
    assert_eq!(day.newest().total(), 2);
}

#[test]
fn no_final_vote_is_spent_and_a_spent_one_doesnt_stop_a_dead_vote() {
    let mut day = Day::new();
    day.table.mark("P3");
    day.table.mark("P5");
    // An ordinary vote first, which spends P3's final vote.
    day.vote(&["P3"]);
    day.table.tell(Command::CloseVote {
        nomination: day.newest().id,
    });
    assert!(day.table.seat("P3").final_vote_spent);

    day.table.deal_to("P4", "elder");
    let nomination = day.vote(&["P3", "P5"]);
    day.table.tell(Command::CloseVote { nomination });
    assert_eq!(day.newest().total(), 2);
    assert!(!day.table.seat("P5").final_vote_spent);
}

#[test]
fn a_token_change_during_the_vote_changes_nothing() {
    let mut day = with_the_elder();
    let nomination = day.table.nominate("P1", "P2");
    day.token("P4", "blight");
    day.table.mark("P4");
    assert!(day.newest().only_dead);
    assert_eq!(day.newest().aim, Aim::None);
    day.start(nomination);
    let p1 = day.person("P1");
    let raise = Command::RaiseHand {
        raised: true,
        hands: None,
        sign: Default::default(),
    };
    assert_eq!(day.table.rejected_as(p1, raise), Rejection::OnlyTheDead);

    // Nor the other way round.
    let mut day = Day::new();
    day.table.nominate("P1", "P2");
    day.table.deal_to("P4", "elder");
    day.table.mark("P5");
    assert!(!day.newest().only_dead);
}

#[test]
fn the_storyteller_can_still_set_a_number_and_take_it_back() {
    let mut day = with_the_elder();
    let nomination = day.table.nominate("P1", "P2");
    day.table.tell(Command::SetNeeded {
        nomination,
        votes: Some(2),
    });
    assert_eq!((day.newest().aim, day.newest().required), (Aim::Chosen, 2));
    day.table.tell(Command::SetNeeded {
        nomination,
        votes: None,
    });
    assert_eq!(day.newest().aim, Aim::None);
}
