//! The WebSocket the browser watches the world through, and tells how fast time goes.

use std::sync::Arc;

use crate::live::Live;

use axum::Router;
use axum::extract::State;
use axum::extract::ws::{Message, WebSocket, WebSocketUpgrade};
use axum::http::header::ORIGIN;
use axum::http::{HeaderMap, StatusCode};
use axum::response::{IntoResponse, Response};
use axum::routing::get;
use protocol::view::{day_of, entity_view, map_view, summaries};
use protocol::{ClientMessage, PROTOCOL_VERSION, RefusalCode, ServerMessage};

// A request is a few dozen bytes.
const LARGEST_REQUEST: usize = 4096;

/// The routes of the server.
pub fn router(live: Arc<Live>) -> Router {
    Router::new().route("/ws", get(connect)).with_state(live)
}

// A browser lets any page open a WebSocket to this machine: only local pages may read the
// world and drive its time.
fn is_local(headers: &HeaderMap) -> bool {
    let Some(origin) = headers.get(ORIGIN) else {
        return true;
    };
    let host = origin
        .to_str()
        .ok()
        .and_then(|origin| origin.strip_prefix("http://"))
        .map(|rest| rest.rsplit_once(':').map_or(rest, |(host, _)| host));
    matches!(host, Some("localhost" | "127.0.0.1"))
}

async fn connect(
    State(live): State<Arc<Live>>,
    headers: HeaderMap,
    upgrade: WebSocketUpgrade,
) -> Response {
    if !is_local(&headers) {
        return StatusCode::FORBIDDEN.into_response();
    }
    upgrade
        .max_message_size(LARGEST_REQUEST)
        .max_frame_size(LARGEST_REQUEST)
        .on_upgrade(move |socket| watch(socket, live))
}

fn refused(code: RefusalCode) -> ServerMessage {
    ServerMessage::Refused { code }
}

// The world as it is now, with the entity the browser watches.
async fn snapshot(live: &Live, (entity, map): (Option<&str>, Option<u32>)) -> ServerMessage {
    let state = live.read().await;
    let view = match entity {
        Some(id) => match entity_view(&state.world, &live.catalog, &state.history, id) {
            Some(view) => Some(Box::new(view)),
            None => return refused(RefusalCode::UnknownEntity),
        },
        None => None,
    };
    ServerMessage::Snapshot {
        day: day_of(state.world.now()),
        pace: live.pace(),
        entities: summaries(&state.world, &live.catalog),
        view,
        // A system the world does not have shows nothing: the page asks among those listed.
        map: map
            .and_then(|system| map_view(&state.world, &live.catalog, system))
            .map(Box::new),
    }
}

async fn send(socket: &mut WebSocket, message: &ServerMessage) -> Result<(), axum::Error> {
    // Our messages hold only text, numbers and lists: they can always be written.
    let text = serde_json::to_string(message).expect("a message can always be written");
    socket.send(Message::text(text)).await
}

// Ends when the browser leaves or the connection fails, as on a request too long.
async fn watch(mut socket: WebSocket, live: Arc<Live>) {
    // Before the greeting, so that nothing happens unseen.
    let mut changes = live.changes();
    let mut failures = live.failures();
    let hello = ServerMessage::Hello {
        protocol: PROTOCOL_VERSION,
        day: day_of(live.read().await.world.now()),
    };
    if send(&mut socket, &hello).await.is_err() {
        return;
    }
    // What the browser watches: nothing until it asks.
    let mut watched: Option<(Option<String>, Option<u32>)> = None;
    loop {
        let message = tokio::select! {
            // In this order: a failure is said before the world it left is shown, and a request
            // is read however fast the world changes.
            biased;
            Ok(()) = failures.changed() => refused(RefusalCode::DayFailed),
            received = socket.recv() => {
                let Some(Ok(message)) = received else { return };
                let Message::Text(request) = message else { continue };
                match serde_json::from_str(&request) {
                    Ok(ClientMessage::Watch { entity, map }) => {
                        let shown = snapshot(&live, (entity.as_deref(), map)).await;
                        watched = Some((entity, map));
                        shown
                    }
                    Ok(ClientMessage::SetPace { pace }) => {
                        live.set_pace(pace).await;
                        continue;
                    }
                    Ok(ClientMessage::Step) => {
                        live.step().await;
                        continue;
                    }
                    Err(_) => refused(RefusalCode::InvalidMessage),
                }
            }
            Ok(()) = changes.changed() => match &watched {
                Some((entity, map)) => snapshot(&live, (entity.as_deref(), *map)).await,
                None => continue,
            },
        };
        if send(&mut socket, &message).await.is_err() {
            return;
        }
    }
}

#[cfg(test)]
mod tests;
