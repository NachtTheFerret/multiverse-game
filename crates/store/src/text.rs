//! Small words of the catalogue, written in the database as they are in the files.

use serde::Serialize;
use serde::de::DeserializeOwned;
use serde_json::Value;

use crate::StoreError;

pub(crate) fn word<T: Serialize>(value: &T) -> String {
    match serde_json::to_value(value) {
        Ok(Value::String(word)) => word,
        other => unreachable!("only unit variants are stored as words: {other:?}"),
    }
}

pub(crate) fn read<T: DeserializeOwned>(word: String) -> Result<T, StoreError> {
    serde_json::from_value(Value::String(word.clone())).map_err(|_| StoreError::Unreadable(word))
}
