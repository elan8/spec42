//! `spec42/modelEdit` and `spec42/modelEditAffordances`: edits requested from a rendered view.
//!
//! The host maps a view address to an [`EditTarget`] through the generator model the view was
//! projected from, asks the language service to plan and materialize it, and applies the result
//! as one versioned workspace edit. It decides nothing about what is editable: that is the
//! planner's answer, and the affordances request asks the same planner.

use std::collections::{BTreeMap, HashMap};
use std::sync::Arc;

use serde::{Deserialize, Serialize};
use serde_json::json;
use sysml_query::resolved_slice::{DiagramTableRow, EditTarget, SymbolId, UsageKind};
use tower_lsp::jsonrpc::{Error, ErrorCode, Result};
use tower_lsp::lsp_types::{
    DocumentChanges, Location, OneOf, OptionalVersionedTextDocumentIdentifier, TextDocumentEdit,
    TextEdit, Url, WorkspaceEdit,
};

use super::{require_current_analysis, Backend};
use crate::common::{text_span::to_lsp_range, util};
use crate::session::snapshot::ServerStateSnapshot;
use crate::session::ServerState;

/// What in a rendered view an edit addresses.
#[derive(Debug, Clone, PartialEq, Eq, Deserialize, Serialize)]
#[serde(
    tag = "kind",
    rename_all = "camelCase",
    rename_all_fields = "camelCase"
)]
pub(super) enum ViewEditTarget {
    /// An `expose` of the element with this qualified name in the view. Preparing it answers
    /// why an element is not shown: it can be exposed, or it is refused as `filtered`,
    /// `already-exposed`, or `absent` for a view not declared in the model.
    ExposeElement { qualified_name: String },
    /// The element a diagram node shows, renamed. `node` is the node's presentation key.
    RenameNode { node: String },
    /// A new usage as the last member of the element a diagram node shows.
    AddUsage {
        node: String,
        usage: NodeUsage,
        /// The qualified name of the definition the usage is typed by, from
        /// `spec42/modelEditTypes`; omit for an untyped usage.
        #[serde(default, skip_serializing_if = "Option::is_none")]
        typed_by: Option<String>,
    },
    /// The element a diagram node shows, deleted.
    DeleteNode { node: String },
    /// Offered on a node that can be one end of a connection; not an edit itself.
    ConnectFrom { node: String },
    /// Offered on a node whose element standard views fit; not an edit itself: the views are the
    /// Create View refactorings at the element's declaration.
    CreateView { node: String },
    /// A `connect` between the features two diagram nodes show, in their shared context.
    Connect {
        from: String,
        to: String,
        /// The qualified name of an interface definition, from `spec42/modelEditTypes` with
        /// `usage: "interface"`; omit for a plain `connect`.
        #[serde(default, skip_serializing_if = "Option::is_none")]
        typed_by: Option<String>,
    },
    /// The name of the element on a table row.
    Name { row: usize },
    /// The short name (identifier) of the element on a table row.
    ShortName { row: usize },
    /// The documentation of the element on a table row.
    Documentation { row: usize },
    /// A new row: a requirement in the namespace the view exposes.
    AddRow,
    /// The element on a table row, deleted.
    Delete { row: usize },
    /// A relationship matrix cell, toggled: the authored relationship it shows is removed, or
    /// one is added. Rows and columns index the rendered grid's.
    MatrixCell { row: usize, column: usize },
    /// The value of the feature a table cell shows.
    FeatureValue { row: usize, column: usize },
}

/// The usages a diagram node can be given.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Deserialize, Serialize)]
#[serde(rename_all = "camelCase")]
pub(super) enum NodeUsage {
    Part,
    Port,
    Attribute,
    /// Only for `spec42/modelEditTypes`: the interface definitions a connection can be typed by.
    Interface,
}

impl NodeUsage {
    fn kind(self) -> UsageKind {
        match self {
            Self::Part => UsageKind::Part,
            Self::Port => UsageKind::Port,
            Self::Attribute => UsageKind::Attribute,
            Self::Interface => UsageKind::Interface,
        }
    }
}

