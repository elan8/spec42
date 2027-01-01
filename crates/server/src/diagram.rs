//! `spec42 diagram`: list a model's diagram views, or render one natively -- the view's typed
//! projection normalized by `diagram_product` and drawn by `diagram_draw`, the same path the LSP
//! serves to the editor.

use std::collections::{BTreeMap, BTreeSet};
use std::fs;
use std::process::ExitCode;
use std::sync::Arc;

use diagram_draw::manual_layout::ManualPosition;
use generator_api::{
    DiagramSemanticReference, DiagramViewSummary, GeneratorModelView, NonstandardViewSummary,
    QueryLimits,
};
use serde::{Deserialize, Serialize};

use crate::cli::{Cli, DiagramArgs, DiagramFormat};
use crate::headless_renderer::{render_arranged_svg, render_presented_svg};
use crate::host_snapshot::load_snapshot_for_paths;

#[derive(Serialize)]
#[serde(rename_all = "camelCase")]
struct ViewListing<'a> {
    /// Absent for a default view, which the model does not author.
    qualified_name: Option<&'a str>,
    /// The view kind, or `not-drawable` for a view no standard view definition types.
    kind: &'static str,
    name: &'a str,
    document: &'a str,
    default: bool,
    /// For a `not-drawable` view: why, and the view definitions that type it.
    #[serde(skip_serializing_if = "Option::is_none")]
    reason: Option<String>,
    #[serde(skip_serializing_if = "Option::is_none")]
    typed_by: Option<&'a [String]>,
}

pub fn run_diagram(cli: &Cli, args: &DiagramArgs) -> Result<ExitCode, String> {
    let snapshot = load_snapshot_for_paths(cli, &args.path, args.workspace_root.as_deref(), false)?;
    let publication = snapshot.published_model_arc();
    let model = GeneratorModelView::new(
        Arc::clone(&publication),
        publication.publication().model_digest().to_string(),
        env!("CARGO_PKG_VERSION"),
        QueryLimits::default(),
    )
    .map_err(|error| format!("the model cannot be projected: {error}"))?;
    let mut views = model
        .diagram_views()
        .map_err(|error| format!("the diagram view catalog failed: {error}"))?;
    views.extend(
        model
            .default_diagram_views()
            .map_err(|error| format!("the default diagram views failed: {error}"))?,
    );
    // Authored views first, by qualified name; then the default views, by document.
    views.sort_by_cached_key(|view| {
        let name = qualified_name(view);
        (name.is_none(), name, view.source.uri.clone())
    });

    let nonstandard = model
        .nonstandard_diagram_views()
        // Informational only: a failure here must not stop drawing a drawable view.
        .unwrap_or_else(|error| {
            eprintln!("warning: the views that cannot be drawn are not listed: {error}");
            Vec::new()
        });

    let target = match (&args.view, args.default) {
        (Some(view), _) => Some(Target::Named(view)),
        (None, true) => Some(Target::Default),
        (None, false) => None,
    };
    let output = match target {
        None => list_views(&views, &nonstandard, args.format)?,
        Some(target) => {
            let view = target.describe();
            let selection = Selection {
                target,
                kind: args.kind.as_deref(),
                document: args.document.as_deref(),
            };
            // A drawable view the selection names wins; only a name no drawable view answers to
            // is explained as a view that cannot be drawn.
            let summary = select_view(&views, &selection).map_err(|error| {
                let Target::Named(name) = target else {
                    return error;
                };
                nonstandard
                    .iter()
                    .find(|view| {
                        nonstandard_name(view) == name
                            && args
                                .document
                                .as_deref()
                                .is_none_or(|document| document_matches(&view.source.uri, document))
                    })
                    .map_or(error, |view| {
                        format!("`{name}` cannot be drawn: {}", nonstandard_reason(view))
                    })
            })?;
            let projection = if summary.kind == generator_api::DiagramViewKind::BrowserView {
                browser_projection(&model, &summary.handle, args.depth)
            } else {
                model.diagram_view(&summary.handle)
            }
            .map_err(|error| format!("`{view}` could not be projected: {error}"))?;
            if projection.exposed_roots.is_empty() {
                eprintln!(
                    "warning[empty_diagram]: `{view}` has no exposed roots; check its expose and filter declarations."
                );
            }
            let product = diagram_product::diagram_product_json(&projection)?;
            let product = String::from_utf8(product).expect("serde_json writes UTF-8");
            if args.stats {
                product_stats(&product)?
            } else {
                match args.format {
                    DiagramFormat::Json => product,
                    DiagramFormat::Svg => draw_view(&model, summary, &product, args)?,
                }
            }
        }
    };
    match &args.output {
        Some(path) => fs::write(path, output)
            .map_err(|error| format!("could not write {}: {error}", path.display()))?,
        None => print!("{output}"),
    }
    Ok(ExitCode::SUCCESS)
}

