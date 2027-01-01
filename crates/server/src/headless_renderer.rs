//! Headless SVG export for diagram products (CLI / `POST /v1/diagrams/export` / generator smoke).
//!
//! Every shipped view prepares and draws in `diagram_draw`. QuickJS is not on this path.

use std::collections::BTreeMap;

use diagram_draw::manual_layout::ManualPosition;
use diagram_draw::pipeline::ManualLayoutDrawing;
use diagram_draw::{render_svg_from_payload_str, DrawError, PipelineError};

const DEFAULT_WIDTH: f64 = 1280.0;
const DEFAULT_HEIGHT: f64 = 900.0;

pub fn render_shared_svg(payload_json: &str) -> Result<String, String> {
    render_native_svg(payload_json)
}

pub fn render_native_svg(payload_json: &str) -> Result<String, String> {
    render_svg_from_payload_str(payload_json, DEFAULT_WIDTH, DEFAULT_HEIGHT).map_err(describe_error)
}

/// Renders a diagram product for a file or a document. The figure is as large as its content.
pub fn render_presented_svg(
    payload_json: &str,
    presentation: &diagram_draw::Presentation<'_>,
) -> Result<String, String> {
    diagram_draw::pipeline::render_svg_from_payload_str_presented(payload_json, presentation)
        .map_err(describe_error)
}

/// Renders a diagram product with the nodes in `positions`, keyed by presentation key, where the
/// reader put them.
pub fn render_arranged_svg(
    payload_json: &str,
    presentation: &diagram_draw::Presentation<'_>,
    positions: &BTreeMap<String, ManualPosition>,
) -> Result<ManualLayoutDrawing, String> {
    let payload = serde_json::from_str(payload_json)
        .map_err(|error| format!("invalid visualization payload: {error}"))?;
    diagram_draw::pipeline::render_svg_with_manual_layout(
        &payload,
        &diagram_draw::theme::LIGHT,
        0.0,
        0.0,
        presentation,
        positions,
    )
    .map_err(describe_error)
}

fn describe_error(error: PipelineError) -> String {
    match error {
        PipelineError::Draw(DrawError::UnsupportedView(_)) => error.to_string(),
        other => format!("Native diagram export failed: {other}"),
    }
}
