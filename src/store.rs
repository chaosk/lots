//! The database: the connection pool and migrations.

use std::time::Duration;

use diesel_async::pooled_connection::{
    AsyncDieselConnectionManager, ManagerConfig, RecyclingMethod,
};
use diesel_async::{AsyncConnection, SimpleAsyncConnection};
use diesel_migrations::{EmbeddedMigrations, MigrationHarness, embed_migrations};

use crate::error::{Error, Result};

pub use diesel_async::AsyncPgConnection as Connection;
pub type Db = diesel_async::pooled_connection::deadpool::Pool<Connection>;

const MIGRATIONS: EmbeddedMigrations = embed_migrations!("migrations");
/// Held while migrating, so servers starting together take turns: "lots" and 1.
const MIGRATION_LOCK: i64 = 0x6c6f_7473_0000_0001;
/// Enough for tests, each of which has its own.
pub const TEST_CONNECTIONS: usize = 10;

/// Migrates the database and opens a pool of up to `size` connections. `schema`
/// keeps each test apart.
pub async fn pool(url: &str, schema: Option<&str>, size: usize) -> Result<Db> {
    let schema = schema.map(str::to_string);
    migrate(connect(url, schema.as_deref()).await.map_err(unopened)?).await?;

    let mut config = ManagerConfig::<Connection>::default();
    // Without a test query each time: a connection that broke fails on its first
    // use, and the pool drops it then.
    config.recycling_method = RecyclingMethod::Fast;
    config.custom_setup = Box::new(move |url| {
        let (url, schema) = (url.to_string(), schema.clone());
        Box::pin(async move { connect(&url, schema.as_deref()).await })
    });
    let wait = Some(Duration::from_secs(5));
    Db::builder(AsyncDieselConnectionManager::new_with_config(url, config))
        .max_size(size)
        .wait_timeout(wait)
        .create_timeout(wait)
        .recycle_timeout(wait)
        .runtime(deadpool::Runtime::Tokio1)
        .build()
        .map_err(unopened)
}

pub async fn connect(
    url: &str,
    schema: Option<&str>,
) -> std::result::Result<Connection, diesel::ConnectionError> {
    let mut conn = Connection::establish(url).await?;
    crate::observe::trace_queries(&mut conn);
    if let Some(schema) = schema {
        assert!(
            schema
                .chars()
                .all(|c| c.is_ascii_alphanumeric() || c == '_'),
            "unusable schema name"
        );
        conn.batch_execute(&format!("SET search_path TO {schema}"))
            .await
            .map_err(diesel::ConnectionError::CouldntSetupConfiguration)?;
    }
    Ok(conn)
}

fn unopened(err: impl std::fmt::Display) -> Error {
    Error::Internal(format!("could not open the database: {err}"))
}

/// Migrations run through diesel's blocking interface, on a thread of their own.
async fn migrate(conn: Connection) -> Result<()> {
    type Harness = diesel_async::async_connection_wrapper::AsyncConnectionWrapper<Connection>;
    let failed = |err: String| Error::Internal(format!("could not update the database: {err}"));
    tokio::task::spawn_blocking(move || {
        use diesel::connection::SimpleConnection;
        let mut conn = Harness::from(conn);
        // Closing the connection lets the lock go.
        SimpleConnection::batch_execute(
            &mut conn,
            &format!("SELECT pg_advisory_lock({MIGRATION_LOCK})"),
        )
        .map_err(|err| err.to_string())?;
        conn.run_pending_migrations(MIGRATIONS)
            .map(drop)
            .map_err(|err| err.to_string())
    })
    .await
    .map_err(|err| failed(err.to_string()))?
    .map_err(failed)
}
