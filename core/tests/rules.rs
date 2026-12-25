//! What holds for every game, checked on made-up ones. See "Rules checked by
//! tests" in `specs/002-storyteller-board/data-model.md`.

mod support;

use lots_core::command::{Command, Refusal, Rejection};
use lots_core::content::Side;
use lots_core::game::{Game, VoteKind, VoteState};
use lots_core::view::View;
use proptest::prelude::*;
use support::{TELLER, Table, custom, label};
use uuid::Uuid;

/// Four numbers that `command` turns into something to do at this table.
type Move = (u8, u8, u8, bool);

fn moves() -> impl Strategy<Value = Vec<Move>> {
    prop::collection::vec(any::<Move>(), 1..120)
}

fn command(game: &Game, (kind, a, b, yes): Move) -> Command {
    let pick = |from: u8| {
        let count = game.seats.len().max(1);
        game.seats
            .get(from as usize % count)
            .map_or(Uuid::nil(), |seat| seat.id)
    };
    let (seat, other) = (pick(a), pick(b));
    let vote = game.nominations.last().map_or(Uuid::nil(), |vote| vote.id);
    let reminder = game
        .seats
        .iter()
        .flat_map(|seat| &seat.reminders)
        .nth(a as usize % 4)
        .map_or(Uuid::nil(), |reminder| reminder.id);
    let picker = format!("picker-{}", char::from(b'a' + a % 10));
    let side = if yes { Side::Good } else { Side::Evil };
    let to = yes.then_some(b as usize % 25);
    match kind % 46 {
        0 => Command::AddSeat {
            name: format!("N{a}"),
            to,
        },
        1 => Command::AddEmptySeat,
        2 => Command::RemoveSeat { seat },
        3 => Command::RenameSeat {
            seat,
            name: format!("R{b}"),
        },
        4 => Command::MoveSeat {
            seat,
            to: b as usize,
        },
        5 => Command::SwapSeats {
            seats: [seat, other],
        },
        6 => Command::ShuffleSeats,
        7 if a == 0 => Command::ClearSeats,
        7 | 8 => Command::ChooseCharacters {
            characters: (0..game.players())
                .map(|at| {
                    if at == 0 {
                        "crow-a".into()
                    } else {
                        format!("picker-{}", char::from(b'a' + (at % 10) as u8))
                    }
                })
                .collect(),
        },
        9 => Command::AddMutator {
            character: "harvest".into(),
        },
        10 => Command::RemoveMutator {
            character: "harvest".into(),
        },
        11 => Command::AssignCharacter {
            seat,
            character: yes.then_some(picker),
        },
        12 | 13 => Command::Deal,
        14 => Command::SetBluffs {
            characters: vec![picker],
        },
        15 => Command::SetCharacter {
            seat,
            character: yes.then(|| "pedlar".into()),
        },
        16 => Command::SetCharacter {
            seat,
            character: Some(picker),
        },
        17 => Command::SetAlignment {
            seat,
            alignment: Some(side),
        },
        18 => Command::SetFinalVote { seat, spent: yes },
        19 | 20 => Command::MarkDeath { seat },
        21 => Command::MarkReturn { seat },
        22 => Command::Unmark { seat },
        23 => Command::Announce { seat },
        24 => Command::AddReminder {
            seat,
            says: if yes {
                custom("Hm")
            } else {
                label("crow-a", "Pecked")
            },
            cause: b > 60,
            duplicates: false,
        },
        25 => Command::TurnReminder {
            reminder,
            turned: yes,
        },
        26 => Command::RemoveReminder { reminder },
        27 | 28 => Command::Advance,
        29 | 30 => Command::GoBack,
        31 | 32 => Command::Nominate {
            nominator: seat,
            nominee: other,
        },
        33..=35 => Command::StartPointer {
            nomination: vote,
            per_seat_ms: 500,
            countdown: yes,
        },
        36 | 37 => Command::CloseVote { nomination: vote },
        38 => Command::Mark { nomination: vote },
        39..=42 => {
            if yes {
                Command::StartTimer { seconds: 60 }
            } else {
                Command::PauseTimer
            }
        }
        43 => Command::StartReveal { winner: side },
        44 => Command::RevealSeat { seat },
        _ => Command::CancelReveal,
    }
}

/// Plays a game, insisting on everything that only warns, and calls `check`
/// with each command and the game before and after it.
fn play(luck: u64, moves: Vec<Move>, mut check: impl FnMut(&Table, &Game, &Command)) {
    let mut table = Table::with_luck(luck);
    for number in 0..5 {
        table.tell(Command::AddSeat {
            name: format!("P{number}"),
            to: None,
        });
    }
    for one in moves {
        table.now += i64::from(one.1) * 500;
        let command = command(&table.session.game, one);
        let before = table.session.game.clone();
        match table.ask(TELLER, &command, &[]) {
            Ok(session) => table.session = session,
            Err(Refusal::Warned(warnings)) => {
                // One of these may be rejected for another reason in between:
                // never, since nothing else happened.
                table.session = table.ask(TELLER, &command, &warnings).unwrap();
            }
            Err(Refusal::Rejected(_)) => {}
        }
        check(&table, &before, &command);
    }
}

fn attached(game: &Game) -> Vec<String> {
    let seats = game.seats.iter().map(|seat| {
        let mut seat = seat.clone();
        if !seat.is_named() {
            // The number belongs to the place.
            seat.name.clear();
        }
        format!("{seat:?}")
    });
    let mut seats: Vec<String> = seats.collect();
    seats.sort();
    seats
}