/// A layout file: the positions of the nodes of one or more views, by the view's key and each
/// node's layout key. The editor writes the same format under `.spec42/layout/`.
#[derive(Deserialize)]
struct LayoutFile {
    version: u32,
    #[serde(default)]
    views: BTreeMap<String, ViewPositions>,
}

#[derive(Deserialize)]
struct ViewPositions {
    #[serde(default)]
    nodes: BTreeMap<String, ManualPosition>,
}

/// The version of the layout file format this command reads.
const LAYOUT_FILE_VERSION: u32 = 1;

fn draw_view(
    model: &GeneratorModelView,
    summary: &DiagramViewSummary,
    product: &str,
    args: &DiagramArgs,
) -> Result<String, String> {
    let presentation = diagram_draw::Presentation {
        disclosure: None,
        nesting: args.depth,
        direction: args.direction.map(Into::into),
    };
    let Some(path) = &args.positions else {
        return render_presented_svg(product, &presentation);
    };
    let text = fs::read_to_string(path)
        .map_err(|error| format!("could not read {}: {error}", path.display()))?;
    let file: LayoutFile = serde_json::from_str(&text)
        .map_err(|error| format!("{} is not a layout file: {error}", path.display()))?;
    if file.version != LAYOUT_FILE_VERSION {
        return Err(format!(
            "{} has layout version {}; this version of Spec42 reads version {LAYOUT_FILE_VERSION}",
            path.display(),
            file.version
        ));
    }
    let failed = |error| format!("the layout keys of the view could not be read: {error}");
    let (_, view_key) = model
        .diagram_view_layout_source(&summary.handle)
        .map_err(failed)?;
    let placed = file.views.get(&view_key).ok_or_else(|| {
        format!(
            "{} has no positions for the view `{view_key}`; it has: {}",
            path.display(),
            if file.views.is_empty() {
                "none".to_owned()
            } else {
                file.views.keys().cloned().collect::<Vec<_>>().join(", ")
            }
        )
    })?;
    let layout_keys = model.diagram_layout_keys(&summary.handle).map_err(failed)?;
    let presentation_keys = layout_keys
        .iter()
        .map(|(presentation, layout)| (layout.as_str(), presentation))
        .collect::<BTreeMap<_, _>>();
    let mut positions = BTreeMap::new();
    for (key, position) in &placed.nodes {
        match presentation_keys.get(key.as_str()) {
            Some(presentation) => {
                positions.insert((*presentation).clone(), *position);
            }
            None => eprintln!("warning[unknown_position]: `{key}` is not a node of `{view_key}`."),
        }
    }
    let drawing = render_arranged_svg(product, &presentation, &positions)?;
    if drawing.frames.is_empty() && !positions.is_empty() {
        eprintln!(
            "warning[positions_ignored]: a {} is drawn as laid out; it takes no positions.",
            diagram_product::kind_id(summary.kind)
        );
    } else {
        for key in positions
            .keys()
            .filter(|key| !drawing.frames.contains_key(*key))
        {
            eprintln!(
                "warning[position_not_drawn]: `{}` is not drawn in this view at this depth.",
                layout_keys[key]
            );
        }
    }
    for (first, second) in &drawing.overlaps {
        eprintln!(
            "warning[overlapping_positions]: `{}` and `{}` are placed on top of each other.",
            layout_keys[first], layout_keys[second]
        );
    }
    Ok(drawing.svg)
}

