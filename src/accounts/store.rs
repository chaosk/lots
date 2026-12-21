//! Accounts and their sign-in methods in the database.

use diesel::prelude::*;
use diesel_async::RunQueryDsl;
use jiff::Timestamp;
use lots_types::{ErrorCode, Me, MethodKind, SignInMethod};
use uuid::Uuid;

use super::admin;
use crate::error::{Error, Result};
use crate::schema::{accounts, pictures, server_settings, sign_in_methods};
use crate::store::Connection;

#[derive(Clone, Debug, Queryable, Selectable)]
#[diesel(table_name = accounts, check_for_backend(diesel::pg::Pg))]
pub struct Account {
    pub id: Uuid,
    pub display_name: Option<String>,
    pub pronouns: Option<String>,
    pub admin: bool,
    pub guest: bool,
}

pub fn kind_text(kind: MethodKind) -> &'static str {
    match kind {
        MethodKind::Discord => "discord",
        MethodKind::Email => "email",
    }
}

/// The email addresses an account signs in with.
pub async fn addresses(conn: &mut Connection, account: Uuid) -> Result<Vec<String>> {
    let found = sign_in_methods::table
        .filter(sign_in_methods::account_id.eq(account))
        .filter(sign_in_methods::kind.eq(kind_text(MethodKind::Email)))
        .select(sign_in_methods::identifier)
        .order(sign_in_methods::identifier)
        .load(conn)
        .await?;
    Ok(found)
}

/// The opposite of `kind_text`.
pub fn kind(text: &str) -> Option<MethodKind> {
    [MethodKind::Discord, MethodKind::Email]
        .into_iter()
        .find(|kind| kind_text(*kind) == text)
}

/// The account, with how its owner signs in, for its owner only.
pub async fn me(conn: &mut Connection, account: Account) -> Result<Me> {
    let rows: Vec<(Uuid, String, String)> = sign_in_methods::table
        .filter(sign_in_methods::account_id.eq(account.id))
        .order(sign_in_methods::added_at)
        .select((
            sign_in_methods::id,
            sign_in_methods::kind,
            sign_in_methods::identifier,
        ))
        .load(conn)
        .await?;
    let methods = rows
        .into_iter()
        .map(|(id, kind, identifier)| match kind.as_str() {
            "email" => Ok(SignInMethod {
                id,
                kind: MethodKind::Email,
                address: Some(identifier),
            }),
            "discord" => Ok(SignInMethod {
                id,
                kind: MethodKind::Discord,
                address: None,
            }),
            _ => Err(Error::Internal(format!("unknown sign-in method {kind}"))),
        })
        .collect::<Result<_>>()?;
    let picture: Option<jiff::Timestamp> = pictures::table
        .find(account.id)
        .select(pictures::changed_at)
        .first(conn)
        .await
        .optional()?;
    Ok(Me {
        id: account.id,
        display_name: account.display_name,
        pronouns: account.pronouns,
        admin: account.admin,
        guest: account.guest,
        methods,
        picture: picture.map(|at| at.as_millisecond()),
    })
}

/// Takes turns with anyone else holding `name`, until the transaction ends.
pub async fn hold(conn: &mut Connection, name: &str) -> Result<()> {
    diesel::sql_query("SELECT pg_advisory_xact_lock(hashtextextended($1, 0))")
        .bind::<diesel::sql_types::Text, _>(name)
        .execute(conn)
        .await?;
    Ok(())
}

/// Whose method this is, and that account's status. Nobody else can claim the
/// method until the transaction ends.
async fn owner(
    conn: &mut Connection,
    kind: MethodKind,
    identifier: &str,
) -> Result<Option<(Uuid, String)>> {
    hold(conn, &format!("{}:{identifier}", kind_text(kind))).await?;
    Ok(sign_in_methods::table
        .inner_join(accounts::table)
        .filter(sign_in_methods::kind.eq(kind_text(kind)))
        .filter(sign_in_methods::identifier.eq(identifier))
        .select((accounts::id, accounts::status))
        .first(conn)
        .await
        .optional()?)
}

/// Refuses a new account while an admin has paused sign-ups. Call it in the
/// transaction that makes one: others can sign up meanwhile, but a pause waits.
pub async fn sign_ups_open(conn: &mut Connection) -> Result<()> {
    let open: bool = server_settings::table
        .select(server_settings::sign_ups_open)
        .for_share()
        .first(conn)
        .await?;
    if open {
        Ok(())
    } else {
        Err(ErrorCode::SignUpsPaused.into())
    }
}

/// The account this method opens, made now if there is none. Call it in a
/// transaction, once the person has proved the method is theirs.
pub async fn find_or_create(
    conn: &mut Connection,
    kind: MethodKind,
    identifier: &str,
    now: Timestamp,
) -> Result<Uuid> {
    let found = owner(conn, kind, identifier).await?;
    if found
        .as_ref()
        .is_some_and(|(_, status)| status == "blocked")
    {
        return Err(ErrorCode::Blocked.into());
    }
    let first_admin = admin::is_missing(conn).await?;
    if let Some((id, _)) = found {
        if first_admin {
            diesel::update(accounts::table.find(id))
                .set(accounts::admin.eq(true))
                .execute(conn)
                .await?;
        }
        return Ok(id);
    }
    sign_ups_open(conn).await?;
    let account = Uuid::now_v7();
    diesel::insert_into(accounts::table)
        .values((
            accounts::id.eq(account),
            accounts::admin.eq(first_admin),
            accounts::created_at.eq(now),
        ))
        .execute(conn)
        .await?;
    add_method(conn, account, kind, identifier, now).await?;
    Ok(account)
}

/// Gives an account another way to sign in. Call it as for `find_or_create`.
pub async fn attach(
    conn: &mut Connection,
    account: Uuid,
    kind: MethodKind,
    identifier: &str,
    now: Timestamp,
) -> Result<()> {
    match owner(conn, kind, identifier).await? {
        Some((id, _)) if id == account => Ok(()),
        Some(_) => Err(ErrorCode::MethodInUse.into()),
        None => add_method(conn, account, kind, identifier, now).await,
    }
}

async fn add_method(
    conn: &mut Connection,
    account: Uuid,
    kind: MethodKind,
    identifier: &str,
    now: Timestamp,
) -> Result<()> {
    diesel::insert_into(sign_in_methods::table)
        .values((
            sign_in_methods::id.eq(Uuid::now_v7()),
            sign_in_methods::account_id.eq(account),
            sign_in_methods::kind.eq(kind_text(kind)),
            sign_in_methods::identifier.eq(identifier),
            sign_in_methods::added_at.eq(now),
        ))
        .execute(conn)
        .await?;
    Ok(())
}
