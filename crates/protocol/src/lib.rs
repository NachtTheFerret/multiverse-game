//! Messages exchanged between the server and the browser, as JSON. The TypeScript types are
//! generated from here. Large numbers (identifiers, values) travel as text, as a JSON number
//! loses digits past 2^53.

use serde::{Deserialize, Serialize};
use ts_rs::{Config, TS};

pub mod view;

use view::{
    AboardView, AnswerView, BodyView, EffectStatusView, EffectView, EntitySummary, EntityView,
    FactView, GroupBarView, GroupView, HomeView, Link, MapPoint, MapView, MovementView,
    PartialEffectView, PathPoint, PlaceView, PointView, PushView, ScopeView, SensitivityView,
    ShipView, SourceView, SplitView, StepView, TemperamentView, ThresholdView, TripView, ValueView,
    ZoneView,
};

/// Raised when a message changes shape.
pub const PROTOCOL_VERSION: u32 = 18;

/// How fast the days of the world go by.
#[derive(Debug, Clone, Copy, Default, PartialEq, Eq, Serialize, Deserialize, TS)]
#[serde(rename_all = "snake_case")]
pub enum Pace {
    /// Time stands still.
    #[default]
    Paused,
    /// A day each second.
    Fast,
    /// Ten days each second.
    Faster,
    /// The pace of the game.
    Game,
}

/// What the browser asks.
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize, TS)]
#[serde(tag = "type", rename_all = "snake_case")]
pub enum ClientMessage {
    /// Show the world, and one entity if it names one.
    Watch {
        /// The identifier of the entity.
        entity: Option<String>,
        /// The system whose map to show too.
        #[serde(default)]
        map: Option<u32>,
    },
    /// Change how fast time goes.
    SetPace {
        /// The pace.
        pace: Pace,
    },
    /// Let one day go by.
    Step,
}

/// Why a request was refused.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize, TS)]
#[serde(rename_all = "snake_case")]
pub enum RefusalCode {
    /// The message is not one the server knows.
    InvalidMessage,
    /// No entity has that identifier.
    UnknownEntity,
    /// The day could not be computed or saved: time is stopped.
    DayFailed,
}

/// What the server says.
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize, TS)]
#[serde(tag = "type", rename_all = "snake_case")]
pub enum ServerMessage {
    /// First message of a connection.
    Hello {
        /// The version of these messages.
        protocol: u32,
        /// The day of the world, counted from 1.
        day: u32,
    },
    /// Everything the watched view shows.
    Snapshot {
        /// The day of the world, counted from 1.
        day: u32,
        /// How fast time goes.
        pace: Pace,
        /// Every entity, by identifier.
        entities: Vec<EntitySummary>,
        /// The watched entity.
        view: Option<Box<EntityView>>,
        /// The map asked for.
        map: Option<Box<MapView>>,
    },
    /// The last request changed nothing.
    Refused {
        /// Why.
        code: RefusalCode,
    },
}

/// The TypeScript file of the types above.
pub fn typescript() -> String {
    let config = Config::new();
    let types = [
        ClientMessage::decl(&config),
        RefusalCode::decl(&config),
        Pace::decl(&config),
        ServerMessage::decl(&config),
        EntitySummary::decl(&config),
        EntityView::decl(&config),
        GroupView::decl(&config),
        GroupBarView::decl(&config),
        TemperamentView::decl(&config),
        SplitView::decl(&config),
        PartialEffectView::decl(&config),
        Link::decl(&config),
        ValueView::decl(&config),
        StepView::decl(&config),
        HomeView::decl(&config),
        AnswerView::decl(&config),
        MovementView::decl(&config),
        PlaceView::decl(&config),
        PushView::decl(&config),
        ScopeView::decl(&config),
        SourceView::decl(&config),
        SensitivityView::decl(&config),
        EffectView::decl(&config),
        EffectStatusView::decl(&config),
        ThresholdView::decl(&config),
        FactView::decl(&config),
        PointView::decl(&config),
        MapView::decl(&config),
        BodyView::decl(&config),
        MapPoint::decl(&config),
        TripView::decl(&config),
        AboardView::decl(&config),
        ZoneView::decl(&config),
        ShipView::decl(&config),
        PathPoint::decl(&config),
    ];
    let mut file =
        String::from("// Generated from crates/protocol by `just types`: do not edit.\n\n");
    file.push_str(&format!(
        "export const PROTOCOL_VERSION = {PROTOCOL_VERSION};\n"
    ));
    for declaration in types {
        file.push_str("\nexport ");
        file.push_str(&declaration);
        file.push('\n');
    }
    file
}

#[cfg(test)]
mod tests;
