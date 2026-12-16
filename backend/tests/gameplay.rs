use futures_util::{SinkExt, StreamExt};
use openhoot::{
    http::{AppState, router},
    quiz::Quiz,
};
use serde_json::{Value, json};
use std::{net::SocketAddr, time::Duration};
use tokio::{net::TcpStream, sync::mpsc};
use tokio_tungstenite::{
    MaybeTlsStream, WebSocketStream, connect_async,
    tungstenite::{Message, client::IntoClientRequest},
};

type Socket = WebSocketStream<MaybeTlsStream<TcpStream>>;
async fn connect(address: SocketAddr, first: Value) -> Socket {
    let mut request = format!("ws://{address}/api/ws")
        .into_client_request()
        .unwrap();
    request
        .headers_mut()
        .insert("origin", format!("http://{address}").parse().unwrap());
    let (mut socket, _) = connect_async(request).await.unwrap();
    send(&mut socket, first).await;
    socket
}
async fn send(socket: &mut Socket, value: Value) {
    socket
        .send(Message::Text(value.to_string().into()))
        .await
        .unwrap();
}
async fn next(socket: &mut Socket, predicate: impl Fn(&Value) -> bool) -> Value {
    tokio::time::timeout(Duration::from_secs(12), async {
        loop {
            match socket.next().await.unwrap().unwrap() {
                Message::Text(text) => {
                    let value: Value = serde_json::from_str(&text).unwrap();
                    if predicate(&value) {
                        return value;
                    }
                }
                Message::Ping(payload) => {
                    socket.send(Message::Pong(payload)).await.unwrap();
                }
                _ => (),
            }
        }
    })
    .await
    .expect("timed out waiting for game event")
}
async fn phase(socket: &mut Socket, phase: &str) -> Value {
    next(socket, |v| {
        v["type"] == "snapshot" && v["state"]["phase"] == phase
    })
    .await["state"]
        .clone()
}

