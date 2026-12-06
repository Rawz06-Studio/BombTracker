//! Starts the room server (docs/06-architecture.md §6 and §9).

use std::process::ExitCode;
use std::sync::Arc;
use std::time::Duration;
use tracker_server::config::Config;
use tracker_server::hub::Hub;

/// How often idle rooms are looked for.
const CLEANUP_INTERVAL: Duration = Duration::from_secs(60);

#[tokio::main]
async fn main() -> ExitCode {
    let config: Config = match Config::from_env() {
        Ok(config) => config,
        Err(message) => {
            eprintln!("error: {message}");
            return ExitCode::FAILURE;
        }
    };
    let hub: Arc<Hub> = Arc::new(Hub::new(config.max_rooms));
    let cleaner: Arc<Hub> = Arc::clone(&hub);
    let timeout: Duration = config.room_idle_timeout;
    tokio::spawn(async move {
        let mut ticks = tokio::time::interval(CLEANUP_INTERVAL);
        loop {
            ticks.tick().await;
            cleaner.remove_idle(timeout);
        }
    });
    let listener = match tokio::net::TcpListener::bind(&config.bind).await {
        Ok(listener) => listener,
        Err(error) => {
            eprintln!("error: cannot listen on {}: {error}", config.bind);
            return ExitCode::FAILURE;
        }
    };
    println!("BombTracker server on {}", config.bind);
    let app = tracker_server::app(hub, config.web_dir.as_deref());
    tokio::select! {
        served = tracker_server::serve(listener, app) => match served {
            Ok(()) => ExitCode::SUCCESS,
            Err(error) => {
                eprintln!("error: {error}");
                ExitCode::FAILURE
            }
        },
        () = stop_requested() => {
            // Rooms live in memory only: there is nothing to save.
            println!("BombTracker server stopped");
            ExitCode::SUCCESS
        }
    }
}

/// Waits for Ctrl+C, or for the SIGTERM that `docker stop` sends: without it,
/// Docker waits ten seconds, then kills the server.
async fn stop_requested() {
    let interrupted = async {
        if let Err(error) = tokio::signal::ctrl_c().await {
            eprintln!("warning: cannot watch Ctrl+C: {error}");
            std::future::pending::<()>().await;
        }
    };
    tokio::select! {
        () = interrupted => {}
        () = terminated() => {}
    }
}

#[cfg(unix)]
async fn terminated() {
    match tokio::signal::unix::signal(tokio::signal::unix::SignalKind::terminate()) {
        Ok(mut signal) => {
            signal.recv().await;
        }
        Err(error) => {
            eprintln!("warning: cannot watch SIGTERM: {error}");
            std::future::pending::<()>().await;
        }
    }
}

/// Other systems have no SIGTERM: only Ctrl+C stops the server.
#[cfg(not(unix))]
async fn terminated() {
    std::future::pending::<()>().await;
}
