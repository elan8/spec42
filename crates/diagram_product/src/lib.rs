//! A typed diagram view projection
//! (`DiagramViewProjection`, as served by `GeneratorModelView::diagram_view`) normalized into the
//! JSON document `diagram_draw` renders -- documents, sources and semantic references interned
//! once and referenced by index.
//!
//! This is the single implementation of the product format. Spec42's LSP (`spec42/diagram`), CLI
//! (`spec42 diagram`) and snapshot tool call it directly.

pub mod wire;

use std::collections::BTreeMap;

use serde::Serialize;
use serde_json::{json, Value};
use spec42_generator_protocol as model;

/// Version of the product format `diagram_draw` consumes.
pub const SCHEMA_VERSION: u32 = 15;

/// The file name under which generators publish the product.
pub const ARTIFACT_PATH: &str = "diagram.json";

type DocumentIndex = usize;
type SourceIndex = usize;
type ReferenceIndex = usize;
type NodeIndex = usize;

#[derive(Serialize)]
#[serde(rename_all = "camelCase")]
struct DiagramProduct<'a> {
    schema_version: u32,
    model_digest: String,
    documents: Vec<DocumentRecord>,
    sources: Vec<SourceRecord>,
    references: Vec<Value>,
    selected_view: SelectedView,
    #[serde(skip_serializing_if = "Option::is_none")]
    rendering: Option<Value>,
    #[serde(skip_serializing_if = "Option::is_none")]
    element_table: Option<wire::ElementTable>,
    #[serde(skip_serializing_if = "Option::is_none")]
    textual_notation: Option<&'a str>,
    #[serde(skip_serializing_if = "Option::is_none")]
    interconnection_metadata: Option<Value>,
    completeness: Completeness,
    projection: Value,
}

#[derive(Serialize)]
#[serde(rename_all = "camelCase")]
struct DocumentRecord {
    uri: String,
    source_domain: &'static str,
    /// `domain_rank` of the source domain, the second half of the document interning key.
    #[serde(skip)]
    domain_rank: u8,
}

#[derive(Serialize)]
struct SourceRecord {
    document: DocumentIndex,
    range: [u32; 4],
}

#[derive(Serialize)]
#[serde(rename_all = "camelCase")]
struct SelectedView {
    reference: ReferenceIndex,
    kind: &'static str,
    name: String,
    source: SourceIndex,
}

#[derive(Serialize)]
struct Completeness {
    status: &'static str,
    reasons: Vec<Value>,
}

#[derive(Clone, Debug, PartialEq, Eq, PartialOrd, Ord)]
enum ReferenceKey {
    Qualified(u8, String, String),
    Tooling(u8, String),
    Anchor(u8, String, Option<String>, String, [u32; 4]),
    Relationship(u8, String, String, String, u32),
    DefaultView(String),
}

#[derive(Clone, Debug, PartialEq, Eq, PartialOrd, Ord)]
struct SourceKey(String, [u32; 4]);

#[derive(Clone, Debug, PartialEq, Eq, PartialOrd, Ord)]
struct OccurrenceKey(Vec<ReferenceKey>);

struct NormalizedProduct {
    documents: Vec<DocumentRecord>,
    document_indexes: BTreeMap<(String, u8), DocumentIndex>,
    sources: Vec<SourceRecord>,
    source_indexes: BTreeMap<SourceKey, SourceIndex>,
    references: Vec<model::DiagramSemanticReference>,
    reference_indexes: BTreeMap<ReferenceKey, ReferenceIndex>,
    node_indexes: BTreeMap<OccurrenceKey, NodeIndex>,
}

/// The diagram product of `projection` as the bytes of `diagram.json`: pretty-printed JSON with a
/// trailing newline. The field order is part of the format, so the product is serialized from its
/// typed form (never through `serde_json::Value`, whose maps sort their keys).
pub fn diagram_product_json(projection: &model::DiagramViewProjection) -> Result<Vec<u8>, String> {
    product_json(projection, true)
}

/// The same product as [`diagram_product_json`], without indentation or the trailing newline:
/// the form for a transport such as the language server, where indentation is a large share of
/// every message and nobody reads the bytes.
pub fn diagram_product_json_compact(
    projection: &model::DiagramViewProjection,
) -> Result<Vec<u8>, String> {
    product_json(projection, false)
}

fn product_json(
    projection: &model::DiagramViewProjection,
    pretty: bool,
) -> Result<Vec<u8>, String> {
    let normalized = NormalizedProduct::new(projection)?;
    let kind = kind_id(projection.view.kind);
    let reasons = projection
        .incomplete_reasons
        .iter()
        .map(|reason| normalized.incomplete_reason(reason))
        .collect::<Result<Vec<_>, _>>()?;
    let references = normalized
        .references
        .iter()
        .map(|reference| normalized.semantic_reference(reference))
        .collect::<Result<Vec<_>, _>>()?;
    let selected_view = SelectedView {
        reference: normalized.reference(&projection.view.reference)?,
        kind,
        name: projection.view.name.clone(),
        source: normalized.source(&projection.view.source)?,
    };
    let projected = normalized.projection(projection)?;
    let rendering = projection
        .rendering
        .as_ref()
        .map(|rendering| normalized.rendering(rendering))
        .transpose()?;
    let element_table = projection
        .element_table
        .as_ref()
        .map(|table| normalized.element_table(table))
        .transpose()?;
    let interconnection_metadata = projection
        .interconnection_metadata
        .as_ref()
        .map(|metadata| normalized.metadata(metadata, &projection.edges))
        .transpose()?;
    let product = DiagramProduct {
        schema_version: SCHEMA_VERSION,
        model_digest: projection.model_digest.clone(),
        documents: normalized.documents,
        sources: normalized.sources,
        references,
        selected_view,
        rendering,
        element_table,
        textual_notation: projection.textual_notation.as_deref(),
        interconnection_metadata,
        completeness: Completeness {
            status: if reasons.is_empty() {
                "complete"
            } else {
                "incomplete"
            },
            reasons,
        },
        projection: projected,
    };
    let mut contents = if pretty {
        serde_json::to_vec_pretty(&product)
    } else {
        serde_json::to_vec(&product)
    }
    .map_err(|error| format!("could not serialize diagram product: {error}"))?;
    if pretty {
        contents.push(b'\n');
    }
    let published: wire::DiagramProduct = serde_json::from_slice(&contents).map_err(|error| {
        format!("diagram product violates the schema-{SCHEMA_VERSION} wire contract: {error}")
    })?;
    if published.schema_version != SCHEMA_VERSION {
        return Err("diagram product has an unexpected schema version".to_owned());
    }
    Ok(contents)
}

/// The relationships a product carries: the authored ones.
///
/// The projection also publishes what the library implies -- `Parts::parts` subsetting, type
/// featuring, inherited redefinitions -- for every projected element. No drawing reads those, and
/// with the references, sources and library documents they pull in they were most of a product's
/// bytes, so since schema 6 they are left to the semantic query.
fn published_relationships(
    typed: &model::DiagramViewProjection,
) -> impl Iterator<Item = &model::DiagramRelationship> {
    typed
        .relationships
        .iter()
        .filter(|relationship| relationship.provenance == model::RelationshipProvenance::Authored)
}