#[derive(Deserialize)]
#[serde(rename_all = "camelCase")]
pub(super) struct ModelEditTypesParams {
    #[serde(flatten)]
    view: ViewAddress,
    usage: NodeUsage,
}

#[derive(Serialize)]
#[serde(rename_all = "camelCase")]
pub(super) struct ModelEditTypes {
    /// Qualified names, in the form view products carry, ordered by them.
    types: Vec<String>,
}

#[derive(Deserialize)]
#[serde(rename_all = "camelCase")]
pub(super) struct ViewSuggestionsParams {
    project_uri: Url,
}

/// `spec42/viewSuggestions`: elements of a model to suggest views of, each where Create View is
/// offered for it.
#[derive(Serialize)]
#[serde(rename_all = "camelCase")]
pub(super) struct ViewSuggestions {
    subjects: Vec<ViewSubject>,
}

#[derive(Serialize)]
#[serde(rename_all = "camelCase")]
struct ViewSubject {
    name: String,
    uri: Url,
    range: tower_lsp::lsp_types::Range,
    views: Vec<&'static str>,
}

/// At most this many elements are suggested, so the suggestions stay a short list of buttons.
const SUGGESTED_SUBJECTS: usize = 6;

#[derive(Deserialize)]
#[serde(rename_all = "camelCase")]
pub(super) struct ViewAddress {
    project_uri: Url,
    model_digest: String,
    view_handle: String,
}

#[derive(Deserialize)]
#[serde(rename_all = "camelCase")]
pub(super) struct ModelEditParams {
    #[serde(flatten)]
    view: ViewAddress,
    target: ViewEditTarget,
    /// Omit to prepare: the current authored text, or a refusal.
    value: Option<String>,
}

#[derive(Serialize)]
#[serde(
    tag = "state",
    rename_all = "camelCase",
    rename_all_fields = "camelCase"
)]
pub(super) enum ModelEditResult {
    Ready {
        text: String,
        document_uri: Url,
    },
    Applied {
        /// The element the edit declared, when it is named: what the view looks for next.
        #[serde(skip_serializing_if = "Option::is_none")]
        created: Option<CreatedElement>,
    },
}

#[derive(Serialize)]
#[serde(rename_all = "camelCase")]
pub(super) struct CreatedElement {
    qualified_name: String,
    location: Location,
}

#[derive(Serialize)]
pub(super) struct ModelEditAffordances {
    targets: Vec<ViewEditTarget>,
}

impl Backend {
    pub(super) async fn spec42_model_edit(
        &self,
        params: ModelEditParams,
    ) -> Result<ModelEditResult> {
        let (state, context) = self.view_context(&params.view).await?;
        let target = context.edit_target(params.target)?;
        let snapshot = ServerStateSnapshot::new(&state, false);
        let edit =
            language_service::model_editing::model_edit(&snapshot, target, params.value.as_deref())
                .map_err(edit_error)?;
        let created = edit.created.map(|created| CreatedElement {
            qualified_name: created.qualified_name,
            location: Location {
                uri: created.document,
                range: to_lsp_range(sysml_query::resolved_slice::TextRange::new(
                    created.at, created.at,
                )),
            },
        });
        if params.value.is_none() {
            return Ok(ModelEditResult::Ready {
                text: edit.current,
                document_uri: edit.document,
            });
        }
        if edit.edits.is_empty() {
            return Ok(ModelEditResult::Applied { created: None });
        }
        if !self
            .runtime_config
            .get()
            .is_some_and(|config| config.versioned_document_changes)
        {
            return Err(Error::invalid_params(
                "The editor does not support versioned document edits.",
            ));
        }
        let mut documents = BTreeMap::<String, (Url, Vec<TextEdit>)>::new();
        for edit in edit.edits {
            let uri =
                language_service::WorkspaceSnapshot::resolve_uri_for_path(&snapshot, &edit.path)
                    .ok_or_else(Error::content_modified)?;
            let entry = state.index.get(&uri).ok_or_else(Error::content_modified)?;
            if uri.scheme() != "file" || util::uri_under_any_library(&uri, &state.library_paths) {
                return Err(refusal(
                    "read-only",
                    "The edit would change a read-only file.",
                ));
            }
            // The plan is spelled against the publication's normalized text; its line breaks take
            // the document's own ending, so an edit to a CRLF file does not mix endings.
            let line_ending = entry.document.line_ending().as_str();
            let new_text = if line_ending == "\n" {
                edit.replacement
            } else {
                edit.replacement.replace('\n', line_ending)
            };
            documents
                .entry(uri.to_string())
                .or_insert_with(|| (uri.clone(), Vec::new()))
                .1
                .push(TextEdit {
                    range: to_lsp_range(edit.range),
                    new_text,
                });
        }
        let document_changes = documents
            .into_values()
            .map(|(uri, edits)| TextDocumentEdit {
                text_document: OptionalVersionedTextDocumentIdentifier {
                    version: state
                        .index
                        .get(&uri)
                        .and_then(|entry| entry.editor_version()),
                    uri,
                },
                edits: edits.into_iter().map(OneOf::Left).collect(),
            })
            .collect();
        let response = self
            .client
            .apply_edit(WorkspaceEdit {
                document_changes: Some(DocumentChanges::Edits(document_changes)),
                ..WorkspaceEdit::default()
            })
            .await?;
        if response.applied {
            Ok(ModelEditResult::Applied { created })
        } else {
            Err(refusal(
                "editor-refused",
                response.failure_reason.unwrap_or_else(|| {
                    "The editor refused the edit. Refresh the view and try again.".to_owned()
                }),
            ))
        }
    }

