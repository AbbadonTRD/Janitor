//! Reads installed programs from Windows. No window, no dialogs, no changes to the system.

pub mod classify;
pub mod command;
pub mod environment;
pub mod http;
pub mod icon;
pub mod location;
pub mod merge;
pub mod model;
pub mod receiver;
pub mod refresh;
pub mod registry;
pub mod report;
pub mod run;
pub mod shortcut;
pub mod size;
pub mod start_data;
pub mod steam;
pub mod storage;
pub mod store;
pub mod traits;
pub mod window_state;

#[derive(Debug, thiserror::Error)]
pub enum Error {
    #[error("invalid data: {0}")]
    Json(#[from] serde_json::Error),
    #[error("invalid rule: {0}")]
    Rule(#[from] regex::Error),
    #[error("database: {0}")]
    Database(#[from] rusqlite::Error),
    #[error("invalid setting: {0}")]
    Setting(String),
    #[error("Windows: {0}")]
    Windows(#[from] windows::core::Error),
}