impl NormalizedProduct {
    fn new(typed: &model::DiagramViewProjection) -> Result<Self, String> {
        let mut presentation_keys = std::collections::BTreeSet::new();
        for element in &typed.elements {
            if element.presentation_key.is_empty()
                || !presentation_keys.insert(&element.presentation_key)
            {
                return Err(
                    "diagram presentation keys must be nonempty and unique within a projection"
                        .to_owned(),
                );
            }
        }
        let mut references = BTreeMap::<ReferenceKey, model::DiagramSemanticReference>::new();
        let mut sources = BTreeMap::<SourceKey, model::SourceReference>::new();
        collect_reference(&mut references, &typed.view.reference);
        if let Some(
            model::DiagramRendering::Supported { target, .. }
            | model::DiagramRendering::Unsupported { target, .. }
            | model::DiagramRendering::Matrix { target, .. },
        ) = &typed.rendering
        {
            collect_reference(&mut references, target);
        }
        collect_source(&mut sources, &typed.view.source);
        if let Some(table) = &typed.element_table {
            for column in &table.columns {
                if let model::DiagramTableColumn::View { view, .. } = column {
                    collect_reference(&mut references, view);
                }
            }
            for row in &table.rows {
                collect_reference(&mut references, &row.element);
                collect_source(&mut sources, &row.source);
            }
        }
        for reference in &typed.exposed_roots {
            collect_occurrence_references(&mut references, reference);
        }
        for element in &typed.elements {
            collect_reference(&mut references, &element.reference);
            match &element.typing {
                model::DiagramElementTyping::Resolved(values)
                | model::DiagramElementTyping::Partial(values) => values
                    .iter()
                    .for_each(|value| collect_reference(&mut references, &value.reference)),
                model::DiagramElementTyping::Ambiguous(values) => values
                    .iter()
                    .for_each(|value| collect_reference(&mut references, value)),
                _ => {}
            }
            if let Some(owner) = &element.owner {
                collect_occurrence_references(&mut references, owner);
            }
            collect_source(&mut sources, &element.source);
            for compartment in &element.compartments {
                for member in &compartment.members {
                    collect_occurrence_references(&mut references, member);
                }
            }
        }
        for relationship in published_relationships(typed) {
            collect_reference(&mut references, &relationship.reference);
            collect_reference(&mut references, &relationship.source_element);
            match &relationship.target {
                model::DiagramRelationshipTarget::Resolved(value) => {
                    collect_reference(&mut references, &value.reference);
                    collect_endpoint_occurrences(&mut references, &value.occurrence)
                }
                model::DiagramRelationshipTarget::Ambiguous(values) => {
                    values.iter().for_each(|value| {
                        collect_reference(&mut references, &value.reference);
                        collect_endpoint_occurrences(&mut references, &value.occurrence);
                    })
                }
                model::DiagramRelationshipTarget::Unresolved
                | model::DiagramRelationshipTarget::Unsupported => {}
            }
            if let Some(source) = &relationship.source {
                collect_source(&mut sources, source);
            }
        }
        for edge in &typed.edges {
            collect_reference(&mut references, &edge.reference);
            collect_reference(&mut references, &edge.source_element);
            collect_reference(&mut references, &edge.target_element);
            if let Some(source) = &edge.source {
                collect_source(&mut sources, source);
            }
        }
        collect_metadata_references(&mut references, &typed.metadata);
        if let Some(metadata) = &typed.interconnection_metadata {
            collect_metadata_references(&mut references, metadata);
        }
        collect_scene_sources(&mut sources, &typed.scene);
        for reason in &typed.incomplete_reasons {
            collect_reason_reference(&mut references, reason);
            if let model::DiagramIncompleteReason::UnsupportedSyntax { diagnostics } = reason {
                for diagnostic in diagnostics {
                    collect_source(&mut sources, &diagnostic.source);
                }
            }
        }
        for reference in references.values() {
            if let model::DiagramSemanticReference::SourceAnchor {
                document,
                source_domain,
                range,
                ..
            } = reference
            {
                collect_source(
                    &mut sources,
                    &model::SourceReference {
                        uri: document.clone(),
                        range: range.clone(),
                    },
                );
                let _ = source_domain;
            }
        }

        let mut documents = BTreeMap::<(String, u8), model::DiagramSourceDomain>::new();
        for reference in references.values() {
            if let Some((uri, domain)) = reference_document(reference) {
                documents.insert((uri.to_owned(), domain_rank(domain)), domain);
            }
        }
        for source in sources.values() {
            let domain = references
                .values()
                .find_map(|reference| {
                    reference_document(reference)
                        .and_then(|(uri, domain)| (uri == source.uri).then_some(domain))
                })
                .unwrap_or(model::DiagramSourceDomain::Workspace);
            documents.insert((source.uri.clone(), domain_rank(domain)), domain);
        }
        let document_indexes: BTreeMap<(String, u8), DocumentIndex> = documents
            .keys()
            .cloned()
            .enumerate()
            .map(|(index, key)| (key, index))
            .collect();
        let document_records = documents
            .into_iter()
            .map(|((uri, _), domain)| DocumentRecord {
                uri,
                source_domain: source_domain(domain),
                domain_rank: domain_rank(domain),
            })
            .collect::<Vec<_>>();

        let source_indexes = sources
            .keys()
            .cloned()
            .enumerate()
            .map(|(index, key)| (key, index))
            .collect::<BTreeMap<_, _>>();
        let source_records = sources
            .values()
            .map(|source| {
                let domain = document_records
                    .iter()
                    .find(|document| document.uri == source.uri)
                    .map(|document| document.domain_rank)
                    .ok_or_else(|| format!("source document `{}` was not interned", source.uri))?;
                let document = *document_indexes
                    .get(&(source.uri.clone(), domain))
                    .ok_or_else(|| format!("source document `{}` has no index", source.uri))?;
                Ok(SourceRecord {
                    document,
                    range: range_array(&source.range),
                })
            })
            .collect::<Result<Vec<_>, String>>()?;
        let reference_indexes = references
            .keys()
            .cloned()
            .enumerate()
            .map(|(index, key)| (key, index))
            .collect();
        let reference_values = references.into_values().collect::<Vec<_>>();
        let node_indexes = typed
            .elements
            .iter()
            .enumerate()
            .map(|(index, element)| (occurrence_key(&element.occurrence), index))
            .collect();
        Ok(Self {
            documents: document_records,
            document_indexes,
            sources: source_records,
            source_indexes,
            references: reference_values,
            reference_indexes,
            node_indexes,
        })
    }

    fn projection(&self, typed: &model::DiagramViewProjection) -> Result<Value, String> {
        Ok(json!({
            "kind": kind_id(typed.view.kind),
            "exposedRoots": typed.exposed_roots.iter().map(|value| self.node(value)).collect::<Result<Vec<_>, _>>()?,
            "nodes": typed.elements.iter().map(|value| self.element(value)).collect::<Result<Vec<_>, _>>()?,
            "relationships": published_relationships(typed).map(|value| self.relationship(value)).collect::<Result<Vec<_>, _>>()?,
            "edges": typed.edges.iter().map(|value| self.edge(value)).collect::<Result<Vec<_>, _>>()?,
            "metadata": self.metadata(&typed.metadata, &typed.edges)?,
            "scene": self.scene(&typed.scene)?,
        }))
    }