    pub(super) async fn spec42_model_edit_types(
        &self,
        params: ModelEditTypesParams,
    ) -> Result<ModelEditTypes> {
        let (_, context) = self.view_context(&params.view).await?;
        let publication = &context.publication;
        Ok(ModelEditTypes {
            types: publication
                .edits()
                .usage_types(params.usage.kind())
                .iter()
                .filter_map(|symbol| publication.qualified_name(*symbol).map(str::to_owned))
                .collect(),
        })
    }

    pub(super) async fn spec42_view_suggestions(
        &self,
        params: ViewSuggestionsParams,
    ) -> Result<ViewSuggestions> {
        let owner = self
            .projects
            .query_handle_for_uri(&params.project_uri, None)
            .map_err(Error::invalid_params)?;
        let state = owner.snapshot();
        require_current_analysis(&state)?;
        let subjects = tokio::task::spawn_blocking(move || {
            let snapshot = ServerStateSnapshot::new(&state, false);
            language_service::view_actions::suggested_subjects(&snapshot, SUGGESTED_SUBJECTS)
        })
        .await
        .map_err(|_| Error::internal_error())?;
        Ok(ViewSuggestions {
            subjects: subjects
                .into_iter()
                .map(|subject| ViewSubject {
                    name: subject.name,
                    uri: subject.uri,
                    range: to_lsp_range(subject.range),
                    views: subject.views,
                })
                .collect(),
        })
    }

