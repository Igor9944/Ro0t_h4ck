use crate::{error::ApiError, state::AppState};
use axum::{
    extract::{
        Query, State,
        ws::{Message, WebSocket, WebSocketUpgrade},
    },
    http::StatusCode,
    response::Response,
};
use futures_util::{Sink, SinkExt, StreamExt};
use serde::Deserialize;
use std::sync::Arc;
use tokio::sync::broadcast::error::RecvError;

#[derive(Deserialize)]
pub struct WsQuery {
    pub token: Option<String>,
}

pub async fn ws_handler(
    ws: WebSocketUpgrade,
    State(state): State<Arc<AppState>>,
    Query(query): Query<WsQuery>,
) -> Result<Response, ApiError> {
    if state.is_shutting_down() {
        return Err(ApiError::new(
            StatusCode::SERVICE_UNAVAILABLE,
            "shutting_down",
            "le serveur est en cours d'arrêt",
        ));
    }
    let Some(token) = query.token.as_deref() else {
        return Err(ApiError::unauthorized());
    };
    if !state.token_matches(token) {
        return Err(ApiError::unauthorized());
    }
    Ok(ws.on_upgrade(move |socket| handle_socket(socket, state)))
}

async fn handle_socket(socket: WebSocket, state: Arc<AppState>) {
    let mut updates = state.jobs.subscribe();
    let mut shutdown = state.shutdown_receiver();
    let (mut sender, mut receiver) = socket.split();

    let snapshot = state.jobs.list_jobs(50).unwrap_or_default();
    let hello = serde_json::json!({
        "type": "snapshot",
        "jobs": snapshot,
        "server_time_unix_ms": crate::state::now_unix_ms(),
    });
    if send_json(&mut sender, &hello).await.is_err() {
        return;
    }

    loop {
        tokio::select! {
            _ = shutdown.changed() => {
                if *shutdown.borrow() {
                    let _ = sender.send(Message::Close(None)).await;
                    break;
                }
            }
            update = updates.recv() => {
                match update {
                    Ok(event) => {
                        if send_json(&mut sender, &event).await.is_err() {
                            break;
                        }
                    }
                    Err(RecvError::Lagged(_)) => {
                        let resync = serde_json::json!({"type": "resync"});
                        if send_json(&mut sender, &resync).await.is_err() {
                            break;
                        }
                    }
                    Err(RecvError::Closed) => break,
                }
            }
            incoming = receiver.next() => {
                match incoming {
                    Some(Ok(Message::Close(_))) | None => break,
                    Some(Ok(Message::Ping(payload))) => {
                        if sender.send(Message::Pong(payload)).await.is_err() {
                            break;
                        }
                    }
                    Some(Ok(_)) => {}
                    Some(Err(_)) => break,
                }
            }
        }
    }
}

async fn send_json<S>(sender: &mut S, value: &impl serde::Serialize) -> Result<(), ()>
where
    S: Sink<Message> + Unpin,
{
    let payload = serde_json::to_string(value).map_err(|_| ())?;
    sender
        .send(Message::Text(payload.into()))
        .await
        .map_err(|_| ())
}