    fn scene(&self, value: &model::DiagramScene) -> Result<Value, String> {
        let marker = |kind: &'static str| json!({ "kind": kind });
        Ok(match value {
            model::DiagramScene::General => marker("general"),
            model::DiagramScene::Interconnection => marker("interconnection"),
            model::DiagramScene::ActionFlow => marker("action-flow"),
            model::DiagramScene::Sequence(scene) => json!({
                "kind": "sequence",
                "lifelines": scene.lifelines.iter().map(|value| self.node(value)).collect::<Result<Vec<_>, _>>()?,
                "messages": scene.messages.iter().map(|message| Ok(json!({
                    "node": self.node(&message.occurrence)?,
                    "label": message.label,
                    "source": sequence_endpoint(&message.source, self)?,
                    "target": sequence_endpoint(&message.target, self)?,
                    "order": match message.order {
                        model::SequenceOrder::Resolved(order) => json!({ "status": "resolved", "value": order }),
                        model::SequenceOrder::Cyclic => json!({ "status": "cyclic" }),
                        model::SequenceOrder::BlockedByCycle => json!({ "status": "blocked-by-cycle" }),
                    },
                    "provenance": provenance(&message.provenance),
                    "navigation": self.source(&message.source_reference)?,
                }))).collect::<Result<Vec<Value>, String>>()?,
            }),
            model::DiagramScene::Browser => marker("browser"),
            model::DiagramScene::Grid => marker("grid"),
            model::DiagramScene::Geometry => marker("geometry"),
            model::DiagramScene::StateTransition(scene) => {
                let vertex_indexes = scene
                    .vertices
                    .iter()
                    .enumerate()
                    .map(|(index, vertex)| (vertex.semantic_id.as_str(), index))
                    .collect::<BTreeMap<_, _>>();
                let transitions =
                    scene
                        .transitions
                        .iter()
                        .enumerate()
                        .map(|(index, transition)| {
                            let source = vertex_indexes
                                .get(transition.source.as_str())
                                .ok_or_else(|| {
                                    format!(
                                        "state transition source `{}` is not a scene vertex",
                                        transition.source
                                    )
                                })?;
                            let target = vertex_indexes
                                .get(transition.target.as_str())
                                .ok_or_else(|| {
                                    format!(
                                        "state transition target `{}` is not a scene vertex",
                                        transition.target
                                    )
                                })?;
                            Ok(json!({
                                "id": format!("transition-{index}"),
                                "label": transition.label,
                                "source": source,
                                "target": target,
                                "trigger": scene_trigger(&transition.trigger, self)?,
                                "guard": scene_feature(&transition.guard, self)?,
                                "effect": scene_feature(&transition.effect, self)?,
                                "provenance": provenance(&transition.provenance),
                                "navigation": self.source(&transition.source_reference)?,
                            }))
                        })
                        .collect::<Result<Vec<Value>, String>>()?;
                json!({
                    "kind": "state-transition",
                    "frame": scene.machine.as_ref().map(|machine| Ok::<Value, String>(json!({
                        "id": "state-machine",
                        "label": machine.label,
                        "navigation": self.source(&machine.source)?,
                    }))).transpose()?,
                    "vertices": scene.vertices.iter().enumerate().map(|(index, vertex)| Ok(json!({
                        "id": format!("state-{index}"),
                        "label": vertex.label,
                        "kind": state_vertex_kind(&vertex.kind),
                        "navigation": self.source(&vertex.source)?,
                    }))).collect::<Result<Vec<Value>, String>>()?,
                    "transitions": transitions,
                })
            }
        })
    }

    fn element(&self, value: &model::DiagramElement) -> Result<Value, String> {
        let typing = match &value.typing {
            model::DiagramElementTyping::Absent => json!({ "status": "absent" }),
            model::DiagramElementTyping::Resolved(values) => {
                json!({ "status": "resolved", "types": values.iter().map(|value| Ok(json!({ "reference": self.reference(&value.reference)?, "label": value.label }))).collect::<Result<Vec<Value>, String>>()? })
            }
            model::DiagramElementTyping::Partial(values) => {
                json!({ "status": "partial", "types": values.iter().map(|value| Ok(json!({ "reference": self.reference(&value.reference)?, "label": value.label }))).collect::<Result<Vec<Value>, String>>()? })
            }
            model::DiagramElementTyping::Ambiguous(targets) => {
                json!({ "status": "ambiguous", "candidates": targets.iter().map(|target| self.reference(target)).collect::<Result<Vec<_>, _>>()? })
            }
            model::DiagramElementTyping::Unresolved => json!({ "status": "unresolved" }),
            model::DiagramElementTyping::Unsupported => json!({ "status": "unsupported" }),
            model::DiagramElementTyping::Recovery => json!({ "status": "recovery" }),
            model::DiagramElementTyping::Incomplete => json!({ "status": "incomplete" }),
        };
        let mut node = json!({
            "reference": self.reference(&value.reference)?,
            "presentationKey": value.presentation_key,
            "metaclass": value.metaclass.as_str(),
            "notationRole": notation_role(value.notation_role),
            "name": value.name,
            "typing": typing,
            "owner": value.owner.as_ref().map(|owner| self.node(owner)).transpose()?,
            "source": self.source(&value.source)?,
            "compartments": value.compartments.iter().map(|compartment| Ok(json!({
                "kind": compartment_kind(compartment.kind),
                "provenance": compartment_provenance(compartment.provenance),
                "members": compartment.members.iter().map(|member| self.node(member)).collect::<Result<Vec<_>, _>>()?,
            }))).collect::<Result<Vec<Value>, String>>()?,
            "multiplicity": value.multiplicity.as_ref().map(multiplicity_text),
            "direction": value.direction,
            "conjugated": value.conjugated,
            "stateSubaction": value.state_subaction,
            "successionGuard": value.succession_guard,
            "featureDirection": value.feature_direction,
        });
        if let Some(text) = &value.required_constraint_text {
            node["requiredConstraintText"] = json!(text);
        }
        if let Some(text) = &value.objective_text {
            node["objective"] = json!(text);
        }
        if let Some(text) = &value.documentation {
            node["documentation"] = json!(text);
        }
        if let Some(text) = &value.action_text {
            node["actionText"] = json!(text);
        }
        Ok(node)
    }

    fn relationship(&self, value: &model::DiagramRelationship) -> Result<Value, String> {
        let target = match &value.target {
            model::DiagramRelationshipTarget::Resolved(endpoint) => match &endpoint.occurrence {
                model::DiagramEndpointOccurrence::Resolved(occurrence) => {
                    json!({ "status": "resolved", "node": self.node(occurrence)? })
                }
                model::DiagramEndpointOccurrence::Ambiguous(occurrences) => json!({
                    "status": "ambiguous",
                    "candidates": occurrences.iter().map(|value| self.node(value)).collect::<Result<Vec<_>, _>>()?
                }),
                model::DiagramEndpointOccurrence::OutsideProjection => {
                    json!({ "status": "resolved", "reference": self.reference(&endpoint.reference)? })
                }
            },
            model::DiagramRelationshipTarget::Ambiguous(values) => json!({
                "status": "ambiguous",
                "candidates": values.iter().map(|value| self.reference(&value.reference)).collect::<Result<Vec<_>, _>>()?
            }),
            model::DiagramRelationshipTarget::Unresolved => json!({ "status": "unresolved" }),
            model::DiagramRelationshipTarget::Unsupported => json!({ "status": "unsupported" }),
        };
        Ok(json!({
            "reference": self.reference(&value.reference)?,
            "source": self.node(&value.source_occurrence)?,
            "kind": value.kind.as_str(),
            "target": target,
            "provenance": provenance(&value.provenance),
            "navigation": value.source.as_ref().map(|source| self.source(source)).transpose()?,
        }))
    }

