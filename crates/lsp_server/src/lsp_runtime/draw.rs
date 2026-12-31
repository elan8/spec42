//! `spec42/draw`: native prepare + layout + SVG for the webview (issue #176 / #181).
//!
//! Stateless like `spec42/layout`: the client supplies the product JSON, canvas size, colour
//! scheme, and renderer-owned disclosure state; the server echoes identity fields and returns
//! SVG. `SPEC42_LAYOUT_ENGINE=legacy` declines this request. There is no client drawing fallback
//! — the webview stays on its last SVG (or an inert placeholder) until native drawing is
//! available again.

use std::collections::BTreeMap;

use diagram_draw::manual_layout::{ManualPosition, NodeFrame};
use diagram_draw::{DisclosureState, LayoutDirection};
use serde::{Deserialize, Serialize};
use serde_json::Value;

#[derive(Debug, Deserialize)]
#[serde(rename_all = "camelCase", deny_unknown_fields)]
pub(crate) struct DrawParams {
    pub(crate) model_digest: String,
    pub(crate) view_handle: String,
    pub(crate) presentation_revision: u64,
    pub(crate) product: Value,
    #[serde(default)]
    pub(crate) width: Option<f64>,
    #[serde(default)]
    pub(crate) height: Option<f64>,
    #[serde(default)]
    pub(crate) color_scheme: Option<String>,
    #[serde(default)]
    pub(crate) disclosure: Option<DisclosureState>,
    /// Where the reader put nodes, by presentation key, relative to each node's drawn parent.
    /// General, interconnection, action flow and state transition views apply them after layout;
    /// other view kinds ignore them.
    #[serde(default)]
    pub(crate) positions: Option<BTreeMap<String, ManualPosition>>,
    /// How many levels below the exposed elements to draw, as `spec42 diagram --depth` does. In
    /// general and interconnection views `disclosure` takes precedence. Omitted: every level.
    #[serde(default)]
    pub(crate) depth: Option<usize>,
    /// The main direction to lay the view out in. Omitted, the layout chooses.
    #[serde(default)]
    pub(crate) direction: Option<LayoutDirection>,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize)]
#[serde(rename_all = "snake_case")]
pub(crate) enum DrawEngine {
    Native,
}

#[derive(Debug, Serialize)]
#[serde(rename_all = "camelCase")]
pub(crate) struct DrawResult {
    pub(crate) model_digest: String,
    pub(crate) view_handle: String,
    pub(crate) presentation_revision: u64,
    pub(crate) svg: String,
    /// Each drawn node's frame by presentation key, for a view that takes manual positions.
    #[serde(skip_serializing_if = "BTreeMap::is_empty")]
    pub(crate) frames: BTreeMap<String, NodeFrame>,
    /// The pairs of placed nodes that overlap each other, by presentation key.
    #[serde(skip_serializing_if = "Vec::is_empty")]
    pub(crate) overlaps: Vec<(String, String)>,
    pub(crate) engine: DrawEngine,
}

pub(crate) fn canvas_size(value: Option<f64>, fallback: f64) -> f64 {
    match value {
        Some(size) if size.is_finite() && size > 0.0 => size,
        _ => fallback,
    }
}