    pub(super) async fn spec42_model_edit_affordances(
        &self,
        params: ViewAddress,
    ) -> Result<ModelEditAffordances> {
        let (state, context) = self.view_context(&params).await?;
        // Every offered target is planned and spelled, which is too much work for the runtime.
        let targets = tokio::task::spawn_blocking(move || {
            let snapshot = ServerStateSnapshot::new(&state, false);
            let cells = context.matrix.iter().flat_map(|matrix| {
                (0..matrix.rows.len()).flat_map(move |row| {
                    (0..matrix.columns.len())
                        .map(move |column| ViewEditTarget::MatrixCell { row, column })
                })
            });
            let nodes = context
                .nodes
                .iter()
                .map(|node| &node.presentation_key)
                .flat_map(|node| {
                    [
                        ViewEditTarget::RenameNode { node: node.clone() },
                        ViewEditTarget::DeleteNode { node: node.clone() },
                    ]
                    .into_iter()
                    .chain(
                        [NodeUsage::Part, NodeUsage::Port, NodeUsage::Attribute].map(|usage| {
                            ViewEditTarget::AddUsage {
                                node: node.clone(),
                                usage,
                                typed_by: None,
                            }
                        }),
                    )
                });
            let connectable = context
                .nodes
                .iter()
                .filter(|node| context.publication.edits().connectable(&node.path))
                .map(|node| ViewEditTarget::ConnectFrom {
                    node: node.presentation_key.clone(),
                })
                .collect::<Vec<_>>();
            // A view draws one element at many occurrences: each element is asked once.
            let mut fits = HashMap::new();
            let viewable = context
                .nodes
                .iter()
                .filter(|node| {
                    node.path.last().is_some_and(|element| {
                        *fits.entry(*element).or_insert_with(|| {
                            !context
                                .publication
                                .edits()
                                .view_suggestions(*element)
                                .is_empty()
                        })
                    })
                })
                .map(|node| ViewEditTarget::CreateView {
                    node: node.presentation_key.clone(),
                })
                .collect::<Vec<_>>();
            let candidates = context
                .rows
                .as_deref()
                .unwrap_or_default()
                .iter()
                .enumerate()
                .flat_map(|(row, entry)| {
                    [
                        ViewEditTarget::Name { row },
                        ViewEditTarget::ShortName { row },
                        ViewEditTarget::Documentation { row },
                        ViewEditTarget::Delete { row },
                    ]
                    .into_iter()
                    .chain(
                        entry
                            .cell_features
                            .keys()
                            .map(move |&column| ViewEditTarget::FeatureValue { row, column }),
                    )
                })
                // A table adds rows even while it has none.
                .chain(context.rows.is_some().then_some(ViewEditTarget::AddRow))
                .chain(cells)
                .chain(nodes)
                .filter_map(|target| Some((context.edit_target(target.clone()).ok()?, target)))
                .collect::<Vec<_>>();
            // One check of the sources for every target the view could offer.
            let editable = language_service::model_editing::editable_targets(
                &snapshot,
                candidates.iter().map(|(target, _)| target.clone()),
            );
            candidates
                .into_iter()
                .zip(editable)
                .filter_map(|((_, target), editable)| editable.then_some(target))
                .chain(connectable)
                .chain(viewable)
                .collect::<Vec<_>>()
        })
        .await
        .map_err(|_| Error::internal_error())?;
        Ok(ModelEditAffordances { targets })
    }

    /// The current state and what the view the client rendered addresses, provided that view was
    /// projected from the current publication.
    async fn view_context(&self, view: &ViewAddress) -> Result<(Arc<ServerState>, ViewContext)> {
        let owner = self
            .projects
            .query_handle_for_uri(&view.project_uri, None)
            .map_err(Error::invalid_params)?;
        let state = owner.snapshot();
        require_current_analysis(&state)?;
        if super::presentation::pending_outcome(&state).is_some() {
            return Err(Error::content_modified());
        }
        let publication = Arc::clone(state.session.current());
        if view.model_digest != publication.publication().model_digest().to_string() {
            return Err(Error::content_modified());
        }
        let service = Arc::clone(&self.generator_service);
        let handle = view.view_handle.clone();
        let context = tokio::task::spawn_blocking(move || {
            let model = service
                .model_for(Arc::clone(&publication))
                .map_err(Error::invalid_params)?;
            let error =
                |error: generator_api::ModelQueryError| Error::invalid_params(error.to_string());
            // A view without a table or a matrix simply addresses none.
            fn optional<T>(
                result: std::result::Result<T, generator_api::ModelQueryError>,
            ) -> Result<Option<T>> {
                match result {
                    Ok(value) => Ok(Some(value)),
                    Err(generator_api::ModelQueryError::Unsupported(_)) => Ok(None),
                    Err(other) => Err(Error::invalid_params(other.to_string())),
                }
            }
            let nodes = model.diagram_nodes(&handle).map_err(error)?;
            Ok::<_, Error>(ViewContext {
                publication,
                view: model.diagram_view_identity(&handle).map_err(error)?,
                node_keys: nodes
                    .iter()
                    .enumerate()
                    .map(|(index, node)| (node.presentation_key.clone(), index))
                    .collect(),
                nodes,
                rows: optional(model.diagram_table_rows(&handle))?,
                matrix: optional(model.diagram_matrix(&handle))?,
            })
        })
        .await
        .map_err(|_| Error::internal_error())??;
        Ok((state, context))
    }
}