    fn edge(&self, value: &model::DiagramEdge) -> Result<Value, String> {
        Ok(json!({
            "reference": self.reference(&value.reference)?,
            "source": self.node(&value.source_occurrence)?,
            "target": self.node(&value.target_occurrence)?,
            "origin": self.node(&value.origin_occurrence)?,
            "kind": edge_kind(&value.kind),
            "provenance": provenance(&value.provenance),
            "navigation": value.source.as_ref().map(|source| self.source(source)).transpose()?,
        }))
    }

    fn metadata(
        &self,
        value: &model::DiagramViewMetadata,
        edges: &[model::DiagramEdge],
    ) -> Result<Value, String> {
        let nodes = |values: &[model::DiagramOccurrenceIdentity]| {
            values
                .iter()
                .map(|value| self.node(value))
                .collect::<Result<Vec<_>, _>>()
        };
        Ok(match value {
            model::DiagramViewMetadata::General { roots } => json!({ "roots": nodes(roots)? }),
            model::DiagramViewMetadata::Interconnection {
                parts,
                ports,
                connectors,
                port_families,
            } => {
                let types = |values: &[model::DiagramElementType]| {
                    values
                        .iter()
                        .map(|value| {
                            Ok(json!({ "reference": self.reference(&value.reference)?, "label": value.label }))
                        })
                        .collect::<Result<Vec<Value>, String>>()
                };
                let families = port_families
                    .iter()
                    .map(|family| {
                        Ok(json!({
                            "general": types(&family.general)?,
                            "types": types(&family.types)?,
                            "connectors": nodes(&family.connectors)?,
                        }))
                    })
                    .collect::<Result<Vec<Value>, String>>()?;
                json!({ "parts": nodes(parts)?, "ports": nodes(ports)?, "connectors": nodes(connectors)?, "portFamilies": families })
            }
            model::DiagramViewMetadata::ActionFlow {
                actions,
                control_nodes,
            } => json!({ "actions": nodes(actions)?, "controlNodes": nodes(control_nodes)? }),
            model::DiagramViewMetadata::StateTransition {
                states,
                initial_nodes,
                final_nodes,
            } => {
                json!({ "states": nodes(states)?, "initialNodes": nodes(initial_nodes)?, "finalNodes": nodes(final_nodes)? })
            }
            model::DiagramViewMetadata::Sequence {
                participants,
                messages,
            } => json!({ "participants": nodes(participants)?, "messages": nodes(messages)? }),
            model::DiagramViewMetadata::Browser { roots, rows } => json!({
                "roots": nodes(roots)?,
                "rows": rows.iter().map(|row| Ok(json!({
                    "node": self.node(&row.occurrence)?,
                    "key": row.key,
                    "membership": match row.membership {
                        model::DiagramMembership::Owned => "owned",
                        model::DiagramMembership::Inherited => "inherited",
                    },
                    "members": match row.members {
                        model::DiagramBrowserMembers::None => "none",
                        model::DiagramBrowserMembers::Loaded => "loaded",
                        model::DiagramBrowserMembers::Unloaded => "unloaded",
                    },
                }))).collect::<Result<Vec<Value>, String>>()?,
            }),
            model::DiagramViewMetadata::Grid {
                layout,
                rows,
                columns,
                cells,
            } => json!({
                "layout": match layout {
                    model::DiagramGridLayout::RelationshipMatrix => "relationship-matrix",
                    model::DiagramGridLayout::ElementTable => "element-table",
                },
                "rows": nodes(rows)?,
                "columns": nodes(columns)?,
                "cells": cells.iter().map(|cell| {
                    // The cell is the edge it names; its kind and navigation are the edge's.
                    edges.get(cell.edge as usize)
                        .ok_or_else(|| "grid cell names no projected edge".to_owned())?;
                    Ok(json!({
                        "row": self.node(&cell.row)?,
                        "column": self.node(&cell.column)?,
                        "edge": cell.edge,
                    }))
                }).collect::<Result<Vec<Value>, String>>()?,
            }),
            model::DiagramViewMetadata::Geometry {
                elements,
                primitives,
            } => json!({ "elements": nodes(elements)?, "primitives": nodes(primitives)? }),
        })
    }

    fn element_table(
        &self,
        table: &model::DiagramElementTable,
    ) -> Result<wire::ElementTable, String> {
        use model::DiagramTableColumn as Column;
        use wire::ElementTableColumn as Wire;
        let columns = table
            .columns
            .iter()
            .map(|column| {
                Ok(match column {
                    Column::Identifier => Wire::Identifier,
                    Column::Name => Wire::Name,
                    Column::Documentation => Wire::Documentation,
                    Column::View { view, name } => Wire::View {
                        reference: self.reference(view)?,
                        name: name.clone(),
                    },
                })
            })
            .collect::<Result<Vec<_>, String>>()?;
        let rows = table
            .rows
            .iter()
            .map(|row| {
                if row.cells.len() != columns.len() {
                    return Err("element table row has a mismatched column count".to_owned());
                }
                Ok(wire::ElementTableRow {
                    reference: self.reference(&row.element)?,
                    source: self.source(&row.source)?,
                    cells: row.cells.clone(),
                })
            })
            .collect::<Result<_, String>>()?;
        Ok(wire::ElementTable { columns, rows })
    }

    fn rendering(&self, value: &model::DiagramRendering) -> Result<Value, String> {
        Ok(match value {
            model::DiagramRendering::Supported { target, kind } => {
                json!({ "status": "supported", "target": self.reference(target)?, "kind": kind })
            }
            model::DiagramRendering::Unsupported { target, kind } => {
                json!({ "status": "unsupported", "target": self.reference(target)?, "kind": kind })
            }
            model::DiagramRendering::Matrix { target, selection } => {
                json!({ "status": "supported", "target": self.reference(target)?, "kind": "relationship-matrix", "matrix": selection })
            }
            model::DiagramRendering::Unresolved => json!({ "status": "unresolved" }),
            model::DiagramRendering::Ambiguous => json!({ "status": "ambiguous" }),
        })
    }