/// Where a diagram product's bytes go. Sizes are of compact JSON, the form the language server
/// sends; the pretty form is what `--format json` writes.
fn product_stats(product: &str) -> Result<String, String> {
    use std::fmt::Write as _;

    let value: serde_json::Value =
        serde_json::from_str(product).map_err(|error| format!("invalid product: {error}"))?;
    let compact = |value: &serde_json::Value| serde_json::to_string(value).map_or(0, |s| s.len());
    let count = |value: &serde_json::Value| value.as_array().map_or(0, Vec::len);
    let sized = |object: &serde_json::Value| {
        let mut entries = object
            .as_object()
            .into_iter()
            .flatten()
            .map(|(key, value)| (key.clone(), compact(value), count(value)))
            .collect::<Vec<_>>();
        entries.sort_by(|left, right| right.1.cmp(&left.1).then_with(|| left.0.cmp(&right.0)));
        entries
    };
    let mut out = String::new();
    let _ = writeln!(out, "schemaVersion: {}", value["schemaVersion"]);
    let _ = writeln!(out, "pretty bytes:  {}", product.len());
    let _ = writeln!(out, "compact bytes: {}", compact(&value));
    for (title, object) in [("sections", &value), ("projection", &value["projection"])] {
        let _ = writeln!(out, "\n{title}:");
        for (key, bytes, items) in sized(object) {
            let items = if items > 0 {
                format!("{items:>8} items")
            } else {
                String::new()
            };
            let _ = writeln!(out, "  {key:<16} {bytes:>12} bytes {items}");
        }
    }
    let mut tally = |title: &str, keys: Vec<String>| {
        let mut counts = BTreeMap::<String, usize>::new();
        for key in keys {
            *counts.entry(key).or_default() += 1;
        }
        let mut counts = counts.into_iter().collect::<Vec<_>>();
        counts.sort_by(|left, right| right.1.cmp(&left.1).then_with(|| left.0.cmp(&right.0)));
        let _ = writeln!(out, "\n{title}:");
        for (key, n) in counts {
            let _ = writeln!(out, "  {n:>8}  {key}");
        }
    };
    let field =
        |item: &serde_json::Value, name: &str| item[name].as_str().unwrap_or("-").to_owned();
    let items = |value: &serde_json::Value| value.as_array().cloned().unwrap_or_default();
    tally(
        "relationships by provenance and kind",
        items(&value["projection"]["relationships"])
            .iter()
            .map(|item| format!("{} {}", field(item, "provenance"), field(item, "kind")))
            .collect(),
    );
    tally(
        "nodes by metaclass",
        items(&value["projection"]["nodes"])
            .iter()
            .map(|item| field(item, "metaclass"))
            .collect(),
    );
    tally(
        "documents by source domain",
        items(&value["documents"])
            .iter()
            .map(|item| field(item, "sourceDomain"))
            .collect(),
    );
    Ok(out)
}

/// A browser projection loads its roots' members; `--depth` opens each further level by asking
/// for the members of every row that still has some to load, as an editor does on expand.
fn browser_projection(
    model: &GeneratorModelView,
    handle: &str,
    depth: diagram_draw::Nesting,
) -> Result<generator_api::DiagramViewProjection, generator_api::ModelQueryError> {
    // A recursive type has an unbounded instance tree; stop opening after this many levels.
    const DEEPEST: usize = 64;
    let levels = match depth {
        diagram_draw::Nesting::Levels(levels) => levels.saturating_sub(1),
        diagram_draw::Nesting::All => DEEPEST,
    };
    let mut expanded = Vec::<String>::new();
    let mut projection = model.diagram_view(handle)?;
    for _ in 0..levels.min(DEEPEST) {
        let generator_api::DiagramViewMetadata::Browser { rows, .. } = &projection.metadata else {
            break;
        };
        let unloaded = rows
            .iter()
            .filter(|row| row.members == generator_api::DiagramBrowserMembers::Unloaded)
            .map(|row| row.key.clone())
            .filter(|key| !expanded.contains(key))
            .collect::<Vec<_>>();
        if unloaded.is_empty() {
            break;
        }
        expanded.extend(unloaded);
        projection = model.diagram_view_expanding(handle, &expanded)?;
    }
    Ok(projection)
}

/// The name `--view` selects an authored view by: its qualified name, or its name where the
/// reference has none. `None` for a default view, which `--default` selects instead.
fn qualified_name(view: &DiagramViewSummary) -> Option<String> {
    match &view.reference {
        DiagramSemanticReference::Qualified { qualified_name, .. } => Some(qualified_name.clone()),
        DiagramSemanticReference::DefaultView { .. } => None,
        _ => Some(view.name.clone()),
    }
}

/// The qualified name of an authored view the catalog cannot draw.
fn nonstandard_name(view: &NonstandardViewSummary) -> &str {
    match &view.reference {
        DiagramSemanticReference::Qualified { qualified_name, .. } => qualified_name,
        _ => &view.name,
    }
}

fn nonstandard_reason(view: &NonstandardViewSummary) -> String {
    if view.definitions.is_empty() {
        return "no view definition types it, so no view kind draws it".to_owned();
    }
    format!(
        "it is typed by {}, which is not a standard view definition and specializes none, so \
         no view kind draws it",
        view.definitions.join(", ")
    )
}

