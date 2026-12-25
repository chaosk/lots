//! Pointing votes (007, User Story 3, FR-030 to FR-035): those taking part point
//! at a player at the same time, and a countdown fixes the result. Nobody else
//! hears of it.

mod support;

use lots_core::command::{Command, Rejection};
use lots_core::game::POINTING_COUNTDOWN_MS;
use std::collections::BTreeMap;
use support::Table;

use uuid::Uuid;

/// Five players by day: P1 has the Flock, with which the crows point; P2 is a
/// crow; the others are pickers. A spectator watches.
struct Night {
    table: Table,
    people: Vec<Uuid>,
    spectator: Uuid,
}

impl Night {
    fn new() -> Self {
        let mut table = Table::by_day(5).traits();
        let dealt = ["flock", "crow-a", "picker-a", "picker-b", "picker-c"];
        for (number, character) in dealt.iter().enumerate() {
            table.deal_to(&format!("P{}", number + 1), character);
        }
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

    fn start(&mut self, character: &str) {
        self.table.tell(Command::StartPointing {
            character: character.into(),
        });
    }

    fn point(&mut self, from: &str, at: Option<&str>) -> Result<(), Rejection> {
        let who = self.person(from);
        let at = at.map(|seat| self.table.id(seat));
        let command = Command::Point { at };
        match self.table.ask(who, &command, &[]) {
            Ok(session) => {
                self.table.session = session;
                Ok(())
            }
            Err(lots_core::command::Refusal::Rejected(rejection)) => Err(rejection),
            Err(other) => panic!("{other:?}"),
        }
    }

    fn ids(&self, seats: &[&str]) -> Vec<Uuid> {
        seats.iter().map(|seat| self.table.id(seat)).collect()
    }

    fn arrows(&self) -> BTreeMap<Uuid, Uuid> {
        self.table.board().pointing.unwrap().arrows
    }
}

#[test]
fn it_starts_only_from_a_character_in_play_at_its_time_and_not_during_a_vote() {
    let mut night = Night::new();
    // Nobody has the Crowd.
    let crowd = Command::StartPointing {
        character: "crowd".into(),
    };
    assert_eq!(night.table.rejected(crowd), Rejection::NotInPlay);
    // The crows' own character has no such trait.
    let crow = Command::StartPointing {
        character: "crow-a".into(),
    };
    assert_eq!(night.table.rejected(crow), Rejection::NoSuchTrait);

    let nomination = night.table.nominate("P3", "P4");
    let flock = Command::StartPointing {
        character: "flock".into(),
    };
    assert_eq!(
        night.table.rejected(flock.clone()),
        Rejection::NominationOpen
    );
    night.table.tell(Command::CloseVote { nomination });

    night.start("flock");
    assert_eq!(night.table.rejected(flock.clone()), Rejection::PointingOpen);
    let nominate = Command::Nominate {
        nominator: night.table.id("P3"),
        nominee: night.table.id("P4"),
    };
    assert_eq!(night.table.rejected(nominate), Rejection::PointingOpen);

    // The Flock points by day only: at night it can't start, and a night ends
    // what was open.
    night.table.tell(Command::Advance);
    assert!(night.table.board().pointing.is_none());
    assert_eq!(night.table.rejected(flock), Rejection::NotNow);
}

#[test]
fn who_takes_part_is_fixed_as_it_starts() {
    let mut night = Night::new();
    // The dead take part too.
    night.table.mark("P2");
    night.start("flock");
    let board = night.table.board();
    assert_eq!(
        board.pointing.unwrap().taking_part,
        night.ids(&["P1", "P2"])
    );
    // Another crow later changes nothing.
    night.table.deal_to("P3", "crow-b");
    assert_eq!(night.point("P3", Some("P1")), Err(Rejection::NoPointing));
}

#[test]
fn without_a_character_type_every_player_takes_part_and_everyone_sees_it() {
    let mut night = Night::new();
    night.table.deal_to("P3", "crowd");
    night.start("crowd");
    let all = night.ids(&["P1", "P2", "P3", "P4", "P5"]);
    assert_eq!(night.table.board().pointing.unwrap().taking_part, all);
    night.point("P4", Some("P5")).unwrap();
    let seen = night.table.public(night.spectator).pointing.unwrap();
    assert_eq!(seen.arrows.len(), 1);
}

#[test]
fn an_arrow_is_set_changed_and_taken_back_and_may_point_at_oneself() {
    let mut night = Night::new();
    night.start("flock");
    let [p1, p2, p3] = [0, 1, 2].map(|at| night.ids(&["P1", "P2", "P3"])[at]);
    night.point("P1", Some("P3")).unwrap();
    assert_eq!(night.arrows(), BTreeMap::from([(p1, p3)]));
    night.point("P1", Some("P1")).unwrap();
    night.point("P2", Some("P1")).unwrap();
    assert_eq!(night.arrows(), BTreeMap::from([(p1, p1), (p2, p1)]));
    night.point("P1", None).unwrap();
    assert_eq!(night.arrows(), BTreeMap::from([(p2, p1)]));
}

#[test]
fn others_cant_point() {
    let mut night = Night::new();
    night.start("flock");
    assert_eq!(night.point("P3", Some("P1")), Err(Rejection::NoPointing));
    // Nor anyone, with nothing open.
    night.table.tell(Command::EndPointing);
    assert_eq!(night.point("P1", Some("P3")), Err(Rejection::NoPointing));
}

#[test]
fn an_outsider_cant_tell_whether_a_character_type_is_pointing() {
    let mut night = Night::new();
    let without = night.point("P3", Some("P1"));
    night.start("flock");
    let during = night.point("P3", Some("P1"));
    assert_eq!(during, without);
    // Nor by taking back an arrow they never set.
    assert_eq!(night.point("P3", None), without);
}

#[test]
fn after_the_countdown_the_arrows_are_fixed() {
    let mut night = Night::new();
    night.start("flock");
    night.point("P1", Some("P3")).unwrap();
    night.table.tell(Command::FreezePointing);
    assert_eq!(
        night.table.rejected(Command::FreezePointing),
        Rejection::PointingFrozen
    );
    // During the countdown, they still can.
    night.table.now += POINTING_COUNTDOWN_MS - 1;
    night.point("P2", Some("P3")).unwrap();
    night.table.now += 1;
    assert_eq!(
        night.point("P2", Some("P4")),
        Err(Rejection::PointingFrozen)
    );
    assert_eq!(night.point("P1", None), Err(Rejection::PointingFrozen));
    assert_eq!(night.arrows().len(), 2);

    // Ending it keeps the result in the history of the day.
    night.table.tell(Command::EndPointing);
    let board = night.table.board();
    assert!(board.pointing.is_none());
    assert_eq!(board.pointed.len(), 1);
    assert_eq!(board.pointed[0].arrows.len(), 2);
    assert_eq!(
        night.table.rejected(Command::EndPointing),
        Rejection::NoPointing
    );
}

#[test]
fn ended_before_the_countdown_it_leaves_nothing() {
    let mut night = Night::new();
    night.start("flock");
    night.point("P1", Some("P3")).unwrap();
    night.table.tell(Command::EndPointing);
    assert!(night.table.board().pointed.is_empty());
}

#[test]
fn a_seat_that_leaves_takes_its_arrow_and_those_at_it() {
    let mut night = Night::new();
    night.table.deal_to("P3", "crowd");
    night.start("crowd");
    night.point("P1", Some("P4")).unwrap();
    night.point("P4", Some("P2")).unwrap();
    night.point("P2", Some("P5")).unwrap();
    let seat = night.table.id("P4");
    night.table.tell(Command::RemoveSeat { seat });
    let (p2, p5) = (night.table.id("P2"), night.table.id("P5"));
    assert_eq!(night.arrows(), BTreeMap::from([(p2, p5)]));
    let pointing = night.table.board().pointing.unwrap();
    assert!(!pointing.taking_part.contains(&seat));
}

#[test]
fn only_those_taking_part_and_storytellers_see_it() {
    let mut night = Night::new();
    night.start("flock");
    night.point("P1", Some("P3")).unwrap();
    night.point("P2", Some("P4")).unwrap();
    for crow in ["P1", "P2"] {
        let seen = night.table.public(night.person(crow)).pointing.unwrap();
        assert_eq!(seen.arrows.len(), 2);
    }
    for other in [night.person("P3"), night.spectator] {
        let public = night.table.public(other);
        assert!(public.pointing.is_none());
        // Not even the field is there.
        let sent = serde_json::to_value(&public).unwrap();
        assert!(sent.get("pointing").is_none());
    }
    assert_eq!(night.table.board().pointing.unwrap().arrows.len(), 2);
}

#[test]
fn a_mutator_or_a_storytellers_own_character_starts_one_too() {
    let mut night = Night::new();
    night.table.tell(Command::SetCharacter {
        seat: support::TELLER,
        character: Some("crowd".into()),
    });
    night.start("crowd");
    night.table.tell(Command::EndPointing);
    night.table.tell(Command::SetCharacter {
        seat: support::TELLER,
        character: None,
    });
    night.table.tell(Command::AddMutator {
        character: "gust".into(),
    });
    night.start("gust");
    assert_eq!(night.table.board().pointing.unwrap().taking_part.len(), 5);
}

#[test]
fn taking_part_follows_the_character_type_a_seat_counts_as() {
    let mut night = Night::new();
    // P2's token counts them as a picker, and so out of the crows' vote.
    night.table.tell(Command::AddReminder {
        seat: night.table.id("P2"),
        says: support::label("mask", "Wears the mask"),
        cause: false,
        duplicates: false,
    });
    night.start("flock");
    let board = night.table.board();
    assert_eq!(board.pointing.unwrap().taking_part, night.ids(&["P1"]));
}