    fn incomplete_reason(&self, value: &model::DiagramIncompleteReason) -> Result<Value, String> {
        Ok(match value {
            model::DiagramIncompleteReason::ParseRecovery => json!({ "code": "parse-recovery" }),
            model::DiagramIncompleteReason::UnsupportedSyntax { diagnostics } => {
                json!({ "code": "unsupported-syntax", "diagnostics": diagnostics.iter().map(|diagnostic| Ok(json!({
                    "code": diagnostic.code,
                    "message": diagnostic.message,
                    "source": self.source(&diagnostic.source)?,
                }))).collect::<Result<Vec<Value>, String>>()? })
            }
            model::DiagramIncompleteReason::NonConverged => json!({ "code": "non-converged" }),
            model::DiagramIncompleteReason::ViewRenderingUnresolved => {
                json!({ "code": "view-rendering-unresolved" })
            }
            model::DiagramIncompleteReason::ViewRenderingAmbiguous => {
                json!({ "code": "view-rendering-ambiguous" })
            }
            model::DiagramIncompleteReason::ViewRenderingUnsupported => {
                json!({ "code": "view-rendering-unsupported" })
            }
            model::DiagramIncompleteReason::ExposureUnresolved { exposure } => {
                json!({ "code": "exposure-unresolved", "exposure": self.reference(exposure)? })
            }
            model::DiagramIncompleteReason::ExposureAmbiguous { exposure } => {
                json!({ "code": "exposure-ambiguous", "exposure": self.reference(exposure)? })
            }
            model::DiagramIncompleteReason::ExposureUnsupported { exposure } => {
                json!({ "code": "exposure-unsupported", "exposure": self.reference(exposure)? })
            }
            model::DiagramIncompleteReason::RelationshipUnresolved { relationship_kind } => {
                json!({ "code": "relationship-unresolved", "relationshipKind": relationship_kind })
            }
            model::DiagramIncompleteReason::RelationshipAmbiguous { relationship_kind } => {
                json!({ "code": "relationship-ambiguous", "relationshipKind": relationship_kind })
            }
            model::DiagramIncompleteReason::RelationshipUnsupported { relationship_kind } => {
                json!({ "code": "relationship-unsupported", "relationshipKind": relationship_kind })
            }
            model::DiagramIncompleteReason::ViewFilterUnresolved => {
                json!({ "code": "view-filter-unresolved" })
            }
            model::DiagramIncompleteReason::ViewFilterAmbiguous => {
                json!({ "code": "view-filter-ambiguous" })
            }
            model::DiagramIncompleteReason::ViewFilterUnsupported => {
                json!({ "code": "view-filter-unsupported" })
            }
            model::DiagramIncompleteReason::GeometryFactsUnavailable => {
                json!({ "code": "geometry-facts-unavailable" })
            }
            model::DiagramIncompleteReason::SequenceMessageEndpointOutsideLifeline => {
                json!({ "code": "sequence-message-endpoint-outside-lifeline" })
            }
            model::DiagramIncompleteReason::SequenceOrderingCycle { witness } => {
                json!({ "code": "sequence-ordering-cycle", "witness": witness.iter().map(|step| Ok(json!({
                    "source": self.node(&step.source)?, "target": self.node(&step.target)?,
                    "events": step.events.iter().map(|event| self.node(event)).collect::<Result<Vec<_>, _>>()?,
                    "provenance": provenance(&step.provenance),
                }))).collect::<Result<Vec<Value>, String>>()? })
            }
            model::DiagramIncompleteReason::SequenceContentOmitted { elements } => {
                json!({ "code": "sequence-content-omitted", "elements": elements.iter().map(|element| self.node(element)).collect::<Result<Vec<_>, _>>()? })
            }
        })
    }

    fn semantic_reference(&self, value: &model::DiagramSemanticReference) -> Result<Value, String> {
        Ok(match value {
            model::DiagramSemanticReference::Qualified {
                document,
                qualified_name,
                source_domain,
            } => json!({
                "kind": "qualified-name",
                "document": self.document(document, *source_domain)?,
                "qualifiedName": qualified_name,
            }),
            model::DiagramSemanticReference::ToolingElementId {
                element_id,
                source_domain,
            } => json!({
                "kind": "tooling-element-id",
                "elementId": element_id,
                "sourceDomain": source_domain_name(*source_domain),
            }),
            model::DiagramSemanticReference::SourceAnchor {
                document,
                owner_qualified_name,
                metaclass,
                source_domain,
                range,
            } => json!({
                "kind": "source-anchor",
                "source": self.source_key(document, range)?,
                "ownerQualifiedName": owner_qualified_name,
                "metaclass": metaclass.as_str(),
                "sourceDomain": source_domain_name(*source_domain),
            }),
            model::DiagramSemanticReference::Relationship {
                document,
                source_qualified_name,
                relationship_kind,
                ordinal,
                source_domain,
            } => json!({
                "kind": "relationship",
                "source": self.reference(&model::DiagramSemanticReference::Qualified {
                    document: document.clone(),
                    qualified_name: source_qualified_name.clone(),
                    source_domain: *source_domain,
                })?,
                "relationshipKind": relationship_kind.as_str(),
                "ordinal": ordinal,
            }),
            model::DiagramSemanticReference::DefaultView { document } => json!({
                "kind": "default-view",
                "document": self.document(document, model::DiagramSourceDomain::Workspace)?,
            }),
        })
    }

    fn document(
        &self,
        uri: &str,
        domain: model::DiagramSourceDomain,
    ) -> Result<DocumentIndex, String> {
        self.document_indexes
            .get(&(uri.to_owned(), domain_rank(domain)))
            .copied()
            .ok_or_else(|| format!("diagram document `{uri}` was not interned"))
    }

    fn source(&self, value: &model::SourceReference) -> Result<SourceIndex, String> {
        self.source_key(&value.uri, &value.range)
    }

    fn source_key(&self, uri: &str, range: &model::SourceRange) -> Result<SourceIndex, String> {
        self.source_indexes
            .get(&SourceKey(uri.to_owned(), range_array(range)))
            .copied()
            .ok_or_else(|| format!("diagram source `{uri}` was not interned"))
    }

    fn reference(&self, value: &model::DiagramSemanticReference) -> Result<ReferenceIndex, String> {
        self.reference_indexes
            .get(&reference_key(value))
            .copied()
            .ok_or_else(|| "diagram semantic reference was not interned".to_owned())
    }

    fn node(&self, value: &model::DiagramOccurrenceIdentity) -> Result<NodeIndex, String> {
        self.node_indexes
            .get(&occurrence_key(value))
            .copied()
            .ok_or_else(|| "diagram occurrence is outside the projected node set".to_owned())
    }
}

fn occurrence_key(value: &model::DiagramOccurrenceIdentity) -> OccurrenceKey {
    OccurrenceKey(value.semantic_path.iter().map(reference_key).collect())
}

fn collect_occurrence_references(
    values: &mut BTreeMap<ReferenceKey, model::DiagramSemanticReference>,
    occurrence: &model::DiagramOccurrenceIdentity,
) {
    for reference in &occurrence.semantic_path {
        collect_reference(values, reference);
    }
}

fn collect_endpoint_occurrences(
    values: &mut BTreeMap<ReferenceKey, model::DiagramSemanticReference>,
    occurrence: &model::DiagramEndpointOccurrence,
) {
    match occurrence {
        model::DiagramEndpointOccurrence::Resolved(value) => {
            collect_occurrence_references(values, value)
        }
        model::DiagramEndpointOccurrence::Ambiguous(values_to_collect) => {
            for value in values_to_collect {
                collect_occurrence_references(values, value);
            }
        }
        model::DiagramEndpointOccurrence::OutsideProjection => {}
    }
}

fn collect_reference(
    values: &mut BTreeMap<ReferenceKey, model::DiagramSemanticReference>,
    value: &model::DiagramSemanticReference,
) {
    if let model::DiagramSemanticReference::Relationship {
        document,
        source_qualified_name,
        source_domain,
        ..
    } = value
    {
        let source = model::DiagramSemanticReference::Qualified {
            document: document.clone(),
            qualified_name: source_qualified_name.clone(),
            source_domain: *source_domain,
        };
        values.entry(reference_key(&source)).or_insert(source);
    }
    values
        .entry(reference_key(value))
        .or_insert_with(|| value.clone());
}

fn collect_source(
    values: &mut BTreeMap<SourceKey, model::SourceReference>,
    value: &model::SourceReference,
) {
    values
        .entry(SourceKey(value.uri.clone(), range_array(&value.range)))
        .or_insert_with(|| value.clone());
}