proptest! {
    #![proptest_config(ProptestConfig { failure_persistence: None, cases: 200, ..ProptestConfig::default() })]

    #[test]
    fn every_game_stays_in_order(luck: u64, moves in moves()) {
        play(luck, moves, |table, before, command| {
            let game = &table.session.game;
            assert!(game.seats.len() <= 20);
            assert!(game.nominations.iter().filter(|vote| vote.state == VoteState::Open).count() <= 1);
            for seat in &game.seats {
                if let Some(change) = seat.unannounced {
                    // A mark always says that something will be different.
                    assert_eq!(seat.dead, change == lots_core::game::Change::Return);
                }
            }
            // Votes, timers and time never kill anyone.
            if matches!(command, Command::CloseVote { .. } | Command::Mark { .. } | Command::StartTimer { .. }) {
                assert!(game.seats.iter().zip(&before.seats).all(|(a, b)| a.dead == b.dead));
            }
            if matches!(command, Command::MoveSeat { .. } | Command::SwapSeats { .. } | Command::ShuffleSeats) {
                assert_eq!(attached(game), attached(before));
            }
            // What is closed stays as it was, except by going back or in a new game.
            if !matches!(command, Command::GoBack | Command::Deal | Command::StartAnotherGame) {
                for vote in before.nominations.iter().filter(|vote| vote.state != VoteState::Open) {
                    assert!(game.nominations.contains(vote));
                }
            }
            // The first character dealt stays on record until characters are dealt
            // again, by assigning them or sending them out.
            if !matches!(command, Command::Deal | Command::SendCharacters) {
                for seat in &before.seats {
                    let now = game.seat(seat.id);
                    assert!(seat.dealt.is_none() || now.is_none_or(|now| now.dealt == seat.dealt));
                }
            }
        });
    }

    #[test]
    fn a_travellers_seat_has_a_travellers_character(luck: u64, moves in moves()) {
        play(luck, moves, |table, _, _| {
            for seat in &table.session.game.seats {
                assert_eq!(seat.traveller, seat.character.as_deref() == Some("pedlar"));
            }
            let nominee = table.session.game.open_vote().map(|vote| (vote.kind, vote.nominee));
            let Some((kind, Some(nominee))) = nominee.map(|(kind, id)| (kind, table.session.game.seat(id))) else { return };
            assert_eq!(kind == VoteKind::Exile, nominee.traveller);
        });
    }

    #[test]
    fn only_exiles_are_for_travellers(luck: u64, moves in moves()) {
        play(luck, moves, |table, before, command| {
            let Command::Nominate { nominee, .. } = command else { return };
            let Some(vote) = table.session.game.open_vote().filter(|_| before.open_vote().is_none()) else { return };
            let traveller = table.session.game.seat(*nominee).unwrap().traveller;
            assert_eq!(vote.kind == VoteKind::Exile, traveller);
        });
    }

    #[test]
    fn saving_and_reopening_changes_nothing(luck: u64, moves in moves()) {
        play(luck, moves, |table, _, _| {
            let saved = serde_json::to_vec(&table.session.game).unwrap();
            assert_eq!(serde_json::from_slice::<Game>(&saved).unwrap(), table.session.game);
            let view = table.see(TELLER).unwrap();
            let sent = serde_json::to_vec(&view).unwrap();
            assert_eq!(serde_json::from_slice::<View>(&sent).unwrap(), view);
        });
    }

    #[test]
    fn commands_survive_the_wire_and_strangers_get_nowhere(luck: u64, moves in moves()) {
        let stranger = Uuid::from_u128(99);
        play(luck, moves, |table, before, command| {
            let sent = serde_json::to_string(command).unwrap();
            assert_eq!(&serde_json::from_str::<Command>(&sent).unwrap(), command);
            let mut again = Table::new();
            again.session.game = before.clone();
            assert_eq!(
                again.ask(stranger, command, &[]),
                Err(Refusal::Rejected(Rejection::NotAllowed))
            );
            assert!(table.see(stranger).is_none());
        });
    }

    #[test]
    fn the_winner_never_leaks(luck: u64, moves in moves()) {
        play(luck, moves, |table, _, _| {
            let Some(reveal) = &table.session.game.reveal else { return };
            // The same view, whoever won.
            let mut other = table.session.clone();
            let side = if reveal.winner == Side::Good { Side::Evil } else { Side::Good };
            other.game.reveal.as_mut().unwrap().winner = side;
            if !reveal.winner_shown {
                assert_eq!(other.view(&table.content, TELLER, &table.around), table.see(TELLER));
            }
        });
    }
}

#[test]
fn no_game_is_built_in() {
    // Whatever the packs call their character types, steps and characters, the rules never do.
    let packs = [
        include_str!("../../content/example/lighthouse.pack.json"),
        include_str!("../../specs/002-storyteller-board/contracts/rules-pack.example.json"),
    ];
    let mut ids = Vec::new();
    for pack in packs {
        let pack: serde_json::Value = serde_json::from_str(pack).unwrap();
        for list in ["characterTypes", "characters", "nightSteps"] {
            let entries = pack[list].as_array().unwrap();
            ids.extend(
                entries
                    .iter()
                    .map(|entry| entry["id"].as_str().unwrap().to_string()),
            );
        }
    }
    let mut folders = vec![std::path::PathBuf::from(env!("CARGO_MANIFEST_DIR")).join("src")];
    let mut read = 0;
    while let Some(folder) = folders.pop() {
        for entry in std::fs::read_dir(folder).unwrap() {
            let path = entry.unwrap().path();
            if path.is_dir() {
                folders.push(path);
                continue;
            }
            read += 1;
            let source = std::fs::read_to_string(&path).unwrap();
            for id in &ids {
                assert!(
                    !source.contains(&format!("\"{id}\"")),
                    "{id} in {}",
                    path.display()
                );
            }
        }
    }
    assert!(read > 10);
}
