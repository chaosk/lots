//! LOTS: a storyteller-run virtual table for social deduction games. This is the server.

pub mod accounts;
pub mod clock;
pub mod config;
pub mod discord;
pub mod email;
pub mod error;
pub mod observe;
mod schema;
pub mod serve;
pub mod sessions;
pub mod store;
pub mod tasks;
pub mod voice;
