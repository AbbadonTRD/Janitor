//! What the interface receives when it opens.

use crate::model::{Program, ProgramId};
use crate::storage::{Origin, Plate, Settings};
use serde::Serialize;

#[derive(Debug, Clone, Serialize)]
#[serde(rename_all = "camelCase")]
pub struct StartData {
    pub programs: Vec<Program>,
    pub icons: Vec<IconMessage>,
    pub settings: Settings,
    pub display_language: String,
    pub region: String,
    pub origin: Origin,
}

/// Says that an icon exists. The picture itself comes through the icon protocol.
#[derive(Debug, Clone, PartialEq, Eq, Serialize)]
pub struct IconMessage {
    pub id: ProgramId,
    pub plate: Plate,
}
