//! Binary entry point. Keep this file thin: load config, init telemetry, serve.
//! `diceri-api backup <file>` writes a database snapshot instead of serving;
//! `diceri-api plan <username> <plan>` assigns an account's plan.

use anyhow::Context as _;
use diceri_api::{AppState, Config, build_router, commands, run_meter, shutdown_signal, telemetry};
use tokio::net::TcpListener;

#[tokio::main]
async fn main() -> anyhow::Result<()> {
    // A missing .env is fine: production injects real environment variables.
    let _ = dotenvy::dotenv();
    diceri_infra::install_tls_provider();
    let config = Config::from_env().context("invalid configuration")?;
    telemetry::init(&config.log_format);

    let args: Vec<String> = std::env::args().skip(1).collect();
    if let [command, target] = args.as_slice()
        && command == "backup"
    {
        return commands::backup::run(&config, std::path::Path::new(target)).await;
    }
    if let [command, username, plan] = args.as_slice()
        && command == "plan"
    {
        return commands::plan::run(&config, username, plan).await;
    }

    let listener = TcpListener::bind(config.bind_address)
        .await
        .with_context(|| format!("failed to bind {}", config.bind_address))?;
    tracing::info!(address = %config.bind_address, "diceri-api listening");
    if config.livekit.is_none() {
        tracing::warn!("LiveKit not configured: joining rooms will return 503");
    }

    let state = AppState::from_config(&config).await?;
    // Guests do not outlive the API (ADR 0019): clones of an earlier run's guests go, before
    // any new guest can record one.
    delete_earlier_guest_clones(&state.guests).await;
    // The call meter runs beside the server and stops with it (tracked, not detached).
    let (stop_meter, meter_stops) = tokio::sync::watch::channel(false);
    let meter = tokio::spawn(run_meter(
        state.metering.clone(),
        state.guests.clone(),
        meter_stops,
    ));
    let router = build_router(state, &config);
    // Peer addresses feed the per-client write limit.
    let service = router.into_make_service_with_connect_info::<std::net::SocketAddr>();
    axum::serve(listener, service)
        .with_graceful_shutdown(shutdown_signal())
        .await
        .context("server error")?;
    let _ = stop_meter.send(true);
    let _ = meter.await;

    tracing::info!("diceri-api stopped");
    Ok(())
}

/// How long startup waits for the provider to delete an earlier run's guest clones.
const STARTUP_SWEEP: std::time::Duration = std::time::Duration::from_secs(30);

async fn delete_earlier_guest_clones(guests: &diceri_application::use_cases::GuestService) {
    // No visit exists yet: every guest clone at the provider is an earlier run's. Whatever
    // this misses, the sweep finds again every few minutes.
    match tokio::time::timeout(STARTUP_SWEEP, guests.reconcile_clones()).await {
        Ok(Ok(deleted)) => log_guest_clones_deleted(deleted),
        Ok(Err(error)) => warn_guest_clones_left(&error.to_string()),
        Err(_) => warn_guest_clones_left("the provider took too long"),
    }
}

fn log_guest_clones_deleted(deleted: usize) {
    tracing::info!(deleted, "guest voice clones of an earlier run deleted");
}

fn warn_guest_clones_left(reason: &str) {
    tracing::warn!(reason, "guest voice clones of an earlier run not deleted");
}
