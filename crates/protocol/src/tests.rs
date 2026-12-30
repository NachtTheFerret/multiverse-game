use std::fs;
use std::path::Path;

use super::*;

const GENERATED: &str = "../../apps/web/src/generated/protocol.ts";

// Run `just types` after changing a message.
#[test]
fn keeps_the_typescript_types_up_to_date() {
    let path = Path::new(env!("CARGO_MANIFEST_DIR")).join(GENERATED);
    if std::env::var_os("UPDATE_TYPES").is_some() {
        fs::write(&path, typescript()).expect("written");
    }

    let committed = fs::read_to_string(&path).unwrap_or_default();

    // Git may check the file out with Windows line endings.
    assert_eq!(
        committed.replace("\r\n", "\n"),
        typescript(),
        "run `just types`"
    );
}

#[test]
fn reads_a_watch_request() {
    let read = serde_json::from_str::<ClientMessage>(r#"{"type":"watch","entity":null}"#);

    assert_eq!(
        read.ok(),
        Some(ClientMessage::Watch {
            entity: None,
            map: None
        })
    );
}
