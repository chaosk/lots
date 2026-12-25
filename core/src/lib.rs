//! The rules of LOTS: reading rules packs and scripts, and running a game.
//!
//! Nothing here touches a network, a database, a clock or random numbers.
//! Whoever calls supplies the time and the chance. No game is built in: character types,
//! numbers and characters all come from files.

pub mod command;
pub mod content;
pub mod game;
pub mod messages;
pub mod part;
pub mod session;
pub mod talk;
pub mod view;
