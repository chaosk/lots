//! What can go wrong with a request, and how it is answered.

use axum::Json;
use axum::http::{HeaderValue, StatusCode, header};
use axum::response::{IntoResponse, Response};
use lots_types::{ErrorBody, ErrorCode};

pub type Result<T> = std::result::Result<T, Error>;

#[derive(Debug, thiserror::Error)]
pub enum Error {
    #[error("{0:?}")]
    Code(ErrorCode),
    #[error("{0}")]
    Invalid(&'static str),
    #[error("too many requests")]
    TooMany { retry_after_seconds: u64 },
    #[error("database: {0}")]
    Db(#[from] diesel::result::Error),
    #[error("database pool: {0}")]
    Pool(#[from] diesel_async::pooled_connection::deadpool::PoolError),
    #[error("{0}")]
    Internal(String),
}

impl From<ErrorCode> for Error {
    fn from(code: ErrorCode) -> Self {
        Self::Code(code)
    }
}

impl Error {
    pub fn code(&self) -> ErrorCode {
        match self {
            Self::Code(code) => *code,
            Self::Invalid(_) => ErrorCode::InvalidRequest,
            Self::TooMany { .. } => ErrorCode::TooManyRequests,
            Self::Db(_) | Self::Pool(_) | Self::Internal(_) => ErrorCode::ServerError,
        }
    }
}

fn status(code: ErrorCode) -> StatusCode {
    use ErrorCode::*;
    match code {
        SignedOut | FreshSignInNeeded => StatusCode::UNAUTHORIZED,
        Blocked | NotAdmin | NameNeeded | SignUpsPaused | WrongOrigin => StatusCode::FORBIDDEN,
        NotFound => StatusCode::NOT_FOUND,
        MethodInUse | LastMethod | LastAdmin => StatusCode::CONFLICT,
        LinkExpired => StatusCode::GONE,
        InvalidRequest => StatusCode::UNPROCESSABLE_ENTITY,
        TooManyRequests => StatusCode::TOO_MANY_REQUESTS,
        DiscordCancelled | DiscordExpired => StatusCode::BAD_REQUEST,
        EmailUnavailable | DiscordUnavailable => StatusCode::SERVICE_UNAVAILABLE,
        ServerError => StatusCode::INTERNAL_SERVER_ERROR,
    }
}

impl IntoResponse for Error {
    fn into_response(self) -> Response {
        let code = self.code();
        if code == ErrorCode::ServerError {
            tracing::error!("request failed: {self}");
        }
        let retry_after_seconds = match self {
            Self::TooMany {
                retry_after_seconds,
            } => Some(retry_after_seconds),
            _ => None,
        };
        let body = ErrorBody {
            code,
            message: match self {
                Self::Invalid(message) => message.to_string(),
                _ => code.message().to_string(),
            },
            retry_after_seconds,
        };
        let mut response = (status(code), Json(body)).into_response();
        if let Some(seconds) = retry_after_seconds {
            response
                .headers_mut()
                .insert(header::RETRY_AFTER, HeaderValue::from(seconds));
        }
        response
    }
}