fn collect_scene_sources(
    values: &mut BTreeMap<SourceKey, model::SourceReference>,
    scene: &model::DiagramScene,
) {
    if let model::DiagramScene::Sequence(scene) = scene {
        for message in &scene.messages {
            collect_source(values, &message.source_reference);
        }
        return;
    }
    let model::DiagramScene::StateTransition(scene) = scene else {
        return;
    };
    if let Some(machine) = &scene.machine {
        collect_source(values, &machine.source);
    }
    for vertex in &scene.vertices {
        collect_source(values, &vertex.source);
    }
    for transition in &scene.transitions {
        collect_source(values, &transition.source_reference);
        if let model::TransitionTrigger::Accept { source, .. } = &transition.trigger {
            collect_source(values, source);
        }
        for feature in [&transition.guard, &transition.effect] {
            if let model::ProjectionFeature::Supported { source, .. } = feature {
                collect_source(values, source);
            }
        }
    }
}

fn sequence_endpoint(
    value: &model::SequenceEndpoint,
    normalized: &NormalizedProduct,
) -> Result<Value, String> {
    Ok(match value {
        model::SequenceEndpoint::Resolved(occurrence) => {
            json!({ "status": "resolved", "lifeline": normalized.node(occurrence)? })
        }
        model::SequenceEndpoint::Ambiguous => json!({ "status": "ambiguous" }),
        model::SequenceEndpoint::Unresolved => json!({ "status": "unresolved" }),
        model::SequenceEndpoint::Unsupported => json!({ "status": "unsupported" }),
        model::SequenceEndpoint::OutsideLifeline => json!({ "status": "outside-lifeline" }),
    })
}

fn state_vertex_kind(value: &model::StateTransitionNodeKind) -> &'static str {
    match value {
        model::StateTransitionNodeKind::Initial => "initial",
        model::StateTransitionNodeKind::State => "state",
        model::StateTransitionNodeKind::Final => "final",
    }
}

fn scene_trigger(
    value: &model::TransitionTrigger,
    normalized: &NormalizedProduct,
) -> Result<Value, String> {
    Ok(match value {
        model::TransitionTrigger::None => json!({ "status": "absent" }),
        model::TransitionTrigger::Accept {
            label,
            target,
            source,
        } => json!({
            "status": "accept",
            "label": label,
            "target": target.as_ref().map(|target| json!({ "id": target.semantic_id, "label": target.label })),
            "navigation": normalized.source(source)?,
        }),
        model::TransitionTrigger::Unsupported { reason } => json!({
            "status": "unsupported",
            "code": reason.code,
            "message": reason.message,
        }),
        model::TransitionTrigger::Unresolved => json!({ "status": "unresolved" }),
        model::TransitionTrigger::Ambiguous => json!({ "status": "ambiguous" }),
    })
}

fn scene_feature(
    value: &model::ProjectionFeature,
    normalized: &NormalizedProduct,
) -> Result<Value, String> {
    Ok(match value {
        model::ProjectionFeature::Absent => json!({ "status": "absent" }),
        model::ProjectionFeature::Supported { label, source } => json!({
            "status": "supported",
            "label": label,
            "navigation": normalized.source(source)?,
        }),
        model::ProjectionFeature::Unsupported { reason } => json!({
            "status": "unsupported",
            "code": reason.code,
            "message": reason.message,
        }),
        model::ProjectionFeature::Unresolved => json!({ "status": "unresolved" }),
        model::ProjectionFeature::Ambiguous => json!({ "status": "ambiguous" }),
        model::ProjectionFeature::Recovery => json!({ "status": "recovery" }),
    })
}

fn collect_reason_reference(
    values: &mut BTreeMap<ReferenceKey, model::DiagramSemanticReference>,
    reason: &model::DiagramIncompleteReason,
) {
    match reason {
        model::DiagramIncompleteReason::ExposureUnresolved { exposure }
        | model::DiagramIncompleteReason::ExposureAmbiguous { exposure }
        | model::DiagramIncompleteReason::ExposureUnsupported { exposure } => {
            collect_reference(values, exposure)
        }
        model::DiagramIncompleteReason::SequenceOrderingCycle { witness } => {
            for step in witness {
                collect_occurrence_references(values, &step.source);
                collect_occurrence_references(values, &step.target);
                for event in &step.events {
                    collect_occurrence_references(values, event);
                }
            }
        }
        model::DiagramIncompleteReason::SequenceContentOmitted { elements } => {
            for element in elements {
                collect_occurrence_references(values, element);
            }
        }
        _ => {}
    }
}

fn collect_metadata_references(
    values: &mut BTreeMap<ReferenceKey, model::DiagramSemanticReference>,
    metadata: &model::DiagramViewMetadata,
) {
    let mut add = |occurrences: &[model::DiagramOccurrenceIdentity]| {
        occurrences
            .iter()
            .for_each(|value| collect_occurrence_references(values, value))
    };
    match metadata {
        model::DiagramViewMetadata::General { roots } => add(roots),
        model::DiagramViewMetadata::Browser { roots, rows } => {
            add(roots);
            rows.iter()
                .for_each(|row| collect_occurrence_references(values, &row.occurrence));
        }
        model::DiagramViewMetadata::Interconnection {
            parts,
            ports,
            connectors,
            port_families,
        } => {
            add(parts);
            add(ports);
            add(connectors);
            for family in port_families {
                for occurrence in &family.connectors {
                    collect_occurrence_references(values, occurrence);
                }
                for ty in family.general.iter().chain(&family.types) {
                    collect_reference(values, &ty.reference);
                }
            }
        }
        model::DiagramViewMetadata::ActionFlow {
            actions,
            control_nodes,
        } => {
            add(actions);
            add(control_nodes);
        }
        model::DiagramViewMetadata::StateTransition {
            states,
            initial_nodes,
            final_nodes,
        } => {
            add(states);
            add(initial_nodes);
            add(final_nodes);
        }
        model::DiagramViewMetadata::Sequence {
            participants,
            messages,
        } => {
            add(participants);
            add(messages);
        }
        model::DiagramViewMetadata::Grid {
            rows,
            columns,
            cells,
            ..
        } => {
            add(rows);
            add(columns);
            cells.iter().for_each(|cell| {
                collect_occurrence_references(values, &cell.row);
                collect_occurrence_references(values, &cell.column);
            });
        }
        model::DiagramViewMetadata::Geometry {
            elements,
            primitives,
        } => {
            add(elements);
            add(primitives);
        }
    }
}

fn reference_key(value: &model::DiagramSemanticReference) -> ReferenceKey {
    match value {
        model::DiagramSemanticReference::Qualified {
            document,
            qualified_name,
            source_domain,
        } => ReferenceKey::Qualified(
            domain_rank(*source_domain),
            document.clone(),
            qualified_name.clone(),
        ),
        model::DiagramSemanticReference::ToolingElementId {
            element_id,
            source_domain,
        } => ReferenceKey::Tooling(domain_rank(*source_domain), element_id.clone()),
        model::DiagramSemanticReference::SourceAnchor {
            document,
            owner_qualified_name,
            metaclass,
            source_domain,
            range,
        } => ReferenceKey::Anchor(
            domain_rank(*source_domain),
            document.clone(),
            owner_qualified_name.clone(),
            metaclass.as_str().to_owned(),
            range_array(range),
        ),
        model::DiagramSemanticReference::Relationship {
            document,
            source_qualified_name,
            relationship_kind,
            ordinal,
            source_domain,
        } => ReferenceKey::Relationship(
            domain_rank(*source_domain),
            document.clone(),
            source_qualified_name.clone(),
            relationship_kind.as_str().to_owned(),
            *ordinal,
        ),
        model::DiagramSemanticReference::DefaultView { document } => {
            ReferenceKey::DefaultView(document.clone())
        }
    }
}