/// What a rendered view addresses: its identity, its table rows and its relationship matrix.
struct ViewContext {
    publication: Arc<sysml_query::resolved_slice::PublishedModel>,
    /// `None` for a default view, which the model does not declare.
    view: Option<SymbolId>,
    nodes: Vec<generator_api::DiagramNodeAddress>,
    /// Where each node's presentation key is in `nodes`.
    node_keys: HashMap<String, usize>,
    /// `None` for a view that does not render as an element table.
    rows: Option<Box<[DiagramTableRow]>>,
    matrix: Option<generator_api::DiagramMatrix>,
}

impl ViewContext {
    /// The element a qualified name, in the form view products carry, names.
    fn resolve(&self, qualified_name: &str) -> Result<SymbolId> {
        use sysml_query::resolved_slice::{QualifiedElementReference, QualifiedReferenceOutcome};
        match self.publication.inspection().resolve_qualified_reference(
            &QualifiedElementReference {
                document: None,
                qualified_name: qualified_name.into(),
                expected_kind: None,
            },
        ) {
            QualifiedReferenceOutcome::Resolved(target) => Ok(target.identity),
            _ => Err(refusal(
                "unresolved",
                format!("`{qualified_name}` is not one element of the model."),
            )),
        }
    }

    /// The semantic target a view address names.
    fn edit_target(&self, target: ViewEditTarget) -> Result<EditTarget> {
        let path = |key: &str| {
            self.node_keys
                .get(key)
                .map(|&index| self.nodes[index].path.clone())
                .ok_or_else(|| refusal("unresolved", "The selected diagram node is unavailable."))
        };
        let node = |key: &str| {
            path(key)?
                .last()
                .copied()
                .ok_or_else(|| refusal("unresolved", "The selected diagram node is unavailable."))
        };
        match &target {
            ViewEditTarget::MatrixCell { row, column } => return self.matrix_target(*row, *column),
            ViewEditTarget::RenameNode { node: key } => return Ok(EditTarget::Name(node(key)?)),
            ViewEditTarget::ExposeElement { qualified_name } => {
                return Ok(EditTarget::AddExpose {
                    view: self.view.ok_or_else(undeclared_view)?,
                    element: self.resolve(qualified_name)?,
                });
            }
            ViewEditTarget::DeleteNode { node: key } => return Ok(EditTarget::Delete(node(key)?)),
            ViewEditTarget::Connect { from, to, typed_by } => {
                return Ok(EditTarget::Connect {
                    from: path(from)?,
                    to: path(to)?,
                    interface: typed_by
                        .as_deref()
                        .map(|name| self.resolve(name))
                        .transpose()?,
                })
            }
            ViewEditTarget::ConnectFrom { .. } => {
                return Err(refusal(
                    "unsupported",
                    "Choose the other end of the connection.",
                ))
            }
            ViewEditTarget::CreateView { .. } => {
                return Err(refusal(
                    "unsupported",
                    "Create a view with the Create View refactoring at the element's declaration.",
                ))
            }
            ViewEditTarget::AddUsage {
                node: key,
                usage,
                typed_by,
            } => {
                return Ok(EditTarget::AddUsage {
                    owner: node(key)?,
                    kind: usage.kind(),
                    typed_by: typed_by
                        .as_deref()
                        .map(|name| self.resolve(name))
                        .transpose()?,
                })
            }
            _ => {}
        }
        edit_target(self.view, self.rows.as_deref(), target)
    }