fn list_views(
    views: &[DiagramViewSummary],
    nonstandard: &[NonstandardViewSummary],
    format: DiagramFormat,
) -> Result<String, String> {
    let names: Vec<Option<String>> = views.iter().map(qualified_name).collect();
    match format {
        DiagramFormat::Json => {
            let listing: Vec<ViewListing> = views
                .iter()
                .zip(&names)
                .map(|(view, qualified_name)| ViewListing {
                    qualified_name: qualified_name.as_deref(),
                    kind: diagram_product::kind_id(view.kind),
                    name: &view.name,
                    document: &view.source.uri,
                    default: qualified_name.is_none(),
                    reason: None,
                    typed_by: None,
                })
                .chain(nonstandard.iter().map(|view| ViewListing {
                    qualified_name: Some(nonstandard_name(view)),
                    kind: "not-drawable",
                    name: &view.name,
                    document: &view.source.uri,
                    default: false,
                    reason: Some(nonstandard_reason(view)),
                    typed_by: Some(&view.definitions),
                }))
                .collect();
            let mut json = serde_json::to_string_pretty(&listing)
                .map_err(|error| format!("could not serialize the view list: {error}"))?;
            json.push('\n');
            Ok(json)
        }
        DiagramFormat::Svg => Ok(views
            .iter()
            .zip(&names)
            .map(|(view, qualified_name)| match qualified_name {
                Some(qualified_name) => format!(
                    "{:<22} {qualified_name}\n",
                    diagram_product::kind_id(view.kind)
                ),
                None => format!(
                    "{:<22} (default) {}\n",
                    diagram_product::kind_id(view.kind),
                    view.source.uri
                ),
            })
            .chain(nonstandard.iter().map(|view| {
                format!(
                    "{:<22} {} ({})\n",
                    "not-drawable",
                    nonstandard_name(view),
                    nonstandard_reason(view)
                )
            }))
            .collect()),
    }
}

/// What `--view` or `--default`, `--kind` and `--document` ask for.
struct Selection<'a> {
    target: Target<'a>,
    kind: Option<&'a str>,
    document: Option<&'a str>,
}

#[derive(Clone, Copy)]
enum Target<'a> {
    /// `--view`: an authored view, by qualified name.
    Named(&'a str),
    /// `--default`: a default view.
    Default,
}

impl Target<'_> {
    fn describe(self) -> String {
        match self {
            Target::Named(name) => name.to_owned(),
            Target::Default => "the default view".to_owned(),
        }
    }

    fn selects(self, view: &DiagramViewSummary) -> bool {
        match self {
            Target::Named(name) => qualified_name(view).as_deref() == Some(name),
            Target::Default => qualified_name(view).is_none(),
        }
    }
}

/// Whether `document` (as given on the command line) names the view's document `uri`: the listed
/// URI itself, or a path suffix of it on a `/` boundary.
fn document_matches(uri: &str, document: &str) -> bool {
    let document = document.replace('\\', "/");
    let document = document.trim_start_matches("./");
    uri == document || uri.ends_with(&format!("/{document}"))
}

fn select_view<'a>(
    views: &'a [DiagramViewSummary],
    selection: &Selection,
) -> Result<&'a DiagramViewSummary, String> {
    let requested = selection.target.describe();
    let named: Vec<&DiagramViewSummary> = views
        .iter()
        .filter(|view| selection.target.selects(view))
        .collect();
    if named.is_empty() {
        if let Target::Default = selection.target {
            return Err(
                "the model has no default view: no document has a named top-level member"
                    .to_owned(),
            );
        }
        let available: Vec<String> = views.iter().filter_map(qualified_name).collect();
        return Err(if available.is_empty() {
            format!("`{requested}` is not a diagram view: the model has no authored diagram views")
        } else {
            format!(
                "`{requested}` is not a diagram view; available views: {}",
                available.join(", ")
            )
        });
    }
    let matches: Vec<&DiagramViewSummary> = named
        .iter()
        .copied()
        .filter(|view| {
            selection
                .kind
                .is_none_or(|kind| diagram_product::kind_id(view.kind) == kind)
                && selection
                    .document
                    .is_none_or(|document| document_matches(&view.source.uri, document))
        })
        .collect();
    let describe = |views: &[&DiagramViewSummary]| {
        views
            .iter()
            .map(|view| {
                format!(
                    "{} in {}",
                    diagram_product::kind_id(view.kind),
                    view.source.uri
                )
            })
            .collect::<Vec<_>>()
            .join("; ")
    };
    if let Target::Default = selection.target {
        return match matches.as_slice() {
            [view] => Ok(view),
            [] => Err(format!(
                "no default view matches the given --kind/--document; the default views are: {}",
                describe(&named)
            )),
            several => Err(format!(
                "{} documents have a default view ({}); select one with --document",
                several.len(),
                describe(several)
            )),
        };
    }
    match matches.as_slice() {
        [view] => Ok(view),
        [] => Err(format!(
            "no `{requested}` view matches the given --kind/--document; `{requested}` is: {}",
            describe(&named)
        )),
        several => {
            let kinds: BTreeSet<_> = several
                .iter()
                .map(|view| diagram_product::kind_id(view.kind))
                .collect();
            let documents: BTreeSet<_> = several.iter().map(|view| &view.source.uri).collect();
            let hint = match (kinds.len() > 1, documents.len() > 1) {
                (true, true) => "--kind and --document",
                (true, false) => "--kind",
                _ => "--document",
            };
            Err(format!(
                "`{requested}` names {} diagram views ({}); select one with {hint}",
                several.len(),
                describe(several)
            ))
        }
    }
}
