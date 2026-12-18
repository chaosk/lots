//! A person's own picture, shown in their square while their camera is off.
//!
//! Browsers make it small and square before sending it. Only a few image kinds
//! are kept, recognised by how they begin, and they are served so that a browser
//! can only ever show them as images.

use axum::body::Bytes;
use axum::extract::{Path, State};
use axum::http::{StatusCode, header};
use axum::response::{IntoResponse, Response};
use chrono::{DateTime, Utc};
use diesel::prelude::*;
use diesel_async::RunQueryDsl;
use lots_types::ErrorCode;
use uuid::Uuid;

use super::devices::SignedIn;
use crate::error::Result;
use crate::schema::pictures;
use crate::serve::Web;

/// As the database allows.
pub const LARGEST: usize = 256 * 1024;

/// The kind of image, from its first bytes.
pub fn kind(bytes: &[u8]) -> Option<&'static str> {
    if bytes.starts_with(b"\x89PNG\r\n\x1a\n") {
        Some("image/png")
    } else if bytes.starts_with(&[0xFF, 0xD8, 0xFF]) {
        Some("image/jpeg")
    } else if bytes.len() > 12 && bytes.starts_with(b"RIFF") && &bytes[8..12] == b"WEBP" {
        Some("image/webp")
    } else {
        None
    }
}

pub async fn show(
    State(web): State<Web>,
    _person: SignedIn,
    Path(id): Path<Uuid>,
) -> Result<Response> {
    let found: Option<(String, Vec<u8>, DateTime<Utc>)> = pictures::table
        .find(id)
        .select((pictures::kind, pictures::bytes, pictures::changed_at))
        .first(&mut web.db.get().await?)
        .await
        .optional()?;
    let (kind, bytes, _) = found.ok_or(ErrorCode::NotFound)?;
    let headers = [
        (header::CONTENT_TYPE, kind),
        (header::X_CONTENT_TYPE_OPTIONS, "nosniff".into()),
        (
            header::CONTENT_SECURITY_POLICY,
            "default-src 'none'; sandbox".into(),
        ),
        (header::CONTENT_DISPOSITION, "inline".into()),
        // Each change has its own address, so what was fetched never goes stale.
        (
            header::CACHE_CONTROL,
            "private, max-age=31536000, immutable".into(),
        ),
    ];
    Ok((StatusCode::OK, headers, bytes).into_response())
}

pub async fn change(State(web): State<Web>, person: SignedIn, body: Bytes) -> Result<StatusCode> {
    if body.is_empty() || body.len() > LARGEST {
        return Err(ErrorCode::FileRefused.into());
    }
    let kind = kind(&body).ok_or(ErrorCode::FileRefused)?;
    let now = web.clock.now();
    let values = (
        pictures::kind.eq(kind),
        pictures::bytes.eq(&body[..]),
        pictures::changed_at.eq(now),
    );
    diesel::insert_into(pictures::table)
        .values((pictures::account_id.eq(person.account.id), values))
        .on_conflict(pictures::account_id)
        .do_update()
        .set(values)
        .execute(&mut web.db.get().await?)
        .await?;
    web.sessions.renamed(person.account.id);
    Ok(StatusCode::NO_CONTENT)
}

pub async fn remove(State(web): State<Web>, person: SignedIn) -> Result<StatusCode> {
    diesel::delete(pictures::table.find(person.account.id))
        .execute(&mut web.db.get().await?)
        .await?;
    web.sessions.renamed(person.account.id);
    Ok(StatusCode::NO_CONTENT)
}

#[cfg(test)]
mod tests {
    use super::kind;

    #[test]
    fn only_images_it_knows_are_taken() {
        assert_eq!(kind(b"\x89PNG\r\n\x1a\nrest"), Some("image/png"));
        assert_eq!(kind(&[0xFF, 0xD8, 0xFF, 0xE0]), Some("image/jpeg"));
        assert_eq!(kind(b"RIFF\0\0\0\0WEBPVP8 "), Some("image/webp"));
        assert_eq!(kind(b"<svg onload=alert(1)>"), None);
        assert_eq!(kind(b"GIF89a"), None);
        assert_eq!(kind(b""), None);
    }
}
