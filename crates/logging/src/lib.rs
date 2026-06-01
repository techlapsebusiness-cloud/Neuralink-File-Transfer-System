//! Production logging with rotating files and structured output.

use neuralink_config::paths::Paths;
use std::path::Path;
use tracing_subscriber::{fmt, layer::SubscriberExt, util::SubscriberInitExt, EnvFilter};

/// Initialize the global tracing subscriber.
pub fn init(debug: bool, log_dir: &Path) -> neuralink_shared::Result<()> {
    std::fs::create_dir_all(log_dir)
        .map_err(|e| neuralink_shared::NeuralinkError::Other(e.to_string()))?;

    let filter = if debug {
        EnvFilter::new("debug,hyper=warn,h2=warn,rustls=warn")
    } else {
        EnvFilter::new("info,hyper=warn,h2=warn,rustls=warn")
    };

    let file_appender = tracing_appender::rolling::daily(log_dir, "neuralink.log");
    let (non_blocking, guard) = tracing_appender::non_blocking(file_appender);

    // SAFETY: intentional Box::leak for process-lifetime flush guard
    Box::leak(Box::new(guard));

    let stdout_layer = fmt::layer().with_target(false).with_thread_ids(false).compact();

    let file_layer =
        fmt::layer().with_target(true).with_ansi(false).json().with_writer(non_blocking);

    tracing_subscriber::registry().with(filter).with(stdout_layer).with(file_layer).init();

    tracing::info!(version = neuralink_shared::APP_VERSION, "NEURALINK logging initialized");
    Ok(())
}

/// Initialize with default config paths.
pub fn init_default(debug: bool) -> neuralink_shared::Result<()> {
    let paths = Paths::resolve()?;
    init(debug, &paths.logs_dir)
}