#[tokio::test]
async fn concurrent_gameplay_authorization_and_reconnect() {
    let state = AppState::new(None);
    let quiz: Quiz = serde_json::from_value(json!({
        "schemaVersion": 1, "title": "Concurrency lab", "questions": [{
            "question": "Which owl?", "timeLimit": 5, "points": 1000,
            "answers": ["This owl", "That owl"], "correctAnswer": 0
        }]
    }))
    .unwrap();
    let (pin, host_token) = state.registry.create(quiz).await.unwrap();
    let listener = tokio::net::TcpListener::bind("127.0.0.1:0").await.unwrap();
    let address = listener.local_addr().unwrap();
    let app = router(state.clone(), "../frontend/dist");
    let server = tokio::spawn(async move {
        axum::serve(
            listener,
            app.into_make_service_with_connect_info::<SocketAddr>(),
        )
        .await
        .unwrap();
    });
    // Origin checks apply before the upgrade.
    assert!(
        connect_async(format!("ws://{address}/api/ws"))
            .await
            .is_err()
    );
    let mut impostor = connect(
        address,
        json!({"type":"authenticate", "version":1, "pin":pin, "token":"wrong"}),
    )
    .await;
    assert_eq!(
        next(&mut impostor, |v| v["type"] == "error").await["code"],
        "connection_error"
    );

    let (ready, mut joined) = mpsc::channel(40);
    let mut players = tokio::task::JoinSet::new();
    for i in 0..40 {
        let pin = pin.clone();
        let ready = ready.clone();
        players.spawn(async move {
            let mut socket = connect(
                address,
                json!({"type":"join", "version":1, "pin":pin, "nickname":format!("Owl {i}")}),
            )
            .await;
            let welcome = next(&mut socket, |v| v["type"] == "welcome").await;
            ready.send(()).await.unwrap();
            let snapshot = phase(&mut socket, "answering").await;
            assert!(snapshot["correct_answer"].is_null());
            assert!(snapshot["distribution"].is_null());
            // Participant commands cannot advance the host state.
            send(
                &mut socket,
                json!({"type":"start", "request_id":"forbidden", "revision":snapshot["revision"]}),
            )
            .await;
            next(&mut socket, |v| {
                v["type"] == "error" && v["request_id"] == "forbidden"
            })
            .await;
            send(
                &mut socket,
                json!({"type":"answer", "request_id":"answer", "question_id":0, "answer":i % 2}),
            )
            .await;
            let result = phase(&mut socket, "results").await;
            assert_eq!(result["correct_answer"], 0);
            assert_eq!(result["distribution"], json!([20, 20]));
            let personal = result["personal"].clone();
            if i % 2 == 0 {
                assert!(personal["score"].as_u64().unwrap() >= 900);
            } else {
                assert_eq!(personal["score"], 0);
            }
            // Reconnection restores the same identity and result, not a second player.
            socket.close(None).await.unwrap();
            let mut resumed = connect(
                address,
                json!({"type":"resume", "version":1, "pin":pin, "token":welcome["token"]}),
            )
            .await;
            let recovered = phase(&mut resumed, "results").await;
            assert_eq!(recovered["personal"], personal);
            assert_eq!(recovered["standings"].as_array().unwrap().len(), 40);
            (resumed, personal)
        });
    }
    for _ in 0..40 {
        joined.recv().await.unwrap();
    }
    let mut host = connect(
        address,
        json!({"type":"authenticate", "version":1, "pin":pin, "token":host_token}),
    )
    .await;
    let lobby = phase(&mut host, "lobby").await;
    assert_eq!(lobby["standings"].as_array().unwrap().len(), 40);
    send(
        &mut host,
        json!({"type":"start", "request_id":"start", "revision":lobby["revision"]}),
    )
    .await;
    let reveal = phase(&mut host, "reveal").await;
    assert_eq!(reveal["question"]["answers"], json!([]));
    assert!(reveal["correct_answer"].is_null());
    let results = phase(&mut host, "results").await;
    assert!(results["personal"].is_null());
    let mut recovered = vec![];
    while let Some(player) = players.join_next().await {
        recovered.push(player.unwrap());
    }
    send(
        &mut host,
        json!({"type":"continue", "request_id":"next", "revision":results["revision"]}),
    )
    .await;
    let leaderboard = phase(&mut host, "leaderboard").await;
    send(
        &mut host,
        json!({"type":"continue", "request_id":"stale", "revision":results["revision"]}),
    )
    .await;
    next(&mut host, |v| {
        v["type"] == "error" && v["request_id"] == "stale"
    })
    .await;
    send(
        &mut host,
        json!({"type":"continue", "request_id":"podium", "revision":leaderboard["revision"]}),
    )
    .await;
    let podium = phase(&mut host, "podium").await;
    let standings = podium["standings"].as_array().unwrap();
    assert_eq!(standings[0]["rank"], 1);
    for pair in standings.windows(2) {
        assert!(pair[0]["score"].as_u64() >= pair[1]["score"].as_u64());
    }
    state.registry.shutdown().await;
    next(&mut host, |v| v["type"] == "closed").await;
    server.abort();
}

#[tokio::test]
async fn http_import_errors_and_health() {
    use tokio::io::{AsyncReadExt, AsyncWriteExt};
    let listener = tokio::net::TcpListener::bind("127.0.0.1:0").await.unwrap();
    let address = listener.local_addr().unwrap();
    let server = tokio::spawn(async move {
        axum::serve(
            listener,
            router(AppState::new(None), "../frontend/dist")
                .into_make_service_with_connect_info::<SocketAddr>(),
        )
        .await
        .unwrap();
    });
    for (request, expected) in [
        ("GET /health/ready HTTP/1.1\r\nHost: localhost\r\nConnection: close\r\n\r\n".to_string(), "200 OK"),
        ("POST /api/games HTTP/1.1\r\nHost: localhost\r\nConnection: close\r\nContent-Type: application/json\r\nContent-Length: 2\r\n\r\n{}".to_string(), "422 Unprocessable Entity"),
    ] {
        let mut connection = TcpStream::connect(address).await.unwrap();
        connection.write_all(request.as_bytes()).await.unwrap();
        let mut response = String::new(); connection.read_to_string(&mut response).await.unwrap();
        assert!(response.contains(expected), "{response}");
    }
    server.abort();
}
