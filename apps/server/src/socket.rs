//! The WebSocket the browser watches the world through. It reads and changes nothing.

use std::sync::Arc;

use axum::Router;
use axum::extract::State;
use axum::extract::ws::{Message, WebSocket, WebSocketUpgrade};
use axum::http::header::ORIGIN;
use axum::http::{HeaderMap, StatusCode};
use axum::response::{IntoResponse, Response};
use axum::routing::get;
use protocol::view::{entity_view, summaries};
use protocol::{ClientMessage, PROTOCOL_VERSION, RefusalCode, ServerMessage};
use sim::catalog::Catalog;
use sim::time::SECONDS_PER_DAY;
use sim::world::World;

// A request is a few dozen bytes.
const LARGEST_REQUEST: usize = 4096;

/// What the server shows: loaded once, as nothing changes it yet.
pub struct Shown {
    /// The world.
    pub world: World,
    /// Its catalogue.
    pub catalog: Catalog,
}

/// The routes of the server.
pub fn router(shown: Shown) -> Router {
    Router::new()
        .route("/ws", get(connect))
        .with_state(Arc::new(shown))
}

// A browser lets any page open a WebSocket to this machine: only local pages may read.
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
    State(shown): State<Arc<Shown>>,
    headers: HeaderMap,
    upgrade: WebSocketUpgrade,
) -> Response {
    if !is_local(&headers) {
        return StatusCode::FORBIDDEN.into_response();
    }
    upgrade
        .max_message_size(LARGEST_REQUEST)
        .max_frame_size(LARGEST_REQUEST)
        .on_upgrade(move |socket| watch(socket, shown))
}

fn day(world: &World) -> u32 {
    u32::try_from(world.now().seconds() / SECONDS_PER_DAY + 1).unwrap_or(u32::MAX)
}

fn answer(shown: &Shown, request: &str) -> ServerMessage {
    let refused = |code| ServerMessage::Refused { code };
    let Ok(ClientMessage::Watch { entity }) = serde_json::from_str(request) else {
        return refused(RefusalCode::InvalidMessage);
    };
    let view = match entity {
        Some(id) => match entity_view(&shown.world, &shown.catalog, &id) {
            Some(view) => Some(Box::new(view)),
            None => return refused(RefusalCode::UnknownEntity),
        },
        None => None,
    };
    ServerMessage::Snapshot {
        day: day(&shown.world),
        entities: summaries(&shown.world, &shown.catalog),
        view,
    }
}

async fn send(socket: &mut WebSocket, message: &ServerMessage) -> Result<(), axum::Error> {
    // Our messages hold only text, numbers and lists: they can always be written.
    let text = serde_json::to_string(message).expect("a message can always be written");
    socket.send(Message::text(text)).await
}

// Ends when the browser leaves or the connection fails, as on a request too long.
async fn watch(mut socket: WebSocket, shown: Arc<Shown>) {
    let hello = ServerMessage::Hello {
        protocol: PROTOCOL_VERSION,
        day: day(&shown.world),
    };
    if send(&mut socket, &hello).await.is_err() {
        return;
    }
    while let Some(Ok(message)) = socket.recv().await {
        let Message::Text(request) = message else {
            continue;
        };
        if send(&mut socket, &answer(&shown, &request)).await.is_err() {
            return;
        }
    }
}

#[cfg(test)]
mod tests;