fn reference_document(
    value: &model::DiagramSemanticReference,
) -> Option<(&str, model::DiagramSourceDomain)> {
    match value {
        model::DiagramSemanticReference::Qualified {
            document,
            source_domain,
            ..
        }
        | model::DiagramSemanticReference::SourceAnchor {
            document,
            source_domain,
            ..
        }
        | model::DiagramSemanticReference::Relationship {
            document,
            source_domain,
            ..
        } => Some((document, *source_domain)),
        // A default view is offered for a workspace document.
        model::DiagramSemanticReference::DefaultView { document } => {
            Some((document, model::DiagramSourceDomain::Workspace))
        }
        model::DiagramSemanticReference::ToolingElementId { .. } => None,
    }
}

fn range_array(value: &model::SourceRange) -> [u32; 4] {
    [
        value.start_line,
        value.start_character,
        value.end_line,
        value.end_character,
    ]
}

fn domain_rank(value: model::DiagramSourceDomain) -> u8 {
    match value {
        model::DiagramSourceDomain::Workspace => 0,
        model::DiagramSourceDomain::StandardLibrary => 1,
        model::DiagramSourceDomain::Library => 2,
        model::DiagramSourceDomain::External => 3,
    }
}

fn source_domain(value: model::DiagramSourceDomain) -> &'static str {
    source_domain_name(value)
}
fn source_domain_name(value: model::DiagramSourceDomain) -> &'static str {
    match value {
        model::DiagramSourceDomain::Workspace => "workspace",
        model::DiagramSourceDomain::StandardLibrary => "standard-library",
        model::DiagramSourceDomain::Library => "library",
        model::DiagramSourceDomain::External => "external",
    }
}

/// A multiplicity as SysML writes it (`[6]`, `[0..*]`, `[*]`, `[1..2]`), for a label. A single
/// bound and a range with equal bounds are the same multiplicity (KerML 8.3.4.11), written once.
fn multiplicity_text(value: &model::Multiplicity) -> String {
    let bound = |bound: &Option<String>| bound.as_deref().unwrap_or("*").to_owned();
    let (lower, upper) = (bound(&value.lower), bound(&value.upper));
    if lower == upper {
        format!("[{upper}]")
    } else {
        format!("[{lower}..{upper}]")
    }
}

fn provenance(value: &model::RelationshipProvenance) -> &'static str {
    match value {
        model::RelationshipProvenance::Authored => "authored",
        model::RelationshipProvenance::Implied => "implied",
    }
}

fn edge_kind(value: &model::DiagramEdgeKind) -> &str {
    match value {
        model::DiagramEdgeKind::Containment => "containment",
        model::DiagramEdgeKind::Connector => "connector",
        model::DiagramEdgeKind::Flow => "flow",
        model::DiagramEdgeKind::Succession => "succession",
        model::DiagramEdgeKind::Transition => "transition",
        model::DiagramEdgeKind::InitialState => "initial-state",
        model::DiagramEdgeKind::Relationship(kind) => kind.as_str(),
    }
}

fn notation_role(value: model::DiagramNotationRole) -> &'static str {
    match value {
        model::DiagramNotationRole::Definition => "definition",
        model::DiagramNotationRole::Usage => "usage",
        model::DiagramNotationRole::ReferenceUsage => "reference-usage",
        model::DiagramNotationRole::Namespace => "namespace",
        model::DiagramNotationRole::Annotation => "annotation",
        model::DiagramNotationRole::Unsupported => "unsupported",
    }
}

fn compartment_kind(value: model::DiagramCompartmentKind) -> &'static str {
    match value {
        model::DiagramCompartmentKind::Attributes => "attributes",
        model::DiagramCompartmentKind::Parts => "parts",
        model::DiagramCompartmentKind::Ports => "ports",
        model::DiagramCompartmentKind::Items => "items",
        model::DiagramCompartmentKind::Constraints => "constraints",
        model::DiagramCompartmentKind::Requirements => "requirements",
        model::DiagramCompartmentKind::Actions => "actions",
        model::DiagramCompartmentKind::States => "states",
        model::DiagramCompartmentKind::Calculations => "calculations",
        model::DiagramCompartmentKind::Connections => "connections",
        model::DiagramCompartmentKind::Interfaces => "interfaces",
        model::DiagramCompartmentKind::Occurrences => "occurrences",
    }
}

fn compartment_provenance(value: model::DiagramCompartmentProvenance) -> &'static str {
    match value {
        model::DiagramCompartmentProvenance::Direct => "direct",
        model::DiagramCompartmentProvenance::Inherited => "inherited",
    }
}

