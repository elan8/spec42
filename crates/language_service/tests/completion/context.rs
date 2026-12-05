use language_service::{
    completion_edit_shape, detect_completion_context, slot_type_kinds, CompletionContext,
};
use sysml_query::resolved_slice::ElementKind;

/// The kinds the type-slot rule offers after `<keyword> x :`.
fn typed_by(keyword: &str) -> Vec<ElementKind> {
    let text = format!("{keyword} x : ");
    slot_type_kinds(&sysml_query::syntax::type_slot_before(&text, text.len()).unwrap()).unwrap()
}
use sysml_query::resolved_slice::TextPosition;

#[test]
fn detects_part_type_reference_context() {
    let context = detect_completion_context("    part laptop: La");
    assert_eq!(
        context,
        CompletionContext::TypeReference {
            prefix: "La".to_string(),
            qualifier: None,
            expected_kinds: typed_by("part"),
            only_expected: true,
            creates: Some("part"),
        }
    );
}

#[test]
fn detects_port_type_reference_context() {
    let context = detect_completion_context("    port control: C");
    assert_eq!(
        context,
        CompletionContext::TypeReference {
            prefix: "C".to_string(),
            qualifier: None,
            expected_kinds: typed_by("port"),
            only_expected: true,
            creates: Some("port"),
        }
    );
}

#[test]
fn detects_attribute_type_reference_context() {
    let context = detect_completion_context("    attribute mass: M");
    assert_eq!(
        context,
        CompletionContext::TypeReference {
            prefix: "M".to_string(),
            qualifier: None,
            expected_kinds: typed_by("attribute"),
            only_expected: true,
            creates: Some("attribute"),
        }
    );
}

/// The `:` trigger character asks for a type the moment it is typed, with or without a space
/// around it; the colon is the operator, not the start of the name being completed.
#[test]
fn a_just_typed_colon_opens_a_type_reference_with_an_empty_prefix() {
    for line in [
        "    part engine:",
        "    part engine :",
        "    part engine : ",
    ] {
        assert_eq!(
            detect_completion_context(line),
            CompletionContext::TypeReference {
                prefix: String::new(),
                qualifier: None,
                expected_kinds: typed_by("part"),
                only_expected: true,
                creates: Some("part"),
            },
            "{line:?}"
        );
    }
}

#[test]
fn a_trailing_double_colon_stays_a_qualified_reference() {
    assert_eq!(
        detect_completion_context("    Pkg::"),
        CompletionContext::QualifiedReference {
            prefix: String::new(),
            qualifier: "Pkg".to_string(),
        }
    );
}

#[test]
fn detects_qualified_reference_context() {
    let context = detect_completion_context("    part laptop: Pkg::La");
    assert_eq!(
        context,
        CompletionContext::TypeReference {
            prefix: "La".to_string(),
            qualifier: Some("Pkg".to_string()),
            expected_kinds: typed_by("part"),
            only_expected: true,
            creates: Some("part"),
        }
    );
}

#[test]
fn detects_member_reference_context() {
    let context = detect_completion_context("    vehicle.eng");
    assert_eq!(
        context,
        CompletionContext::MemberReference {
            prefix: "eng".to_string(),
            receiver: "vehicle".to_string(),
        }
    );
}

#[test]
fn detects_declaration_modifier_context() {
    let context = detect_completion_context("    part ");
    assert_eq!(
        context,
        CompletionContext::DeclarationModifier {
            prefix: String::new(),
            keyword: "part".to_string(),
        }
    );
}

#[test]
fn does_not_treat_comments_as_type_context() {
    let context = detect_completion_context("// part laptop: La");
    assert_eq!(
        context,
        CompletionContext::General {
            prefix: "La".to_string(),
        }
    );
}

#[test]
fn detects_top_level_keyword_context() {
    let context = detect_completion_context("    pa");
    assert_eq!(
        context,
        CompletionContext::TopLevelKeyword {
            prefix: "pa".to_string(),
        }
    );
}

#[test]
fn replacement_range_uses_only_member_prefix() {
    let shape = completion_edit_shape(TextPosition::new(0, 11), "eng");
    assert_eq!(shape.replace_range.start, TextPosition::new(0, 8));
    assert_eq!(shape.replace_range.end, TextPosition::new(0, 11));
}

#[test]
fn replacement_range_uses_only_qualified_suffix() {
    let shape = completion_edit_shape(TextPosition::new(0, 7), "Fo");
    assert_eq!(shape.replace_range.start, TextPosition::new(0, 5));
    assert_eq!(shape.replace_range.end, TextPosition::new(0, 7));
}

#[test]
fn type_slots_offer_what_the_shared_rule_offers_for_every_usage_keyword() {
    assert_eq!(typed_by("part"), [ElementKind::PartDefinition]);
    assert_eq!(typed_by("port"), [ElementKind::PortDefinition]);
    assert_eq!(typed_by("action"), [ElementKind::ActionDefinition]);
    assert_eq!(typed_by("use case"), [ElementKind::UseCaseDefinition]);
    let attribute = typed_by("attribute");
    for kind in [
        ElementKind::AttributeDefinition,
        ElementKind::EnumerationDefinition,
        ElementKind::DataType,
    ] {
        assert!(attribute.contains(&kind), "{kind:?}");
    }
    // Past modifiers and line breaks.
    match detect_completion_context("package P {\n    abstract ref part wheel\n        : Wh") {
        CompletionContext::TypeReference {
            prefix,
            expected_kinds,
            ..
        } => {
            assert_eq!((prefix.as_str(), expected_kinds), ("Wh", typed_by("part")));
        }
        other => panic!("{other:?}"),
    }
    // A usage's `:>` names usages of its kind; a definition's names definitions.
    match detect_completion_context("    part front :> ") {
        CompletionContext::TypeReference { expected_kinds, .. } => {
            assert_eq!(expected_kinds, [ElementKind::PartUsage]);
        }
        other => panic!("{other:?}"),
    }
    match detect_completion_context("    part def Car :> ") {
        CompletionContext::TypeReference { expected_kinds, .. } => {
            assert_eq!(expected_kinds, [ElementKind::PartDefinition]);
        }
        other => panic!("{other:?}"),
    }
}
