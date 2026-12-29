use std::path::Path;
use std::sync::Arc;
use std::time::Duration;

use futures_util::{SinkExt, StreamExt};
use protocol::Pace;
use protocol::view::EntityView;
use sim::id::RegionId;
use sim::world::World;
use tokio::net::{TcpListener, TcpStream};
use tokio_tungstenite::tungstenite::client::IntoClientRequest;
use tokio_tungstenite::{MaybeTlsStream, WebSocketStream, connect_async, tungstenite};

use super::*;

type Client = WebSocketStream<MaybeTlsStream<TcpStream>>;

fn trial() -> Arc<Live> {
    let folder = Path::new(env!("CARGO_MANIFEST_DIR")).join("../../content/trial");
    let file = content::read_folder(&folder).expect("readable files");
    let catalog = content::compile::compile(&file, &mut Default::default()).expect("sound");
    let mut world = World::new(1);
    let now = world.now();
    let region = world.region_mut(RegionId::default());
    content::world::populate(&file, &catalog, region, now).expect("trial entities");
    let game_day = Duration::from_secs(1_657);
    Arc::new(Live::new(world, catalog, None, game_day))
}

async fn serve() -> String {
    serve_from(trial()).await
}

async fn serve_from(live: Arc<Live>) -> String {
    let listener = TcpListener::bind("127.0.0.1:0").await.expect("a free port");
    let address = listener.local_addr().expect("an address");
    tokio::spawn(async move { axum::serve(listener, router(live)).await });
    format!("ws://{address}/ws")
}

async fn next(client: &mut Client) -> ServerMessage {
    let message = client.next().await.expect("open").expect("readable");
    serde_json::from_str(message.to_text().expect("text")).expect("a server message")
}

async fn ask(client: &mut Client, request: &str) -> ServerMessage {
    let request = tungstenite::Message::text(request);
    client.send(request).await.expect("sent");
    next(client).await
}

async fn joined() -> Client {
    joined_at(&serve().await).await
}

async fn joined_at(url: &str) -> Client {
    let (mut client, _) = connect_async(url).await.expect("connected");
    let hello = next(&mut client).await;
    assert_eq!(
        hello,
        ServerMessage::Hello {
            protocol: PROTOCOL_VERSION,
            day: 1
        }
    );
    client
}

async fn watch(client: &mut Client, name: &str) -> EntityView {
    let ServerMessage::Snapshot { entities, .. } =
        ask(client, r#"{"type":"watch","entity":null}"#).await
    else {
        panic!("a snapshot");
    };
    let id = &entities.iter().find(|e| e.name == name).expect("listed").id;
    let request = format!(r#"{{"type":"watch","entity":"{id}"}}"#);
    match ask(client, &request).await {
        ServerMessage::Snapshot {
            view: Some(view), ..
        } => *view,
        other => panic!("a view, got {other:?}"),
    }
}

#[tokio::test]
async fn shows_aria_with_the_reason_of_her_piety() {
    let mut client = joined().await;

    let aria = watch(&mut client, "Aria").await;

    assert_eq!(aria.tags, ["vivant", "elfe"]);
    let homes: Vec<_> = aria
        .lives_in
        .iter()
        .map(|home| home.name.as_str())
        .collect();
    assert_eq!(homes, ["Quartier d'essai", "Ville d'essai"]);
    let piety = aria
        .values
        .iter()
        .find(|v| v.name == "Piété")
        .expect("piety");
    assert_eq!((piety.value.as_str(), piety.steps.len()), ("40", 4));
}

#[tokio::test]
async fn refuses_what_it_cannot_read_and_stays_open() {
    let mut client = joined().await;
    let refused = |code| ServerMessage::Refused { code };

    for request in ["nonsense", r#"{"type":"order"}"#] {
        let answer = ask(&mut client, request).await;
        assert_eq!(answer, refused(RefusalCode::InvalidMessage));
    }
    let unknown = ask(&mut client, r#"{"type":"watch","entity":"999"}"#).await;
    assert_eq!(unknown, refused(RefusalCode::UnknownEntity));
    assert_eq!(watch(&mut client, "Bo").await.birth_profile, "Humain");
}

#[tokio::test]
async fn closes_on_a_request_far_too_long() {
    let mut client = joined().await;
    let long = tungstenite::Message::text("x".repeat(LARGEST_REQUEST + 1));

    client.send(long).await.expect("sent");

    let end = client.next().await;
    assert!(
        !matches!(end, Some(Ok(tungstenite::Message::Text(_)))),
        "{end:?}"
    );
}

#[tokio::test]
async fn refuses_a_page_of_another_site() {
    let url = serve().await;
    let from = |origin: &str| {
        let mut request = url.as_str().into_client_request().expect("a request");
        let origin = origin.parse().expect("a header");
        request.headers_mut().insert("origin", origin);
        request
    };

    assert!(connect_async(from("http://example.com")).await.is_err());
    assert!(
        connect_async(from("http://localhost.example.com"))
            .await
            .is_err()
    );
    assert!(connect_async(from("http://localhost:5173")).await.is_ok());
}

fn shown(message: ServerMessage) -> (u32, Pace) {
    match message {
        ServerMessage::Snapshot { day, pace, .. } => (day, pace),
        other => panic!("a snapshot, got {other:?}"),
    }
}

#[tokio::test]
async fn shows_the_world_again_after_a_step() {
    let mut client = joined().await;
    watch(&mut client, "Bo").await;

    let stepped = shown(ask(&mut client, r#"{"type":"step"}"#).await);

    assert_eq!(stepped, (2, Pace::Paused));
}

#[tokio::test]
async fn shows_a_new_pace_to_everyone_watching() {
    let url = serve().await;
    let (mut first, mut second) = (joined_at(&url).await, joined_at(&url).await);
    watch(&mut first, "Bo").await;
    watch(&mut second, "Bo").await;

    let asked = shown(ask(&mut first, r#"{"type":"set_pace","pace":"game"}"#).await);
    let told = shown(next(&mut second).await);

    assert_eq!((asked, told), ((1, Pace::Game), (1, Pace::Game)));
}

#[tokio::test]
async fn says_that_a_day_failed_before_showing_the_world() {
    let live = trial();
    live.break_for_test().await;
    let url = serve_from(live).await;
    // Several times over, as the order is what is tested.
    for _ in 0..20 {
        let mut client = joined_at(&url).await;
        watch(&mut client, "Bo").await;

        let answer = ask(&mut client, r#"{"type":"step"}"#).await;

        assert_eq!(
            answer,
            ServerMessage::Refused {
                code: RefusalCode::DayFailed
            }
        );
    }
}
