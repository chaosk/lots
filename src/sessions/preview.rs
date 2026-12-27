//! What a link to a session shows where it is posted, such as in Discord. Chat
//! apps read the page once, signed out, when the link is posted. They get only
//! what anyone in the channel could tell from the board's corner: the script,
//! the phase, and how many are alive and seated. No names and no characters.

use diesel::prelude::*;
use diesel_async::RunQueryDsl;
use lots_core::game::Phase;
use lots_core::part::Part;
use lots_core::session::Session;
use lots_types::sessions::{LinkPreview, clean_session_code};
use uuid::Uuid;

use super::store;
use crate::accounts::limits::{self, Caller};
use crate::error::Result;
use crate::schema::sessions;
use crate::serve::Web;

/// How many previews someone signed out can see in an hour. A preview tells
/// whether a code opens a session, so this, like entering, keeps people from
/// looking for sessions. Chat apps fetch a link once, when it is posted.
const MOST_PREVIEWS: i32 = 60;

/// The preview for a session's code, if it opens one. `None` for a code that
/// doesn't, and once this caller has seen too many.
pub async fn preview(web: &Web, caller: &Caller, code: &str) -> Result<Option<LinkPreview>> {
    let Ok(code) = clean_session_code(code) else {
        return Ok(None);
    };
    let mut conn = web.db.get().await?;
    let key = format!("previews for {}", caller.key());
    if limits::hourly(&mut conn, &key, MOST_PREVIEWS, web.clock.now())
        .await
        .is_err()
    {
        return Ok(None);
    }
    type Row = (Uuid, Option<String>, i32, String, String);
    let row: Option<Row> = sessions::table
        .filter(sessions::code.eq(code))
        .select((
            sessions::id,
            sessions::script_name,
            sessions::format_version,
            sessions::state,
            sessions::votes,
        ))
        .first(&mut conn)
        .await
        .optional()?;
    let Some((id, script, format, state, votes)) = row else {
        return Ok(None);
    };
    // Without the night messages, which a preview never shows.
    let session = store::read(id, format, &state, "[]", &votes)?;
    Ok(Some(described(
        &web.config.name,
        script.as_deref(),
        &session,
    )))
}

/// The title and the line under it.
fn described(site: &str, script: Option<&str>, session: &Session) -> LinkPreview {
    let game = &session.game;
    let title = match script {
        Some(script) => format!("{script} · {site}"),
        None => format!("A game on {site}"),
    };
    let mut parts = vec![standing(game.phase)];
    let seats = game.seats.len();
    let seated = session
        .people
        .values()
        .filter(|person| matches!(person.part, Part::Player { .. }))
        .count();
    if game.phase.under_way() {
        let alive = game.seats.iter().filter(|seat| !seat.dead).count();
        parts.push(format!("{alive} of {seats} alive"));
    } else {
        parts.push(count(seats, "player", "players"));
    }
    if game.phase != Phase::Ended && seated < seats {
        parts.push(count(seats - seated, "seat free", "seats free"));
    }
    LinkPreview {
        title,
        description: parts.join(" · "),
    }
}

fn standing(phase: Phase) -> String {
    match phase {
        Phase::Setup => "Being set up".into(),
        Phase::Night { number } => format!("Night {number}"),
        Phase::Day { number } => format!("Day {number}"),
        Phase::Ended => "Ended".into(),
    }
}

fn count(how_many: usize, one: &str, more: &str) -> String {
    match how_many {
        1 => format!("1 {one}"),
        _ => format!("{how_many} {more}"),
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use lots_core::game::Seat;
    use lots_core::session::Person;

    fn session(phase: Phase, seats: usize, seated: usize, dead: usize) -> Session {
        let owner = Uuid::new_v4();
        let mut session = Session::new(owner, 0);
        session.game.phase = phase;
        for at in 0..seats {
            let seat = Seat {
                id: Uuid::new_v4(),
                name: format!("Seat {at}"),
                traveller: false,
                dealt: None,
                character: None,
                alignment: None,
                dead: at < dead,
                unannounced: None,
                final_vote_spent: false,
                spent_in_secret: false,
                reminders: Vec::new(),
            };
            if at < seated {
                let part = Part::Player { seat: seat.id };
                session
                    .people
                    .insert(Uuid::new_v4(), Person { part, since: 0 });
            }
            session.game.seats.push(seat);
        }
        session
    }

    #[test]
    fn a_game_under_way_counts_the_living_and_the_free_seats() {
        let preview = described(
            "LOTS",
            Some("Night at Gull Rock"),
            &session(Phase::Day { number: 2 }, 8, 7, 2),
        );
        assert_eq!(preview.title, "Night at Gull Rock · LOTS");
        assert_eq!(preview.description, "Day 2 · 6 of 8 alive · 1 seat free");
    }

    #[test]
    fn a_full_circle_says_nothing_of_seats() {
        let preview = described("LOTS", None, &session(Phase::Night { number: 1 }, 5, 5, 0));
        assert_eq!(preview.title, "A game on LOTS");
        assert_eq!(preview.description, "Night 1 · 5 of 5 alive");
    }

    #[test]
    fn before_and_after_a_game() {
        let setup = described("LOTS", None, &session(Phase::Setup, 1, 0, 0));
        assert_eq!(setup.description, "Being set up · 1 player · 1 seat free");
        let ended = described("LOTS", None, &session(Phase::Ended, 6, 3, 4));
        assert_eq!(ended.description, "Ended · 6 players");
    }

    #[test]
    fn names_never_show() {
        let preview = described("LOTS", None, &session(Phase::Day { number: 1 }, 3, 3, 0));
        assert!(!preview.description.contains("Seat"));
    }
}
