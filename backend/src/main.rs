use openhoot::http::{AppState, router};
use std::{net::SocketAddr, sync::atomic::Ordering};

#[tokio::main]
async fn main() {
    tracing_subscriber::fmt()
        .with_env_filter(
            tracing_subscriber::EnvFilter::try_from_default_env()
                .unwrap_or_else(|_| "openhoot=info,tower_http=info".into()),
        )
        .init();
    let bind = std::env::var("BIND_ADDR").unwrap_or("0.0.0.0:8080".into());
    let frontend = std::env::var("FRONTEND_DIR").unwrap_or("frontend/dist".into());
    let origin = std::env::var("PUBLIC_ORIGIN").ok();
    if let Some(origin) = &origin {
        let parsed: axum::http::Uri = origin
            .parse()
            .expect("PUBLIC_ORIGIN must be an absolute HTTP(S) origin");
        assert!(
            matches!(parsed.scheme_str(), Some("http" | "https"))
                && parsed.authority().is_some()
                && parsed.path() == "/"
                && parsed.query().is_none()
                && !origin.ends_with('/'),
            "PUBLIC_ORIGIN must be an HTTP(S) origin without a trailing slash or path"
        );
    }
    let state = AppState::new(origin);
    let listener = tokio::net::TcpListener::bind(&bind)
        .await
        .expect("bind HTTP listener");
    tracing::info!(%bind, "OpenHoot is ready. Hoot hoot!");
    axum::serve(
        listener,
        router(state.clone(), &frontend).into_make_service_with_connect_info::<SocketAddr>(),
    )
    .with_graceful_shutdown(async move {
        #[cfg(unix)]
        {
            let mut terminate =
                tokio::signal::unix::signal(tokio::signal::unix::SignalKind::terminate())
                    .expect("install SIGTERM handler");
            tokio::select! { _ = tokio::signal::ctrl_c() => {}, _ = terminate.recv() => {} }
        }
        #[cfg(not(unix))]
        tokio::signal::ctrl_c()
            .await
            .expect("install Ctrl-C handler");
        state.ready.store(false, Ordering::Relaxed);
        state.registry.shutdown().await;
        tracing::info!("shutting down; in-memory games will not survive restart");
    })
    .await
    .expect("HTTP server");
}
