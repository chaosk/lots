//! Who writes where in text, and who may read it (features 003 and 006).

mod support;

use lots_core::talk::chat::{Channel, Kind, ONLY_BESIDE, Readable, Reader, Talk};
use support::{TELLER, Table};
use uuid::Uuid;

/// Five players round the circle, a spectator and the storyteller.
fn table() -> (Table, Vec<Uuid>, Uuid) {
    let mut table = Table::seated(5);
    let players = (1..=5)
        .map(|number| table.join_at(number, &format!("P{number}")))
        .collect();
    let watcher = table.join(9, "Wren");
    (table, players, watcher)
}

fn channel(kind: Kind, with: Option<Uuid>) -> Channel {
    Channel { kind, with }
}

#[test]
fn everyone_writes_only_where_they_may() {
    let (table, p, watcher) = table();
    let of = |from, to| Channel::of(&table.session, from, to);
    let to = |person| Talk::Player { person };
    assert_eq!(
        of(watcher, Talk::Everyone),
        Err("Only players and storytellers can write here.")
    );
    assert_eq!(of(p[0], Talk::Everyone), Ok(channel(Kind::Everyone, None)));
    assert_eq!(
        of(p[0], Talk::Spectators),
        Err("Only spectators and storytellers can write here.")
    );
    assert_eq!(
        of(watcher, Talk::Spectators),
        Ok(channel(Kind::Spectators, None))
    );
    assert_eq!(
        of(p[0], Talk::Storytellers),
        Ok(channel(Kind::Storytellers, Some(p[0])))
    );
    assert_eq!(
        of(TELLER, to(p[2])),
        Ok(channel(Kind::Storytellers, Some(p[2])))
    );
    assert_eq!(of(TELLER, to(watcher)), Err("They aren't playing now."));
    assert_eq!(of(p[0], to(p[1])), Ok(channel(Kind::Direct, Some(p[1]))));
    // The circle has no ends.
    assert_eq!(of(p[0], to(p[4])), Ok(channel(Kind::Direct, Some(p[4]))));
    assert_eq!(of(p[0], to(p[2])), Err(ONLY_BESIDE));
    assert_eq!(of(p[0], to(watcher)), Err("They aren't playing now."));
    let between = Talk::Between {
        one: p[0],
        other: p[1],
    };
    assert_eq!(
        of(p[0], between),
        Err("Only the two players can write there.")
    );
    assert_eq!(of(TELLER, Talk::Tellers), Ok(channel(Kind::Tellers, None)));
    assert_eq!(
        of(p[0], Talk::Tellers),
        Err("Only storytellers can write there.")
    );
    assert_eq!(
        of(TELLER, Talk::Storytellers),
        Err("Only players can write there.")
    );
    assert_eq!(of(watcher, to(p[0])), Err("Only players can write there."));
    let stranger = Uuid::from_u128(999);
    assert_eq!(
        of(stranger, Talk::Everyone),
        Err("You aren't in this session.")
    );
}

#[test]
fn spectators_read_only_what_is_for_everyone_and_for_them() {
    let (_, p, watcher) = table();
    let seen = |kind, with, from| channel(kind, with).seen_by(watcher, Reader::Spectator, from);
    assert_eq!(seen(Kind::Everyone, None, p[0]), Some(Talk::Everyone));
    assert_eq!(seen(Kind::Spectators, None, TELLER), Some(Talk::Spectators));
    assert_eq!(seen(Kind::Storytellers, Some(p[0]), p[0]), None);
    assert_eq!(seen(Kind::Direct, Some(p[1]), p[0]), None);
    assert_eq!(seen(Kind::Tellers, None, TELLER), None);
}

#[test]
fn players_read_only_what_is_theirs() {
    let (_, p, watcher) = table();
    let seen = |who, kind, with, from| channel(kind, with).seen_by(who, Reader::Player, from);
    assert_eq!(seen(p[2], Kind::Everyone, None, p[0]), Some(Talk::Everyone));
    assert_eq!(seen(p[2], Kind::Spectators, None, watcher), None);
    assert_eq!(seen(p[2], Kind::Tellers, None, TELLER), None);
    // With the storytellers, whoever of them wrote.
    let theirs = Some(Talk::Storytellers);
    assert_eq!(seen(p[0], Kind::Storytellers, Some(p[0]), p[0]), theirs);
    assert_eq!(seen(p[0], Kind::Storytellers, Some(p[0]), TELLER), theirs);
    assert_eq!(seen(p[1], Kind::Storytellers, Some(p[0]), p[0]), None);
    // Between two players: each sees the other, and nobody else sees it.
    let direct = |who| seen(who, Kind::Direct, Some(p[1]), p[0]);
    assert_eq!(direct(p[0]), Some(Talk::Player { person: p[1] }));
    assert_eq!(direct(p[1]), Some(Talk::Player { person: p[0] }));
    assert_eq!(direct(p[2]), None);
}

#[test]
fn storytellers_read_everything_and_both_directions_alike() {
    let (_, p, watcher) = table();
    let seen = |kind, with, from| channel(kind, with).seen_by(TELLER, Reader::Storyteller, from);
    assert_eq!(seen(Kind::Everyone, None, p[0]), Some(Talk::Everyone));
    assert_eq!(
        seen(Kind::Spectators, None, watcher),
        Some(Talk::Spectators)
    );
    assert_eq!(seen(Kind::Tellers, None, TELLER), Some(Talk::Tellers));
    let with_them = Some(Talk::Player { person: p[0] });
    assert_eq!(seen(Kind::Storytellers, Some(p[0]), p[0]), with_them);
    let (one, other) = (p[0].min(p[1]), p[0].max(p[1]));
    let between = Some(Talk::Between { one, other });
    assert_eq!(seen(Kind::Direct, Some(p[1]), p[0]), between);
    assert_eq!(seen(Kind::Direct, Some(p[0]), p[1]), between);
}

/// The search for someone's messages never leaves out one that they may read.
#[test]
fn what_someone_may_read_is_always_searched_for() {
    let people = [1, 2, 3].map(Uuid::from_u128);
    let withs = [None].into_iter().chain(people.map(Some));
    let withs: Vec<_> = withs.collect();
    for reader in [Reader::Storyteller, Reader::Player, Reader::Spectator] {
        let readable = Readable::by(reader);
        for kind in Kind::ALL {
            for &with in &withs {
                for from in people {
                    for who in people {
                        let channel = channel(kind, with);
                        if channel.seen_by(who, reader, from).is_some() {
                            assert!(
                                readable.admits(channel, who, from),
                                "{reader:?} {who} misses {channel:?} from {from}"
                            );
                        }
                    }
                }
            }
        }
    }
}

#[test]
fn every_kind_keeps_its_name() {
    for kind in Kind::ALL {
        assert_eq!(Kind::named(kind.name()), Some(kind));
    }
    assert_eq!(Kind::named("elsewhere"), None);
}
