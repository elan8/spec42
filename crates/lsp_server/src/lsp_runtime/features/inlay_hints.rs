//! Standard LSP presentation of settled evaluation and typing queries.

use std::collections::BTreeSet;

use sysml_query::resolved_slice::{
    ContextualEvaluationOutcome, EffectiveName, EffectiveTypeOrigin, ElementKind, EvaluatedScalar,
    EvaluationState, PublishedModel, QueryAnswer, RelationshipOutcome, RelationshipProvenance,
    SymbolEntry, TextPosition, TextRange,
};
use tower_lsp::lsp_types::{InlayHint, InlayHintKind, InlayHintLabel, Position, Range, Url};

use crate::common::{text_span::to_core_range, util::normalize_file_uri};
use crate::session::state::{InlayHintSettings, ServerState};

pub(crate) fn inlay_hint(
    state: &ServerState,
    uri: Url,
    range: Range,
    settings: InlayHintSettings,
) -> Vec<InlayHint> {
    let mut hints = Vec::new();
    // The handler answers pending analysis with ContentModified, which the client retries,
    // so the editor keeps the hints it shows rather than clearing them on every keystroke.
    if !settings.evaluated_values && !settings.implicit_types {
        return hints;
    }
    let uri = normalize_file_uri(&uri);
    let (Some(current), Some(published)) = (state.index.get(&uri), state.published_index.get(&uri))
    else {
        return hints;
    };
    if current.document.digest() != published.document.digest() {
        return hints;
    }
    let model = state.published_model();
    let QueryAnswer::Resolved(symbols) = model.inspection().document_symbols(uri.as_str()).answer
    else {
        return hints;
    };
    let range = to_core_range(range);
    for symbol in symbols.iter() {
        let anchor = symbol.location.range.end;
        let usage = symbol.kind.conforms_to(ElementKind::Usage);
        if settings.implicit_types && usage && in_range(range, anchor) {
            if let Some(label) = implicit_type_label(model, symbol) {
                hints.push(hint(anchor, label, Some(InlayHintKind::TYPE), false));
            }
        }
        if !settings.evaluated_values {
            continue;
        }
        if symbol.kind.conforms_to(ElementKind::Feature)
            && symbol.declaration_range.start <= range.end
            && symbol.declaration_range.end >= range.start
        {
            if let Some(value) = authored_value_hint(model, symbol, range) {
                hints.push(value);
            }
        }
        if usage && in_range(range, anchor) {
            hints.extend(inherited_value_hints(model, symbol));
        }
    }
    hints.sort_by_key(|hint| hint.position);
    hints
}

fn implicit_type_label(model: &PublishedModel, symbol: &SymbolEntry) -> Option<String> {
    let QueryAnswer::Resolved(details) = model.inspection().element_details(symbol.identity).answer
    else {
        return None;
    };
    if details.typing.outcome != RelationshipOutcome::NotApplicable
        || details.effective_typing.outcome != RelationshipOutcome::Resolved
    {
        return None;
    }
    let names = details
        .effective_typing
        .types
        .iter()
        .filter(|ty| {
            ty.provenance == RelationshipProvenance::Authored
                && matches!(ty.origin, EffectiveTypeOrigin::Inherited(_))
        })
        .map(|ty| ty.element.name.as_deref())
        .collect::<Option<Vec<_>>>()?;
    (!names.is_empty()).then(|| format!(": {}", names.join(", ")))
}

fn authored_value_hint(
    model: &PublishedModel,
    symbol: &SymbolEntry,
    range: TextRange,
) -> Option<InlayHint> {
    let QueryAnswer::Resolved(evaluation) = model.evaluation().evaluate(symbol.identity).answer
    else {
        return None;
    };
    let label = value_label(&evaluation.state, evaluation.resolved_unit.is_some())?;
    let end = evaluation.authored_value_range?.end;
    in_range(range, end).then(|| hint(end, format!("⇒ {label}"), None, true))
}

fn inherited_value_hints(model: &PublishedModel, usage: &SymbolEntry) -> Vec<InlayHint> {
    let QueryAnswer::Resolved(evaluations) = model
        .evaluation()
        .contextual_evaluations(usage.identity)
        .answer
    else {
        return Vec::new();
    };
    let inspection = model.inspection();
    let mut seen = BTreeSet::new();
    evaluations
        .iter()
        .filter_map(|evaluation| {
            let ContextualEvaluationOutcome::Resolved(state) = &evaluation.outcome else {
                return None;
            };
            let label = value_label(state, evaluation.resolved_unit.is_some())?;
            let QueryAnswer::Resolved(authored) =
                inspection.inspect(evaluation.authored_element).answer
            else {
                return None;
            };
            // A computed value written in this usage already has a hint at its expression.
            if authored.owner == Some(usage.identity) {
                return None;
            }
            authored.value?;
            let QueryAnswer::Resolved(identification) = inspection
                .effective_identification(evaluation.effective_element)
                .answer
            else {
                return None;
            };
            let EffectiveName::Resolved(name) = identification.name else {
                return None;
            };
            seen.insert(evaluation.effective_element).then(|| {
                hint(
                    usage.location.range.end,
                    format!("{name} ⇒ {label}"),
                    None,
                    true,
                )
            })
        })
        .collect()
}

fn value_label(state: &EvaluationState, resolved_unit: bool) -> Option<String> {
    match state {
        EvaluationState::Evaluated(EvaluatedScalar::Quantity { .. }) if !resolved_unit => None,
        EvaluationState::Evaluated(value) => Some(scalar_label(value)),
        _ => None,
    }
}

/// A value as Spec42 shows one everywhere: see `EvaluatedScalar::display_text`.
fn scalar_label(value: &EvaluatedScalar) -> String {
    value.display_text()
}

/// Whether `position` lies in the requested range, its end included: a hint anchored at the end
/// of the last visible line belongs to that line.
fn in_range(range: TextRange, position: TextPosition) -> bool {
    range.start <= position && position <= range.end
}

fn hint(
    position: TextPosition,
    label: String,
    kind: Option<InlayHintKind>,
    padding_left: bool,
) -> InlayHint {
    InlayHint {
        position: Position::new(position.line, position.character),
        label: InlayHintLabel::String(label),
        kind,
        text_edits: None,
        tooltip: None,
        padding_left: Some(padding_left),
        padding_right: None,
        data: None,
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn a_hint_at_the_end_of_the_requested_range_is_in_it() {
        let range = TextRange::new(TextPosition::new(1, 0), TextPosition::new(4, 10));
        assert!(in_range(range, TextPosition::new(4, 10)));
        assert!(!in_range(range, TextPosition::new(4, 11)));
    }
}