/// The product's id for a view kind (`general-view`, `action-flow-view`, ...).
pub fn kind_id(kind: model::DiagramViewKind) -> &'static str {
    match kind {
        model::DiagramViewKind::GeneralView => "general-view",
        model::DiagramViewKind::InterconnectionView => "interconnection-view",
        model::DiagramViewKind::ActionFlowView => "action-flow-view",
        model::DiagramViewKind::StateTransitionView => "state-transition-view",
        model::DiagramViewKind::SequenceView => "sequence-view",
        model::DiagramViewKind::BrowserView => "browser-view",
        model::DiagramViewKind::GridView => "grid-view",
        model::DiagramViewKind::GeometryView => "geometry-view",
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    fn qualified(name: &str) -> model::DiagramSemanticReference {
        model::DiagramSemanticReference::Qualified {
            document: "file:///workspace/model.sysml".to_owned(),
            qualified_name: name.to_owned(),
            source_domain: model::DiagramSourceDomain::Workspace,
        }
    }

    fn occurrence(name: &str) -> model::DiagramOccurrenceIdentity {
        model::DiagramOccurrenceIdentity {
            semantic_path: vec![qualified(name)],
        }
    }

    fn source(line: u32) -> model::SourceReference {
        model::SourceReference {
            uri: "file:///workspace/model.sysml".to_owned(),
            range: model::SourceRange {
                start_line: line,
                start_character: 0,
                end_line: line,
                end_character: 1,
            },
        }
    }

    fn projection(elements: Vec<model::DiagramElement>) -> model::DiagramViewProjection {
        model::DiagramViewProjection {
            schema_version: 3,
            model_digest: "blake3:model".to_owned(),
            view: model::DiagramViewSummary {
                handle: "opaque".to_owned(),
                reference: qualified("P::view"),
                kind: model::DiagramViewKind::GeneralView,
                name: "view".to_owned(),
                source: source(0),
            },
            completeness: model::ProjectionCompleteness::Complete,
            incomplete_reasons: Vec::new(),
            exposed_roots: vec![occurrence("P::root")],
            elements,
            relationships: Vec::new(),
            edges: Vec::new(),
            metadata: model::DiagramViewMetadata::General {
                roots: vec![occurrence("P::root")],
            },
            scene: model::DiagramScene::General,
            rendering: None,
            element_table: None,
            textual_notation: None,
            interconnection_metadata: None,
        }
    }

    #[test]
    fn normalization_interns_references_and_sources_once() {
        let product = projection(vec![model::DiagramElement {
            presentation_key: "p:root".to_owned(),
            occurrence: occurrence("P::root"),
            reference: qualified("P::root"),
            metaclass: model::Metaclass::PartDefinition,
            notation_role: model::DiagramNotationRole::Definition,
            name: Some("root".to_owned()),
            typing: model::DiagramElementTyping::Absent,
            owner: None,
            source: source(1),
            compartments: Vec::new(),
            multiplicity: None,
            direction: None,
            conjugated: false,
            required_constraint_text: None,
            objective_text: None,
            documentation: None,
            action_text: None,
            state_subaction: None,
            succession_guard: None,
            feature_direction: None,
        }]);
        let normalized = NormalizedProduct::new(&product).expect("normalized product");
        assert_eq!(normalized.documents.len(), 1);
        assert_eq!(normalized.sources.len(), 2);
        assert_eq!(normalized.references.len(), 2);
        assert_eq!(normalized.reference(&qualified("P::root")).unwrap(), 0);
        assert_eq!(normalized.node(&occurrence("P::root")).unwrap(), 0);
        assert_eq!(
            normalized.element(&product.elements[0]).unwrap()["notationRole"],
            "definition"
        );
        assert_eq!(
            normalized.element(&product.elements[0]).unwrap()["presentationKey"],
            "p:root"
        );
        let mut invalid = product.clone();
        invalid.elements.push(invalid.elements[0].clone());
        assert!(
            NormalizedProduct::new(&invalid).is_err(),
            "duplicate presentation identities must be rejected"
        );
        invalid.elements.pop();
        invalid.elements[0].presentation_key.clear();
        assert!(
            NormalizedProduct::new(&invalid).is_err(),
            "missing presentation identity must be rejected"
        );
    }

    #[test]
    fn reference_table_order_does_not_depend_on_node_insertion_order() {
        let element = |name: &str, line| model::DiagramElement {
            presentation_key: format!("p:{name}"),
            occurrence: occurrence(name),
            reference: qualified(name),
            metaclass: model::Metaclass::PartDefinition,
            notation_role: model::DiagramNotationRole::Definition,
            name: Some(name.to_owned()),
            typing: model::DiagramElementTyping::Absent,
            owner: None,
            source: source(line),
            compartments: Vec::new(),
            multiplicity: None,
            direction: None,
            conjugated: false,
            required_constraint_text: None,
            objective_text: None,
            documentation: None,
            action_text: None,
            state_subaction: None,
            succession_guard: None,
            feature_direction: None,
        };
        let forward =
            NormalizedProduct::new(&projection(vec![element("P::a", 1), element("P::b", 2)]))
                .unwrap();
        let reverse =
            NormalizedProduct::new(&projection(vec![element("P::b", 2), element("P::a", 1)]))
                .unwrap();
        assert_eq!(forward.reference_indexes, reverse.reference_indexes);
        assert_eq!(forward.source_indexes, reverse.source_indexes);
        assert_eq!(forward.document_indexes, reverse.document_indexes);
    }

    #[test]
    fn state_scene_serializes_vertices_and_transitions_independently_of_the_generic_graph() {
        let mut product = projection(Vec::new());
        product.view.kind = model::DiagramViewKind::StateTransitionView;
        product.exposed_roots.clear();
        product.metadata = model::DiagramViewMetadata::StateTransition {
            states: Vec::new(),
            initial_nodes: Vec::new(),
            final_nodes: Vec::new(),
        };
        product.scene = model::DiagramScene::StateTransition(model::StateTransitionScene {
            machine: Some(model::StateMachineSummary {
                semantic_id: "P::Machine".to_owned(),
                label: "Machine".to_owned(),
                source: source(1),
            }),
            vertices: vec![
                model::StateTransitionNode {
                    semantic_id: "P::Machine#initial".to_owned(),
                    label: String::new(),
                    kind: model::StateTransitionNodeKind::Initial,
                    source: source(2),
                },
                model::StateTransitionNode {
                    semantic_id: "P::Machine::idle".to_owned(),
                    label: "idle".to_owned(),
                    kind: model::StateTransitionNodeKind::State,
                    source: source(3),
                },
            ],
            transitions: vec![model::StateTransitionEdge {
                semantic_id: "P::Machine#entry".to_owned(),
                label: None,
                source: "P::Machine#initial".to_owned(),
                target: "P::Machine::idle".to_owned(),
                trigger: model::TransitionTrigger::None,
                guard: model::ProjectionFeature::Absent,
                effect: model::ProjectionFeature::Absent,
                provenance: model::RelationshipProvenance::Authored,
                source_reference: source(2),
            }],
        });
        let normalized = NormalizedProduct::new(&product).unwrap();
        let scene = normalized.projection(&product).unwrap()["scene"].clone();
        assert_eq!(scene["kind"], "state-transition");
        assert_eq!(scene["vertices"].as_array().unwrap().len(), 2);
        assert_eq!(scene["transitions"][0]["source"], 0);
        assert_eq!(scene["transitions"][0]["target"], 1);
    }

    #[test]
    fn normalized_product_scales_to_thousands_of_graph_records() {
        let elements = (0..1_000)
            .map(|index| model::DiagramElement {
                presentation_key: format!("p:{index}"),
                occurrence: occurrence(&format!("P::n{index:04}")),
                reference: qualified(&format!("P::n{index:04}")),
                metaclass: model::Metaclass::PartUsage,
                notation_role: model::DiagramNotationRole::Usage,
                name: Some(format!("n{index}")),
                typing: model::DiagramElementTyping::Absent,
                owner: None,
                source: source(index),
                compartments: Vec::new(),
                multiplicity: None,
                direction: None,
                conjugated: false,
                required_constraint_text: None,
                objective_text: None,
                documentation: None,
                action_text: None,
                state_subaction: None,
                succession_guard: None,
                feature_direction: None,
            })
            .collect::<Vec<_>>();
        let mut product = projection(elements);
        product.exposed_roots = vec![occurrence("P::n0000")];
        product.metadata = model::DiagramViewMetadata::General {
            roots: product.exposed_roots.clone(),
        };
        product.edges = (0..10_000)
            .map(|ordinal| {
                let source_index = ordinal % 1_000;
                let target_index = (ordinal + 1) % 1_000;
                model::DiagramEdge {
                    reference: model::DiagramSemanticReference::Relationship {
                        document: "file:///workspace/model.sysml".to_owned(),
                        source_qualified_name: format!("P::n{source_index:04}"),
                        relationship_kind: model::RelationshipKind::Flow,
                        ordinal,
                        source_domain: model::DiagramSourceDomain::Workspace,
                    },
                    source_element: qualified(&format!("P::n{source_index:04}")),
                    target_element: qualified(&format!("P::n{target_index:04}")),
                    source_occurrence: occurrence(&format!("P::n{source_index:04}")),
                    target_occurrence: occurrence(&format!("P::n{target_index:04}")),
                    origin_occurrence: occurrence(&format!("P::n{source_index:04}")),
                    kind: model::DiagramEdgeKind::Flow,
                    provenance: model::RelationshipProvenance::Authored,
                    source: None,
                }
            })
            .collect();
        let normalized = NormalizedProduct::new(&product).expect("large normalized product");
        let projection = normalized
            .projection(&product)
            .expect("large graph projection");
        let references = normalized
            .references
            .iter()
            .map(|reference| normalized.semantic_reference(reference))
            .collect::<Result<Vec<_>, _>>()
            .expect("large reference table");
        let bytes = serde_json::to_vec(&(references, projection)).expect("large JSON");
        assert_eq!(normalized.documents.len(), 1);
        assert_eq!(normalized.node_indexes.len(), 1_000);
        assert_eq!(normalized.reference_indexes.len(), 11_001);
        assert!(
            bytes.len() < 2_500_000,
            "normalized graph was {} bytes",
            bytes.len()
        );
    }
}
