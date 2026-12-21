//! Shapes the server and the browser share. See
//! `specs/001-accounts/contracts/http.md` for accounts.

pub mod changes;
pub mod sessions;

use lots_core::content::Problem;
use serde::{Deserialize, Serialize};
use uuid::Uuid;

/// The signed-in person, as only they see themselves.
#[derive(Clone, Debug, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct Me {
    pub id: Uuid,
    /// `None` until they choose one.
    pub display_name: Option<String>,
    pub pronouns: Option<String>,
    pub admin: bool,
    /// They only gave a name, and are deleted when they sign out.
    #[serde(default)]
    pub guest: bool,
    pub methods: Vec<SignInMethod>,
    /// When their own picture last changed, if they have one.
    #[serde(default)]
    pub picture: Option<i64>,
}

#[derive(Clone, Debug, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct SignInMethod {
    pub id: Uuid,
    pub kind: MethodKind,
    /// The email address. Discord methods have none.
    pub address: Option<String>,
}

#[derive(Clone, Copy, Debug, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "snake_case")]
pub enum MethodKind {
    Discord,
    Email,
}

#[derive(Clone, Debug, Serialize, Deserialize)]
pub struct EmailLinkRequest {
    pub address: String,
    /// The page to go on to after signing in. Only one of ours counts.
    #[serde(default, rename = "return")]
    pub return_page: String,
}

#[derive(Clone, Debug, Serialize, Deserialize)]
pub struct ConfirmLinkRequest {
    pub code: String,
}

/// What an emailed link is for, before it is used.
#[derive(Clone, Debug, PartialEq, Eq, Serialize, Deserialize)]
pub struct LinkFor {
    pub address: String,
}

/// Who an emailed link signed in, or whose address it added.
#[derive(Clone, Debug, Serialize, Deserialize)]
pub struct LinkUsed {
    #[serde(flatten)]
    pub me: Me,
    /// The page they asked for the link on.
    #[serde(rename = "return")]
    pub return_page: String,
}

/// Also what someone gives to play as a guest.
#[derive(Clone, Debug, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct UpdateMe {
    pub display_name: String,
    /// Left as they are without this, and removed when it is blank.
    #[serde(default)]
    pub pronouns: Option<String>,
}

/// A device someone is signed in on, shown only to them.
#[derive(Clone, Debug, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct Device {
    pub id: Uuid,
    /// Its browser and system.
    pub name: String,
    /// RFC 3339, like every time here. Noted at most once an hour.
    pub last_used_at: String,
    /// The one that asked.
    pub current: bool,
}

/// An account as admins see it.
#[derive(Clone, Debug, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct Member {
    pub id: Uuid,
    pub display_name: Option<String>,
    pub blocked: bool,
    pub admin: bool,
    #[serde(default)]
    pub guest: bool,
    pub joined_at: String,
}

#[derive(Clone, Debug, PartialEq, Eq, Serialize, Deserialize)]
pub struct Members {
    /// One page, newest first.
    pub members: Vec<Member>,
    /// How many match in all.
    pub total: i64,
}

/// How many members one page holds.
pub const MEMBERS_PER_PAGE: i64 = 25;

/// Which members an admin wants to see.
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "lowercase")]
pub enum Show {
    #[default]
    All,
    Admins,
    Blocked,
}

/// What an admin sees about one member. Never an address or Discord name.
#[derive(Clone, Debug, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct MemberDetails {
    pub member: Member,
    /// The kinds only, in the order they were added.
    pub methods: Vec<MethodKind>,
    /// On how many devices they are signed in.
    pub devices: i64,
    /// When one of those was last used.
    pub last_seen_at: Option<String>,
}

#[derive(Clone, Copy, Debug, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct Overview {
    pub members: i64,
    /// In the last 7 days.
    pub joined_this_week: i64,
    pub admins: i64,
    pub blocked: i64,
    pub sign_ups_open: bool,
}

/// What the voice server has carried since it started, in bytes. For admins who
/// look into how much sound and pictures cost.
#[derive(Clone, Copy, Debug, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct VoiceTraffic {
    /// From browsers.
    pub received: u64,
    /// To browsers.
    pub sent: u64,
}

/// Changes to a member. What is left out stays as it is.
#[derive(Clone, Debug, Default, Serialize, Deserialize)]
pub struct UpdateMember {
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub blocked: Option<bool>,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub admin: Option<bool>,
}

#[derive(Clone, Copy, Debug, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct ServerSettings {
    pub sign_ups_open: bool,
}

