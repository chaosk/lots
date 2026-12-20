//! Work that runs beside the requests for as long as the server does.

use std::future::Future;
use std::time::Duration;

/// How long to wait before starting again after a panic.
const AGAIN_AFTER: Duration = Duration::from_secs(5);

/// Runs this for good, and starts it again if it panics. The panic itself is
/// logged by the hook that [`log_panics`] sets.
pub fn keep_running<F, Fut>(what: &'static str, make: F)
where
    F: Fn() -> Fut + Send + 'static,
    Fut: Future<Output = ()> + Send + 'static,
{
    tokio::spawn(async move {
        loop {
            match tokio::spawn(make()).await {
                Err(err) if err.is_panic() => {
                    tracing::error!("{what} stopped, and starts again");
                    tokio::time::sleep(AGAIN_AFTER).await;
                }
                _ => return,
            }
        }
    });
}

/// Sends panics to the log, from any task, as well as where they went before.
pub fn log_panics() {
    let before = std::panic::take_hook();
    std::panic::set_hook(Box::new(move |info| {
        tracing::error!("panic: {info}");
        before(info);
    }));
}
