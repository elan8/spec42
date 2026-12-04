//! Visualization payload → prepare → layout → SVG. This is the fully native path
//! (spec42 #176 / #181): QuickJS is not involved. Headless export omits disclosure so nested
//! membership stays visible; `spec42/draw` supplies renderer-owned expansion state.

use serde_json::Value;

use crate::disclosure::{apply_general_disclosure, DisclosureState};
use crate::draw_input::DrawError;
use crate::layout::layout_to_draw_input;
use crate::nesting::{apply_nesting, Nesting};
use crate::prepare::prepare_view_data;
use crate::theme::{Theme, LIGHT};

#[derive(Debug)]
pub enum PipelineError {
    Draw(DrawError),
    Layout(diagram_layout::LayoutError),
    InvalidPayload(String),
}

impl std::fmt::Display for PipelineError {
    fn fmt(&self, f: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        match self {
            PipelineError::Draw(err) => write!(f, "{err}"),
            PipelineError::Layout(err) => write!(f, "Native diagram layout failed: {err}"),
            PipelineError::InvalidPayload(message) => {
                write!(f, "invalid visualization payload: {message}")
            }
        }
    }
}

impl std::error::Error for PipelineError {}

impl From<DrawError> for PipelineError {
    fn from(value: DrawError) -> Self {
        PipelineError::Draw(value)
    }
}

impl From<diagram_layout::LayoutError> for PipelineError {
    fn from(value: diagram_layout::LayoutError) -> Self {
        PipelineError::Layout(value)
    }
}

/// Prepare + layout a visualization payload into the JSON `render_svg_from_json` draws from.
/// Headless export uses this (no disclosure projection).
pub fn draw_input_from_payload(payload: &Value) -> Result<Value, PipelineError> {
    draw_input_from_payload_with_disclosure(payload, None)
}

pub fn draw_input_from_payload_with_disclosure(
    payload: &Value,
    disclosure: Option<&DisclosureState>,
) -> Result<Value, PipelineError> {
    draw_input_from_payload_with_presentation(payload, disclosure, Nesting::All)
}

/// Prepare + layout with the renderer-owned presentation choices: which nested nodes a general
/// view discloses, and how many levels below its exposed elements a view draws.
/// Explicit disclosure takes precedence over the nesting default.
pub fn draw_input_from_payload_with_presentation(
    payload: &Value,
    disclosure: Option<&DisclosureState>,
    nesting: Nesting,
) -> Result<Value, PipelineError> {
    let mut prepared = prepare_view_data(payload).map_err(PipelineError::InvalidPayload)?;
    // Disclosure names the reader's choices for individual occurrences. A depth
    // default must not clip that projection again or reopen a deliberately closed
    // definition next to an expanded usage.
    if let Some(state) = disclosure {
        apply_general_disclosure(&mut prepared, state);
    } else {
        apply_nesting(&mut prepared, nesting);
    }
    Ok(layout_to_draw_input(&prepared)?)
}

/// Renders a payload for a document or a file: the light theme and a nesting limit.
pub fn render_svg_from_payload_str_nested(
    payload_json: &str,
    nesting: Nesting,
) -> Result<String, PipelineError> {
    let payload: Value = serde_json::from_str(payload_json)
        .map_err(|err| PipelineError::InvalidPayload(err.to_string()))?;
    let draw_input = draw_input_from_payload_with_presentation(&payload, None, nesting)?;
    Ok(crate::draw_input::render_svg_from_json_with_theme(
        &draw_input,
        &LIGHT,
        0.0,
        0.0,
    )?)
}

pub fn render_svg_from_payload(
    payload: &Value,
    width: f64,
    height: f64,
) -> Result<String, PipelineError> {
    render_svg_from_payload_with_theme(payload, &LIGHT, width, height)
}

