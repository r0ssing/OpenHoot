use crate::{
    game::{
        registry::Registry,
        session::{Command, Identity},
    },
    protocol::{ClientMessage, PROTOCOL_VERSION, ServerMessage},
    quiz::Quiz,
};
use axum::{
    Json, Router,
    extract::{
        ConnectInfo, DefaultBodyLimit, State, WebSocketUpgrade,
        rejection::JsonRejection,
        ws::{Message, WebSocket},
    },
    http::{HeaderMap, HeaderValue, StatusCode},
    response::{IntoResponse, Response},
    routing::{get, post},
};
use std::{
    collections::HashMap,
    net::{IpAddr, SocketAddr},
    sync::{
        Arc,
        atomic::{AtomicBool, Ordering},
    },
    time::Duration,
};
use tokio::{
    sync::{Mutex, Semaphore, mpsc, oneshot, watch},
    time::Instant,
};
use tower_http::{
    services::{ServeDir, ServeFile},
    set_header::SetResponseHeaderLayer,
    trace::TraceLayer,
};
use uuid::Uuid;

#[derive(Clone)]
pub struct AppState {
    pub registry: Registry,
    pub ready: Arc<AtomicBool>,
    origin: Option<String>,
    limits: Arc<Mutex<HashMap<IpAddr, RateWindow>>>,
    connections: Arc<Semaphore>,
}

struct RateWindow {
    started: Instant,
    creates: u32,
    upgrades: u32,
}

impl AppState {
    pub fn new(origin: Option<String>) -> Self {
        Self {
            registry: Registry::default(),
            ready: Arc::new(AtomicBool::new(true)),
            origin,
            limits: Default::default(),
            connections: Arc::new(Semaphore::new(1000)),
        }
    }

    async fn allow(&self, ip: IpAddr, create: bool) -> bool {
        let mut limits = self.limits.lock().await;
        limits.retain(|_, window| window.started.elapsed() < Duration::from_secs(60));
        if limits.len() >= 10_000 && !limits.contains_key(&ip) {
            return false;
        }
        let entry = limits.entry(ip).or_insert(RateWindow {
            started: Instant::now(),
            creates: 0,
            upgrades: 0,
        });
        if create {
            entry.creates = entry.creates.saturating_add(1);
            entry.creates <= 20
        } else {
            entry.upgrades = entry.upgrades.saturating_add(1);
            entry.upgrades <= 600
        }
    }
}

pub fn router(state: AppState, frontend: &str) -> Router {
    Router::new()
        .route("/api/games", post(create))
        .route("/api/ws", get(upgrade))
        .route("/health/live", get(|| async { "ok" }))
        .route("/health/ready", get(|State(state): State<AppState>| async move {
            if state.ready.load(Ordering::Relaxed) { StatusCode::OK } else { StatusCode::SERVICE_UNAVAILABLE }
        }))
        .fallback_service(ServeDir::new(frontend).not_found_service(ServeFile::new(format!("{frontend}/index.html"))))
        .layer(DefaultBodyLimit::max(256 * 1024))
        .layer(SetResponseHeaderLayer::if_not_present(axum::http::header::CACHE_CONTROL, HeaderValue::from_static("no-store")))
        .layer(SetResponseHeaderLayer::if_not_present(axum::http::header::X_CONTENT_TYPE_OPTIONS, HeaderValue::from_static("nosniff")))
        .layer(SetResponseHeaderLayer::if_not_present(axum::http::header::REFERRER_POLICY, HeaderValue::from_static("no-referrer")))
        .layer(SetResponseHeaderLayer::if_not_present(axum::http::header::CONTENT_SECURITY_POLICY, HeaderValue::from_static("default-src 'self'; connect-src 'self'; img-src 'self' data:; style-src 'self' 'unsafe-inline'; frame-ancestors 'none'; base-uri 'none'; form-action 'self'")))
        .layer(TraceLayer::new_for_http())
        .with_state(state)
}

fn failure(status: StatusCode, message: impl Into<String>) -> Response {
    (status, Json(serde_json::json!({"error": message.into()}))).into_response()
}

async fn create(
    State(state): State<AppState>,
    ConnectInfo(addr): ConnectInfo<SocketAddr>,
    quiz: Result<Json<Quiz>, JsonRejection>,
) -> Response {
    if !state.ready.load(Ordering::Relaxed) {
        return failure(StatusCode::SERVICE_UNAVAILABLE, "Server is shutting down.");
    }
    if !state.allow(addr.ip(), true).await {
        return failure(
            StatusCode::TOO_MANY_REQUESTS,
            "Too many games created. Wait a minute.",
        );
    }
    let quiz = match quiz {
        Ok(Json(q)) => q,
        Err(error) => return failure(error.status(), error.body_text()),
    };
    if let Err(message) = quiz.validate() {
        return failure(StatusCode::UNPROCESSABLE_ENTITY, message);
    }
    match state.registry.create(quiz).await {
        Ok((pin, token)) => {
            tracing::info!(%pin, "game created");
            (
                StatusCode::CREATED,
                Json(serde_json::json!({ "pin": pin, "token": token })),
            )
                .into_response()
        }
        Err(message) => failure(StatusCode::SERVICE_UNAVAILABLE, message),
    }
}