#[derive(Clone, Copy, Debug, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "snake_case")]
pub enum ErrorCode {
    SignedOut,
    FreshSignInNeeded,
    Blocked,
    NotAdmin,
    NameNeeded,
    SignUpsPaused,
    WrongOrigin,
    NotFound,
    MethodInUse,
    LastMethod,
    LastAdmin,
    LinkExpired,
    InvalidRequest,
    TooManyRequests,
    EmailUnavailable,
    DiscordUnavailable,
    DiscordCancelled,
    DiscordExpired,
    FileRefused,
    LibraryFull,
    TooManySessions,
    CodeTaken,
    ConfirmFirst,
    RemovedFromSession,
    SessionFull,
    ServerError,
}

impl ErrorCode {
    /// What to tell people.
    pub fn message(self) -> &'static str {
        use ErrorCode::*;
        match self {
            SignedOut => "Sign in to continue.",
            FreshSignInNeeded => "Sign in again to confirm this.",
            Blocked => "This account is blocked.",
            NotAdmin => "Only admins can do that.",
            NameNeeded => "Choose a display name first.",
            SignUpsPaused => "New sign-ups are paused at the moment.",
            WrongOrigin => "That request came from another site.",
            NotFound => "That isn't here.",
            MethodInUse => "That already belongs to another account.",
            LastMethod => "Add another way to sign in before removing this one.",
            LastAdmin => "Make someone else an admin first.",
            LinkExpired => "That link no longer works. Ask for a new one.",
            InvalidRequest => "That request isn't valid.",
            TooManyRequests => "Too many requests. Wait a while, then try again.",
            EmailUnavailable => "The email could not be sent. Try again later.",
            DiscordUnavailable => "Discord can't be reached. Try again later.",
            DiscordCancelled => "You cancelled on Discord. You can try again.",
            DiscordExpired => "That took too long, or was already used. Try Discord again.",
            FileRefused => "This file can't be used. Nothing was saved.",
            LibraryFull => "Your library is full. Delete something first.",
            TooManySessions => "You already have 3 sessions. Delete one first.",
            CodeTaken => "Another session has that code. Choose a different one.",
            ConfirmFirst => "This clears the game. Confirm it first.",
            RemovedFromSession => "A storyteller removed you from this session.",
            SessionFull => "This session is full.",
            ServerError => "Something went wrong.",
        }
    }
}

#[derive(Clone, Debug, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct ErrorBody {
    pub code: ErrorCode,
    /// For people to read.
    pub message: String,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub retry_after_seconds: Option<u64>,
    /// Everything wrong with a file that was refused.
    #[serde(default, skip_serializing_if = "Vec::is_empty")]
    pub errors: Vec<Problem>,
}

pub const DISPLAY_NAME_MAX: usize = 40;
pub const PRONOUNS_MAX: usize = 30;

/// The name as it will be stored, or why it can't be used.
pub fn clean_display_name(raw: &str) -> Result<String, &'static str> {
    let name = raw.trim();
    if name.is_empty() {
        return Err("Enter a name.");
    }
    if name.chars().count() > DISPLAY_NAME_MAX {
        return Err("Use 40 characters or fewer.");
    }
    if name.chars().any(char::is_control) {
        return Err("That name has characters that can't be shown.");
    }
    Ok(name.to_string())
}

/// Pronouns as they are kept, or what is wrong with them. Nobody has to give any.
pub fn clean_pronouns(raw: &str) -> Result<Option<String>, &'static str> {
    let pronouns = raw.trim();
    if pronouns.chars().count() > PRONOUNS_MAX {
        return Err("Use 30 characters or fewer for pronouns.");
    }
    if pronouns.chars().any(char::is_control) {
        return Err("Those pronouns have characters that can't be shown.");
    }
    Ok((!pronouns.is_empty()).then(|| pronouns.to_string()))
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn names_are_trimmed_and_counted_in_characters() {
        assert_eq!(clean_display_name("  Żaneta ").as_deref(), Ok("Żaneta"));
        assert!(clean_display_name(&"ż".repeat(40)).is_ok());
        assert!(clean_display_name(&"ż".repeat(41)).is_err());
        assert!(clean_display_name("   ").is_err());
        assert!(clean_display_name("a\u{7}b").is_err());
    }

    #[test]
    fn pronouns_are_optional() {
        assert_eq!(clean_pronouns(" they/them "), Ok(Some("they/them".into())));
        assert_eq!(clean_pronouns("  "), Ok(None));
        assert!(clean_pronouns(&"x".repeat(31)).is_err());
        assert!(clean_pronouns("a\u{7}b").is_err());
    }

    #[test]
    fn error_codes_are_written_as_in_the_contract() {
        let code = serde_json::to_string(&ErrorCode::TooManyRequests).unwrap();
        assert_eq!(code, "\"too_many_requests\"");
    }
}
