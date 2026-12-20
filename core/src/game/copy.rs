//! A copy of the board in a night message. Storytellers change it with the
//! board's own commands, and by the board's rules, but only the copy changes and
//! it shows what it says at once: there is nothing to announce in a picture.

use uuid::Uuid;

use super::setup::seat_kind;
use super::{Change, MOST_REMINDERS, Reminder, Seat, make_room};
use crate::command::{Command, Rejection};
use crate::content::{Content, DeadVotes};

/// Changes the seats of a copy as the command would change the board's.
///
/// # Errors
///
/// Why the board would refuse it, or [`Rejection::NotAllowed`] for what a copy
/// doesn't show.
pub fn change_copy(
    seats: &mut [Seat],
    content: &Content,
    command: &Command,
    new_id: &mut dyn FnMut() -> Uuid,
) -> Result<(), Rejection> {
    match command {
        Command::SetCharacter { seat, character } => {
            let character = character.as_deref();
            let traveller = seat_kind(content, character)?;
            seat_of(seats, *seat)?.take(content, character, traveller);
        }
        Command::SetAlignment { seat, alignment } => seat_of(seats, *seat)?.alignment = *alignment,
        Command::MarkDeath { seat } => die_or_return(seat_of(seats, *seat)?, Change::Death)?,
        Command::MarkReturn { seat } => die_or_return(seat_of(seats, *seat)?, Change::Return)?,
        Command::SetFinalVote { seat, spent } => {
            if content.votes.dead != DeadVotes::Once {
                return Err(Rejection::NotAllowed);
            }
            seat_of(seats, *seat)?.final_vote_spent = *spent;
        }
        Command::AddReminder {
            seat,
            says,
            duplicates,
            ..
        } => {
            let says = says.checked(content)?;
            if seat_of(seats, *seat)?.reminders.len() >= MOST_REMINDERS {
                return Err(Rejection::TooManyReminders);
            }
            let places = seats.iter_mut().map(|seat| &mut seat.reminders);
            let placed = make_room(content, places.collect(), &says, *duplicates);
            seat_of(seats, *seat)?.reminders.push(Reminder {
                id: new_id(),
                says,
                turned: false,
                cause: false,
                placed,
            });
        }
        Command::RewriteReminder { reminder, text } => {
            reminder_of(seats, *reminder)?.says.rewrite(text)?;
        }
        Command::RemoveReminder { reminder } => {
            reminder_of(seats, *reminder)?;
            for seat in seats {
                seat.reminders.retain(|one| one.id != *reminder);
            }
        }
        _ => return Err(Rejection::NotAllowed),
    }
    Ok(())
}

fn seat_of(seats: &mut [Seat], id: Uuid) -> Result<&mut Seat, Rejection> {
    let found = seats.iter_mut().find(|seat| seat.id == id);
    found.ok_or(Rejection::NoSuchSeat)
}

fn reminder_of(seats: &mut [Seat], id: Uuid) -> Result<&mut Reminder, Rejection> {
    let mut all = seats.iter_mut().flat_map(|seat| &mut seat.reminders);
    all.find(|reminder| reminder.id == id)
        .ok_or(Rejection::NoSuchReminder)
}

fn die_or_return(seat: &mut Seat, change: Change) -> Result<(), Rejection> {
    if seat.dead == (change == Change::Death) {
        return Err(if seat.dead {
            Rejection::AlreadyDead
        } else {
            Rejection::AlreadyLiving
        });
    }
    seat.change_now(change);
    Ok(())
}