async fn upgrade(
    State(state): State<AppState>,
    ConnectInfo(addr): ConnectInfo<SocketAddr>,
    headers: HeaderMap,
    ws: WebSocketUpgrade,
) -> Response {
    if !state.ready.load(Ordering::Relaxed) {
        return failure(StatusCode::SERVICE_UNAVAILABLE, "Server is shutting down.");
    }
    // Browsers must be same-origin. A configured public origin is required behind TLS ingress.
    let origin = headers
        .get("origin")
        .and_then(|h| h.to_str().ok())
        .unwrap_or("");
    let valid = if let Some(expected) = &state.origin {
        origin == expected
    } else {
        headers
            .get("host")
            .and_then(|h| h.to_str().ok())
            .is_some_and(|host| origin == format!("http://{host}"))
    };
    if !valid {
        return failure(StatusCode::FORBIDDEN, "WebSocket origin is not allowed.");
    }
    if !state.allow(addr.ip(), false).await {
        return failure(
            StatusCode::TOO_MANY_REQUESTS,
            "Too many connection attempts. Wait a minute.",
        );
    }
    let Ok(permit) = state.connections.clone().try_acquire_owned() else {
        return failure(StatusCode::SERVICE_UNAVAILABLE, "Connection limit reached.");
    };
    ws.max_message_size(8192)
        .max_frame_size(8192)
        .on_upgrade(move |socket| async move {
            let _permit = permit;
            connection(socket, state).await;
        })
        .into_response()
}

async fn send(socket: &mut WebSocket, message: ServerMessage) -> bool {
    tokio::time::timeout(
        Duration::from_secs(5),
        socket.send(Message::Text(
            serde_json::to_string(&message).unwrap().into(),
        )),
    )
    .await
    .is_ok_and(|r| r.is_ok())
}

async fn connection(mut socket: WebSocket, state: AppState) {
    let first = tokio::time::timeout(Duration::from_secs(10), socket.recv()).await;
    let message = match first {
        Ok(Some(Ok(Message::Text(text)))) => serde_json::from_str::<ClientMessage>(&text).ok(),
        _ => None,
    };
    let (version, pin, identity) = match message {
        Some(ClientMessage::Authenticate {
            version,
            pin,
            token,
        }) => (version, pin, Identity::Host(token)),
        Some(ClientMessage::Join {
            version,
            pin,
            nickname,
        }) => (version, pin, Identity::Join(nickname)),
        Some(ClientMessage::Resume {
            version,
            pin,
            token,
        }) => (version, pin, Identity::Resume(token)),
        _ => {
            send_error(
                &mut socket,
                "Send a valid join or authentication message first.",
            )
            .await;
            return;
        }
    };
    if version != PROTOCOL_VERSION {
        send_error(&mut socket, "Protocol version mismatch. Refresh the page.").await;
        return;
    }
    let Some(game) = state.registry.get(&pin).await else {
        send_error(
            &mut socket,
            "Game not found. Check the PIN, or ask your host for a new game.",
        )
        .await;
        return;
    };
    let id = Uuid::new_v4();
    let (tx, mut rx) = mpsc::channel(32);
    let (snapshots, mut latest) = watch::channel(None);
    let (reply, result) = oneshot::channel();
    if game
        .send(Command::Connect {
            connection: id,
            identity,
            output: tx,
            snapshots,
            reply,
        })
        .await
        .is_err()
    {
        return;
    }
    match result.await {
        Ok(Ok(())) => (),
        Ok(Err(message)) => {
            send_error(&mut socket, &message).await;
            return;
        }
        Err(_) => return,
    }
    let mut heartbeat = tokio::time::interval(Duration::from_secs(15));
    let mut last_seen = Instant::now();
    let mut rate_start = Instant::now();
    let mut commands = 0;
    loop {
        tokio::select! {
            biased;
            message = rx.recv() => match message {
                Some(message) => {
                    let closed = matches!(message, ServerMessage::Closed { .. });
                    if !send(&mut socket, message).await || closed { break; }
                }
                None => break,
            },
            changed = latest.changed() => {
                if changed.is_err() { break; }
                let snapshot = latest.borrow_and_update().clone();
                if let Some(state) = snapshot
                    && !send(&mut socket, ServerMessage::Snapshot { state }).await {
                    break;
                }
            },
            _ = heartbeat.tick() => {
                if last_seen.elapsed() > Duration::from_secs(45) { break; }
                if !tokio::time::timeout(Duration::from_secs(5), socket.send(Message::Ping(vec![].into()))).await.is_ok_and(|r| r.is_ok()) { break; }
            }
            message = socket.recv() => match message {
                Some(Ok(Message::Text(text))) => {
                    last_seen = Instant::now();
                    if rate_start.elapsed() >= Duration::from_secs(1) { rate_start = Instant::now(); commands = 0; }
                    commands += 1;
                    if commands > 30 { break; }
                    match serde_json::from_str(&text) {
                        Ok(message) => if game.send(Command::Message { connection: id, message }).await.is_err() { break; },
                        Err(_) => { send_error(&mut socket, "Invalid command format.").await; break; }
                    }
                }
                Some(Ok(Message::Pong(_))) | Some(Ok(Message::Ping(_))) => last_seen = Instant::now(),
                Some(Ok(Message::Close(_))) | Some(Err(_)) | None => break,
                _ => (),
            }
        }
    }
    let _ = game.send(Command::Disconnect(id)).await;
    let _ = tokio::time::timeout(Duration::from_secs(1), socket.send(Message::Close(None))).await;
}

async fn send_error(socket: &mut WebSocket, message: &str) {
    send(
        socket,
        ServerMessage::Error {
            request_id: None,
            code: "connection_error".into(),
            message: message.into(),
        },
    )
    .await;
}