    /// A toggle of a satisfaction matrix cell: delete the one authored `satisfy` it shows, or add
    /// one where it shows none. Other relationship kinds, and cells that show a relationship
    /// that is not authored as a `satisfy`, are not toggled.
    fn matrix_target(&self, row: usize, column: usize) -> Result<EditTarget> {
        use spec42_generator_protocol::{
            DiagramMatrixRelationship, RelationshipKind, RelationshipProvenance,
        };
        let matrix = self.matrix.as_ref().ok_or_else(|| {
            refusal(
                "unresolved",
                "The selected view is not a relationship matrix.",
            )
        })?;
        if matrix.relationship != DiagramMatrixRelationship::Satisfaction {
            return Err(refusal(
                "unsupported",
                "Only satisfaction matrices can add or remove relationships.",
            ));
        }
        let (source, target) = matrix
            .ends(row, column)
            .ok_or_else(|| refusal("unresolved", "The selected matrix cell is unavailable."))?;
        let shown = matrix.relationships(row, column).collect::<Vec<_>>();
        let authored = shown
            .iter()
            .filter(|relationship| {
                relationship.kind == RelationshipKind::Satisfy
                    && relationship.provenance == RelationshipProvenance::Authored
            })
            .collect::<Vec<_>>();
        match (shown.len(), authored.as_slice()) {
            (0, _) => Ok(EditTarget::AddSatisfy {
                requirement: target,
                by: source,
            }),
            (1, [satisfy]) => Ok(EditTarget::Delete(satisfy.declaration)),
            _ => Err(refusal(
                "not-authored",
                "The cell shows a relationship that is not one authored `satisfy`. Edit it in the source.",
            )),
        }
    }
}

/// The semantic target a view address names.
fn edit_target(
    view: Option<SymbolId>,
    rows: Option<&[DiagramTableRow]>,
    target: ViewEditTarget,
) -> Result<EditTarget> {
    let row = |index: usize| {
        rows.unwrap_or_default()
            .get(index)
            .ok_or_else(|| refusal("unresolved", "The selected table row is unavailable."))
    };
    Ok(match target {
        ViewEditTarget::Name { row: index } => EditTarget::Name(row(index)?.element),
        ViewEditTarget::ShortName { row: index } => EditTarget::ShortName(row(index)?.element),
        ViewEditTarget::AddRow if rows.is_some() => EditTarget::AddRequirement {
            view: view.ok_or_else(undeclared_view)?,
        },
        ViewEditTarget::AddRow => {
            return Err(refusal(
                "unresolved",
                "The selected view is not an element table.",
            ))
        }
        ViewEditTarget::MatrixCell { .. }
        | ViewEditTarget::RenameNode { .. }
        | ViewEditTarget::ExposeElement { .. }
        | ViewEditTarget::DeleteNode { .. }
        | ViewEditTarget::Connect { .. }
        | ViewEditTarget::ConnectFrom { .. }
        | ViewEditTarget::CreateView { .. }
        | ViewEditTarget::AddUsage { .. } => {
            return Err(refusal(
                "unresolved",
                "The selected view is not a relationship matrix.",
            ))
        }
        ViewEditTarget::Delete { row: index } => EditTarget::Delete(row(index)?.element),
        ViewEditTarget::Documentation { row: index } => {
            EditTarget::Documentation(row(index)?.element)
        }
        ViewEditTarget::FeatureValue { row: index, column } => {
            let row = row(index)?;
            let feature = row.cell_features.get(&column).copied().ok_or_else(|| {
                refusal(
                    "absent",
                    "The selected cell does not show a single feature.",
                )
            })?;
            EditTarget::FeatureValue {
                owner: row.element,
                feature,
            }
        }
    })
}

/// The refusal for an edit to a default view's own declaration, which the model does not have.
fn undeclared_view() -> Error {
    refusal(
        "absent",
        "The view has no declaration in the model. Add the view to the model first.",
    )
}

fn edit_error(error: language_service::model_editing::ModelEditError) -> Error {
    if error.is_stale() {
        Error::content_modified()
    } else {
        refusal(error.code, error.message)
    }
}

/// A typed refusal: `data.code` is stable, the message is for the modeller.
fn refusal(code: &str, message: impl Into<String>) -> Error {
    let message = message.into();
    Error {
        code: ErrorCode::InvalidParams,
        data: Some(json!({ "code": code, "message": message })),
        message: message.into(),
    }
}