pub fn render_svg_from_payload_str(
    payload_json: &str,
    width: f64,
    height: f64,
) -> Result<String, PipelineError> {
    let payload: Value = serde_json::from_str(payload_json)
        .map_err(|err| PipelineError::InvalidPayload(err.to_string()))?;
    render_svg_from_payload(&payload, width, height)
}

pub fn render_svg_from_payload_with_theme(
    payload: &Value,
    theme: &Theme,
    width: f64,
    height: f64,
) -> Result<String, PipelineError> {
    render_svg_from_payload_with_options(payload, theme, width, height, None)
}

/// A drawing with the reader's manual positions applied, and each node's frame, both keyed by
/// the product's presentation keys.
pub struct ManualLayoutDrawing {
    pub svg: String,
    /// Empty for a view kind that does not take manual positions.
    pub frames: std::collections::BTreeMap<String, crate::manual_layout::NodeFrame>,
}

/// Draw with `positions`, keyed by presentation key and relative to each node's drawn parent.
/// Only a general view takes manual positions; other kinds draw as laid out.
pub fn render_svg_with_manual_layout(
    payload: &Value,
    theme: &Theme,
    width: f64,
    height: f64,
    disclosure: Option<&DisclosureState>,
    positions: &std::collections::BTreeMap<String, crate::manual_layout::ManualPosition>,
) -> Result<ManualLayoutDrawing, PipelineError> {
    use crate::json_util::{as_array, as_string, field};
    let draw_input = draw_input_from_payload_with_disclosure(payload, disclosure)?;
    let view = as_string(field(&draw_input, "view"), "");
    if view != "general-view" && view != "interconnection-view" {
        let svg =
            crate::draw_input::render_svg_from_json_with_theme(&draw_input, theme, width, height)?;
        return Ok(ManualLayoutDrawing {
            svg,
            frames: std::collections::BTreeMap::new(),
        });
    }
    let mut scene: crate::types::LaidOutScene = serde_json::from_value(draw_input.clone())
        .map_err(|error| PipelineError::InvalidPayload(error.to_string()))?;
    // Drawn node ids index the product's nodes.
    let keys = as_array(field(field(payload, "projection"), "nodes"))
        .iter()
        .enumerate()
        .map(|(index, node)| {
            (
                format!("n:{index}"),
                as_string(field(node, "presentationKey"), ""),
            )
        })
        .filter(|(_, key)| !key.is_empty())
        .collect::<std::collections::HashMap<_, _>>();
    let ids = keys
        .iter()
        .map(|(id, key)| (key.as_str(), id.clone()))
        .collect::<std::collections::HashMap<_, _>>();
    let by_id = positions
        .iter()
        .filter_map(|(key, position)| Some((ids.get(key.as_str())?.clone(), *position)))
        .collect();
    crate::manual_layout::apply_manual_positions(&mut scene, &by_id);
    let frames = crate::manual_layout::node_frames(&scene)
        .into_iter()
        .filter_map(|(id, mut frame)| {
            frame.parent = frame.parent.and_then(|parent| keys.get(&parent).cloned());
            Some((keys.get(&id)?.clone(), frame))
        })
        .collect();
    // An empty view keeps the shared empty-state drawing.
    let svg = if scene.nodes.is_empty() {
        crate::draw_input::render_svg_from_json_with_theme(&draw_input, theme, width, height)?
    } else if view == "interconnection-view" {
        crate::render_interconnection_view_svg(&scene, theme, width, height)
    } else {
        crate::render_general_view_svg(&scene, theme, width, height)
    };
    Ok(ManualLayoutDrawing { svg, frames })
}

pub fn render_svg_from_payload_with_options(
    payload: &Value,
    theme: &Theme,
    width: f64,
    height: f64,
    disclosure: Option<&DisclosureState>,
) -> Result<String, PipelineError> {
    let draw_input = draw_input_from_payload_with_disclosure(payload, disclosure)?;
    Ok(crate::draw_input::render_svg_from_json_with_theme(
        &draw_input,
        theme,
        width,
        height,
    )?)
}
