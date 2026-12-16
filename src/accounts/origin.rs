//! Refuses changes that another site's page asked for. Browsers name the site
//! in the `Origin` header of every such request.

use axum::extract::{Request, State};
use axum::http::{Method, header};
use axum::middleware::Next;
use axum::response::Response;
use lots_types::ErrorCode;

use crate::error::Result;
use crate::serve::Web;

pub async fn own_site_only(
    State(web): State<Web>,
    request: Request,
    next: Next,
) -> Result<Response> {
    let reads = matches!(
        *request.method(),
        Method::GET | Method::HEAD | Method::OPTIONS
    );
    let own = web.config.public_url.origin().ascii_serialization();
    let named = request.headers().get(header::ORIGIN);
    if reads || named.is_some_and(|origin| origin.as_bytes() == own.as_bytes()) {
        Ok(next.run(request).await)
    } else {
        Err(ErrorCode::WrongOrigin.into())
    }
}
