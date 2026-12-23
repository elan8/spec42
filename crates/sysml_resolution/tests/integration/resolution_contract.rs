//! Contract tests for the resolution phase, driven through the crate's public
//! `build()` / `PublishedResolution` surface. Relocated verbatim from the inline
//! `#[cfg(test)]` modules of `src/lib.rs` and `src/model.rs`.

#![allow(clippy::too_many_lines)]

#[allow(unused_imports)]
use crate::common::*;
#[allow(unused_imports)]
use sysml_resolution::*;

/// Supplemental parity check for the owning construction paths. Detailed body and hop
/// semantics are pinned by the contextual_inherited_expressions and connector_complete_paths
/// standalone snapshots.
#[test]
fn contextual_expressions_and_connector_paths_have_seeded_schedule_parity() {
    const LIBRARY: &str = "package L {
        port def Port;
        part def Pump { port outlet : Port; }
        part def Base {
            attribute mass;
            attribute limit = 100;
            constraint budget { mass <= limit }
            part left : Pump;
            part right : Pump;
            connect left.outlet to right.outlet;
        }
    }";
    const WORKSPACE: &str = "package W {
        part def Derived :> L::Base {
            attribute :>> limit = 200;
            connect left.outlet to right.outlet;
        }
        part instance : Derived;
    }";
    let library_input = || {
        SourceInput::new(
            "memory://library.sysml",
            LIBRARY.into(),
            SourceKind::StandardLibrary,
        )
    };
    let workspace_input = || {
        SourceInput::new(
            "memory://workspace.sysml",
            WORKSPACE.into(),
            SourceKind::Workspace,
        )
    };
    let library = std::sync::Arc::new(build_library_stratum(vec![library_input()]).unwrap());
    let cold = build(
        BuildRequest::new(
            vec![library_input(), workspace_input()],
            ConstructionSchedule::Sequential,
            "parity-v1",
        )
        .unwrap(),
    )
    .unwrap();
    let answers = |published: &PublishedResolution| {
        let budget = identity_of(published, "memory://library.sysml", "L::Base::budget");
        let context = identity_of(published, "memory://workspace.sysml", "W::instance");
        let base = identity_of(published, "memory://workspace.sysml", "W::Derived");
        (
            settled(published.contextual_expression(budget, context)),
            settled(published.connections(base)),
        )
    };
    let expected = answers(&cold);
    assert!(matches!(
        &expected.0,
        ContextualExpressionOutcome::Resolved(_)
    ));
    assert!(!expected.1.connectors.is_empty());
    for schedule in [
        ConstructionSchedule::Sequential,
        ConstructionSchedule::Parallel,
    ] {
        let seeded = build(
            BuildRequest::with_library(
                vec![workspace_input()],
                schedule,
                "parity-v1",
                std::sync::Arc::clone(&library),
            )
            .unwrap(),
        )
        .unwrap();
        let unseeded = build(
            BuildRequest::new(
                vec![library_input(), workspace_input()],
                schedule,
                "parity-v1",
            )
            .unwrap(),
        )
        .unwrap();
        assert_eq!(answers(&seeded), expected);
        assert_eq!(answers(&unseeded), expected);
    }
}

/// An enumeration literal owns the members and documentation authored in its body.
///
/// `EnumeratedValue.body` is a full `PartUsageBody`, the same shape `lower_part_usage` walks,
/// so its members go through the same `lower_part_usage_body_element`. Before it was walked, a
/// literal's redefinitions and its own doc comment were both unreachable -- the per-literal
/// half of the old Gap 56.
#[test]
fn enumeration_literal_bodies_publish_their_members_and_documentation() {
    let output = build_semantic_sexpr(
        "package Demo {\n\
         \tattribute def Level {\n\
         \t\tattribute code : String;\n\
         \t}\n\
         \tenum def Kind specializes Level {\n\
         \t\tsecret {\n\
         \t\t\tdoc /* The secret level. */\n\
         \t\t\t:>> code = \"secr\";\n\
         \t\t}\n\
         \t}\n\
         }\n",
    );
    // The doc comment is the literal's own Documentation element, owned by the literal.
    let documentation = output
        .lines()
        .find(|line| {
            line.contains("(named (kind enum-literal) (name \"secret\"))")
                && line.contains("(kind documentation)")
        })
        .unwrap_or_else(|| panic!("no documentation owned by the enum literal, got:\n{output}"));
    assert!(
        documentation.contains("(documentation (doc (text \"The secret level. \")))"),
        "expected the literal to publish its own doc comment, got:\n{documentation}"
    );
    assert!(
        output.contains("(named (kind enum-literal) (name \"secret\"))"),
        "expected the literal to own the members authored in its body, got:\n{output}"
    );
    assert!(
        output.contains("(redefinition (reference \"code\"))"),
        "expected the literal body's `:>>` redefinition to reach the model, got:\n{output}"
    );
}

/// The authored value spelling on a requirement subject and an enumeration literal.
///
/// `SubjectDecl.value` became a `FeatureValue` and `EnumeratedValue` gained one, so both can
/// record `=`/`:=`/`default` through the same `record_feature_value` every sibling usage
/// already calls. The canonical value Expression and result are constructed even where this
/// declaration-specific lowering path does not yet classify the expression's operands.
#[test]
fn subjects_and_enumeration_literals_record_their_authored_value() {
    let subject = build_semantic_sexpr(
        "package Demo {\n\tpart def Vehicle;\n\tpart v : Vehicle;\n\trequirement def R {\n\t\tsubject s = v;\n\t}\n}\n",
    );
    let line = subject
        .lines()
        .find(|line| {
            line.contains("(qualified-name \"Demo::R::s\")") && line.contains("(declaration ")
        })
        .unwrap_or_else(|| panic!("no subject declaration, got:\n{subject}"));
    assert!(
        line.contains("(feature-value (kind bind)"),
        "expected the subject to record its `=` spelling, got:\n{line}"
    );

    let literal =
        build_semantic_sexpr("package Demo {\n\tenum def E {\n\t\tenum red = 1;\n\t}\n}\n");
    let line = literal
        .lines()
        .find(|line| {
            line.contains("(qualified-name \"Demo::E::red\")") && line.contains("(declaration ")
        })
        .unwrap_or_else(|| panic!("no enum literal declaration, got:\n{literal}"));
    assert!(
        line.contains("(feature-value (kind bind)"),
        "expected the enumeration literal to record its `=` spelling, got:\n{line}"
    );
}

/// `abstract` on a connection-like definition is published, and exempts its end count.
///
/// The four connection-like definitions gained a `definition_prefix` upstream. Until they
/// did, `structural.rs`'s "an abstract declaration is deliberately incomplete" guard could
/// never fire for them, so an abstract declaration authoring one end was reported as an
/// incomplete end pair. Both halves are asserted here: the modifier reaches the model, and
/// the diagnostic it suppresses is gone.
#[test]
fn abstract_connection_like_definitions_publish_the_modifier_and_skip_the_end_guard() {
    for (label, source, qualified_name) in [
        (
            "connection def",
            "package Demo {\n\tabstract connection def C {\n\t\tend a;\n\t}\n}\n",
            "Demo::C",
        ),
        (
            "flow def",
            "package Demo {\n\tabstract flow def F {\n\t\tend a;\n\t}\n}\n",
            "Demo::F",
        ),
        (
            "allocation def",
            "package Demo {\n\tabstract allocation def A {\n\t\tend a;\n\t}\n}\n",
            "Demo::A",
        ),
        (
            "interface def",
            "package Demo {\n\tabstract interface def I {\n\t\tend a;\n\t}\n}\n",
            "Demo::I",
        ),
    ] {
        let output = build_semantic_sexpr(source);
        let expected = format!("(qualified-name \"{qualified_name}\")");
        let line = output
            .lines()
            .find(|line| line.contains(&expected) && line.contains("(declaration "))
            .unwrap_or_else(|| panic!("no declaration for {label}, got:\n{output}"));
        assert!(
            line.contains("(modifiers abstract)"),
            "expected {label} to publish (modifiers abstract), got:\n{line}"
        );

        let diagnostics = build_diagnostics_sexpr(source);
        assert!(
            !diagnostics.contains("incomplete_connection_like_end_pair"),
            "expected abstract {label} to be exempt from the end-pair guard, got:\n{diagnostics}"
        );
    }

    // The guard still fires when the declaration is not abstract -- both sides of the rule.
    let concrete =
        build_diagnostics_sexpr("package Demo {\n\tconnection def C {\n\t\tend a;\n\t}\n}\n");
    assert!(
        concrete.contains("incomplete_connection_like_end_pair"),
        "expected a concrete one-ended connection def to still be reported, got:\n{concrete}"
    );
}

/// Every declaration kind whose parser node gained a `multiplicity` field publishes it.
///
/// Five lowerings passed no `multiplicity` because their nodes genuinely had no such field.
/// Upstream brought all five to sibling parity, and each carried a comment asserting the
/// absence that had become false.
#[test]
fn every_multiplicity_carrying_declaration_publishes_it() {
    for (label, source, qualified_name, bounds) in [
        (
            "attribute def",
            "package Demo {\n\tattribute def A[2];\n}\n",
            "Demo::A",
            "(multiplicity (lower 2) (upper 2))",
        ),
        (
            "constraint usage",
            "package Demo {\n\tconstraint c[3];\n}\n",
            "Demo::c",
            "(multiplicity (lower 3) (upper 3))",
        ),
        (
            "requirement usage",
            "package Demo {\n\trequirement r[4];\n}\n",
            "Demo::r",
            "(multiplicity (lower 4) (upper 4))",
        ),
        (
            "calc usage",
            "package Demo {\n\tcalc c1[5];\n}\n",
            "Demo::c1",
            "(multiplicity (lower 5) (upper 5))",
        ),
        (
            "requirement actor",
            "package Demo {\n\trequirement def R {\n\t\tactor a : Person[6];\n\t}\n}\n",
            "Demo::R::a",
            "(multiplicity (lower 6) (upper 6))",
        ),
    ] {
        let output = build_semantic_sexpr(source);
        let expected = format!("(qualified-name \"{qualified_name}\")");
        let line = output
            .lines()
            .find(|line| line.contains(&expected) && line.contains("(declaration "))
            .unwrap_or_else(|| panic!("no declaration for {label}, got:\n{output}"));
        assert!(
            line.contains(bounds),
            "expected {label} to publish {bounds}, got:\n{line}"
        );
    }
}

/// Every declaration kind whose parser node carries a `short_name` publishes it.
///
/// Nine lowerings dropped the `<short>` spelling even though their nodes had the field. The
/// corpus never exercises these seven keywords with a short name, so `spec42-snapshot` cannot
/// pin them and this table is the only coverage.
#[test]
fn every_short_name_carrying_declaration_publishes_it() {
    for (label, source, qualified_name, short_name) in [
        (
            "action usage",
            "package Demo {\n\taction <a> act;\n}\n",
            "Demo::act",
            "a",
        ),
        (
            "occurrence usage",
            "package Demo {\n\toccurrence <o> occ;\n}\n",
            "Demo::occ",
            "o",
        ),
        (
            "constraint usage",
            "package Demo {\n\tconstraint <c> con;\n}\n",
            "Demo::con",
            "c",
        ),
        (
            "ref declaration",
            "package Demo {\n\tref <r> refUsage;\n}\n",
            "Demo::refUsage",
            "r",
        ),
        (
            "return declaration",
            "package Demo {\n\tcalc def C {\n\t\treturn <r> res : Boolean;\n\t}\n}\n",
            "Demo::C::res",
            "r",
        ),
        (
            "view usage",
            "package Demo {\n\tview <v> viewUsage;\n}\n",
            "Demo::viewUsage",
            "v",
        ),
        (
            "subject declaration",
            "package Demo {\n\trequirement def R {\n\t\tsubject <s> subj;\n\t}\n}\n",
            "Demo::R::subj",
            "s",
        ),
        (
            "end declaration",
            "package Demo {\n\tconnection def C {\n\t\tend <e> source;\n\t\tend <t> target;\n\t}\n}\n",
            "Demo::C::source",
            "e",
        ),
        (
            "enumerated value",
            "package Demo {\n\tenum def E {\n\t\tenum <r> red;\n\t}\n}\n",
            "Demo::E::red",
            "r",
        ),
        (
            "use case usage",
            // `UseCaseUsage` had no `short_name` field in the parser AST at all until this fix
            // (sysml-v2-parser#144) -- a different, more severe gap than the other rows here,
            // whose nodes already carried the field but whose lowering dropped it.
            "package Demo {\n\tuse case <u> uc;\n}\n",
            "Demo::uc",
            "u",
        ),
        (
            "verification usage",
            "package Demo {\n\tverification def VD;\n\tverification <v> ver : VD;\n}\n",
            "Demo::ver",
            "v",
        ),
        (
            "verification usage in a part body",
            "package Demo {\n\tverification def VD;\n\tpart def P {\n\t\tverification <v> ver : VD;\n\t}\n}\n",
            "Demo::P::ver",
            "v",
        ),
        (
            "analysis usage",
            "package Demo {\n\tanalysis <a> ana;\n}\n",
            "Demo::ana",
            "a",
        ),
        (
            "case usage",
            "package Demo {\n\tcase <c> cs;\n}\n",
            "Demo::cs",
            "c",
        ),
        (
            "concern usage",
            "package Demo {\n\tconcern <c> conc;\n}\n",
            "Demo::conc",
            "c",
        ),
        (
            "concern definition",
            "package Demo {\n\tconcern def <c> Conc;\n}\n",
            "Demo::Conc",
            "c",
        ),
        (
            "state usage",
            "package Demo {\n\tstate <s> st;\n}\n",
            "Demo::st",
            "s",
        ),
        (
            "exhibit state",
            "package Demo {\n\tpart def P {\n\t\texhibit state <x> ex;\n\t}\n}\n",
            "Demo::P::ex",
            "x",
        ),
        (
            "viewpoint usage",
            "package Demo {\n\tviewpoint <v> vp;\n}\n",
            "Demo::vp",
            "v",
        ),
        (
            "rendering usage",
            "package Demo {\n\trendering <r> rn;\n}\n",
            "Demo::rn",
            "r",
        ),
        (
            "enumeration usage",
            "package Demo {\n\tenum def E { e1; }\n\tpart def P {\n\t\tenum <e> en : E;\n\t}\n}\n",
            "Demo::P::en",
            "e",
        ),
        (
            "allocation usage",
            "package Demo {\n\tallocation def A;\n\tallocation <a> al : A;\n}\n",
            "Demo::al",
            "a",
        ),
        (
            "interface usage",
            "package Demo {\n\tinterface def I;\n\tpart def P {\n\t\tinterface <i> ifc : I;\n\t}\n}\n",
            "Demo::P::ifc",
            "i",
        ),
        (
            "metadata usage in a part body",
            "package Demo {\n\tmetadata def M;\n\tpart def P {\n\t\tmetadata <m> md : M;\n\t}\n}\n",
            "Demo::P::md",
            "m",
        ),
        (
            "assert constraint",
            "package Demo {\n\tpart def P {\n\t\tassert constraint <c> ac;\n\t}\n}\n",
            "Demo::P::ac",
            "c",
        ),
        (
            "succession usage",
            "package Demo {\n\tpart def P {\n\t\taction s1;\n\t\taction s2;\n\t\tsuccession <s> sc first s1 then s2;\n\t}\n}\n",
            "Demo::P::sc",
            "s",
        ),
        (
            "binding connector",
            "package Demo {\n\tpart def P {\n\t\tpart a;\n\t\tpart b;\n\t\tbinding <b> bd bind a = b;\n\t}\n}\n",
            "Demo::P::bd",
            "b",
        ),
        (
            "transition usage",
            "package Demo {\n\tstate def S {\n\t\tstate s1;\n\t\tstate s2;\n\t\ttransition <t> tr first s1 then s2;\n\t}\n}\n",
            "Demo::S::tr",
            "t",
        ),
        (
            "directed parameter",
            "package Demo {\n\taction def A {\n\t\tin <x> inp;\n\t}\n}\n",
            "Demo::A::inp",
            "x",
        ),
        (
            "stakeholder declaration",
            "package Demo {\n\tpart def T;\n\trequirement def R {\n\t\tstakeholder <s> sh : T;\n\t}\n}\n",
            "Demo::R::sh",
            "s",
        ),
        (
            "concern usage in a part definition body",
            "package Demo {\n\tconcern def C;\n\tpart def P {\n\t\tconcern <c> conc : C;\n\t}\n}\n",
            "Demo::P::conc",
            "c",
        ),
        (
            "concern usage in a part usage body",
            "package Demo {\n\tconcern def C;\n\tpart p {\n\t\tconcern <c> conc : C;\n\t}\n}\n",
            "Demo::p::conc",
            "c",
        ),
        (
            "case usage in a part usage body",
            "package Demo {\n\tcase def K;\n\tpart p {\n\t\tcase <k> cs : K;\n\t}\n}\n",
            "Demo::p::cs",
            "k",
        ),
        (
            "return ref",
            "package Demo {\n\tuse case def U {\n\t\treturn ref <r> res { }\n\t}\n}\n",
            "Demo::U::res",
            "r",
        ),
        (
            "dependency",
            "package Demo {\n\tpart def A;\n\tpart def B;\n\tdependency <d> dep from A to B;\n}\n",
            "Demo::dep",
            "d",
        ),
    ] {
        let output = build_semantic_sexpr(source);
        let expected = format!("(qualified-name \"{qualified_name}\")");
        let fact = format!("(short-name \"{short_name}\")");
        let line = output
            .lines()
            .find(|line| line.contains(&expected) && line.contains("(declaration "))
            .unwrap_or_else(|| panic!("no declaration for {label}, got:\n{output}"));
        assert!(
            line.contains(&fact),
            "expected {label} to publish {fact}, got:\n{line}"
        );
    }
}

#[test]
fn a_declared_short_name_is_a_namespace_relative_resolution_name() {
    let output = build_semantic_sexpr(
        "package Demo {\n\
         \tattribute <isq> quantities {\n\
         \t\tattribute L = 1;\n\
         \t}\n\
         \tattribute x = isq.L;\n\
         }\n",
    );
    assert!(
        output.contains(
            "(authored-target \"isq::L\")\n      (outcome (status resolved) (target (node \
             (document \"memory://test/enum.sysml\") (qualified-name \
             \"Demo::quantities::L\")))))"
        ),
        "expected the declared short name `isq` to resolve as an alias for `quantities`, \
         got:\n{output}"
    );
}

#[test]
fn attribute_typed_by_an_enum_def_resolves_its_feature_typing_reference() {
    let output = build_semantic_sexpr(
        "package Demo {\n\
         \tenum def StatusKind {\n\
         \t\tenum approved;\n\
         \t}\n\
         \tattribute def Holder {\n\
         \t\tattribute status : StatusKind;\n\
         \t}\n\
         }\n",
    );
    assert!(
        output.contains(
            "(kind featureTyping) (ordinal 0))\n      (authored-target \"StatusKind\")\n      (outcome (status resolved) (target (node (document \"memory://test/enum.sysml\") (qualified-name \"Demo::StatusKind\"))))"
        ),
        "expected the attribute's featureTyping reference to StatusKind to resolve, got:\n{output}"
    );
}

#[test]
fn enum_def_specializing_another_enum_def_resolves_its_subclassification_reference() {
    let output = build_semantic_sexpr(
        "package Demo {\n\
         \tenum def Base {\n\
         \t\tenum on;\n\
         \t}\n\
         \tenum def Derived :> Base;\n\
         }\n",
    );
    assert!(
        output.contains(
            "(kind specialization) (source (node (document \"memory://test/enum.sysml\") (qualified-name \"Demo::Derived\"))) (target (node (document \"memory://test/enum.sysml\") (qualified-name \"Demo::Base\")))"
        ),
        "expected Derived's specialization of Base to resolve, got:\n{output}"
    );
}

#[test]
fn requirement_def_specializing_another_requirement_def_resolves_its_subclassification_reference() {
    let output = build_semantic_sexpr(
        "package Demo {\n\
         \trequirement def Base;\n\
         \trequirement def Derived :> Base;\n\
         }\n",
    );
    assert!(
        output.contains(
            "(kind specialization) (source (node (document \"memory://test/enum.sysml\") (qualified-name \"Demo::Derived\"))) (target (node (document \"memory://test/enum.sysml\") (qualified-name \"Demo::Base\")))"
        ),
        "expected Derived's specialization of Base to resolve, got:\n{output}"
    );
}

#[test]
fn requirement_usage_typed_by_a_requirement_def_resolves_its_feature_typing_reference() {
    let output = build_semantic_sexpr(
        "package Demo {\n\
         \trequirement def MassRequirement;\n\
         \tpart def Vehicle {\n\
         \t\trequirement massReq : MassRequirement;\n\
         \t}\n\
         }\n",
    );
    assert!(
        output.contains(
            "(kind featureTyping) (ordinal 0))\n      (authored-target \"MassRequirement\")\n      (outcome (status resolved) (target (node (document \"memory://test/enum.sysml\") (qualified-name \"Demo::MassRequirement\"))))"
        ),
        "expected the requirement usage's featureTyping reference to MassRequirement to resolve, got:\n{output}"
    );
}

#[test]
fn port_def_specializing_another_port_def_resolves_its_specialization_reference() {
    let output = build_semantic_sexpr(
        "package Demo {\n\
         \tport def Base;\n\
         \tport def Derived :> Base;\n\
         }\n",
    );
    assert!(
        output.contains(
            "(kind specialization) (source (node (document \"memory://test/enum.sysml\") (qualified-name \"Demo::Derived\"))) (target (node (document \"memory://test/enum.sysml\") (qualified-name \"Demo::Base\")))"
        ),
        "expected Derived's specialization of Base to resolve, got:\n{output}"
    );
}

#[test]
fn connection_def_specializing_another_connection_def_resolves_its_specialization_reference() {
    let output = build_semantic_sexpr(
        "package Demo {\n\
         \tconnection def Base;\n\
         \tconnection def Derived :> Base;\n\
         }\n",
    );
    assert!(
        output.contains(
            "(kind specialization) (source (node (document \"memory://test/enum.sysml\") (qualified-name \"Demo::Derived\"))) (target (node (document \"memory://test/enum.sysml\") (qualified-name \"Demo::Base\")))"
        ),
        "expected Derived's specialization of Base to resolve, got:\n{output}"
    );
}

#[test]
fn connector_end_dotted_member_access_resolves_through_its_bases_type() {
    let output = build_semantic_sexpr(
        "package Demo {\n\
         \tpart def T {\n\
         \t\tpart bead;\n\
         \t}\n\
         \tconnection def C;\n\
         \tpart t : T;\n\
         \tpart d2;\n\
         \tconnection bus : C connect t.bead to d2;\n\
         }\n",
    );
    assert!(
        output.contains(
            "(kind memberAccessOperand) (ordinal 0))\n      (authored-target \"t::bead\")\n      (outcome (status resolved) (target (node (document \"memory://test/enum.sysml\") (qualified-name \"Demo::T::bead\")))))"
        ),
        "expected t.bead to resolve to T's owned `bead` member, got:\n{output}"
    );
}

#[test]
fn attribute_default_value_dotted_member_access_resolves_through_its_bases_type() {
    let output = build_semantic_sexpr(
        "package Demo {\n\
         \tpart def F {\n\
         \t\tattribute a;\n\
         \t}\n\
         \tpart f : F;\n\
         \tattribute g = f.a;\n\
         }\n",
    );
    assert!(
        output.contains(
            "(kind memberAccessOperand) (ordinal 0))\n      (authored-target \"f::a\")\n      (outcome (status resolved) (target (node (document \"memory://test/enum.sysml\") (qualified-name \"Demo::F::a\")))))"
        ),
        "expected f.a to resolve to F's owned `a` member, got:\n{output}"
    );
}

#[test]
fn attribute_default_value_dotted_member_access_chain_resolves_through_multiple_hops() {
    let output = build_semantic_sexpr(
        "package Demo {\n\
         \tpart def C3 {\n\
         \t\tattribute z;\n\
         \t}\n\
         \tpart def B3 {\n\
         \t\tpart c : C3;\n\
         \t}\n\
         \tpart def A3 {\n\
         \t\tpart b : B3;\n\
         \t}\n\
         \tpart a : A3;\n\
         \tattribute g = a.b.c.z;\n\
         }\n",
    );
    assert!(
        output.contains(
            "(kind memberAccessOperand) (ordinal 0))\n      (authored-target \"a::b::c::z\")\n      (outcome (status resolved) (target (node (document \"memory://test/enum.sysml\") (qualified-name \"Demo::C3::z\")))))"
        ),
        "expected the a.b.c.z chain to resolve through three hops to C3's owned `z` member, got:\n{output}"
    );
}

#[test]
fn attribute_default_value_member_access_through_type_check_cast_resolves_through_the_operand() {
    let output = build_semantic_sexpr(
        "package Demo {\n\
         \tpart def F {\n\
         \t\tattribute a;\n\
         \t}\n\
         \tpart f : F;\n\
         \tattribute g = (f as F).a;\n\
         }\n",
    );
    assert!(
        output.contains(
            "(kind memberAccessOperand) (ordinal 0))\n      (authored-target \"f::a\")\n      (outcome (status resolved) (target (node (document \"memory://test/enum.sysml\") (qualified-name \"Demo::F::a\")))))"
        ),
        "expected the TypeCheck cast wrapping f to be transparent, resolving (f as F).a exactly \
         like the uncast f.a case, got:\n{output}"
    );
}

#[test]
fn attribute_default_value_member_access_through_parenthesized_base_resolves_through_the_operand() {
    let output = build_semantic_sexpr(
        "package Demo {\n\
         \tpart def F {\n\
         \t\tattribute a;\n\
         \t}\n\
         \tpart f : F;\n\
         \tattribute g = (f).a;\n\
         }\n",
    );
    assert!(
        output.contains(
            "(kind memberAccessOperand) (ordinal 0))\n      (authored-target \"f::a\")\n      (outcome (status resolved) (target (node (document \"memory://test/enum.sysml\") (qualified-name \"Demo::F::a\")))))"
        ),
        "expected the redundant parentheses around f to be transparent, resolving (f).a exactly \
         like the unparenthesized f.a case, got:\n{output}"
    );
}

#[test]
fn interface_def_specializing_another_interface_def_resolves_its_specialization_reference() {
    let output = build_semantic_sexpr(
        "package Demo {\n\
         \tinterface def Base;\n\
         \tinterface def Derived :> Base;\n\
         }\n",
    );
    assert!(
        output.contains(
            "(kind specialization) (source (node (document \"memory://test/enum.sysml\") (qualified-name \"Demo::Derived\"))) (target (node (document \"memory://test/enum.sysml\") (qualified-name \"Demo::Base\")))"
        ),
        "expected Derived's specialization of Base to resolve, got:\n{output}"
    );
}

#[test]
fn view_def_specializing_another_view_def_resolves_its_specialization_reference() {
    let output = build_semantic_sexpr(
        "package Demo {\n\
         \tview def Base;\n\
         \tview def Derived :> Base;\n\
         }\n",
    );
    assert!(
        output.contains(
            "(kind specialization) (source (node (document \"memory://test/enum.sysml\") (qualified-name \"Demo::Derived\"))) (target (node (document \"memory://test/enum.sysml\") (qualified-name \"Demo::Base\")))"
        ),
        "expected Derived's specialization of Base to resolve, got:\n{output}"
    );
}

#[test]
fn constraint_def_specializing_another_constraint_def_resolves_its_specialization_reference() {
    let output = build_semantic_sexpr(
        "package Demo {\n\
         \tconstraint def Base;\n\
         \tconstraint def Derived :> Base;\n\
         }\n",
    );
    assert!(
        output.contains(
            "(kind specialization) (source (node (document \"memory://test/enum.sysml\") (qualified-name \"Demo::Derived\"))) (target (node (document \"memory://test/enum.sysml\") (qualified-name \"Demo::Base\")))"
        ),
        "expected Derived's specialization of Base to resolve, got:\n{output}"
    );
}

#[test]
fn constraint_usage_typed_by_a_constraint_def_resolves() {
    // planning/UPSTREAM_PARSER_GAPS.md #4 was resolved upstream in `0757de13`: `ConstraintUsage` now
    // carries `subsets`/`redefines` fields.
    let output = build_semantic_sexpr(
        "package Demo {\n\
         \tconstraint def C;\n\
         \tconstraint c : C;\n\
         }\n",
    );
    assert!(
        output.contains("(qualified-name \"Demo::c\"))) (kind constraint)"),
        "expected constraint c to lower to a declaration with kind constraint, got:\n{output}"
    );
    assert!(
        output.contains(
            "(kind typing) (source (node (document \"memory://test/enum.sysml\") (qualified-name \"Demo::c\")))"
        ) && output.contains(
            "(target (node (document \"memory://test/enum.sysml\") (qualified-name \"Demo::C\")))"
        ),
        "expected c's featureTyping of C to resolve, got:\n{output}"
    );
}

#[test]
fn constraint_usage_subsetting_another_constraint_usage_resolves() {
    let output = build_semantic_sexpr(
        "package Demo {\n\
         \tconstraint baseConstraint;\n\
         \tconstraint derivedConstraint :> baseConstraint;\n\
         }\n",
    );
    assert!(
        output.contains("(qualified-name \"Demo::derivedConstraint\"))) (kind constraint)"),
        "expected a constraint usage declaration, got:\n{output}"
    );
    assert!(
        output.contains(
            "(kind subsetting) (source (node (document \"memory://test/enum.sysml\") (qualified-name \"Demo::derivedConstraint\")))"
        ),
        "expected derivedConstraint's subsetting of baseConstraint to resolve, got:\n{output}"
    );
}

#[test]
fn constraint_comparison_expression_resolves_both_operands() {
    let output = build_semantic_sexpr(
        "package Demo {\n\
         \tattribute x : ScalarValues::Integer;\n\
         \tattribute y : ScalarValues::Integer;\n\
         \tconstraint def C { x > y }\n\
         }\n",
    );
    assert!(
        output.contains(
            "(kind expressionOperand) (ordinal 0))\n      (authored-target \"x\")\n      (outcome (status resolved) (target (node (document \"memory://test/enum.sysml\") (qualified-name \"Demo::x\")))))"
        ),
        "expected x to resolve as an expressionOperand reference, got:\n{output}"
    );
    assert!(
        output.contains(
            "(kind expressionOperand) (ordinal 1))\n      (authored-target \"y\")\n      (outcome (status resolved) (target (node (document \"memory://test/enum.sysml\") (qualified-name \"Demo::y\")))))"
        ),
        "expected y to resolve as an expressionOperand reference, got:\n{output}"
    );
}

#[test]
fn assert_constraint_operand_resolves_to_sibling_declaration() {
    let output = build_semantic_sexpr(
        "package Demo {\n\
         \tpart def P {\n\
         \t\tattribute x : ScalarValues::Integer;\n\
         \t\tattribute y : ScalarValues::Integer;\n\
         \t\tassert constraint { x > y }\n\
         \t}\n\
         }\n",
    );
    assert!(
        output.contains(
            "(kind expressionOperand) (ordinal 0))\n      (authored-target \"x\")\n      (outcome (status resolved) (target (node (document \"memory://test/enum.sysml\") (qualified-name \"Demo::P::x\")))))"
        ),
        "expected x to resolve to the sibling attribute declaration, got:\n{output}"
    );
    assert!(
        output.contains(
            "(kind expressionOperand) (ordinal 1))\n      (authored-target \"y\")\n      (outcome (status resolved) (target (node (document \"memory://test/enum.sysml\") (qualified-name \"Demo::P::y\")))))"
        ),
        "expected y to resolve to the sibling attribute declaration, got:\n{output}"
    );
}

#[test]
fn assert_constraint_typed_reference_form_resolves_its_type() {
    let output = build_semantic_sexpr(
        "package Demo {\n\
         \tconstraint def MassConstraint;\n\
         \tpart def P {\n\
         \t\tassert constraint massConstraint : MassConstraint;\n\
         \t}\n\
         }\n",
    );
    assert!(
        output.contains(
            "(kind featureTyping) (ordinal 0))\n      (authored-target \"MassConstraint\")\n      (outcome (status resolved) (target (node (document \"memory://test/enum.sysml\") (qualified-name \"Demo::MassConstraint\")))))"
        ),
        "expected `assert constraint massConstraint : MassConstraint;` to resolve its type \
         reference through the shared FeatureTyping fixed point, got:\n{output}"
    );
}

#[test]
fn constraint_collection_op_arrow_invocation_resolves_base_and_argument_operands() {
    // `x->excludes(y)` (KerML `->` collection-operator invocation, e.g.
    // `derivedRequirements->excludes(originalRequirement)` in the Systems Library). The base
    // (`x`) and the argument (`y`) are both plain feature references and resolve exactly like
    // `Expression::Invocation`'s operands; the operator name (`excludes`) itself is a fixed
    // `CollectionOperator` enum value with no `QualifiedReferenceId` in the parser AST, so it
    // is never pushed as a reference.
    let output = build_semantic_sexpr(
        "package Demo {\n\
         \tpart def P {\n\
         \t\tattribute x : ScalarValues::Integer;\n\
         \t\tattribute y : ScalarValues::Integer;\n\
         \t\tassert constraint { x->excludes(y) }\n\
         \t}\n\
         }\n",
    );
    assert!(
        output.contains(
            "(kind expressionOperand) (ordinal 0))\n      (authored-target \"x\")\n      (outcome (status resolved) (target (node (document \"memory://test/enum.sysml\") (qualified-name \"Demo::P::x\")))))"
        ),
        "expected `x` (the collection-op base) to resolve to the sibling attribute \
         declaration, got:\n{output}"
    );
    assert!(
        output.contains(
            "(kind expressionOperand) (ordinal 1))\n      (authored-target \"y\")\n      (outcome (status resolved) (target (node (document \"memory://test/enum.sysml\") (qualified-name \"Demo::P::y\")))))"
        ),
        "expected `y` (the collection-op argument) to resolve to the sibling attribute \
         declaration, got:\n{output}"
    );
}

#[test]
fn redefinition_value_with_a_qualified_reference_is_pushed_and_classified() {
    // The exact `enum_status_redefinition.md` shape (`attribute :>> status =
    // RequirementStatusKind::approved;`): the `= RequirementStatusKind::approved` value
    // portion publishes an `ExpressionOperand` reference (the shared lookup every
    // constraint/calc operand reference already uses) sourced at the redefining attribute's
    // own anonymous declaration, and -- since the multi-segment qualified-path lookup bug
    // fixed alongside this test -- now resolves to the enum literal, exactly as the same
    // qualified name would resolve if used as e.g. a `FeatureTyping` target.
    let output = build_semantic_sexpr(
        "package Demo {\n\
         \tenum def RequirementStatusKind {\n\
         \t\tenum approved;\n\
         \t}\n\
         \trequirement def Base {\n\
         \t\tattribute status : RequirementStatusKind;\n\
         \t}\n\
         \trequirement def Derived :> Base {\n\
         \t\tattribute :>> status = RequirementStatusKind::approved;\n\
         \t}\n\
         }\n",
    );
    assert!(
        output.contains(
            "(authored-target \"RequirementStatusKind::approved\")\n      (outcome (status \
             resolved) (target (node (document \"memory://test/enum.sysml\") \
             (qualified-name \"Demo::RequirementStatusKind::approved\")))))"
        ),
        "expected the redefinition value `RequirementStatusKind::approved` to resolve its \
         ExpressionOperand reference to the enum literal, got:\n{output}"
    );
}

#[test]
fn multi_segment_qualified_expression_operand_resolves_through_nested_namespaces() {
    // Regression for the qualified-path `ExpressionOperand` lookup bug: `resolve_reference`'s
    // multi-segment segment loop was reading `exported_names` (the cross-file import
    // propagation index, which treats a member owned by a non-Package/LibraryPackage
    // namespace as private by KerML's default-visibility rule) instead of `direct_names` (the
    // unfiltered index every other same-scope qualified traversal -- e.g. usage-typing
    // redefinition targets -- reads from). A three-segment qualified name reaching through two
    // nested non-Package namespaces (`Outer::Inner::member`, `Inner` owned by `Outer`, not by
    // a package) now resolves, matching how `Outer::Inner` alone already resolved as e.g. a
    // `FeatureTyping` target.
    let output = build_semantic_sexpr(
        "package Demo {\n\
         \tpart def Outer {\n\
         \t\tpart def Inner {\n\
         \t\t\tattribute member = 5;\n\
         \t\t}\n\
         \t}\n\
         \tattribute x = Outer::Inner::member;\n\
         }\n",
    );
    assert!(
        output.contains(
            "(authored-target \"Outer::Inner::member\")\n      (outcome (status resolved) \
             (target (node (document \"memory://test/enum.sysml\") (qualified-name \
             \"Demo::Outer::Inner::member\")))))"
        ),
        "expected the three-segment qualified name `Outer::Inner::member` to resolve its \
         ExpressionOperand reference to the nested attribute, got:\n{output}"
    );
}

#[test]
fn qualified_relationship_target_traverses_an_intermediate_features_effective_type() {
    let output = build_semantic_sexpr(
        "package Demo {\n\
         \tpart def Face {\n\
         \t\tref edges;\n\
         \t}\n\
         \tpart def Shape {\n\
         \t\tpart faces : Face;\n\
         \t}\n\
         \tpart def Derived :> Shape {\n\
         \t\tpart :>> faces {\n\
         \t\t\tref :>> Shape::faces::edges;\n\
         \t\t}\n\
         \t}\n\
         }\n",
    );
    assert!(
        output.contains(
            "(authored-target \"Shape::faces::edges\")\n      (outcome (status resolved) (target \
             (node (document \"memory://test/enum.sysml\") (qualified-name \
             \"Demo::Face::edges\")))))"
        ),
        "expected qualified traversal through `Shape::faces` to use `faces`' effective `Face` \
         member scope, got:\n{output}"
    );
}

#[test]
fn qualified_inherited_member_hides_the_feature_it_redefines() {
    let output = build_semantic_sexpr(
        "package Demo {\n\
         \tassoc BinaryLink {\n\
         \t\tend feature source;\n\
         \t}\n\
         \tassoc Transfer :> BinaryLink {\n\
         \t\tend feature source redefines BinaryLink::source;\n\
         \t}\n\
         \tassoc Message :> Transfer;\n\
         \tassoc Flow :> Message {\n\
         \t\tend feature source redefines Message::source;\n\
         \t}\n\
         }\n",
    );
    assert!(
        output.contains(
            "(authored-target \"Message::source\")\n      (outcome (status resolved) (target (node \
             (document \"memory://test/enum.sysml\") (qualified-name \
             \"Demo::Transfer::source\")))))"
        ),
        "expected `Transfer::source` to hide the `BinaryLink::source` it redefines in \
         `Message`'s inherited member scope, got:\n{output}"
    );
}

/// KerML 8.3.1.8 removes redefined Features from a Type's inheritedMemberships. Projecting a
/// Feature's effective Type into its local member scope must preserve that same visible-membership
/// set rather than reintroducing a shadowed ancestor alongside the redefining Feature.
#[test]
fn effective_type_scope_excludes_a_member_shadowed_by_an_owned_redefinition() {
    let output = build_semantic_sexpr(
        "package Demo {\n\
         \tclass Base { feature self; }\n\
         \tclass Derived :> Base { feature self redefines Base::self; }\n\
         \tfeature holder : Derived { feature selected default self; }\n\
         }\n",
    );
    assert!(
        output.contains(
            "(authored-target \"self\")\n      (outcome (status resolved) (target (node \
             (document \"memory://test/enum.sysml\") (qualified-name \
             \"Demo::Derived::self\")))))"
        ),
        "expected the effective Type's owned `self` to hide the redefined `Base::self`, got:\n\
         {output}"
    );
}

/// KerML 8.3.1.8 defines every owned Specialization general as a supertype. In particular, a
/// Subsetting makes members owned by the subsetted Feature inherited members of the subsetting
/// Feature; carrying only its effective FeatureTyping loses this scope.
#[test]
fn a_subsetting_feature_inherits_members_owned_by_the_subsetted_feature() {
    let output = build_semantic_sexpr(
        "package Demo {\n\
         \tclass Context {\n\
         \t\tfeature general { feature nested; }\n\
         \t\tfeature specific subsets general { feature selected subsets nested; }\n\
         \t}\n\
         }\n",
    );
    assert!(
        output.contains(
            "(authored-target \"nested\")\n      (outcome (status resolved) (target (node \
             (document \"memory://test/enum.sysml\") (qualified-name \
             \"Demo::Context::general::nested\")))))"
        ),
        "expected the subsetted Feature's owned member to be inherited, got:\n{output}"
    );
}

#[test]
fn parameter_default_value_with_member_access_resolves() {
    // The `out v_out : SpeedValue = vel.v;` shape deferred by `494b0ba6`: the parameter
    // default value now resolves its `vel.v` member-access operand through the exact same
    // pipeline `ReturnDecl::value` already used (bd50fccd precedent).
    let output = build_semantic_sexpr(
        "package Demo {\n\
         \taction def Calc {\n\
         \t\tattribute vel;\n\
         \t\tout v_out = vel.v;\n\
         \t}\n\
         }\n",
    );
    assert!(
        output.contains("(memberAccessOperand (reference \"vel::v\"))"),
        "expected `out v_out = vel.v;`'s parameter default value to resolve `vel.v` as a \
         memberAccessOperand reference, got:\n{output}"
    );
}

#[test]
fn concern_usage_typed_by_a_concern_def_resolves() {
    let output = build_semantic_sexpr(
        "package Demo {\n\
         \tconcern def C;\n\
         \tconcern c : C;\n\
         }\n",
    );
    assert!(
        output.contains("(qualified-name \"Demo::c\"))) (kind concern)"),
        "expected concern c to lower to a declaration with kind concern, got:\n{output}"
    );
    assert!(
        output.contains(
            "(kind typing) (source (node (document \"memory://test/enum.sysml\") (qualified-name \"Demo::c\")))"
        ) && output.contains(
            "(target (node (document \"memory://test/enum.sysml\") (qualified-name \"Demo::C\")))"
        ),
        "expected c's featureTyping of C to resolve, got:\n{output}"
    );
}

#[test]
fn concern_usage_subsetting_another_concern_usage_resolves() {
    let output = build_semantic_sexpr(
        "package Demo {\n\
         \tconcern baseConcern;\n\
         \tconcern derivedConcern :> baseConcern;\n\
         }\n",
    );
    assert!(
        output.contains("(qualified-name \"Demo::derivedConcern\"))) (kind concern)"),
        "expected a concern usage declaration, got:\n{output}"
    );
    assert!(
        output.contains(
            "(kind subsetting) (source (node (document \"memory://test/enum.sysml\") (qualified-name \"Demo::derivedConcern\")))"
        ),
        "expected derivedConcern's subsetting of baseConcern to resolve, got:\n{output}"
    );
}

#[test]
fn calc_def_specializing_another_calc_def_resolves_its_specialization_reference() {
    let output = build_semantic_sexpr(
        "package Demo {\n\
         \tpart def P {\n\
         \t\tcalc def Base;\n\
         \t\tcalc def Derived :> Base;\n\
         \t}\n\
         }\n",
    );
    assert!(
        output.contains(
            "(kind specialization) (source (node (document \"memory://test/enum.sysml\") (qualified-name \"Demo::P::Derived\"))) (target (node (document \"memory://test/enum.sysml\") (qualified-name \"Demo::P::Base\")))"
        ),
        "expected Derived's specialization of Base to resolve, got:\n{output}"
    );
}

#[test]
fn calc_usage_typed_by_a_calc_def_resolves() {
    let output = build_semantic_sexpr(
        "package Demo {\n\
         \tpart def P {\n\
         \t\tcalc def Calc;\n\
         \t\tcalc c : Calc;\n\
         \t}\n\
         }\n",
    );
    assert!(
        output.contains("(qualified-name \"Demo::P::c\"))) (kind calc)"),
        "expected calc c to lower to a declaration with kind calc, got:\n{output}"
    );
    assert!(
        output.contains(
            "(kind typing) (source (node (document \"memory://test/enum.sysml\") (qualified-name \"Demo::P::c\")))"
        ) && output.contains(
            "(target (node (document \"memory://test/enum.sysml\") (qualified-name \"Demo::P::Calc\")))"
        ),
        "expected c's featureTyping of Calc to resolve, got:\n{output}"
    );
}

#[test]
fn view_usage_typed_by_a_view_def_resolves() {
    // planning/UPSTREAM_PARSER_GAPS.md #8 was resolved upstream in `0757de13`: `ViewUsage` now carries
    // a `subsets` field, so `view` usage lowering is no longer deferred.
    let output = build_semantic_sexpr(
        "package Demo {\n\
         \tview def V;\n\
         \tview v : V;\n\
         }\n",
    );
    assert!(
        output.contains("(qualified-name \"Demo::V\"))) (kind view-def)"),
        "expected view def V to still lower to a declaration, got:\n{output}"
    );
    assert!(
        output.contains("(qualified-name \"Demo::v\"))) (kind view)"),
        "expected view v to lower to a declaration with kind view, got:\n{output}"
    );
    assert!(
        output.contains(
            "(kind typing) (source (node (document \"memory://test/enum.sysml\") (qualified-name \"Demo::v\")))"
        ) && output.contains(
            "(target (node (document \"memory://test/enum.sysml\") (qualified-name \"Demo::V\")))"
        ),
        "expected v's featureTyping of V to resolve, got:\n{output}"
    );
}

#[test]
fn view_usage_subsetting_another_view_usage_resolves() {
    let output = build_semantic_sexpr(
        "package Demo {\n\
         \tview baseView;\n\
         \tview derivedView :> baseView;\n\
         }\n",
    );
    assert!(
        output.contains("(qualified-name \"Demo::derivedView\"))) (kind view)"),
        "expected a view usage declaration, got:\n{output}"
    );
    assert!(
        output.contains(
            "(kind subsetting) (source (node (document \"memory://test/enum.sysml\") (qualified-name \"Demo::derivedView\")))"
        ),
        "expected derivedView's subsetting of baseView to resolve, got:\n{output}"
    );
}

#[test]
fn rendering_usage_typed_and_subsetting_resolve() {
    // planning/UPSTREAM_PARSER_GAPS.md #26 was resolved upstream in `cb026cd`: `RenderingUsage` now
    // carries `subsets`/`redefines` fields (full parity with `ViewUsage`), so package-level
    // `rendering` usage lowering (previously unconditionally `unsupported_package_member`) is
    // no longer deferred.
    let output = build_semantic_sexpr(
        "package Demo {\n\
         \trendering def R;\n\
         \trendering renderings : R;\n\
         \trendering asTree : R :> renderings;\n\
         }\n",
    );
    assert!(
        output.contains("(qualified-name \"Demo::asTree\"))) (kind rendering)"),
        "expected a rendering usage declaration, got:\n{output}"
    );
    assert!(
        output.contains(
            "(kind typing) (source (node (document \"memory://test/enum.sysml\") (qualified-name \"Demo::asTree\")))"
        ) && output.contains(
            "(target (node (document \"memory://test/enum.sysml\") (qualified-name \"Demo::R\")))"
        ),
        "expected asTree's featureTyping of R to resolve, got:\n{output}"
    );
    assert!(
        output.contains(
            "(kind subsetting) (source (node (document \"memory://test/enum.sysml\") (qualified-name \"Demo::asTree\"))) (target (node (document \"memory://test/enum.sysml\") (qualified-name \"Demo::renderings\")))"
        ),
        "expected asTree's subsetting of renderings to resolve, got:\n{output}"
    );
}

#[test]
fn use_case_usage_and_verification_case_usage_at_package_scope_resolve() {
    // `UseCaseUsage`/`VerificationCaseUsage` were previously unconditionally
    // `unsupported_package_member` at package scope even for the plain `use case <name> :
    // <Type> { ... }` header shape, which needs no multiplicity field (still missing
    // upstream, planning/UPSTREAM_PARSER_GAPS.md Gap 53).
    let output = build_semantic_sexpr(
        "package Demo {\n\
         \tuse case def UC;\n\
         \tuse case uc : UC;\n\
         \tverification def V;\n\
         \tverification v : V;\n\
         }\n",
    );
    assert!(
        output.contains("(qualified-name \"Demo::uc\"))) (kind use-case)"),
        "expected a use case usage declaration, got:\n{output}"
    );
    assert!(
        output.contains("(qualified-name \"Demo::v\"))) (kind verification)"),
        "expected a verification case usage declaration, got:\n{output}"
    );
    assert!(
        output.contains(
            "(kind typing) (source (node (document \"memory://test/enum.sysml\") (qualified-name \"Demo::uc\")))"
        ) && output.contains(
            "(target (node (document \"memory://test/enum.sysml\") (qualified-name \"Demo::UC\")))"
        ),
        "expected uc's featureTyping of UC to resolve, got:\n{output}"
    );
}

#[test]
fn viewpoint_usage_at_package_scope_resolves() {
    // `ViewpointUsage` was previously unconditionally `unsupported_package_member`. Only the
    // plain `viewpoint <name>[: <Type>]` header shape lowers: its `subsets`/`redefines`
    // clauses now parse but are not lowered yet (see `lower_viewpoint_usage`).
    let output = build_semantic_sexpr(
        "package Demo {\n\
         \tviewpoint def VP;\n\
         \tviewpoint vp : VP;\n\
         }\n",
    );
    assert!(
        output.contains("(qualified-name \"Demo::vp\"))) (kind viewpoint)"),
        "expected a viewpoint usage declaration, got:\n{output}"
    );
    assert!(
        output.contains(
            "(kind typing) (source (node (document \"memory://test/enum.sysml\") (qualified-name \"Demo::vp\")))"
        ) && output.contains(
            "(target (node (document \"memory://test/enum.sysml\") (qualified-name \"Demo::VP\")))"
        ),
        "expected vp's featureTyping of VP to resolve, got:\n{output}"
    );
}

#[test]
fn interface_usage_declaration_typed_by_an_interface_def_resolves() {
    // planning/UPSTREAM_PARSER_GAPS.md #6 was resolved upstream in `0757de13`: all three
    // `InterfaceUsage` variants now carry `subsets`/`redefines` fields. Nested in a `part def`
    // body: `part/body.rs` tries `interface_usage` before `interface_def_required`, so a bare
    // `interface i : I;` (no `connect`) unambiguously parses as `InterfaceUsage::Declaration`
    // there, unlike at package level where `interface_def` (optional `def`) is tried first.
    let output = build_semantic_sexpr(
        "package Demo {\n\
         \tinterface def I;\n\
         \tpart def P {\n\
         \t\tinterface i : I;\n\
         \t}\n\
         }\n",
    );
    assert!(
        output.contains("(qualified-name \"Demo::I\"))) (kind interface-def)"),
        "expected interface def I to lower to a declaration, got:\n{output}"
    );
    assert!(
        output.contains("(qualified-name \"Demo::P::i\"))) (kind interface)"),
        "expected interface i to lower to a declaration with kind interface, got:\n{output}"
    );
    assert!(
        output.contains(
            "(kind typing) (source (node (document \"memory://test/enum.sysml\") (qualified-name \"Demo::P::i\")))"
        ) && output.contains(
            "(target (node (document \"memory://test/enum.sysml\") (qualified-name \"Demo::I\")))"
        ),
        "expected i's featureTyping of I to resolve, got:\n{output}"
    );
}

#[test]
fn interface_usage_subsetting_another_interface_usage_resolves() {
    // `interface_usage`'s `named_interface` capture requires a `:` typed form to consume the
    // name at all (a bare `name :> target` with no `: Type` never captures `name` -- see
    // `part::usage::interface_usage`'s doc comments), so both usages carry an explicit `: I`
    // typing target alongside the `:>` subsetting clause.
    let output = build_semantic_sexpr(
        "package Demo {\n\
         \tinterface def I;\n\
         \tpart def P {\n\
         \t\tinterface baseInterface : I;\n\
         \t\tinterface derivedInterface : I :> baseInterface;\n\
         \t}\n\
         }\n",
    );
    assert!(
        output.contains("(qualified-name \"Demo::P::derivedInterface\"))) (kind interface)"),
        "expected an interface usage declaration, got:\n{output}"
    );
    assert!(
        output.contains(
            "(kind subsetting) (source (node (document \"memory://test/enum.sysml\") (qualified-name \"Demo::P::derivedInterface\")))"
        ),
        "expected derivedInterface's subsetting of baseInterface to resolve, got:\n{output}"
    );
}

#[test]
fn occurrence_def_specializing_another_occurrence_def_resolves_its_specialization_reference() {
    let output = build_semantic_sexpr(
        "package Demo {\n\
         \toccurrence def Base;\n\
         \toccurrence def Derived :> Base;\n\
         }\n",
    );
    assert!(
        output.contains(
            "(kind specialization) (source (node (document \"memory://test/enum.sysml\") (qualified-name \"Demo::Derived\"))) (target (node (document \"memory://test/enum.sysml\") (qualified-name \"Demo::Base\")))"
        ),
        "expected Derived's specialization of Base to resolve, got:\n{output}"
    );
}

#[test]
fn occurrence_usage_typed_by_an_occurrence_def_resolves() {
    let output = build_semantic_sexpr(
        "package Demo {\n\
         \toccurrence def Occ;\n\
         \toccurrence o : Occ;\n\
         }\n",
    );
    assert!(
        output.contains("(qualified-name \"Demo::o\"))) (kind occurrence)"),
        "expected an occurrence usage declaration, got:\n{output}"
    );
    assert!(
        output.contains(
            "(kind typing) (source (node (document \"memory://test/enum.sysml\") (qualified-name \"Demo::o\"))) (target (node (document \"memory://test/enum.sysml\") (qualified-name \"Demo::Occ\")))"
        ),
        "expected o's typing reference to Occ to resolve, got:\n{output}"
    );
}

#[test]
fn analysis_case_def_specializing_another_analysis_case_def_resolves_its_specialization_reference()
{
    let output = build_semantic_sexpr(
        "package Demo {\n\
         \tanalysis def Base;\n\
         \tanalysis def Derived :> Base;\n\
         }\n",
    );
    assert!(
        output.contains(
            "(kind specialization) (source (node (document \"memory://test/enum.sysml\") (qualified-name \"Demo::Derived\"))) (target (node (document \"memory://test/enum.sysml\") (qualified-name \"Demo::Base\")))"
        ),
        "expected Derived's specialization of Base to resolve, got:\n{output}"
    );
}

#[test]
fn case_def_specializing_another_case_def_resolves_its_specialization_reference() {
    let output = build_semantic_sexpr(
        "package Demo {\n\
         \tcase def Base;\n\
         \tcase def Derived :> Base;\n\
         }\n",
    );
    assert!(
        output.contains(
            "(kind specialization) (source (node (document \"memory://test/enum.sysml\") (qualified-name \"Demo::Derived\"))) (target (node (document \"memory://test/enum.sysml\") (qualified-name \"Demo::Base\")))"
        ),
        "expected Derived's specialization of Base to resolve, got:\n{output}"
    );
}

#[test]
fn verification_case_def_specializing_another_verification_case_def_resolves_its_specialization_reference(
) {
    let output = build_semantic_sexpr(
        "package Demo {\n\
         \tverification def Base;\n\
         \tverification def Derived :> Base;\n\
         }\n",
    );
    assert!(
        output.contains(
            "(kind specialization) (source (node (document \"memory://test/enum.sysml\") (qualified-name \"Demo::Derived\"))) (target (node (document \"memory://test/enum.sysml\") (qualified-name \"Demo::Base\")))"
        ),
        "expected Derived's specialization of Base to resolve, got:\n{output}"
    );
}

#[test]
fn use_case_def_specializing_another_use_case_def_resolves_its_specialization_reference() {
    let output = build_semantic_sexpr(
        "package Demo {\n\
         \tuse case def Base;\n\
         \tuse case def Derived :> Base;\n\
         }\n",
    );
    assert!(
        output.contains(
            "(kind specialization) (source (node (document \"memory://test/enum.sysml\") (qualified-name \"Demo::Derived\"))) (target (node (document \"memory://test/enum.sysml\") (qualified-name \"Demo::Base\")))"
        ),
        "expected Derived's specialization of Base to resolve, got:\n{output}"
    );
}

#[test]
fn conjugated_port_usage_typing_reference_resolves_and_carries_the_conjugated_flag() {
    // `port p : ~Base;` nested inside a `part def` body dispatches through the real
    // `PortUsage` grammar production (package-level bare `port name : Type;` instead folds
    // into `PortDef`, see `lower_port_def`'s doc comment) -- the `~` conjugation polarity
    // must survive as an explicit fact distinct from the (unconjugated) target declaration.
    let output = build_semantic_sexpr(
        "package Demo {\n\
         \tport def Base;\n\
         \tpart def Holder {\n\
         \t\tport p : ~Base;\n\
         \t}\n\
         }\n",
    );
    assert!(
        output.contains("(qualified-name \"Demo::Holder::p\"))) (kind port)"),
        "expected a port usage declaration, got:\n{output}"
    );
    assert!(
        output.contains(
            "(kind typing) (conjugated true) (source (node (document \"memory://test/enum.sysml\") (qualified-name \"Demo::Holder::p\"))) (target (node (document \"memory://test/enum.sysml\") (qualified-name \"Demo::Base\")))"
        ),
        "expected p's conjugated typing reference to Base to resolve with the conjugated flag, got:\n{output}"
    );
}

#[test]
fn non_conjugated_port_usage_typing_reference_does_not_carry_the_conjugated_flag() {
    let output = build_semantic_sexpr(
        "package Demo {\n\
         \tport def Base;\n\
         \tpart def Holder {\n\
         \t\tport p : Base;\n\
         \t}\n\
         }\n",
    );
    assert!(
        output.contains(
            "(kind typing) (source (node (document \"memory://test/enum.sysml\") (qualified-name \"Demo::Holder::p\"))) (target (node (document \"memory://test/enum.sysml\") (qualified-name \"Demo::Base\")))"
        ),
        "expected p's unconjugated typing reference to Base to resolve without a conjugated flag, got:\n{output}"
    );
    assert!(
        !output.contains("(kind typing) (conjugated true)"),
        "did not expect the conjugated flag on an unconjugated port typing reference, got:\n{output}"
    );
}

#[test]
fn item_def_specializing_another_item_def_resolves_its_specialization_reference() {
    let output = build_semantic_sexpr(
        "package Demo {\n\
         \titem def Base;\n\
         \titem def Derived :> Base;\n\
         }\n",
    );
    assert!(
        output.contains(
            "(kind specialization) (source (node (document \"memory://test/enum.sysml\") (qualified-name \"Demo::Derived\"))) (target (node (document \"memory://test/enum.sysml\") (qualified-name \"Demo::Base\")))"
        ),
        "expected Derived's specialization of Base to resolve, got:\n{output}"
    );
}

#[test]
fn item_usage_typed_by_an_item_def_resolves() {
    let output = build_semantic_sexpr(
        "package Demo {\n\
         \titem def Base;\n\
         \tpart def Holder {\n\
         \t\titem w : Base;\n\
         \t}\n\
         }\n",
    );
    assert!(
        output.contains("(qualified-name \"Demo::Holder::w\"))) (kind item)"),
        "expected an item usage declaration, got:\n{output}"
    );
    assert!(
        output.contains(
            "(kind typing) (source (node (document \"memory://test/enum.sysml\") (qualified-name \"Demo::Holder::w\"))) (target (node (document \"memory://test/enum.sysml\") (qualified-name \"Demo::Base\")))"
        ),
        "expected w's typing reference to Base to resolve, got:\n{output}"
    );
}

#[test]
fn calc_def_parameter_subsets_clause_resolves_as_a_subsetting_relationship() {
    // `in value :> seq;` on a *named* `InOutDecl` is an authored subsetting clause, carried on
    // `ast::InOutDecl::subsets`. The parser previously folded the `:>` spelling into
    // `type_name`, which reported a subsetting as a typing; the two clauses are now separate
    // fields, so this lowers through `lower_subsetting_relationship` like every other
    // `:>` clause and no typing reference is invented for it.
    let output = build_semantic_sexpr(
        "package Demo {\n\
         \tcalc def ExcludingOnce {\n\
         \t\tin seq;\n\
         \t\tin value :> seq;\n\
         \t}\n\
         }\n",
    );
    assert!(
        output.contains(
            "(kind subsetting) (source (node (document \"memory://test/enum.sysml\") (qualified-name \"Demo::ExcludingOnce::value\"))) (target (node (document \"memory://test/enum.sysml\") (qualified-name \"Demo::ExcludingOnce::seq\")))"
        ),
        "expected value's `:>` clause to resolve as a subsetting relationship to seq, got:\n{output}"
    );
    assert!(
        !output.contains("(kind typing)"),
        "expected no FeatureTyping reference for the subsets clause, got:\n{output}"
    );
}

#[test]
fn stakeholder_concern_reference_resolves_through_the_any_domain_lookup() {
    let output = build_semantic_sexpr(
        "package Demo {\n\
         \tconcern modularity;\n\
         \tviewpoint def SystemView {\n\
         \t\tstakeholder modularity;\n\
         \t}\n\
         }\n",
    );
    assert!(
        output.contains("(kind stakeholderTarget)"),
        "expected a stakeholderTarget reference, got:\n{output}"
    );
    assert!(
        output.contains(
            "(target (node (document \"memory://test/enum.sysml\") (qualified-name \"Demo::modularity\")))"
        ),
        "expected the stakeholder concern reference to resolve to modularity, got:\n{output}"
    );
}

#[test]
fn stakeholder_redefinition_resolves_through_the_redefinition_reference_kind() {
    let output = build_semantic_sexpr(
        "package Demo {\n\
         \tconcern modularity;\n\
         \tviewpoint def SystemView {\n\
         \t\tstakeholder :>> modularity;\n\
         \t}\n\
         }\n",
    );
    assert!(
        output.contains(
            "(kind redefinition) (source (node (document \"memory://test/enum.sysml\") (path (named (kind package) (name \"Demo\")) (named (kind viewpoint-def) (name \"SystemView\")) (anonymous (kind stakeholder) (ordinal 0))))"
        ),
        "expected a redefinition reference sourced at the anonymous stakeholder declaration, got:\n{output}"
    );
    assert!(
        output.contains(
            "(target (node (document \"memory://test/enum.sysml\") (qualified-name \"Demo::modularity\")))"
        ),
        "expected the stakeholder redefinition to resolve to modularity, got:\n{output}"
    );
}

#[test]
fn frame_member_recurses_into_its_nested_body_content() {
    let output = build_semantic_sexpr(
        "package Demo {\n\
         \tpart def Driver;\n\
         \trequirement def SafetyRequirement {\n\
         \t\tframe concernFraming {\n\
         \t\t\tstakeholder driver : Driver;\n\
         \t\t}\n\
         \t}\n\
         }\n",
    );
    assert!(
        output.contains(
            "(qualified-name \"Demo::SafetyRequirement::concernFraming\"))) (kind frame)"
        ),
        "expected a frame declaration, got:\n{output}"
    );
    assert!(
        output.contains(
            "(qualified-name \"Demo::SafetyRequirement::concernFraming::driver\"))) (kind stakeholder)"
        ),
        "expected the nested stakeholder to lower under the frame, got:\n{output}"
    );
    assert!(
        output.contains(
            "(kind typing) (source (node (document \"memory://test/enum.sysml\") (qualified-name \"Demo::SafetyRequirement::concernFraming::driver\"))) (target (node (document \"memory://test/enum.sysml\") (qualified-name \"Demo::Driver\")))"
        ),
        "expected the nested stakeholder's typing reference to resolve, got:\n{output}"
    );
}

#[test]
fn subject_ref_shorthand_is_recognized_and_ignored() {
    let output = build_semantic_sexpr(
        "package Demo {\n\
         \tviewpoint def SystemView {\n\
         \t\tsubject;\n\
         \t}\n\
         }\n",
    );
    assert!(
        !output.contains("unsupported_requirement_definition_member"),
        "expected the bare `subject;` shorthand not to be reported as unsupported, got:\n{output}"
    );
}

#[test]
fn class_def_specializing_another_class_def_resolves_its_specialization_reference() {
    let output = build_semantic_sexpr(
        "package Demo {\n\
         \tclass Base;\n\
         \tclass Derived :> Base;\n\
         }\n",
    );
    assert!(
        output.contains(
            "(kind specialization) (source (node (document \"memory://test/enum.sysml\") (qualified-name \"Demo::Derived\"))) (target (node (document \"memory://test/enum.sysml\") (qualified-name \"Demo::Base\")))"
        ),
        "expected Derived's specialization of Base to resolve, got:\n{output}"
    );
}

#[test]
fn kerml_classifier_decl_specializing_another_classifier_resolves_its_specialization_reference() {
    let output = build_semantic_sexpr(
        "package Demo {\n\
         \tstruct Base;\n\
         \tstruct Derived specializes Base;\n\
         }\n",
    );
    assert!(
        output.contains(
            "(kind specialization) (source (node (document \"memory://test/enum.sysml\") (qualified-name \"Demo::Derived\"))) (target (node (document \"memory://test/enum.sysml\") (qualified-name \"Demo::Base\")))"
        ),
        "expected Derived's specialization of Base to resolve, got:\n{output}"
    );
}

#[test]
fn kerml_feature_member_nested_inside_classifier_decl_resolves_its_typing() {
    // `classifier { ... }` bodies share the `CalcDefBody` grammar (b7d6ac36), so a bare
    // `feature` member inside a `classifier` body dispatches through the same
    // `CalcDefBodyElement::KermlFeature` -> `lower_kerml_feature_member` path already used
    // for package-level and calc-def-nested feature members; it should resolve identically.
    let output = build_semantic_sexpr(
        "package Demo {\n\
         \tclassifier Wheel {}\n\
         \tclassifier Bicycle {\n\
         \t\tfeature rollsOn : Wheel [2];\n\
         \t}\n\
         }\n",
    );
    assert!(
        output.contains("(qualified-name \"Demo::Bicycle::rollsOn\"))) (kind kerml-feature)"),
        "expected a nested kerml-feature declaration for rollsOn, got:\n{output}"
    );
    assert!(
        output.contains("(relationships (featureTyping (reference \"Wheel\")))"),
        "expected rollsOn's FeatureTyping reference, got:\n{output}"
    );
    assert!(
        output.contains(
            "(outcome (status resolved) (target (node (document \"memory://test/enum.sysml\") (qualified-name \"Demo::Wheel\"))))"
        ),
        "expected rollsOn's featureTyping reference to Wheel to resolve, got:\n{output}"
    );
}

#[test]
fn bare_connect_at_package_scope_resolves_ends() {
    // `PackageBodyElement::Connect` (the keyword-less `Connect` struct, distinct from
    // `ConnectStmt`) dispatches into the new `lower_bare_connect`.
    let output = build_semantic_sexpr(
        "package Demo {\n\
         \tpart a;\n\
         \tpart b;\n\
         \tconnect a to b;\n\
         }\n",
    );
    assert!(
        output.contains("(kind connectorEnd)")
            && output.contains(
                "(target (node (document \"memory://test/enum.sysml\") (qualified-name \"Demo::a\")))"
            )
            && output.contains(
                "(target (node (document \"memory://test/enum.sysml\") (qualified-name \"Demo::b\")))"
            ),
        "expected both connector ends to resolve, got:\n{output}"
    );
}

#[test]
fn metadata_def_specializing_another_metadata_def_resolves_its_specialization_reference() {
    let output = build_semantic_sexpr(
        "package Demo {\n\
         \tmetadata def Base;\n\
         \tmetadata def Derived :> Base;\n\
         }\n",
    );
    assert!(
        output.contains(
            "(kind specialization) (source (node (document \"memory://test/enum.sysml\") (qualified-name \"Demo::Derived\"))) (target (node (document \"memory://test/enum.sysml\") (qualified-name \"Demo::Base\")))"
        ),
        "expected Derived's specialization of Base to resolve, got:\n{output}"
    );
}

#[test]
fn metadata_usage_typed_by_a_metadata_def_resolves() {
    let output = build_semantic_sexpr(
        "package Demo {\n\
         \tmetadata def Base;\n\
         \tpart def Holder {\n\
         \t\tmetadata m : Base;\n\
         \t}\n\
         }\n",
    );
    assert!(
        output.contains("(qualified-name \"Demo::Holder::m\"))) (kind metadata)"),
        "expected a metadata usage declaration, got:\n{output}"
    );
    assert!(
        output.contains(
            "(kind typing) (source (node (document \"memory://test/enum.sysml\") (qualified-name \"Demo::Holder::m\"))) (target (node (document \"memory://test/enum.sysml\") (qualified-name \"Demo::Base\")))"
        ),
        "expected m's typing reference to Base to resolve, got:\n{output}"
    );
}

/// `private import P::**` re-exports the members of `P` and, transitively, the members of every
/// publicly-visible namespace nested under it. Before, the recursive suffix parsed and lowered
/// but name resolution left the reference `Unsupported`, reporting `unsupported_filtered_import`
/// and cascading every dependent name to `unresolved_*` (#102).
#[test]
fn recursive_membership_import_brings_nested_namespace_members_into_scope() {
    let output = build_semantic_sexpr(
        "package Lib {\n\
         \tpart def Surface;\n\
         \tpackage Inner {\n\
         \t\tpart def Rover;\n\
         \t}\n\
         }\n\
         package Model {\n\
         \tprivate import Lib::**;\n\
         \tpart surface : Surface;\n\
         \tpart rover : Rover;\n\
         }\n",
    );
    assert!(
        output.contains("(authored-target \"Surface\")\n      (outcome (status resolved) (target (node (document \"memory://test/enum.sysml\") (qualified-name \"Lib::Surface\"))))"),
        "expected `Surface` (a direct member of the recursively imported namespace) to resolve, got:\n{output}"
    );
    assert!(
        output.contains("(authored-target \"Rover\")\n      (outcome (status resolved) (target (node (document \"memory://test/enum.sysml\") (qualified-name \"Lib::Inner::Rover\"))))"),
        "expected `Rover` (nested one namespace deep) to resolve through `private import Lib::**`, got:\n{output}"
    );
    assert!(
        !build_diagnostics_sexpr(
            "package Lib { part def Surface; package Inner { part def Rover; } }\n\
             package Model { private import Lib::**; part surface : Surface; part rover : Rover; }\n"
        )
        .contains("unsupported_filtered_import"),
        "a plain `::**` import is a recursive namespace import, not a filtered one"
    );
}

/// The `::*::**` spelling imports the members of the target namespace's subtree but not the
/// target namespace itself.
#[test]
fn recursive_wildcard_import_resolves_deeply_nested_members() {
    let output = build_semantic_sexpr(
        "package Lib {\n\
         \tpackage A {\n\
         \t\tpackage B {\n\
         \t\t\tpackage C {\n\
         \t\t\t\tpart def Deep;\n\
         \t\t\t}\n\
         \t\t}\n\
         \t}\n\
         }\n\
         package Model {\n\
         \tprivate import Lib::*::**;\n\
         \tpart deep : Deep;\n\
         }\n",
    );
    assert!(
        output.contains("(authored-target \"Deep\")\n      (outcome (status resolved) (target (node (document \"memory://test/enum.sysml\") (qualified-name \"Lib::A::B::C::Deep\"))))"),
        "expected `Deep`, nested four namespaces deep, to resolve through `private import Lib::*::**`, got:\n{output}"
    );
}

/// A privately-owned nested package is not importable, so a recursive import never reaches its
/// members.
#[test]
fn recursive_import_does_not_leak_a_private_nested_package() {
    let output = build_semantic_sexpr(
        "package Lib {\n\
         \tpart def Public;\n\
         \tprivate package Secret {\n\
         \t\tpart def Hidden;\n\
         \t}\n\
         }\n\
         package Model {\n\
         \tprivate import Lib::**;\n\
         \tpart ok : Public;\n\
         \tpart leaked : Hidden;\n\
         }\n",
    );
    assert!(
        output.contains("(authored-target \"Public\")\n      (outcome (status resolved)"),
        "expected the public member to resolve, got:\n{output}"
    );
    assert!(
        output.contains("(authored-target \"Hidden\")\n      (outcome (status unresolved)"),
        "a private nested package's member must not enter scope through `private import Lib::**`, got:\n{output}"
    );
}

/// A genuinely filtered recursive import (`private import P::** [ ... ]`) is still parsed but not
/// semantically supported -- issue #102 keeps that boundary.
#[test]
fn filtered_recursive_import_remains_unsupported() {
    let output = build_diagnostics_sexpr(
        "package Lib {\n\
         \tmetadata def Safety;\n\
         \tpart def Belt { @Safety; }\n\
         }\n\
         package Model {\n\
         \tprivate import Lib::** [ @Safety ];\n\
         }\n",
    );
    assert!(
        output.contains("unsupported_filtered_import"),
        "a bracketed filter on a recursive import is still unsupported, got:\n{output}"
    );
}

#[test]
fn filter_metadata_test_resolves_the_metadata_reference() {
    let output = build_semantic_sexpr(
        "package Demo {\n\
         \tmetadata def Safety;\n\
         \tpackage 'Safety Features' {\n\
         \t\tpublic import Demo::**;\n\
         \t\tfilter @Safety;\n\
         \t}\n\
         }\n",
    );
    assert!(
        output.contains(
            "(kind filterMetadataTest) (source (node (document \"memory://test/enum.sysml\") (qualified-name \"Demo::Safety Features\"))) (target (node (document \"memory://test/enum.sysml\") (qualified-name \"Demo::Safety\")))"
        ),
        "expected the filter's @Safety metadata-test reference to resolve, got:\n{output}"
    );
}

#[test]
fn filter_with_not_unary_operator_resolves_its_operand() {
    // `lower_filter_expression` previously had no `Expression::UnaryOp` arm at all (unlike
    // `lower_calc_expression`/`lower_constraint_expression`, which both already recurse
    // through `not`), so `not <operand>` inside a `filter` statement always fell to the
    // blanket `unsupported_package_member` diagnostic even though the operand itself is an
    // ordinary resolvable reference (`kerml/filtering.md`'s `filter (... and not
    // Type::isAbstract) or ...`).
    let output = build_semantic_sexpr(
        "package Demo {\n\
         \tmetadata def Safety {\n\
         \t\tattribute isMandatory : Boolean;\n\
         \t}\n\
         \tpackage 'Not Mandatory' {\n\
         \t\tpublic import Demo::**;\n\
         \t\tfilter not Safety::isMandatory;\n\
         \t}\n\
         }\n",
    );
    assert!(
        !output.contains("unsupported_package_member"),
        "expected `not Safety::isMandatory` to no longer trip the blanket unsupported \
         diagnostic, got:\n{output}"
    );
    assert!(
        output.contains("(kind expressionOperand)")
            && output.contains("(authored-target \"Safety::isMandatory\")"),
        "expected the filter's `not`-wrapped operand reference to still be lowered and \
         attempted, got:\n{output}"
    );
}

#[test]
fn action_def_specializing_another_action_def_resolves_its_specialization_reference() {
    let output = build_semantic_sexpr(
        "package Demo {\n\
         \taction def Base;\n\
         \taction def Derived :> Base;\n\
         }\n",
    );
    assert!(
        output.contains(
            "(kind specialization) (source (node (document \"memory://test/enum.sysml\") (qualified-name \"Demo::Derived\"))) (target (node (document \"memory://test/enum.sysml\") (qualified-name \"Demo::Base\")))"
        ),
        "expected Derived's specialization of Base to resolve, got:\n{output}"
    );
}

#[test]
fn action_usage_typed_by_an_action_def_resolves() {
    let output = build_semantic_sexpr(
        "package Demo {\n\
         \taction def Base;\n\
         \taction a : Base;\n\
         }\n",
    );
    assert!(
        output.contains("(qualified-name \"Demo::a\"))) (kind action)"),
        "expected an action usage declaration, got:\n{output}"
    );
    assert!(
        output.contains(
            "(kind typing) (source (node (document \"memory://test/enum.sysml\") (qualified-name \"Demo::a\"))) (target (node (document \"memory://test/enum.sysml\") (qualified-name \"Demo::Base\")))"
        ),
        "expected a's typing reference to Base to resolve, got:\n{output}"
    );
}

#[test]
fn state_def_specializing_another_state_def_resolves_its_specialization_reference() {
    let output = build_semantic_sexpr(
        "package Demo {\n\
         \tstate def Base;\n\
         \tstate def Derived :> Base;\n\
         }\n",
    );
    assert!(
        output.contains(
            "(kind specialization) (source (node (document \"memory://test/enum.sysml\") (qualified-name \"Demo::Derived\"))) (target (node (document \"memory://test/enum.sysml\") (qualified-name \"Demo::Base\")))"
        ),
        "expected Derived's specialization of Base to resolve, got:\n{output}"
    );
}

#[test]
fn state_usage_typed_by_a_state_def_resolves() {
    let output = build_semantic_sexpr(
        "package Demo {\n\
         \tstate def Base;\n\
         \tstate s : Base;\n\
         }\n",
    );
    assert!(
        output.contains("(qualified-name \"Demo::s\"))) (kind state)"),
        "expected a state usage declaration, got:\n{output}"
    );
    assert!(
        output.contains(
            "(kind typing) (source (node (document \"memory://test/enum.sysml\") (qualified-name \"Demo::s\"))) (target (node (document \"memory://test/enum.sysml\") (qualified-name \"Demo::Base\")))"
        ),
        "expected s's typing reference to Base to resolve, got:\n{output}"
    );
}

#[test]
fn bind_statement_with_dotted_feature_chain_operands_resolves_both_ends() {
    // Regression test: `lower_satisfy_operand` (shared by `lower_bind`, `lower_satisfy`,
    // `lower_allocate`, etc.) only matched `Expression::MemberAccess` in its dotted-chain arm,
    // not `Expression::FeatureChainRef` -- the shape the parser actually produces for a
    // dotted path like `f.a`/`a.g` (see `flatten_member_access_chain`, which has always
    // handled both). `lower_connector_end` (used by `connect`) already matched both variants,
    // so `connect f.a to a.g;` resolved while the very next line, `bind f.a = a.g;`, fell
    // through to an unsupported diagnostic on both operands -- exactly the shape from
    // `tests/snapshots/sysml/examples/feature_path_test.md`. Fixed by adding
    // `Expression::FeatureChainRef(_)` to `lower_satisfy_operand`'s dotted-chain match arm,
    // mirroring `lower_connector_end`.
    let output = build_semantic_sexpr(
        "package Demo {\n\
         \tpart def F { part a : A; }\n\
         \tpart def A { part g : F; }\n\
         \tpart def B {\n\
         \t\tpart f : F;\n\
         \t\tpart a : A;\n\
         \t}\n\
         \tpart b : B {\n\
         \t\tbind f.a = a.g;\n\
         \t}\n\
         }\n",
    );
    assert!(
        output.contains("(kind bind)"),
        "expected an owned bind declaration, got:\n{output}"
    );
    assert!(
        output.contains("(kind bindSource)") && output.contains("(kind bindTarget)"),
        "expected dotted bind operands to retain their directional roles, \
         got:\n{output}"
    );
    assert!(
        !output.contains("(status unresolved)") && !output.contains("unsupported"),
        "expected both dotted bind operands (f.a, a.g) to resolve, got:\n{output}"
    );
}

/// KerML 8.2.3.5.3 makes inherited memberships part of local name resolution. Binding operands
/// are ordinary feature references, so they must consume the final inherited scope rather than
/// the pre-inheritance provisional scope used to settle imports.
#[test]
fn binding_operands_resolve_inherited_effective_members() {
    let output = build_semantic_sexpr(
        "package Demo {\n\
         \tpart def Base { part left; part right; }\n\
         \tpart def Derived :> Base { bind left = right; }\n\
         }\n",
    );
    assert!(
        output.contains("(kind bindSource)") && output.contains("(kind bindTarget)"),
        "expected both inherited binding endpoints to be published, got:\n{output}"
    );
    assert!(
        !output.contains("(status unresolved)") && !output.contains("(status ambiguous"),
        "expected inherited binding operands to resolve, got:\n{output}"
    );
}

#[test]
fn connect_statement_with_dotted_feature_chain_operands_resolves_both_ends() {
    // Companion regression to the `bind` test above: `connect a.b to c.d;` with dotted
    // endpoints already resolved correctly (via `lower_connector_end`, which has always
    // matched both `Expression::MemberAccess` and `Expression::FeatureChainRef`) -- this
    // pins that behavior down explicitly so a future refactor of the shared
    // `flatten_member_access_chain`/`push_member_access_reference` path can't silently
    // regress the `connect` side while fixing/touching the `bind` side.
    let output = build_semantic_sexpr(
        "package Demo {\n\
         \tpart def A { part d : A; }\n\
         \tpart def B {\n\
         \t\tpart a : A;\n\
         \t\tpart c : A;\n\
         \t}\n\
         \tpart b : B {\n\
         \t\tconnect a.d to c.d;\n\
         \t}\n\
         }\n",
    );
    assert!(
        output.matches("(kind memberAccessOperand)").count() >= 2,
        "expected both dotted connect endpoints to lower as memberAccessOperand \
         references, got:\n{output}"
    );
    assert!(
        !output.contains("(status unresolved)") && !output.contains("unsupported"),
        "expected both dotted connect endpoints (a.d, c.d) to resolve, got:\n{output}"
    );
}

#[test]
fn variation_part_resolves_both_variant_members_to_sibling_declarations() {
    let output = build_semantic_sexpr(
        "package Demo {\n\
         \tpart def Transmission;\n\
         \tpart manualTransmission;\n\
         \tpart automaticTransmission;\n\
         \tpart vehicle {\n\
         \t\tvariation part transmission : Transmission {\n\
         \t\t\tvariant manualTransmission;\n\
         \t\t\tvariant automaticTransmission;\n\
         \t\t}\n\
         \t}\n\
         }\n",
    );
    assert_eq!(
        output.matches("(role variant)").count(),
        4,
        "expected two effective and two authored VariantMembership roles, got:\n{output}"
    );
    assert_eq!(
        output.matches("(kind subsetting)").count(),
        6,
        "expected each anonymous reference usage to author and publish a Subsetting, got:\n{output}"
    );
    assert!(
        output.contains("(authored-target \"manualTransmission\")")
            && output.contains("(authored-target \"automaticTransmission\")"),
        "expected both variant targets to be authored, got:\n{output}"
    );
    assert!(
        !output.contains("(status unresolved)"),
        "expected both variant members to resolve to their sibling declarations, \
         got:\n{output}"
    );
    assert!(
        output.contains("(variation true)"),
        "expected the variation part's own typing reference to carry the variation flag, \
         got:\n{output}"
    );
}

#[test]
fn ref_decl_resolves_its_typing_reference() {
    let output = build_semantic_sexpr(
        "package Demo {\n\
         \tpart def Part;\n\
         \tpart def Holder {\n\
         \t\tref self: Part;\n\
         \t}\n\
         }\n",
    );
    assert!(
        output.contains("(kind ref)"),
        "expected a `ref` declaration, got:\n{output}"
    );
    assert!(
        output.contains("(kind featureTyping)"),
        "expected a featureTyping relationship kind for the ref's `:` clause, got:\n{output}"
    );
    assert!(
        output.contains("(authored-target \"Part\")"),
        "expected the ref's typing target to be authored, got:\n{output}"
    );
    assert!(
        !output.contains("(status unresolved)"),
        "expected the ref's typing target to resolve, got:\n{output}"
    );
}

#[test]
fn ref_decl_resolves_its_redefines_reference() {
    // `part def`/`part` usage bodies parse `ref` through the narrower `part_ref_usage`
    // production (`ast::part::usage::part_ref_usage`), which does not capture a trailing
    // `:>>` redefines target at all. `connection def`/`interface def` bodies instead parse
    // `ref` through `connector::ref_decl`, which captures the full `:`/`:>>`/`:>` clause set
    // -- use a `connection def` body here so the redefines clause actually round-trips.
    let output = build_semantic_sexpr(
        "package Demo {\n\
         \tpart def Item {\n\
         \t\tref self: Item;\n\
         \t}\n\
         \tconnection def C {\n\
         \t\tref self: Item :>> Item::self;\n\
         \t}\n\
         }\n",
    );
    assert!(
        output.contains("(kind redefinition)"),
        "expected a redefinition relationship kind for the ref's `:>>` clause, got:\n{output}"
    );
    assert!(
        output.contains("(authored-target \"Item::self\")"),
        "expected the ref's redefines target to be authored, got:\n{output}"
    );
}

#[test]
fn viewpoint_def_specializing_another_viewpoint_def_resolves_its_specialization_reference() {
    let output = build_semantic_sexpr(
        "package Demo {\n\
         \tviewpoint def Base;\n\
         \tviewpoint def Derived :> Base;\n\
         }\n",
    );
    assert!(
        output.contains(
            "(kind specialization) (source (node (document \"memory://test/enum.sysml\") (qualified-name \"Demo::Derived\"))) (target (node (document \"memory://test/enum.sysml\") (qualified-name \"Demo::Base\")))"
        ),
        "expected Derived's specialization of Base to resolve, got:\n{output}"
    );
}

#[test]
fn rendering_def_specializing_another_rendering_def_resolves_its_specialization_reference() {
    let output = build_semantic_sexpr(
        "package Demo {\n\
         \trendering def Base;\n\
         \trendering def Derived :> Base;\n\
         }\n",
    );
    assert!(
        output.contains(
            "(kind specialization) (source (node (document \"memory://test/enum.sysml\") (qualified-name \"Demo::Derived\"))) (target (node (document \"memory://test/enum.sysml\") (qualified-name \"Demo::Base\")))"
        ),
        "expected Derived's specialization of Base to resolve, got:\n{output}"
    );
}

#[test]
fn allocation_def_specializing_another_allocation_def_resolves_its_specialization_reference() {
    let output = build_semantic_sexpr(
        "package Demo {\n\
         \tallocation def Base;\n\
         \tallocation def Derived :> Base;\n\
         }\n",
    );
    assert!(
        output.contains(
            "(kind specialization) (source (node (document \"memory://test/enum.sysml\") (qualified-name \"Demo::Derived\"))) (target (node (document \"memory://test/enum.sysml\") (qualified-name \"Demo::Base\")))"
        ),
        "expected Derived's specialization of Base to resolve, got:\n{output}"
    );
}

#[test]
fn flow_def_specializing_another_flow_def_resolves_its_specialization_reference() {
    let output = build_semantic_sexpr(
        "package Demo {\n\
         \tflow def Base;\n\
         \tflow def Derived :> Base;\n\
         }\n",
    );
    assert!(
        output.contains(
            "(kind specialization) (source (node (document \"memory://test/enum.sysml\") (qualified-name \"Demo::Derived\"))) (target (node (document \"memory://test/enum.sysml\") (qualified-name \"Demo::Base\")))"
        ),
        "expected Derived's specialization of Base to resolve, got:\n{output}"
    );
}

#[test]
fn value_assignment_tuple_resolves_every_element_reference() {
    // `Expression::Tuple` (`(a, b, c)`) reuses the Invocation-shaped reference-resolution
    // slice: no callee, but every element recurses back into `lower_constraint_expression`
    // exactly like an invocation argument, so all three feature references resolve.
    let output = build_semantic_sexpr(
        "package Demo {\n\
         \tattribute a : ScalarValues::Integer;\n\
         \tattribute b : ScalarValues::Integer;\n\
         \tattribute c : ScalarValues::Integer;\n\
         \tattribute tuple = (a, b, c);\n\
         }\n",
    );
    for (name, ordinal) in [("a", 0), ("b", 1), ("c", 2)] {
        assert!(
            output.contains(&format!(
                "(kind expressionOperand) (ordinal {ordinal}))\n      (authored-target \
                 \"{name}\")\n      (outcome (status resolved) (target (node (document \
                 \"memory://test/enum.sysml\") (qualified-name \"Demo::{name}\")))))"
            )),
            "expected tuple element `{name}` to resolve as an expressionOperand reference, \
             got:\n{output}"
        );
    }
}

#[test]
fn default_reference_usage_typed_binding_resolves_its_typing() {
    // A typed keyword-less binding, `<name> : <Type> = <expr>;`, still routes through
    // `DefaultReferenceUsage` (no leading keyword) and should resolve its `FeatureTyping`
    // reference in addition to the declaration and value.
    let output = build_semantic_sexpr(
        "package Demo {\n\
         \tattribute def MassValue;\n\
         \tpart def Vehicle {\n\
         \t\tmass : MassValue = 10;\n\
         \t}\n\
         }\n",
    );
    assert!(
        output.contains("(kind default-reference)")
            && output.contains("(qualified-name \"Demo::Vehicle::mass\")"),
        "expected a DefaultReferenceUsage declaration for mass, got:\n{output}"
    );
    assert!(
        output.contains("(kind featureTyping)")
            && output.contains(
                "(outcome (status resolved) (target (node (document \
                 \"memory://test/enum.sysml\") (qualified-name \"Demo::MassValue\")))))"
            ),
        "expected `mass`'s typing to resolve to Demo::MassValue, got:\n{output}"
    );
}

/// The standard-view rule needs library-admitted definitions, and the source roles that make a
/// document the standard library or a library are not expressible in the snapshot corpus, so it
/// is pinned here. A stand-in standard library declares two standard view definitions; a domain
/// library declares the views the workspace uses.
#[test]
fn a_view_typed_by_a_library_definition_outside_the_standard_views_is_reported() {
    let publish = |library: &str, view_type: &str| {
        let request = BuildRequest::new(
            vec![
                SourceInput::new(
                    "memory://standard.sysml",
                    "standard library package StandardViewDefinitions { \
                     view def View; view def GeneralView :> View; }"
                        .to_owned(),
                    SourceKind::StandardLibrary,
                ),
                SourceInput::new(
                    "memory://domain.sysml",
                    format!(
                        "library package Domain {{ private import StandardViewDefinitions::*; \
                         {library} }}"
                    ),
                    SourceKind::Library,
                ),
                SourceInput::new(
                    "memory://test.sysml",
                    format!(
                        "package P {{ private import StandardViewDefinitions::*; \
                         private import Domain::*; view v : {view_type}; }}"
                    ),
                    SourceKind::Workspace,
                ),
            ],
            ConstructionSchedule::Sequential,
            "contract-v1",
        )
        .unwrap();
        build(request)
            .unwrap()
            .document_diagnostics("memory://test.sysml")
            .iter()
            .map(|diagnostic| diagnostic.code().as_str().to_string())
            .collect::<Vec<_>>()
    };
    let reported = |library: &str, view_type: &str| {
        publish(library, view_type).contains(&"view_type_non_standard".to_string())
    };
    // Specializes no standard view definition: no standard notation draws it.
    assert!(reported("view def RequirementView;", "RequirementView"));
    // A domain view that specializes a standard one is drawn with its notation, directly or
    // through another domain view.
    assert!(!reported(
        "view def ContextView :> GeneralView;",
        "ContextView"
    ));
    assert!(!reported(
        "view def ContextView :> GeneralView; view def SystemContextView :> ContextView;",
        "SystemContextView"
    ));
    // The standard definitions themselves, including the normative abstract base View.
    assert!(!reported("", "GeneralView"));
    assert!(!reported("", "View"));
    // A library outside the standard library cannot make a view standard by reusing its name.
    assert!(reported("view def GeneralView;", "Domain::GeneralView"));
}

/// A workspace's own `view def` is the author's to define, whatever it is called.
#[test]
fn a_view_typed_by_a_workspace_definition_is_never_reported_as_non_standard() {
    let published =
        published_for("package P { view def RequirementView; view v : RequirementView; }");
    assert!(!published
        .diagnostics()
        .iter()
        .any(|diagnostic| diagnostic.code() == &DiagnosticCode::ViewTypeNonStandard));
}

/// The library-context hint consumes the host-owned standard-library availability fact.
#[test]
fn the_library_context_hint_reads_standard_library_availability() {
    let workspace = "package P { private import Lib::*; part def D :> Missing; }";
    let codes = |published: PublishedResolution| {
        published
            .document_diagnostics("memory://workspace.sysml")
            .iter()
            .map(|diagnostic| diagnostic.code().as_str().to_string())
            .collect::<Vec<_>>()
    };

    let alone = build(
        BuildRequest::new(
            vec![SourceInput::new(
                "memory://workspace.sysml",
                workspace.to_string(),
                SourceKind::Workspace,
            )],
            ConstructionSchedule::Sequential,
            "contract-v1",
        )
        .unwrap(),
    )
    .unwrap();
    assert!(
        codes(alone).contains(&"missing_library_context".to_string()),
        "a workspace with unresolved imports and no library admitted reports the hint"
    );

    let with_stratum = build(
        BuildRequest::with_library(
            vec![SourceInput::new(
                "memory://workspace.sysml",
                workspace.to_string(),
                SourceKind::Workspace,
            )],
            ConstructionSchedule::Sequential,
            "contract-v1",
            library_stratum(),
        )
        .unwrap()
        .with_standard_library_availability(StandardLibraryAvailability::Available),
    )
    .unwrap();
    assert!(
        !codes(with_stratum).contains(&"missing_library_context".to_string()),
        "a publication that admitted a library stratum has library context"
    );

    let with_source = build(
        BuildRequest::new(
            vec![
                SourceInput::new(
                    "memory://lib.sysml",
                    LIBRARY_SOURCE.to_string(),
                    SourceKind::StandardLibrary,
                ),
                SourceInput::new(
                    "memory://workspace.sysml",
                    workspace.to_string(),
                    SourceKind::Workspace,
                ),
            ],
            ConstructionSchedule::Sequential,
            "contract-v1",
        )
        .unwrap()
        .with_standard_library_availability(StandardLibraryAvailability::Available),
    )
    .unwrap();
    assert!(
        !codes(with_source).contains(&"missing_library_context".to_string()),
        "admitting the library as a source is the same fact as admitting it as a stratum"
    );

    // A project that draws its language context from an authored project library resolves those
    // names even with no standard-library baseline. An unrelated unresolved name there is not the
    // baseline's fault, so the hint stays suppressed whenever a non-workspace source took part.
    let with_project_library = build(
        BuildRequest::new(
            vec![
                SourceInput::new(
                    "memory://project-lib.sysml",
                    "library package Lib { part def Base; }".to_string(),
                    SourceKind::Library,
                ),
                SourceInput::new(
                    "memory://workspace.sysml",
                    workspace.to_string(),
                    SourceKind::Workspace,
                ),
            ],
            ConstructionSchedule::Sequential,
            "contract-v1",
        )
        .unwrap()
        .with_standard_library_availability(StandardLibraryAvailability::Unavailable),
    )
    .unwrap();
    let project_library_codes = codes(with_project_library);
    assert!(
        project_library_codes.contains(&"unresolved_specializes_reference".to_string()),
        "the unrelated name is still unresolved without a standard-library baseline"
    );
    assert!(
        !project_library_codes.contains(&"missing_library_context".to_string()),
        "an admitted project-library source suppresses the baseline hint"
    );
}

/// A library document is reported only when the host names it as an authoring surface.
///
/// Provenance and authoring surface are different questions. The default answers the first --
/// a workspace does not inherit its library's diagnostics -- and naming the document answers
/// the second, which is the only thing an editor with that file open needs.
#[test]
fn an_admitted_library_document_is_reported_only_when_the_host_names_it() {
    let sources = || {
        vec![
            SourceInput::new(
                "memory://lib.sysml",
                "library package Lib { part def A; part def A; }".to_string(),
                SourceKind::Library,
            ),
            SourceInput::new(
                "memory://workspace.sysml",
                "package W { part w; }".to_string(),
                SourceKind::Workspace,
            ),
        ]
    };
    let codes = |published: &PublishedResolution, document: &str| {
        published
            .document_diagnostics(document)
            .iter()
            .map(|diagnostic| diagnostic.code().as_str().to_string())
            .collect::<Vec<_>>()
    };

    let default = build(
        BuildRequest::new(sources(), ConstructionSchedule::Sequential, "contract-v1").unwrap(),
    )
    .unwrap();
    assert!(
        codes(&default, "memory://lib.sysml").is_empty(),
        "a library is admitted for resolution, not reported: {:?}",
        codes(&default, "memory://lib.sysml")
    );
    assert!(
        !codes(&default, "memory://workspace.sysml").is_empty(),
        "the workspace is always reported"
    );

    let named = build(
        BuildRequest::new(sources(), ConstructionSchedule::Sequential, "contract-v1")
            .unwrap()
            .reporting([Box::from("memory://lib.sysml")]),
    )
    .unwrap();
    assert!(
        codes(&named, "memory://lib.sysml").contains(&"duplicate_namespace_member".to_string()),
        "a named library document reports its own diagnostics: {:?}",
        codes(&named, "memory://lib.sysml")
    );
    assert_eq!(
        codes(&named, "memory://workspace.sysml"),
        codes(&default, "memory://workspace.sysml"),
        "naming a library document does not change what the workspace reports"
    );
    assert!(
        named
            .diagnostics()
            .iter()
            .any(|diagnostic| diagnostic.location().document() == "memory://lib.sysml"),
        "the aggregate carries the named document too, so the two cannot disagree"
    );
}

/// A `first X then Y;` control-flow succession statement inside an `action def` body (BNF
/// `ActionDefBodyElement::FirstStmt`) must resolve both ends as `succession` relationships
/// against the two sibling owned action declarations, not fall through to
/// `unsupported_action_definition_member`.
#[test]
fn first_then_succession_inside_action_def_body_resolves_both_ends() {
    let sexpr = semantic_sexpr_for(
        "package P { action def ExecuteMission { action validateRoute; action startMission; first validateRoute then startMission; } }",
    );
    assert!(
        sexpr.contains("(kind succession)"),
        "expected a succession relationship kind, got: {sexpr}"
    );
    assert!(
        !sexpr.contains("unsupported_action_definition_member"),
        "did not expect unsupported_action_definition_member, got: {sexpr}"
    );
    // Both ends resolve to their sibling declarations, not unresolved/unsupported.
    assert!(
        sexpr.matches("(kind succession)").count() >= 2,
        "expected a succession reference for both the `first` and `then` ends, got: {sexpr}"
    );
    assert!(
        !sexpr.contains("(status unresolved)") || !sexpr.contains("succession"),
        "did not expect an unresolved succession outcome for two declared siblings, got: {sexpr}"
    );
}

/// A `state def` body's `then <target>;` initial-state marker (BNF `ThenStmt.state_reference`)
/// must resolve to the sibling owned state declaration, not fall through to
/// `unsupported_state_definition_member`.
#[test]
fn then_initial_state_inside_state_def_body_resolves() {
    let sexpr = semantic_sexpr_for("package P { state def S { state off; then off; } }");
    assert!(
        sexpr.contains("(kind initialState)"),
        "expected an initialState relationship kind, got: {sexpr}"
    );
    assert!(
        !sexpr.contains("unsupported_state_definition_member"),
        "did not expect unsupported_state_definition_member, got: {sexpr}"
    );
    assert!(
        !sexpr.contains("(status unresolved)"),
        "expected the `then` target to resolve to its sibling state declaration, got: {sexpr}"
    );
}

/// A transition's shorthand `accept <trigger>;` and `do action <effect>;` clauses must each
/// resolve to their sibling declarations, not fall through to
/// `unsupported_state_definition_member`.
#[test]
fn transition_trigger_and_effect_resolve() {
    let sexpr = semantic_sexpr_for(
        "package P { action doStuff; state def S { state off; state on; transition first off accept trigger1 do doStuff then on; } action trigger1; }",
    );
    assert!(
        sexpr.contains("(kind transitionTrigger)"),
        "expected a transitionTrigger relationship kind, got: {sexpr}"
    );
    assert!(
        sexpr.contains("(kind transitionEffect)"),
        "expected a transitionEffect relationship kind, got: {sexpr}"
    );
    assert!(
        !sexpr.contains("(status unresolved)"),
        "expected both the trigger and effect to resolve to their sibling declarations, got: {sexpr}"
    );
}

/// A control-node declaration does not fabricate an unresolved input reference from its name.
#[test]
fn decide_stmt_name_is_not_an_input_reference() {
    let sexpr = semantic_sexpr_for("package P { action def A { decide missing; } }");
    assert!(
        sexpr.contains("(qualified-name \"P::A::missing\"))) (kind decide)"),
        "expected the authored control-node name, got: {sexpr}"
    );
    assert!(
        !sexpr.contains("(kind decisionInput)") && !sexpr.contains("(status unresolved)"),
        "did not expect a declaration name to become a reference, got: {sexpr}"
    );
}

/// Standalone `merge`/`fork`/`join` declarations retain their authored names and kinds.
#[test]
fn merge_fork_join_stmts_resolve() {
    let sexpr = semantic_sexpr_for("package P { action def A { merge m; fork f; join j; } }");
    for (kind, name) in [("merge", "m"), ("fork", "f"), ("join", "j")] {
        assert!(
            sexpr.contains(&format!(
                "(qualified-name \"P::A::{name}\"))) (kind {kind})"
            )),
            "expected a named {kind} declaration, got: {sexpr}"
        );
    }
    assert!(
        !sexpr.contains("unsupported_action_definition_member"),
        "did not expect unsupported_action_definition_member, got: {sexpr}"
    );
    assert!(!sexpr.contains("(kind mergeInput)"));
    assert!(!sexpr.contains("(kind forkInput)"));
    assert!(!sexpr.contains("(kind joinInput)"));
}

/// A `then accept <sig>;` shorthand trigger (`ThenTarget::Accept`, `TransitionAccept::
/// Shorthand`) must resolve its expression operand through the same constraint-expression
/// machinery as an ordinary `accept`, not fall through to `unsupported_action_definition_member`.
#[test]
fn then_accept_shorthand_resolves_its_payload() {
    let sexpr =
        semantic_sexpr_for("package P { attribute def Sig; action def A { then accept Sig; } }");
    assert!(
        sexpr.contains("(kind expressionOperand)"),
        "expected an expressionOperand reference for the accept payload, got: {sexpr}"
    );
    assert!(
        !sexpr.contains("unsupported_action_definition_member"),
        "did not expect unsupported_action_definition_member, got: {sexpr}"
    );
}

/// A `then accept at <expr>;` time trigger whose expression is a `new Type(...)` invocation
/// must resolve the invocation callee through the existing `Expression::Invocation`/
/// `InvocationCallee` machinery (session `1c035232`), reused unchanged here.
#[test]
fn then_accept_at_time_trigger_resolves_invocation_callee() {
    let sexpr = semantic_sexpr_for(
        "package P { attribute def Time; action def A { then accept at new Time(); } }",
    );
    assert!(
        sexpr.contains("(kind invocationCallee)"),
        "expected an invocationCallee reference for the `new Time()` constructor, got: {sexpr}"
    );
    assert!(
        !sexpr.contains("unsupported_action_definition_member"),
        "did not expect unsupported_action_definition_member, got: {sexpr}"
    );
}

/// A `then accept when <boolExpr>;` change trigger must resolve its dotted feature-chain
/// operand as a `memberAccessOperand` reference, reusing the general `MemberAccess` machinery
/// (session `64318c70`) directly rather than duplicating it.
#[test]
fn then_accept_when_resolves_member_access_operand() {
    let sexpr = semantic_sexpr_for(
        "package P { action def A { action b { attribute f; } then accept when b.f; } }",
    );
    assert!(
        sexpr.contains("(kind memberAccessOperand)"),
        "expected a memberAccessOperand reference for `b.f`, got: {sexpr}"
    );
    assert!(
        !sexpr.contains("unsupported_action_definition_member"),
        "did not expect unsupported_action_definition_member, got: {sexpr}"
    );
}

/// A `Transition`'s own `accept at <expr>`/`accept when <expr>`/`accept after <expr>` time
/// trigger (`TransitionAccept::TimeTrigger`) previously fell through to
/// `unsupported_state_definition_member` unconditionally. It now mirrors
/// `lower_then_accept`'s `TimeTrigger` arm, lowering the trigger expression through the
/// general constraint-expression dispatch (picking up `MemberAccess` chains like
/// `vehicle.maintenanceTime`, not just bare `FeatureRef` names).
#[test]
fn transition_time_trigger_resolves_member_access_operand() {
    let sexpr = semantic_sexpr_for(
        "package P { part def Vehicle { attribute maintenanceTime; } state def S { in vehicle : Vehicle; state a; state b; accept at vehicle.maintenanceTime then b; } }",
    );
    assert!(
        sexpr.contains("(kind memberAccessOperand)"),
        "expected a memberAccessOperand reference for `vehicle.maintenanceTime`, got: {sexpr}"
    );
    assert!(
        !sexpr.contains("unsupported_state_definition_member"),
        "did not expect unsupported_state_definition_member, got: {sexpr}"
    );
}

/// `RequirementDefBodyElement::VariantUsage` (a bare `variant <name>;` member inside a
/// `requirement def`/usage body, e.g. inside a `variation`-flavored requirement choice) was
/// unconditionally unsupported even though `lower_variant_usage` is already shared by
/// `part def`/`part usage` bodies for the identical AST node. Wires the existing lowering
/// into the requirement-shaped body walker.
#[test]
fn requirement_def_variant_usage_resolves() {
    let sexpr = semantic_sexpr_for(
        "package P { requirement def R1; requirement def R2; requirement def choice { variant R1; variant R2; } }",
    );
    assert_eq!(
        sexpr.matches("(role variant)").count(),
        4,
        "expected two effective and two authored VariantMembership roles, got: {sexpr}"
    );
    assert!(
        sexpr.contains("(kind subsetting)"),
        "expected the reference usages to subset their authored targets, got: {sexpr}"
    );
    assert!(
        !sexpr.contains("unsupported_requirement_definition_member"),
        "did not expect unsupported_requirement_definition_member, got: {sexpr}"
    );
}

/// `RequirementDefBodyElement::RequireConstraint` (`require constraint { ... }`/`assume
/// constraint <name> { ... }`) was unconditionally unsupported even though its body is the
/// exact same `ConstraintDefBody`-shaped `elements` list `lower_constraint_def_body` already
/// walks for `Constraint`/`AssertConstraintMember`. Wires the anonymous and named forms into
/// the requirement-shaped body walker (`lower_require_constraint_member`), covering both
/// `require`/`assume` spellings.
#[test]
fn require_and_assume_constraint_members_resolve() {
    let sexpr = semantic_sexpr_for(
        "package P { attribute massActual; attribute massReqd; requirement def R { require constraint { massActual <= massReqd } assume constraint fuelOk { massActual >= 0 } } }",
    );
    // The two spellings get their own declaration kinds, because the `assume`/`require`
    // keyword is the only thing that carries `RequirementConstraintMembership.kind`.
    assert!(
        sexpr.contains("(kind require-constraint)"),
        "expected a require-constraint declaration for the anonymous `require`, got: {sexpr}"
    );
    assert!(
        sexpr.contains("(qualified-name \"P::R::fuelOk\"))) (kind assume-constraint)"),
        "expected an assume-constraint declaration for `assume constraint fuelOk`, got: {sexpr}"
    );
    assert!(
        !sexpr.contains("unsupported_requirement_definition_member"),
        "did not expect unsupported_requirement_definition_member, got: {sexpr}"
    );
}

/// A `while <condition> { ... }` loop must lower as an anonymous `while` declaration whose
/// condition resolves its operand and whose nested body recurses back into the same action-
/// body-element dispatch (a nested `action x;` usage must be reachable), not fall through to
/// `unsupported_action_definition_member`.
#[test]
fn while_stmt_condition_and_body_resolve() {
    let sexpr =
        semantic_sexpr_for("package P { action def A { action x; while x { action y; } } }");
    assert!(
        sexpr.contains("(kind while)"),
        "expected a while declaration, got: {sexpr}"
    );
    assert!(
        !sexpr.contains("unsupported_action_definition_member"),
        "did not expect unsupported_action_definition_member, got: {sexpr}"
    );
    assert!(
        sexpr.contains("(path (named (kind package) (name \"P\")) (named (kind action-def) (name \"A\")) (anonymous (kind while) (ordinal 0)) (named (kind action) (name \"y\")))"),
        "expected the nested `action y;` body member to be lowered, got: {sexpr}"
    );
}

/// A bare `loop { ... }` (no condition) must lower as an anonymous `loop` declaration whose
/// body recurses, not fall through to `unsupported_action_definition_member`.
#[test]
fn loop_stmt_body_resolves() {
    let sexpr = semantic_sexpr_for("package P { action def A { loop { action y; } } }");
    assert!(
        sexpr.contains("(kind loop)"),
        "expected a loop declaration, got: {sexpr}"
    );
    assert!(
        !sexpr.contains("unsupported_action_definition_member"),
        "did not expect unsupported_action_definition_member, got: {sexpr}"
    );
}

/// An `if <condition> { ... } else { ... }` control node must lower as an anonymous `if`
/// declaration whose condition resolves and whose then/else bodies both recurse, not fall
/// through to `unsupported_action_definition_member`.
#[test]
fn if_stmt_condition_and_both_branches_resolve() {
    let sexpr = semantic_sexpr_for(
        "package P { action def A { action x; if x { action y; } else { action z; } } }",
    );
    assert!(
        sexpr.contains("(kind if)"),
        "expected an if declaration, got: {sexpr}"
    );
    assert!(
        !sexpr.contains("unsupported_action_definition_member"),
        "did not expect unsupported_action_definition_member, got: {sexpr}"
    );
    assert!(
        sexpr.contains(
            "(path (named (kind package) (name \"P\")) (named (kind action-def) (name \"A\")) (anonymous (kind if) (ordinal 0)) (named (kind action) (name \"y\")))"
        ) && sexpr.contains(
            "(path (named (kind package) (name \"P\")) (named (kind action-def) (name \"A\")) (anonymous (kind if) (ordinal 0)) (named (kind action) (name \"z\")))"
        ),
        "expected both the then and else branch body members to be lowered, got: {sexpr}"
    );
}

/// A `for <var> in <range> { ... }` loop must lower as an anonymous `forLoop` declaration
/// whose range expression resolves, whose loop variable is declared as a named
/// `forLoopVariable` sibling, and whose body recurses, not fall through to
/// `unsupported_action_definition_member`.
#[test]
fn for_loop_range_variable_and_body_resolve() {
    let sexpr = semantic_sexpr_for(
        "package P { action def A { action items; for i in items { action y; } } }",
    );
    assert!(
        sexpr.contains("(kind for-loop)"),
        "expected a for-loop declaration, got: {sexpr}"
    );
    assert!(
        sexpr.contains("(kind for-loop-variable)"),
        "expected a for-loop-variable declaration for `i`, got: {sexpr}"
    );
    assert!(
        !sexpr.contains("unsupported_action_definition_member"),
        "did not expect unsupported_action_definition_member, got: {sexpr}"
    );
    assert!(
        !sexpr.contains("(status unresolved)"),
        "expected the for-loop range `items` to resolve to its sibling action, got: {sexpr}"
    );
}

/// `UseCaseDefBodyElement::ActorUsage` (`actor <name> : <Type>;`) was unconditionally
/// unsupported despite being a fully typed node (name, mandatory `type_name`, membership).
/// Wires it into the shared case-family body walker (`lower_actor_usage`), mirroring
/// `lower_requirement_actor_decl`'s shape.
#[test]
fn case_family_actor_usage_resolves() {
    let sexpr = semantic_sexpr_for(
        "package P { part def Person; use case def U { actor driver : Person; } }",
    );
    assert!(
        sexpr.contains("(kind case-actor)"),
        "expected a case-actor declaration for `driver`, got: {sexpr}"
    );
    assert!(
        !sexpr.contains("unsupported_use_case_definition_member"),
        "did not expect unsupported_use_case_definition_member, got: {sexpr}"
    );
    assert!(
        !sexpr.contains("(status unresolved)"),
        "expected `driver`'s `Person` type to resolve, got: {sexpr}"
    );
}

/// `UseCaseDefBodyElement::CaseReturnDecl` (`return [part|attribute]? [:>>]? <name>?
/// [:|:>] <Type> [= expr];`) is a fully typed node (declared name, redefinition target, typed
/// or subsetting type reference, bound value) but was unconditionally unsupported. Wires it
/// (`lower_case_return_decl`), mirroring `lower_parameter_declaration`'s shape: a `:>>`
/// redefinition target lowers as an authored `Redefinition` reference, and a `:`-typed name
/// lowers as a `FeatureTyping` reference.
#[test]
fn case_return_decl_resolves_redefinition_and_type() {
    let sexpr = semantic_sexpr_for(
        "package P { part def Engine; part def selectedAlternative; analysis def A { return part :>> selectedAlternative : Engine; } }",
    );
    assert!(
        sexpr.contains("(kind redefinition)"),
        "expected a redefinition relationship for the `:>>` target, got: {sexpr}"
    );
    assert!(
        !sexpr.contains("unsupported_analysis_case_definition_member"),
        "did not expect unsupported_analysis_case_definition_member, got: {sexpr}"
    );
    assert!(
        !sexpr.contains("(status unresolved)"),
        "expected both the redefinition target and the `Engine` type to resolve, got: {sexpr}"
    );
}

/// A bare `return <name> = <expr>;` (no type, no `part`/`attribute` keyword, no `:>>`) is the
/// anonymous-declared-name shape of `CaseReturnDecl`; its value expression should be lowered
/// through the same `classify_expression`/`lower_calc_expression` pipeline `lower_return_
/// decl` (a calc's own `return`) uses.
#[test]
fn case_return_decl_value_expression_resolves() {
    let sexpr = semantic_sexpr_for(
        "package P { analysis def A { attribute source; return computed = source; } }",
    );
    assert!(
        sexpr.contains("(kind parameter)"),
        "expected an anonymous parameter declaration for the bare return, got: {sexpr}"
    );
    assert!(
        !sexpr.contains("unsupported_analysis_case_definition_member"),
        "did not expect unsupported_analysis_case_definition_member, got: {sexpr}"
    );
    assert!(
        !sexpr.contains("(status unresolved)"),
        "expected `source` to resolve as the return value's operand, got: {sexpr}"
    );
}

/// `UseCaseDefBodyElement::Expression` (a bare result expression directly in an analysis/case
/// body, e.g. `vehicle.mass`) mirrors `CalcDefBodyElement::Expression`'s identical shape: it is
/// the enclosing declaration's own evaluated result, not a new nested declaration.
#[test]
fn case_family_bare_expression_resolves_as_own_result() {
    let sexpr = semantic_sexpr_for(
        "package P { part def Vehicle { attribute mass; } analysis def A { in vehicle : Vehicle; vehicle.mass } }",
    );
    assert!(
        sexpr.contains("(kind memberAccessOperand)"),
        "expected a memberAccessOperand reference for `vehicle.mass`, got: {sexpr}"
    );
    assert!(
        !sexpr.contains("unsupported_analysis_case_definition_member"),
        "did not expect unsupported_analysis_case_definition_member, got: {sexpr}"
    );
}

/// `UseCaseDefBodyElement::Assign`/`ForLoop`/`ThenAction`/`FlowUsage` all already had working
/// `lower_*` functions shared with `ActionDefBodyElement`/`ActionUsageBodyElement`, but were
/// never dispatched from the case-family body walker. Wires all four through the same shared
/// functions.
#[test]
fn case_family_shares_action_body_statement_wiring() {
    let sexpr = semantic_sexpr_for(
        "package P { analysis def A { attribute x; for i in 1 { assign x := i; } } }",
    );
    assert!(
        sexpr.contains("(kind for-loop)"),
        "expected a for-loop declaration inside the analysis def body, got: {sexpr}"
    );
    assert!(
        sexpr.contains("(kind assign)"),
        "expected an assign declaration nested inside the for-loop body, got: {sexpr}"
    );
    assert!(
        !sexpr.contains("unsupported_analysis_case_definition_member"),
        "did not expect unsupported_analysis_case_definition_member, got: {sexpr}"
    );
}

/// `PerformBodyElement::Action` (an anonymous `perform action { ... }`'s own body, e.g. the
/// OMG spec Annex A vehicle model's `perform action startVehicle { action turnVehicleOn send
/// ... via ...; }`) was unconditionally unsupported despite wrapping the exact same
/// `ActionUsageBodyElement` shape `lower_action_usage_body` already dispatches -- wires it
/// through the shared `lower_action_usage_body_element` dispatcher.
#[test]
fn perform_action_body_element_dispatches_nested_action_usage() {
    let sexpr = semantic_sexpr_for(
        "package P { part def Driver { port p1; } part part0 { perform action startVehicle { action turnVehicleOn send ignitionCmd via driver.p1 { in ignitionCmd:IgnitionCmd; } } } }",
    );
    assert!(
        sexpr.contains("(kind action)"),
        "expected a nested action-usage declaration inside the perform body, got: {sexpr}"
    );
    assert!(
        sexpr.contains("(kind memberAccessOperand)"),
        "expected the send-usage's dotted `via driver.p1` clause to resolve as memberAccessOperand, got: {sexpr}"
    );
    assert!(
        !sexpr.contains("unsupported_action_usage_member"),
        "did not expect unsupported_action_usage_member, got: {sexpr}"
    );
}

/// `Expression::Null` (KerML `null`) had no arm in `lower_constraint_expression`, so `assign x
/// := null;` fell through to unsupported even though it needs no reference resolution at all,
/// mirroring the existing literal arms.
#[test]
fn assign_value_null_literal_is_supported() {
    let sexpr = semantic_sexpr_for("package P { action def Act { assign x := null; } }");
    assert!(
        sexpr.contains("(kind assign)"),
        "expected an assign declaration, got: {sexpr}"
    );
    assert!(
        !sexpr.contains("unsupported_action_definition_member"),
        "did not expect unsupported_action_definition_member, got: {sexpr}"
    );
}

/// `flow of <payload> from <a> to <b>;` (the payload-first anonymous flow shorthand, BNF §6
/// G12) was unconditionally unsupported purely because `payload.is_some()` was treated the
/// same as a genuinely out-of-scope named/typed flow -- widens `lower_flow_usage` to resolve
/// the payload's type as a new `FlowPayloadType` reference alongside `FlowSource`/
/// `FlowTarget`.
#[test]
fn flow_usage_with_payload_only_resolves() {
    let sexpr = semantic_sexpr_for(
        "package P { item def Exposure; action def Focus { out xrsl: Exposure; } action def Shoot { in xsf: Exposure; } action takePicture { action focus: Focus; action shoot: Shoot; flow of Exposure from focus.xrsl to shoot.xsf; } }",
    );
    assert!(
        sexpr.contains("(kind flow)"),
        "expected a flow declaration, got: {sexpr}"
    );
    assert!(
        sexpr.contains("(kind flowPayloadType)"),
        "expected the payload type to resolve as flowPayloadType, got: {sexpr}"
    );
    assert!(
        !sexpr.contains("unsupported_action_usage_member"),
        "did not expect unsupported_action_usage_member, got: {sexpr}"
    );
}

#[test]
fn a_bare_bound_sets_both_multiplicity_bounds() {
    let sexpr = semantic_sexpr_for("package P { part def Wheel; part wheels : Wheel[3]; }");
    assert!(
        sexpr.contains("(multiplicity (lower 3) (upper 3))"),
        "expected `[3]` to set both bounds to 3, got: {sexpr}"
    );
}

/// `[*]` writes neither bound and `[1..*]` writes only the lower one, so both render their
/// missing side as `unbounded` -- but a declaration with no `[...]` at all publishes no
/// multiplicity fact whatsoever, which is a different answer from `[*]`.
#[test]
fn unwritten_and_absent_multiplicity_bounds_stay_distinct() {
    let unbounded = semantic_sexpr_for("package P { part def Wheel; part wheels : Wheel[*]; }");
    assert!(
        unbounded.contains("(multiplicity (lower unbounded) (upper unbounded))"),
        "expected `[*]` to publish an unbounded multiplicity fact, got: {unbounded}"
    );

    let lower_only = semantic_sexpr_for("package P { part def Wheel; part wheels : Wheel[1..*]; }");
    assert!(
        lower_only.contains("(multiplicity (lower 1) (upper unbounded))"),
        "expected `[1..*]` to keep its authored lower bound, got: {lower_only}"
    );

    let absent = semantic_sexpr_for("package P { part def Wheel; part wheels : Wheel; }");
    assert!(
        !absent.contains("(multiplicity"),
        "expected no multiplicity fact when none is authored, got: {absent}"
    );
}

/// A bound the parser records as a non-literal `Expression` is published as an explicit
/// non-literal fact rather than folded, dropped, or re-read from source text.
#[test]
fn a_non_literal_multiplicity_bound_is_published_as_an_expression() {
    let sexpr = semantic_sexpr_for(
        "package P { part def Wheel; attribute n : Integer; part wheels : Wheel[1..n]; }",
    );
    assert!(
        sexpr.contains("(multiplicity (lower 1) (upper expression))"),
        "expected the non-literal upper bound published as `expression`, got: {sexpr}"
    );
}

/// A `doc` body element annotates the declaration owning that body, and the recorded text is
/// the body processed per KerML 8.2.3.3.2 note 1 (leading white space after `/*` removed).
#[test]
fn doc_comments_bind_to_the_declaration_owning_their_body() {
    let sexpr = semantic_sexpr_for("package P { part def Wheel { doc /* a wheel */ } }");
    assert!(
        sexpr.contains(r#"(documentation (doc (text "a wheel ")))"#),
        "expected the doc comment bound to the part def, got: {sexpr}"
    );
}

/// All five authored value spellings stay distinguishable: `=`, `:=`, `default =`,
/// `default :=`, and the operator-less bare `default`.
#[test]
fn a_named_declaration_under_an_anonymous_owner_renders_an_explicit_path() {
    let sexpr = semantic_sexpr_for(
        "package P { action def A { action x; if x { action y; } else { action z; } } }",
    );
    assert!(
        sexpr.contains(
            r#"(path (named (kind package) (name "P")) (named (kind action-def) (name "A")) (anonymous (kind if) (ordinal 0)) (named (kind action) (name "y")))"#
        ),
        "expected the branch member to render an explicit path, got: {sexpr}"
    );
    assert!(
        !sexpr.contains(r#"(qualified-name "P::A::::y")"#),
        "expected no ambiguous empty-segment qualified name, got: {sexpr}"
    );
}

#[test]
fn binding_connector_query_uses_the_same_paired_fact_for_kerml_binding_members() {
    let published = publication_for(&[(
        "memory://kerml-binding.sysml",
        r#"
package Binding {
classifier C {
    feature left : Integer;
    feature right : Integer;
    binding left = right;
}
}
"#,
    )]);
    let values = match published.binding_connectors().answer {
        QueryAnswer::Resolved(values) => values,
        other => panic!("expected resolved binding connector, got {other:?}"),
    };
    assert_eq!(values.len(), 1);
    assert!(matches!(values[0].source, BindingEndpoint::Resolved(_)));
    assert!(matches!(values[0].target, BindingEndpoint::Resolved(_)));
    assert_eq!(values[0].provenance, RelationshipProvenance::Authored);
}

/// `connections(root)` publishes every `connect` / `interface` connector reachable from an
/// element, with its type and resolved ends -- bare, dotted, named, and unresolved.
#[test]
fn connection_graph_publishes_connectors_with_resolved_ends() {
    let published = publication_for(&[(
        "memory://connections.sysml",
        "package P {\n\
         \tport def Pt;\n\
         \tpart def Pump { port inlet : Pt; port outlet : Pt; }\n\
         \tinterface def If :> BaseIf { end a : Pt; end b : Pt; }\n\
         \tinterface def BaseIf;\n\
         \tpart system {\n\
         \t\tpart pumpA : Pump;\n\
         \t\tpart pumpB : Pump;\n\
         \t\tconnect pumpA to pumpB;\n\
         \t\tconnect pumpA.outlet to pumpB.inlet;\n\
         \t\tconnect pumpA to keyed references pumpB.inlet;\n\
         \t\tinterface link : If connect pumpA.outlet to pumpB.inlet;\n\
         \t\tconnect pumpA.outlet to missing.port;\n\
         \t}\n\
         }",
    )]);
    let system = identity_of(&published, "memory://connections.sysml", "P::system");
    let graph = settled(published.connections(system));
    assert_eq!(graph.root, system);
    // Four `connect`s + one `interface` usage; the `interface def`s are not under `system`.
    assert_eq!(graph.connectors.len(), 5, "{:?}", graph.connectors);

    let bare = &graph.connectors[0];
    assert_eq!(bare.kind, ConnectorKind::Connection);
    assert_eq!(bare.ends.len(), 2);
    assert!(matches!(
        bare.ends[0].endpoint,
        ConnectorEndpoint::Feature(RelationshipTarget::Resolved(_))
    ));
    assert!(bare.ends[0].declaration.is_none());
    assert_eq!(bare.ends[0].multiplicity, MultiplicityFacts::Absent);

    let dotted = &graph.connectors[1];
    match &dotted.ends[0].endpoint {
        ConnectorEndpoint::FeatureChain {
            root,
            terminal,
            authored,
            ..
        } => {
            // `pumpA.outlet` — the component instance and the port are both resolved.
            let RelationshipTarget::Resolved(root) = root else {
                panic!("expected a resolved feature-chain root, got {root:?}");
            };
            assert_eq!(
                published.qualified_name(*root),
                Some("P::system::pumpA"),
                "the feature-chain root is the specific part usage"
            );
            assert!(matches!(terminal, RelationshipTarget::Resolved(_)));
            assert_eq!(authored.as_ref(), "pumpA::outlet");
        }
        other => panic!("expected a feature chain, got {other:?}"),
    }

    let unresolved_end = graph
        .connectors
        .iter()
        .flat_map(|connector| connector.ends.iter())
        .find_map(|end| match &end.endpoint {
            ConnectorEndpoint::FeatureChain {
                terminal, authored, ..
            } if authored.as_ref() == "missing::port" => Some(terminal.clone()),
            _ => None,
        })
        .expect("the unresolved dotted end");
    assert_eq!(unresolved_end, RelationshipTarget::Unresolved);

    let interface = graph
        .connectors
        .iter()
        .find(|connector| connector.kind == ConnectorKind::Interface)
        .expect("the interface usage");
    assert!(matches!(
        interface.declared_type,
        RelationshipTarget::Resolved(_)
    ));

    // A mixed `connect a to b references c.d`: bare end then named end, in authored order.
    let mixed = graph
        .connectors
        .iter()
        .find(|connector| {
            connector.ends.len() == 2
                && connector.ends[0].declaration.is_none()
                && connector.ends[1].declaration.is_some()
        })
        .expect("the mixed bare+named connector");
    assert!(matches!(
        mixed.ends[0].endpoint,
        ConnectorEndpoint::Feature(RelationshipTarget::Resolved(_))
    ));
    assert!(matches!(
        mixed.ends[1].endpoint,
        ConnectorEndpoint::FeatureChain { .. }
    ));

    // `connections(If)` — a `connection`/`interface def` publishes its declared-but-unwired
    // ends as `Unconnected` carrying their own identities.
    let if_def = identity_of(&published, "memory://connections.sysml", "P::If");
    let if_graph = settled(published.connections(if_def));
    let if_connector = &if_graph.connectors[0];
    assert_eq!(if_connector.ends.len(), 2);
    assert!(if_connector
        .ends
        .iter()
        .all(|end| end.endpoint == ConnectorEndpoint::Unconnected && end.declaration.is_some()));

    // A leaf with no connectors under it yields an empty graph.
    let pump = identity_of(&published, "memory://connections.sysml", "P::Pump");
    assert!(settled(published.connections(pump)).connectors.is_empty());
}

/// `model_projection` composes the per-element query groups into one deterministic whole-model
/// answer: workspace-only elements in canonical order with their relationship families, resolved
/// expression trees and metadata annotations, every connector, a publication envelope, and an
/// explicit truncation record.
#[test]
fn model_projection_composes_elements_connectors_and_envelope() {
    let published = publication_for(&[(
        "memory://projection.sysml",
        "package P {\n\
         \tpart def Base;\n\
         \tpart def Engine :> Base {\n\
         \t\tattribute power;\n\
         \t\tconstraint pos { power > 0 }\n\
         \t}\n\
         \tmetadata def Note { attribute note; }\n\
         \tport def Pt;\n\
         \tpart def Car {\n\
         \t\t@Note { note = 1; }\n\
         \t\tpart l : Engine { port p : Pt; }\n\
         \t\tpart r : Engine { port p : Pt; }\n\
         \t\tconnect l.p to r.p;\n\
         \t}\n\
         }",
    )]);

    let projection = settled(published.model_projection(usize::MAX));
    assert_eq!(projection.schema_version, MODEL_PROJECTION_SCHEMA_VERSION);
    assert_eq!(projection.envelope.phase, ProjectionPhase::Resolved);
    assert!(projection.envelope.completeness.is_complete());
    // No library admitted: every admitted document is workspace-authored.
    assert_eq!(
        projection.envelope.admitted,
        AdmittedSourceCounts {
            workspace: 1,
            ..AdmittedSourceCounts::default()
        }
    );

    assert!(projection
        .elements
        .iter()
        .all(|element| element.source == ElementSource::Workspace));
    assert_eq!(
        projection.truncation.elements_total,
        projection.elements.len()
    );
    assert_eq!(
        projection.truncation.elements_returned,
        projection.elements.len()
    );
    assert!(!projection.truncation.is_truncated());

    let find = |qualified: &str| {
        let id = identity_of(&published, "memory://projection.sysml", qualified);
        projection
            .elements
            .iter()
            .find(|element| element.identity == id)
            .unwrap_or_else(|| panic!("{qualified} not in projection"))
    };

    // The Engine part def carries its authored specialization of Base.
    assert_eq!(
        find("P::Engine").details.specialization.outcome,
        RelationshipOutcome::Resolved
    );
    // The constraint's expression tree is resolved and carried inline.
    let constraint = find("P::Engine::pos");
    assert_eq!(constraint.expression.outcome, ExpressionOutcome::Resolved);
    assert!(constraint.expression.root.is_some());
    // A plain part def authored no expression.
    assert_eq!(
        find("P::Base").expression.outcome,
        ExpressionOutcome::NotApplicable
    );
    // The Car part def carries the `@Note` metadata annotation.
    assert_eq!(find("P::Car").metadata_annotations.len(), 1);

    // The `connect l.p to r.p` connector is projected once, whole-workspace.
    assert_eq!(projection.connectors.len(), 1);
    assert_eq!(projection.connectors[0].kind, ConnectorKind::Connection);
    assert_eq!(projection.connectors[0].ends.len(), 2);

    // `max_nodes` bounds the element list and records the truncation; the envelope and
    // connectors are unaffected by the bound.
    let truncated = settled(published.model_projection(3));
    assert_eq!(truncated.elements.len(), 3);
    assert_eq!(truncated.truncation.elements_returned, 3);
    assert_eq!(
        truncated.truncation.elements_total,
        projection.truncation.elements_total
    );
    assert!(truncated.truncation.is_truncated());
    assert_eq!(truncated.connectors.len(), 1);
    assert_eq!(truncated.envelope.phase, ProjectionPhase::Resolved);
}

#[test]
fn binding_connector_checks_are_manifest_scoped_and_preserve_first_missing_prerequisite() {
    let published = publication_for(&[(
        "memory://binding-rule-family.sysml",
        "package Binding { action def Act { action start; action done; bind start = done; } }",
    )]);
    // The result-expression rules are decided where they hold vacuously, as here; the snapshot
    // corpus pins their unsupported (occupied) and unresolved (recovered body) outcomes.
    let expected = [
        (
            BindingConnectorCheckKind::ConstructorExpressionResultDefaultValueTbd,
            BindingConnectorValidationPrerequisite::NormativeSpecificationTbd,
        ),
        (
            BindingConnectorCheckKind::InvocationExpressionDefaultValueTbd,
            BindingConnectorValidationPrerequisite::NormativeSpecificationTbd,
        ),
        (
            BindingConnectorCheckKind::AcceptActionUsageReceiver,
            BindingConnectorValidationPrerequisite::AcceptActionUsageReceiverEndpointFacts,
        ),
        (
            BindingConnectorCheckKind::SatisfyRequirementUsage,
            BindingConnectorValidationPrerequisite::SatisfyRequirementUsageEndpointFacts,
        ),
    ];

    for (rule, prerequisite) in expected {
        let outcome = match published.binding_connector_validation(rule).answer {
            QueryAnswer::Resolved(outcome) => outcome,
            other => panic!("expected resolved validation outcome for {rule:?}, got {other:?}"),
        };
        assert_eq!(
            outcome,
            BindingConnectorValidationOutcome::Unsupported { prerequisite },
            "{rule:?} must not be mistaken for a satisfied predicate before its canonical endpoint facts exist"
        );
    }
}

#[test]
fn redefinition_checks_are_evaluated_over_published_role_facts() {
    let published = publication_for(&[(
        "memory://redefinition-rule-family.sysml",
        "package Model { classifier Parent { feature shared; } classifier Child :> Parent { feature shared; } }",
    )]);
    // Checks whose role facts are published are evaluated, never reported as unsupported. This
    // model has no end feature, for loop, feature chain expression, case objective, parameter,
    // result, constructor, assignment, state action or view rendering, so each holds vacuously; the snapshot
    // corpus carries the occupied cases.
    for rule in [
        RedefinitionCheckKind::FeatureEnd,
        RedefinitionCheckKind::FeatureOwnedCrossFeatureSpecialization,
        RedefinitionCheckKind::FeatureParameter,
        RedefinitionCheckKind::FeatureResult,
        RedefinitionCheckKind::ConstructorExpressionResultFeature,
        RedefinitionCheckKind::AssignmentActionUsageAccessedFeature,
        RedefinitionCheckKind::AssignmentActionUsageReferent,
        RedefinitionCheckKind::AssignmentActionUsageStartingAt,
        RedefinitionCheckKind::FeatureChainExpressionSourceTarget,
        RedefinitionCheckKind::FeatureChainExpressionTarget,
        RedefinitionCheckKind::ForLoopActionUsageVar,
        RedefinitionCheckKind::RequirementUsageObjective,
        RedefinitionCheckKind::ActionUsageStateAction,
        RedefinitionCheckKind::RenderingUsage,
    ] {
        assert_eq!(
            published.redefinition_check(rule),
            QueryOutcome::new(
                published.completeness(),
                QueryAnswer::Resolved(RedefinitionCheckOutcome::Satisfied),
            ),
            "{rule:?} is evaluated over its published role facts"
        );
    }
}

#[test]
fn redefinition_check_outcomes_have_cold_warm_and_schedule_parity() {
    let sources = [(
        "memory://redefinition-parity.sysml",
        "package Model { classifier Parent { feature shared; } classifier Child :> Parent { feature shared; } }",
    )];
    let sequential = detail_publication(&sources, ConstructionSchedule::Sequential);
    let parallel = detail_publication(&sources, ConstructionSchedule::Parallel);
    let warm = detail_publication(&sources, ConstructionSchedule::Sequential);
    let query = |published: &PublishedResolution| {
        [
            RedefinitionCheckKind::FeatureEnd,
            RedefinitionCheckKind::FeatureFlowFeature,
            RedefinitionCheckKind::FeatureOwnedCrossFeatureSpecialization,
            RedefinitionCheckKind::FeatureParameter,
            RedefinitionCheckKind::FeatureResult,
            RedefinitionCheckKind::ConstructorExpressionResultFeature,
            RedefinitionCheckKind::FeatureChainExpressionSourceTarget,
            RedefinitionCheckKind::FeatureChainExpressionTarget,
            RedefinitionCheckKind::ActionUsageStateAction,
            RedefinitionCheckKind::AssignmentActionUsageAccessedFeature,
            RedefinitionCheckKind::AssignmentActionUsageReferent,
            RedefinitionCheckKind::AssignmentActionUsageStartingAt,
            RedefinitionCheckKind::ForLoopActionUsageVar,
            RedefinitionCheckKind::RequirementUsageObjective,
            RedefinitionCheckKind::RenderingUsage,
        ]
        .map(|rule| settled(published.redefinition_check(rule)))
    };
    assert_eq!(query(&sequential), query(&parallel));
    assert_eq!(query(&sequential), query(&warm));
}

#[test]
fn specialization_checks_have_cold_warm_and_schedule_parity() {
    let sources = [(
        "memory://specialization-check-rule-family.sysml",
        "package Model { classifier Parent { feature shared; } classifier Child :> Parent { feature shared; } }",
    )];
    let sequential = detail_publication(&sources, ConstructionSchedule::Sequential);
    let parallel = detail_publication(&sources, ConstructionSchedule::Parallel);
    let warm = detail_publication(&sources, ConstructionSchedule::Sequential);
    let rules = [
        SpecializationCheckKind::UsageVariationDefinition,
        SpecializationCheckKind::UsageVariationUsage,
    ];
    let query = |published: &PublishedResolution| {
        rules.map(|rule| settled(published.specialization_check(rule)))
    };
    assert_eq!(query(&sequential), query(&parallel));
    assert_eq!(query(&sequential), query(&warm));
}

#[test]
fn owned_cross_features_are_implied_typed_by_their_owners_effective_types() {
    let sources = [(
        "memory://owned-cross-feature.kerml",
        "package Model { classifier Thing; feature baseEndpoint : Thing; assoc Link { end crossing [1] feature endpoint :>> baseEndpoint; } }",
    )];
    let sequential = detail_publication(&sources, ConstructionSchedule::Sequential);
    let parallel = detail_publication(&sources, ConstructionSchedule::Parallel);
    let warm = detail_publication(&sources, ConstructionSchedule::Sequential);
    let query = |published: &PublishedResolution| {
        let cross = symbol_named(
            published,
            "memory://owned-cross-feature.kerml",
            "Model::Link::endpoint::crossing",
        );
        let thing = symbol_named(
            published,
            "memory://owned-cross-feature.kerml",
            "Model::Thing",
        );
        let types = settled(published.direct_types(cross));
        assert_eq!(types.len(), 1);
        assert_eq!(types[0].symbol, thing);
        assert_eq!(types[0].provenance, RelationshipProvenance::Implied);
        assert_eq!(
            settled(
                published.specialization_check(SpecializationCheckKind::FeatureOwnedCrossFeature,)
            ),
            SpecializationCheckOutcome::Satisfied,
        );
        (
            types,
            settled(published.all_supertypes(cross, SpecializationScope::AnySpecialization)),
        )
    };
    assert_eq!(query(&sequential), query(&parallel));
    assert_eq!(query(&sequential), query(&warm));
}

#[test]
fn feature_valuations_publish_value_result_endpoints_and_implied_subsetting() {
    let sources = [(
        "memory://feature-valuations.kerml",
        "package Model { classifier Thing; feature source : Thing; feature inferred = source; feature 'typed' : Thing = source; out feature directed = source; feature defaulted default = source; }",
    )];
    let sequential = detail_publication(&sources, ConstructionSchedule::Sequential);
    let parallel = detail_publication(&sources, ConstructionSchedule::Parallel);
    let warm = detail_publication(&sources, ConstructionSchedule::Sequential);
    let query = |published: &PublishedResolution| {
        let inferred = identity_of(
            published,
            "memory://feature-valuations.kerml",
            "Model::inferred",
        );
        let relationships = settled(published.inspect(inferred))
            .relationships
            .into_vec()
            .into_iter()
            .filter(|relationship| relationship.kind == "subsetting")
            .collect::<Vec<_>>();
        let implied = relationships
            .iter()
            .find(|relationship| relationship.provenance == RelationshipProvenance::Implied)
            .expect("the untyped, undirected regular valuation must imply a Subsetting");
        let RelationshipTarget::Resolved(result) = implied.target else {
            panic!("the implied valuation target must be settled")
        };
        let result_details = settled(published.element_details(result));
        assert_eq!(result_details.inspection.kind, ElementKind::Feature);
        let expression = result_details
            .owner
            .as_ref()
            .expect("the result must be owned by its value Expression");
        assert_eq!(expression.kind, ElementKind::Expression);
        let expression_details = settled(published.element_details(expression.identity));
        assert_eq!(
            expression_details
                .owner
                .as_ref()
                .map(|owner| owner.identity),
            Some(inferred),
        );
        let feature_evaluation = settled(published.evaluate(inferred));
        let expression_evaluation = settled(published.evaluate(expression.identity));
        assert_eq!(feature_evaluation.state, expression_evaluation.state);
        assert_eq!(feature_evaluation.units, expression_evaluation.units);
        assert_eq!(
            feature_evaluation.expected_measurement, expression_evaluation.expected_measurement,
            "the valued Feature must project its canonical value Expression evaluation",
        );
        for suppressed_name in ["typed", "directed", "defaulted"] {
            let suppressed = identity_of(
                published,
                "memory://feature-valuations.kerml",
                &format!("Model::{suppressed_name}"),
            );
            assert!(
                settled(published.inspect(suppressed))
                    .relationships
                    .iter()
                    .all(|relationship| !(relationship.kind == "subsetting"
                        && relationship.provenance == RelationshipProvenance::Implied)),
                "{suppressed_name} must not receive the conditional implied Subsetting",
            );
        }
        assert_eq!(
            settled(published.specialization_check(SpecializationCheckKind::FeatureValuation,)),
            SpecializationCheckOutcome::Satisfied,
        );
        (relationships, result_details, expression_details)
    };
    assert_eq!(query(&sequential), query(&parallel));
    assert_eq!(query(&sequential), query(&warm));
}

#[test]
fn binding_connector_facts_have_sequential_parallel_and_source_order_parity() {
    let sources = [
        (
            "memory://z.sysml",
            "package Z { action def Act { action start; action done; bind start = done; } }",
        ),
        ("memory://a.sysml", "package A { action def Other; }"),
    ];
    let build_with = |sources: &[(&str, &str)], schedule| {
        build(
            BuildRequest::new(
                sources
                    .iter()
                    .map(|(identity, source)| {
                        SourceInput::new(*identity, (*source).to_string(), SourceKind::Workspace)
                    })
                    .collect(),
                schedule,
                "contract-v1",
            )
            .unwrap(),
        )
        .unwrap()
    };
    let permuted = [sources[1], sources[0]];
    let render = |published: &PublishedResolution| match published.binding_connectors().answer {
        QueryAnswer::Resolved(values) => values,
        other => panic!("expected binding facts, got {other:?}"),
    };
    let sequential = build_with(&sources, ConstructionSchedule::Sequential);
    let parallel = build_with(&sources, ConstructionSchedule::Parallel);
    let reordered = build_with(&permuted, ConstructionSchedule::Sequential);
    assert_eq!(render(&sequential), render(&parallel));
    assert_eq!(render(&sequential), render(&reordered));
}

#[test]
fn effective_features_follow_usage_typing_and_nearest_inheritance_with_shadowing() {
    let published = publication_for(&[(
        "memory://features.sysml",
        r#"
package P {
part def Base {
    attribute inherited;
    attribute shadowed;
}
part def Vehicle :> Base {
    attribute direct;
    attribute shadowed;
}
part vehicle : Vehicle;
}
"#,
    )]);
    let entries = match published
        .search_elements(ElementSearch {
            kind: ElementKind::PartUsage,
            source: ElementSource::Workspace,
        })
        .answer
    {
        QueryAnswer::Resolved(entries) => entries,
        other => panic!("expected part usage, got {other:?}"),
    };
    let vehicle = entries
        .iter()
        .find(|entry| published.qualified_name(entry.identity) == Some("P::vehicle"))
        .expect("vehicle usage");
    let features = match published.effective_features(vehicle.identity).answer {
        QueryAnswer::Resolved(features) => features,
        other => panic!("expected effective features, got {other:?}"),
    };
    assert_eq!(
        features
            .iter()
            .map(|entry| published.qualified_name(entry.identity).unwrap_or_default())
            .collect::<Vec<_>>(),
        vec![
            "P::Vehicle::direct",
            "P::Vehicle::shadowed",
            "P::Base::inherited"
        ]
    );
}

#[test]
fn conformance_is_reflexive_and_transitive() {
    let published = publication_for(&[(
        "memory://types.sysml",
        "package P { part def A; part def B :> A; part def C :> B; }",
    )]);
    let a = symbol_named(&published, "memory://types.sysml", "P::A");
    let c = symbol_named(&published, "memory://types.sysml", "P::C");

    assert_eq!(
        conformance(published.conforms_to(a, a, SpecializationScope::AnySpecialization)),
        Conformance::Conforms,
        "a type conforms to itself"
    );
    assert_eq!(
        conformance(published.conforms_to(c, a, SpecializationScope::AnySpecialization)),
        Conformance::Conforms,
        "C :> B :> A conforms through the chain"
    );
    assert_eq!(
        conformance(published.conforms_to(a, c, SpecializationScope::AnySpecialization)),
        Conformance::DoesNotConform,
        "conformance is directional"
    );
}

#[test]
fn all_supertypes_includes_the_type_itself() {
    let published = publication_for(&[(
        "memory://types.sysml",
        "package P { part def A; part def B :> A; }",
    )]);
    let a = symbol_named(&published, "memory://types.sysml", "P::A");
    let b = symbol_named(&published, "memory://types.sysml", "P::B");

    let supertypes = symbols(published.all_supertypes(b, SpecializationScope::AnySpecialization));
    assert!(
        supertypes.contains(&b) && supertypes.contains(&a),
        "the Pilot's allSupertypes is reflexive, got: {supertypes:?}"
    );
}

/// A feature reaches its type through `FeatureTyping`, which is a `Specialization` but not a
/// `Subclassification`. Asking in the narrower scope must not return it.
#[test]
fn specialization_scope_selects_which_paths_count() {
    let published = publication_for(&[(
        "memory://types.sysml",
        "package P { part def A; part def B :> A; part b : B; }",
    )]);
    let a = symbol_named(&published, "memory://types.sysml", "P::A");
    let b = symbol_named(&published, "memory://types.sysml", "P::B");
    let usage = symbol_named(&published, "memory://types.sysml", "P::b");

    assert_eq!(
        conformance(published.conforms_to(usage, a, SpecializationScope::AnySpecialization)),
        Conformance::Conforms,
        "the usage reaches A through its typing"
    );
    assert_eq!(
        conformance(published.conforms_to(usage, a, SpecializationScope::Subclassification)),
        Conformance::DoesNotConform,
        "a typing edge is not classifier generalization"
    );
    assert_eq!(
        conformance(published.conforms_to(b, a, SpecializationScope::Subclassification)),
        Conformance::Conforms,
        "`:>` between part defs is classifier generalization"
    );
}

#[test]
fn direct_subtypes_reports_the_reverse_edge() {
    let published = publication_for(&[(
        "memory://types.sysml",
        "package P { part def A; part def B :> A; part def C :> A; }",
    )]);
    let a = symbol_named(&published, "memory://types.sysml", "P::A");
    let b = symbol_named(&published, "memory://types.sysml", "P::B");
    let c = symbol_named(&published, "memory://types.sysml", "P::C");

    let subtypes = symbols(published.direct_subtypes(a, SpecializationScope::Subclassification));
    assert!(
        subtypes.contains(&b) && subtypes.contains(&c) && subtypes.len() == 2,
        "expected both direct specializers, got: {subtypes:?}"
    );
}

#[test]
fn an_untyped_feature_conforms_because_it_inherits_the_typing() {
    let published = publication_for(&[(
        "memory://types.sysml",
        "package P { part def T; part def A { part x : T; } part def B :> A { part y :>> x; } }",
    )]);
    let general = symbol_named(&published, "memory://types.sysml", "P::A::x");
    let specific = symbol_named(&published, "memory://types.sysml", "P::B::y");

    assert_eq!(
        conformance(published.feature_typing_conforms(specific, general)),
        Conformance::Conforms,
        "a redefinition that declares no typing takes the redefined feature's"
    );
    let effective = match published.effective_types(specific).answer {
        QueryAnswer::Resolved(types) => types,
        other => panic!("expected settled effective types, got: {other:?}"),
    };
    assert!(
        effective
            .iter()
            .any(|entry| matches!(entry.origin, EffectiveTypeOrigin::Inherited(_))),
        "the inherited typing must keep the feature it came from, got: {effective:?}"
    );
}

/// KerML §8.4.3.4 has two halves, and a consumer reporting a violation has to say which one
/// failed. Here the types conform and the featuring types do not.
#[test]
fn subsetting_conformance_reports_its_halves_separately() {
    let published = publication_for(&[(
        "memory://types.sysml",
        "package P { part def T; part def A { part x : T; } part def U { part y : T subsets x; } }",
    )]);
    let subsetting = symbol_named(&published, "memory://types.sysml", "P::U::y");
    let subsetted = symbol_named(&published, "memory://types.sysml", "P::A::x");

    let outcome = match published.subsetting_conforms(subsetting, subsetted).answer {
        QueryAnswer::Resolved(value) => value,
        other => panic!("expected a settled subsetting answer, got: {other:?}"),
    };
    assert_eq!(
        outcome.types,
        Conformance::Conforms,
        "both features are typed by T"
    );
    assert_eq!(
        outcome.featuring,
        Conformance::DoesNotConform,
        "U does not specialize A, so it cannot subset A's feature"
    );
}

/// A type query reads one declaration's row, so its answer is a property of that declaration's
/// type structure and nothing else. Growing the model around it must change neither the answer
/// nor its size -- if either moved, some part of the query would be reading the whole model.
#[test]
fn type_query_answers_do_not_grow_with_the_model() {
    let core = "package P { part def A; part def B :> A; part def C :> B; }";
    let mut padded = String::from("package P { part def A; part def B :> A; part def C :> B; }");
    for index in 0..200 {
        padded.push_str(&format!(" package Q{index} {{ part def U{index}; part def V{index} :> U{index}; part v{index} : V{index}; }}"));
    }

    let small = publication_for(&[("memory://types.sysml", core)]);
    let large = publication_for(&[("memory://types.sysml", &padded)]);

    let small_c = symbol_named(&small, "memory://types.sysml", "P::C");
    let large_c = symbol_named(&large, "memory://types.sysml", "P::C");
    let small_a = symbol_named(&small, "memory://types.sysml", "P::A");
    let large_a = symbol_named(&large, "memory://types.sysml", "P::A");

    assert_eq!(
        symbols(small.all_supertypes(small_c, SpecializationScope::AnySpecialization)).len(),
        symbols(large.all_supertypes(large_c, SpecializationScope::AnySpecialization)).len(),
        "C's supertypes are C, B and A whatever else the model contains"
    );
    assert_eq!(
        symbols(small.direct_subtypes(small_a, SpecializationScope::AnySpecialization)).len(),
        symbols(large.direct_subtypes(large_a, SpecializationScope::AnySpecialization)).len(),
        "only B specializes A directly, whatever else the model contains"
    );
    assert_eq!(
        conformance(small.conforms_to(small_c, small_a, SpecializationScope::AnySpecialization)),
        conformance(large.conforms_to(large_c, large_a, SpecializationScope::AnySpecialization)),
        "conformance is a property of the pair, not of the publication's size"
    );
}

/// The set entailments are query-time recursion rather than a closure lookup, so they need the
/// same complexity property the closure has: an answer is a function of the operand structure,
/// not of how much else the publication contains.
#[test]
fn set_entailment_answers_do_not_grow_with_the_model() {
    let core = "package P { classifier Base; classifier L :> Base; classifier R :> Base; \
                classifier U unions L, R; }";
    let mut padded = String::from(core);
    for index in 0..200 {
        padded.push_str(&format!(
            " package Q{index} {{ classifier A{index}; classifier B{index}; \
             classifier U{index} unions A{index}, B{index}; }}"
        ));
    }
    let small = publication_for(&[("memory://sets.kerml", core)]);
    let large = publication_for(&[("memory://sets.kerml", &padded)]);
    for (published, label) in [(&small, "small"), (&large, "large")] {
        let union = symbol_named(published, "memory://sets.kerml", "P::U");
        let base = symbol_named(published, "memory://sets.kerml", "P::Base");
        let left = symbol_named(published, "memory://sets.kerml", "P::L");
        assert_eq!(
            conformance(published.conforms_to(union, base, SpecializationScope::AnySpecialization)),
            Conformance::Conforms,
            "{label}: every operand of U is a Base, so U is one"
        );
        assert_eq!(
            conformance(published.conforms_to(left, union, SpecializationScope::AnySpecialization)),
            Conformance::Conforms,
            "{label}: each operand is included in the union it belongs to"
        );
    }
}

/// A union whose operands reach back to it is malformed, and the entailment has to answer rather
/// than recurse forever. The visiting set is what bounds it.
#[test]
fn mutually_recursive_unions_terminate() {
    let published = publication_for(&[(
        "memory://sets.kerml",
        "package P { classifier Other; classifier A unions B, Other; classifier B unions A, Other; }",
    )]);
    let a = symbol_named(&published, "memory://sets.kerml", "P::A");
    let other = symbol_named(&published, "memory://sets.kerml", "P::Other");
    // `A` is `B` union `Other`, and `B` is `A` union `Other`; nothing establishes that either
    // is an `Other`, and the answer is reached rather than looped over.
    assert_eq!(
        conformance(published.conforms_to(a, other, SpecializationScope::AnySpecialization)),
        Conformance::DoesNotConform
    );
}

/// The published closure carries only what the model actually specializes. A model with no
/// specialization at all publishes no ancestors, so the storage cannot quietly become
/// quadratic in declaration count.
#[test]
fn a_model_without_specialization_publishes_no_supertypes() {
    let published = publication_for(&[(
        "memory://types.sysml",
        "package P { part def A; part def B; part def C; }",
    )]);
    for name in ["P::A", "P::B", "P::C"] {
        let symbol = symbol_named(&published, "memory://types.sysml", name);
        let supertypes =
            symbols(published.all_supertypes(symbol, SpecializationScope::AnySpecialization));
        assert_eq!(supertypes, vec![symbol], "{name} should report only itself");
    }
}

/// Reusing settled outcomes is an optimisation, so it has to be invisible. Everything the
/// publication owns -- facts, type answers and diagnostics -- must come out identical.
#[test]
fn a_seeded_publication_matches_an_unseeded_one() {
    let (seeded, unseeded) =
        seeded_and_unseeded("package W { part def Car :> Lib::Wheel; attribute m : Lib::Mass; }");
    assert_eq!(
        seeded, unseeded,
        "a workspace built against a settled library must publish what a full build does"
    );
    assert!(
        seeded.contains("Lib::Base"),
        "the workspace should reach the library's own supertypes, got: {seeded}"
    );
}

/// A settled library contributes its resolved import references to the effective import
/// indexes rebuilt for a workspace publication. Omitting the settled prefix makes a public
/// import disappear only on the warm path, so a qualified metadata filter becomes unresolved
/// even though the same source resolves in a cold/full build.
#[test]
fn a_seeded_publication_preserves_publicly_reexported_filter_metadata() {
    let library = concat!(
        "standard library package Lib { ",
        "public import Systems::*; ",
        "package Systems { metadata def PartUsage; } ",
        "}"
    );
    let workspace = concat!(
        "package W { ",
        "part candidate; ",
        "view selected { expose candidate; filter @Lib::PartUsage; } ",
        "}"
    );
    let (seeded, unseeded) = seeded_and_unseeded_with_library(library, workspace);
    assert_eq!(
        seeded, unseeded,
        "publicly re-exported metadata must resolve identically with a library stratum"
    );
    assert!(
        seeded.contains("(filterMetadataTest (reference \"Lib::PartUsage\"))"),
        "the parity fixture must exercise the metadata filter reference: {seeded}"
    );
    assert!(
        !seeded.contains("(unresolved (reference \"Lib::PartUsage\"))"),
        "the publicly re-exported metadata reference must settle: {seeded}"
    );
}

/// The parity above only proves what the workspace it builds exercises, and a clean workspace
/// exercises no conformance rule. This one authors a violation of each family that reads a
/// library declaration, so a seeded build that answered any of them differently would show up.
#[test]
fn a_seeded_publication_matches_an_unseeded_one_for_feature_conformance() {
    let (seeded, unseeded) = seeded_and_unseeded(
        "package W { \
         part def Holder { part wrong : Lib::Mass; attribute right : Lib::Mass; } \
         part def Widened :> Lib::Wheel { part slot[0..*] : Lib::Wheel; } \
         part def Narrowed :> Lib::Wheel { part slot[1..2] : Lib::Wheel; } \
         part def Cycle :> Cycle; }",
    );
    assert_eq!(
        seeded, unseeded,
        "feature-conformance decisions must not depend on library-stratum reuse"
    );
    for code in ["incompatible_type_kind", "specialization_cycle"] {
        assert!(
            seeded.contains(code),
            "the parity workspace must actually exercise {code}, got: {seeded}"
        );
    }
}

/// A workspace root sharing a library root's name is the one way a workspace declaration can
/// change what a library reference resolves to. The guard has to notice and fall back, and the
/// fallback has to be invisible too.
#[test]
fn a_workspace_root_colliding_with_the_library_falls_back_to_a_full_solve() {
    let (seeded, unseeded) = seeded_and_unseeded(
        "package Lib { part def Intruder; } package W { part def Car :> Lib::Wheel; }",
    );
    assert_eq!(
        seeded, unseeded,
        "a colliding workspace root must not be answered from stale library outcomes"
    );
}

/// The library leaves `Missing` unresolved. A workspace that then declares a root by that name
/// would newly satisfy the library's own reference, so its outcomes cannot be reused.
#[test]
fn a_workspace_root_answering_an_unsettled_library_reference_falls_back() {
    let library = std::sync::Arc::new(
        build_library_stratum(vec![SourceInput::new(
            "memory://lib.sysml",
            "standard library package Lib { part def Wheel :> Missing; }".to_string(),
            SourceKind::StandardLibrary,
        )])
        .expect("library stratum"),
    );
    let workspace = "part def Missing;";
    let seeded = build(
        BuildRequest::with_library(
            vec![SourceInput::new(
                "memory://workspace.sysml",
                workspace.to_string(),
                SourceKind::Workspace,
            )],
            ConstructionSchedule::Sequential,
            "contract-v1",
            library,
        )
        .expect("seeded request"),
    )
    .expect("seeded build");
    // The projection reports workspace documents, so the library's own reference is not in it.
    // Its outcome is observable through the reverse type edge instead: if the stratum's
    // unresolved outcome had been reused, nothing would specialize `Missing`.
    let missing = symbol_named(&seeded, "memory://workspace.sysml", "Missing");
    let subtypes = symbols(seeded.direct_subtypes(missing, SpecializationScope::Subclassification));
    assert_eq!(
        subtypes.len(),
        1,
        "the library's reference must resolve against the workspace root rather than staying \
         unresolved from the stratum, got: {subtypes:?}"
    );
}

#[test]
fn a_library_document_cannot_be_admitted_twice() {
    let error = BuildRequest::with_library(
        vec![SourceInput::new(
            "memory://lib.sysml",
            LIBRARY_SOURCE.to_string(),
            SourceKind::Workspace,
        )],
        ConstructionSchedule::Sequential,
        "contract-v1",
        library_stratum(),
    )
    .expect_err("a source already in the stratum must be rejected");
    assert_eq!(error, BuildFailure::DuplicateSourceIdentity);
}

#[test]
fn derived_element_owner_projects_the_canonical_ownership_fact() {
    let published = detail_publication(
        &[(
            "memory://model.sysml",
            "package Model { part def Vehicle { attribute mass; } }",
        )],
        ConstructionSchedule::Sequential,
    );
    let package = identity_of(&published, "memory://model.sysml", "Model");
    let vehicle = identity_of(&published, "memory://model.sysml", "Model::Vehicle");
    let mass = identity_of(&published, "memory://model.sysml", "Model::Vehicle::mass");

    assert_eq!(
        settled(published.derived_element_owner(mass)),
        DerivedElementOwner::Owner(vehicle)
    );
    assert_eq!(
        settled(published.derived_element_owner(package)),
        DerivedElementOwner::NoOwner
    );
    assert_eq!(
        settled(published.inspect(mass)).owner,
        Some(vehicle),
        "the exact derivation must read the same canonical owner inspection publishes"
    );
}

#[test]
fn derived_element_owner_has_cold_warm_and_schedule_parity() {
    let sources = [(
        "memory://model.sysml",
        "package Model { part def Vehicle { attribute mass; } }",
    )];
    let sequential = detail_publication(&sources, ConstructionSchedule::Sequential);
    let parallel = detail_publication(&sources, ConstructionSchedule::Parallel);
    let warm = detail_publication(&sources, ConstructionSchedule::Sequential);
    let query = |published: &PublishedResolution| {
        let mass = identity_of(published, "memory://model.sysml", "Model::Vehicle::mass");
        settled(published.derived_element_owner(mass))
    };
    assert_eq!(query(&sequential), query(&parallel));
    assert_eq!(query(&sequential), query(&warm));
}

#[test]
fn derived_element_documentation_filters_canonical_typed_forms() {
    let published = detail_publication(
        &[(
            "memory://model.sysml",
            "package Model { action def Vehicle { doc /* vehicle documentation */ language \"Alf\" /* vehicle implementation */ } }",
        )],
        ConstructionSchedule::Sequential,
    );
    let vehicle = identity_of(&published, "memory://model.sysml", "Model::Vehicle");
    let documentation = settled(published.element_derived_documentation(
        vehicle,
        ElementDerivedDocumentationCollection::Documentation,
    ));
    assert_eq!(documentation.len(), 1);
    assert_eq!(documentation[0].form, AnnotationForm::Documentation);
    assert_eq!(
        published.text(documentation[0].text).unwrap_or_default(),
        "vehicle documentation "
    );
    assert!(documentation[0].language.is_none());

    let representations = settled(published.element_derived_documentation(
        vehicle,
        ElementDerivedDocumentationCollection::TextualRepresentation,
    ));
    assert_eq!(representations.len(), 1);
    assert_eq!(
        representations[0].form,
        AnnotationForm::TextualRepresentation
    );
    assert_eq!(representations[0].language.as_deref(), Some("Alf"));
    assert_eq!(
        published.text(representations[0].text).unwrap_or_default(),
        "vehicle implementation "
    );
}

/// Comment, documentation, and textual-representation bodies publish the text KerML 8.2.3.3.2
/// note 1 defines, not the authored bytes: the continuation `*` and the indentation before it
/// are removed, while line structure (paragraphs, list items) survives -- spec42 issue #210.
#[test]
fn derived_element_documentation_publishes_processed_comment_bodies() {
    let source = "package Model {\n    view overview {\n        doc /* The system consists of the airframe\n             * and the flight controller.\n             *\n             * - patrol\n             * - search */\n        comment /*\n           * first\n           *   indented\n           */\n        language \"Alf\" /*\n            *  x = 1;\n            */\n    }\n}";
    let published = detail_publication(
        &[("memory://model.sysml", source)],
        ConstructionSchedule::Sequential,
    );
    let overview = identity_of(&published, "memory://model.sysml", "Model::overview");
    let body = |collection| {
        let records = settled(published.element_derived_documentation(overview, collection));
        assert_eq!(records.len(), 1, "{collection:?}");
        published
            .text(records[0].text)
            .unwrap_or_default()
            .to_string()
    };
    assert_eq!(
        body(ElementDerivedDocumentationCollection::Documentation),
        "The system consists of the airframe\nand the flight controller.\n\n- patrol\n- search "
    );
    let inspection = settled(published.inspect(overview));
    let comment = inspection
        .documentation
        .iter()
        .find(|record| record.form == AnnotationForm::Comment)
        .expect("expected the comment annotation");
    assert_eq!(
        published.text(comment.text).unwrap_or_default(),
        "first\n  indented\n"
    );
    assert_eq!(
        body(ElementDerivedDocumentationCollection::TextualRepresentation),
        " x = 1;\n"
    );
}

#[test]
fn derived_element_documentation_has_cold_warm_and_schedule_parity() {
    let sources = [(
        "memory://model.sysml",
        "package Model { action def Vehicle { doc /* vehicle documentation */ language \"Alf\" /* vehicle implementation */ } }",
    )];
    let sequential = detail_publication(&sources, ConstructionSchedule::Sequential);
    let parallel = detail_publication(&sources, ConstructionSchedule::Parallel);
    let warm = detail_publication(&sources, ConstructionSchedule::Sequential);
    let query = |published: &PublishedResolution| {
        let vehicle = identity_of(published, "memory://model.sysml", "Model::Vehicle");
        [
            ElementDerivedDocumentationCollection::Documentation,
            ElementDerivedDocumentationCollection::TextualRepresentation,
        ]
        .into_iter()
        .map(|collection| settled(published.element_derived_documentation(vehicle, collection)))
        .collect::<Vec<_>>()
    };
    assert_eq!(query(&sequential), query(&parallel));
    assert_eq!(query(&sequential), query(&warm));
}

#[test]
fn namespace_derived_elements_project_canonical_membership_and_import_facts() {
    let published = detail_publication(
        &[
            (
                "memory://library.sysml",
                "package Library { part def Imported; }",
            ),
            (
                "memory://model.sysml",
                "package Model { private import Library::*; part def Owned; }",
            ),
        ],
        ConstructionSchedule::Sequential,
    );
    let model = identity_of(&published, "memory://model.sysml", "Model");
    let owned = identity_of(&published, "memory://model.sysml", "Model::Owned");

    let members = settled(
        published.namespace_derived_elements(model, NamespaceDerivedElementCollection::OwnedMember),
    );
    assert_eq!(members.as_ref(), std::slice::from_ref(&owned));
    let imports = settled(
        published.namespace_derived_elements(model, NamespaceDerivedElementCollection::OwnedImport),
    );
    assert_eq!(imports.len(), 1);
    assert_eq!(
        settled(published.inspect(imports[0])).kind,
        ElementKind::Import,
        "the owned-import derivation returns the canonical lowered import declaration"
    );
    // A part definition is a Type, and so a Namespace, with no owned members here.
    assert!(settled(
        published.namespace_derived_elements(owned, NamespaceDerivedElementCollection::OwnedMember)
    )
    .is_empty());
    // An Import is a Relationship, not a Namespace.
    assert!(matches!(
        published
            .namespace_derived_elements(imports[0], NamespaceDerivedElementCollection::OwnedMember)
            .answer,
        QueryAnswer::Unsupported
    ));
}

#[test]
fn namespace_derived_elements_have_cold_warm_and_schedule_parity() {
    let sources = [
        (
            "memory://library.sysml",
            "package Library { part def Imported; }",
        ),
        (
            "memory://model.sysml",
            "package Model { private import Library::*; part def Owned; }",
        ),
    ];
    let sequential = detail_publication(&sources, ConstructionSchedule::Sequential);
    let parallel = detail_publication(&sources, ConstructionSchedule::Parallel);
    let warm = detail_publication(&sources, ConstructionSchedule::Sequential);
    let query = |published: &PublishedResolution| {
        let model = identity_of(published, "memory://model.sysml", "Model");
        [
            NamespaceDerivedElementCollection::OwnedMember,
            NamespaceDerivedElementCollection::OwnedImport,
        ]
        .into_iter()
        .map(|collection| settled(published.namespace_derived_elements(model, collection)))
        .collect::<Vec<_>>()
    };
    assert_eq!(query(&sequential), query(&parallel));
    assert_eq!(query(&sequential), query(&warm));
}

#[test]
fn namespace_import_derived_elements_have_cold_warm_and_schedule_parity() {
    let sources = [
        (
            "memory://library.sysml",
            "package Library { part def Imported; }",
        ),
        (
            "memory://model.sysml",
            "package Model { private import Library::*; part def Owned; }",
        ),
    ];
    let sequential = detail_publication(&sources, ConstructionSchedule::Sequential);
    let parallel = detail_publication(&sources, ConstructionSchedule::Parallel);
    let warm = detail_publication(&sources, ConstructionSchedule::Sequential);
    let query = |published: &PublishedResolution| {
        let model = identity_of(published, "memory://model.sysml", "Model");
        settled(published.namespace_import_derived_elements(model))
    };
    assert_eq!(query(&sequential), query(&parallel));
    assert_eq!(query(&sequential), query(&warm));
}

/// The three states an inspector must keep apart. An empty target list alone cannot tell
/// "nothing was written" from "what was written did not resolve".
#[test]
fn a_relationship_family_separates_no_declaration_from_a_failed_one() {
    let published = detail_publication(
        &[("memory://model.sysml", VEHICLE_MODEL)],
        ConstructionSchedule::Sequential,
    );

    let wheel = details_of(&published, "memory://model.sysml", "P::Wheel");
    assert_eq!(wheel.typing.outcome, RelationshipOutcome::NotApplicable);
    assert!(wheel.typing.targets.is_empty());

    let broken = details_of(&published, "memory://model.sysml", "P::broken");
    assert_eq!(broken.typing.outcome, RelationshipOutcome::Unresolved);
    assert!(
        broken.typing.targets.is_empty(),
        "an unresolved typing must not present a guessed target"
    );

    let rover = details_of(&published, "memory://model.sysml", "P::rover");
    assert_eq!(rover.typing.outcome, RelationshipOutcome::Resolved);
    assert_eq!(names(&rover.typing.targets), vec!["Rover"]);
}

/// A family where one reference settled and another did not is not a resolved family.
#[test]
fn a_partly_settled_relationship_family_is_not_reported_as_resolved() {
    let published = detail_publication(
        &[(
            "memory://model.sysml",
            "package P { part def Wheel; part def Frame; part axle : Wheel, Missing; }",
        )],
        ConstructionSchedule::Sequential,
    );
    let axle = details_of(&published, "memory://model.sysml", "P::axle");
    assert_eq!(axle.typing.outcome, RelationshipOutcome::Partial);
    assert_eq!(names(&axle.typing.targets), vec!["Wheel"]);
}

#[test]
fn effective_typing_preserves_partial_and_inherited_ambiguous_candidates() {
    let published = detail_publication(
        &[(
            "memory://model.sysml",
            concat!(
                "package P {\n",
                "  part def A; part def B;\n",
                "  package Left { part shared : A; }\n",
                "  package Right { part shared : B; }\n",
                "  package Use { private import Left::*; private import Right::*;\n",
                "    part partial : A, Missing;\n",
                "    part inherited subsets shared;\n",
                "  }\n",
                "}\n",
            ),
        )],
        ConstructionSchedule::Sequential,
    );

    let partial = details_of(&published, "memory://model.sysml", "P::Use::partial");
    assert_eq!(
        partial.effective_typing.outcome,
        RelationshipOutcome::Partial,
        "a settled type must not hide another typing that failed"
    );
    assert_eq!(
        names(
            &partial
                .effective_typing
                .types
                .iter()
                .map(|entry| entry.element.clone())
                .collect::<Vec<_>>()
        ),
        vec!["A"]
    );

    let inherited = details_of(&published, "memory://model.sysml", "P::Use::inherited");
    assert_eq!(
        inherited.effective_typing.outcome,
        RelationshipOutcome::Ambiguous
    );
    assert_eq!(
        inherited
            .effective_typing
            .candidates
            .iter()
            .map(|entry| entry.element.name.as_deref().unwrap_or_default())
            .collect::<Vec<_>>(),
        vec!["A", "B"]
    );
    assert!(inherited
        .effective_typing
        .candidates
        .iter()
        .all(|entry| { matches!(entry.origin, EffectiveTypeOrigin::Inherited(_)) }));
}

/// Effective typing is a fact about the declaration, so its outcome distinguishes a feature
/// that inherits nothing from one whose declaration did not resolve.
#[test]
fn effective_typing_reports_its_own_outcome_rather_than_an_empty_list() {
    let published = detail_publication(
        &[("memory://model.sysml", VEHICLE_MODEL)],
        ConstructionSchedule::Sequential,
    );

    let wheel = details_of(&published, "memory://model.sysml", "P::Wheel");
    assert_eq!(
        wheel.effective_typing.outcome,
        RelationshipOutcome::NotApplicable
    );

    let broken = details_of(&published, "memory://model.sysml", "P::broken");
    assert_eq!(
        broken.effective_typing.outcome,
        RelationshipOutcome::Unresolved
    );

    // A feature that declares no typing of its own still has one along its subsetting chain.
    let selected = details_of(&published, "memory://model.sysml", "P::selected");
    assert_eq!(selected.typing.outcome, RelationshipOutcome::NotApplicable);
    assert_eq!(
        selected.effective_typing.outcome,
        RelationshipOutcome::Resolved
    );
    assert_eq!(
        selected
            .effective_typing
            .types
            .iter()
            .map(|entry| entry.element.name.as_deref().unwrap_or_default())
            .collect::<Vec<_>>(),
        vec!["Rover"]
    );
    assert!(
        selected
            .effective_typing
            .types
            .iter()
            .all(|entry| matches!(entry.origin, EffectiveTypeOrigin::Inherited(_))),
        "a type reached through subsetting is inherited, not direct: {:?}",
        selected.effective_typing
    );
}

#[test]
fn view_selection_applies_inherited_metadata_disjunctions_and_conjoins_conditions() {
    let document = "memory://views.sysml";
    let published = detail_publication(
        &[(
            (document),
            concat!(
                "package P {\n",
                "  metadata def Safety; metadata def Security;\n",
                "  part safe { @Safety; }\n",
                "  part secure { @Security; }\n",
                "  part both { @Safety; @Security; }\n",
                "  part plain;\n",
                "  view def Classified { filter @Safety | @Security; filter true; }\n",
                "  view selected : Classified;\n",
                "  view requiresBoth { filter @Safety; filter @Security; }\n",
                "}\n",
            ),
        )],
        ConstructionSchedule::Sequential,
    );
    let view = identity_of(&published, document, "P::selected");
    for name in ["P::safe", "P::secure"] {
        let candidate = identity_of(&published, document, name);
        assert_eq!(
            settled(published.view_selection(view, candidate)).outcome,
            ViewSelectionOutcome::Included
        );
    }
    let plain = identity_of(&published, document, "P::plain");
    assert_eq!(
        settled(published.view_selection(view, plain)).outcome,
        ViewSelectionOutcome::Excluded
    );
    let requires_both = identity_of(&published, document, "P::requiresBoth");
    let safe = identity_of(&published, document, "P::safe");
    assert_eq!(
        settled(published.view_selection(requires_both, safe)).outcome,
        ViewSelectionOutcome::Excluded
    );
    let both = identity_of(&published, document, "P::both");
    assert_eq!(
        settled(published.view_selection(requires_both, both)).outcome,
        ViewSelectionOutcome::Included
    );
}

#[test]
fn view_rendering_resolves_short_inline_and_inherited_memberships() {
    let document = "memory://renderings.sysml";
    let published = detail_publication(
        &[(
            document,
            concat!(
                "package P {\n",
                "  metadata def Tag;\n",
                "  rendering def Tree;\n",
                "  rendering shared : Tree { rendering nested : Tree; }\n",
                "  view def Base { render shared { @Tag; rendering local : Tree; } }\n",
                "  view inherited : Base;\n",
                "  view inline { render rendering own : Tree { @Tag; rendering child : Tree; } }\n",
                "  view empty;\n",
                "  view broken { render missing; }\n",
                "  view duplicate { render shared; render rendering second : Tree; }\n",
                "}\n",
            ),
        )],
        ConstructionSchedule::Sequential,
    );
    let shared = identity_of(&published, document, "P::shared");
    let inherited = identity_of(&published, document, "P::inherited");
    let inherited_rendering =
        settled(published.view_rendering(inherited)).expect("inherited rendering");
    assert_eq!(inherited_rendering.referenced_rendering, shared);
    assert_ne!(inherited_rendering.owned_rendering, shared);
    assert_eq!(inherited_rendering.owned_body_members.len(), 2);
    assert_eq!(inherited_rendering.body_members.len(), 1);
    assert_eq!(
        settled(published.element_details(inherited_rendering.owned_rendering))
            .metadata
            .len(),
        1
    );

    let inline = identity_of(&published, document, "P::inline");
    let inline_rendering = settled(published.view_rendering(inline)).expect("inline rendering");
    assert_eq!(
        inline_rendering.owned_rendering,
        inline_rendering.referenced_rendering
    );
    assert_eq!(inline_rendering.body_members.len(), 2);
    assert_eq!(inline_rendering.owned_body_members.len(), 2);
    assert_eq!(
        details_of(&published, document, "P::inline::own")
            .metadata
            .len(),
        1
    );

    let empty = identity_of(&published, document, "P::empty");
    assert!(settled(published.view_rendering(empty)).is_none());
    let broken = identity_of(&published, document, "P::broken");
    assert!(matches!(
        published.view_rendering(broken).answer,
        QueryAnswer::Unresolved
    ));
    let duplicate = identity_of(&published, document, "P::duplicate");
    assert!(matches!(
        published.view_rendering(duplicate).answer,
        QueryAnswer::Ambiguous(_)
    ));
}

/// Inherited features carry the type that declares them, and a redefinition replaces the
/// feature it redefines even when the redefining feature is anonymous.
#[test]
fn inherited_features_carry_provenance_and_a_redefinition_shadows_the_redefined_feature() {
    let published = detail_publication(
        &[("memory://model.sysml", VEHICLE_MODEL)],
        ConstructionSchedule::Sequential,
    );
    let rover = details_of(&published, "memory://model.sysml", "P::Rover");
    assert_eq!(
        rover
            .inherited_features
            .iter()
            .map(|entry| (
                entry.feature.name.as_deref().unwrap_or_default(),
                entry.declared_in.name.as_deref().unwrap_or_default()
            ))
            .collect::<Vec<_>>(),
        vec![("spare", "Vehicle")],
        "the anonymous `part :>> wheel[4]` must replace the inherited wheel"
    );

    // A usage reaches the same features through the definition it is typed by.
    let usage = details_of(&published, "memory://model.sysml", "P::rover");
    assert!(
        usage
            .inherited_features
            .iter()
            .any(|entry| entry.feature.name.as_deref() == Some("spare")),
        "{:?}",
        usage.inherited_features
    );
}

/// A metadata annotation is a settled binding to the definition it names, not a string.
#[test]
fn metadata_annotations_publish_the_definition_they_bind_to() {
    let published = detail_publication(
        &[("memory://model.sysml", VEHICLE_MODEL)],
        ConstructionSchedule::Sequential,
    );
    let vehicle = details_of(&published, "memory://model.sysml", "P::Vehicle");
    assert_eq!(names(&vehicle.metadata), vec!["Safety"]);

    // An annotation naming nothing publishes no binding at all rather than an empty-named one.
    let unresolved = detail_publication(
        &[(
            "memory://unresolved.sysml",
            "package P { part def Vehicle { @Missing; } }",
        )],
        ConstructionSchedule::Sequential,
    );
    let vehicle = details_of(&unresolved, "memory://unresolved.sysml", "P::Vehicle");
    assert!(vehicle.metadata.is_empty(), "{:?}", vehicle.metadata);
}

/// `metadata_annotations` publishes each authored annotation with its form, its resolved
/// definition, its `about` targets, and the resolved values its body redefines.
#[test]
fn metadata_annotations_publish_form_about_and_body_values() {
    let published = detail_publication(
        &[(
            "memory://annotations.sysml",
            "package P {\n\
             \tmetadata def Risk {\n\
             \t\tattribute baseline;\n\
             \t\tattribute probability;\n\
             \t\tattribute mitigated;\n\
             \t}\n\
             \tpart def Component;\n\
             \tpart pump : Component {\n\
             \t\t@Risk {\n\
             \t\t\tprobability = baseline + 1;\n\
             \t\t\tmitigated;\n\
             \t\t}\n\
             \t}\n\
             \t#Risk part spare : Component;\n\
             \tmetadata shared : Risk about pump, missing;\n\
             \tmetadata orphan : Risk about nowhere;\n\
             }",
        )],
        ConstructionSchedule::Sequential,
    );

    let pump = identity_of(&published, "memory://annotations.sysml", "P::pump");
    let annotations = settled(published.metadata_annotations(pump));
    // The `@Risk` body annotation and the `metadata shared ... about pump` annotation.
    assert_eq!(annotations.len(), 2, "{annotations:?}");

    let body = annotations
        .iter()
        .find(|annotation| annotation.form == MetadataAnnotationForm::AnnotatingMember)
        .expect("the @Risk annotation");
    assert!(matches!(body.definition, RelationshipTarget::Resolved(_)));
    assert!(body.about.is_empty());
    // `probability = baseline + 1` is published as its resolved tree; `mitigated;` wrote no value.
    let probability = &body.body[0];
    assert_eq!(probability.value.outcome, ExpressionOutcome::Resolved);
    assert!(matches!(
        probability.redefined_feature,
        RelationshipTarget::Resolved(_)
    ));
    assert_eq!(body.body[1].value.outcome, ExpressionOutcome::NotApplicable);

    let usage = annotations
        .iter()
        .find(|annotation| annotation.form == MetadataAnnotationForm::Usage)
        .expect("the metadata-usage annotation");
    assert!(matches!(usage.definition, RelationshipTarget::Resolved(_)));
    assert_eq!(usage.about.len(), 2);
    assert!(matches!(usage.about[0], RelationshipTarget::Resolved(_)));
    assert_eq!(usage.about[1], RelationshipTarget::Unresolved);

    // The `#Risk` prefix form binds to `spare`, carries no body and no `about` clause.
    let spare = identity_of(&published, "memory://annotations.sysml", "P::spare");
    let spare_annotations = settled(published.metadata_annotations(spare));
    assert_eq!(spare_annotations.len(), 1);
    assert_eq!(
        spare_annotations[0].form,
        MetadataAnnotationForm::PrefixKeyword
    );
    assert!(spare_annotations[0].body.is_empty());
    assert!(spare_annotations[0].about.is_empty());

    // `metadata orphan : Risk about nowhere;` — the `about` clause resolves to nothing, so the
    // annotation falls back to its owner rather than vanishing from the published set.
    let package = identity_of(&published, "memory://annotations.sysml", "P");
    let package_annotations = settled(published.metadata_annotations(package));
    let orphan = package_annotations
        .iter()
        .find(|annotation| matches!(annotation.about.as_ref(), [RelationshipTarget::Unresolved]))
        .expect("the orphan annotation is still published under its owner");
    assert_eq!(orphan.form, MetadataAnnotationForm::Usage);
}

/// An annotation binds to each distinct resolved `about` target instead of its owner, once per
/// target however often it is listed, and to its owner only when no target resolves. The model
/// projection and the point query publish the same set for every element.
#[test]
fn metadata_annotations_bind_once_to_each_about_target_or_to_their_owner() {
    let uri = "memory://bindings.sysml";
    let published = detail_publication(
        &[(
            uri,
            "package P {\n\
             \tmetadata def Tag;\n\
             \tmetadata def Mark;\n\
             \tpart front { @Tag; @Mark; metadata inner : Tag about rear; }\n\
             \tpart rear;\n\
             \tmetadata both : Tag about front, rear, front;\n\
             \tmetadata lost : Tag about nowhere;\n\
             \tpart plain;\n\
             }",
        )],
        ConstructionSchedule::Sequential,
    );
    let bound = |path: &str| {
        let annotations =
            settled(published.metadata_annotations(identity_of(&published, uri, path)));
        annotations
            .iter()
            .map(|annotation| (annotation.form, annotation.about.len()))
            .collect::<Vec<_>>()
    };
    let member = (MetadataAnnotationForm::AnnotatingMember, 0);
    let usage = |about| (MetadataAnnotationForm::Usage, about);
    assert_eq!(bound("P::front"), vec![member, member, usage(3)]);
    assert_eq!(bound("P::rear"), vec![usage(1), usage(3)]);
    assert_eq!(bound("P"), vec![usage(1)]);
    assert!(bound("P::plain").is_empty());
}
/// Spec42 issue #201 (L-06): a `comment`'s `Identification` used to be read nowhere -- only its
/// `locale` and body text were interned as a `DocumentationRecord` keyed by the *owner*
/// declaration -- so a named comment never became a real, referenceable declaration, and a later
/// `metadata ... about aboutP;` reference had no `aboutP` to resolve to.
#[test]
fn named_comment_resolves_as_a_metadata_about_target() {
    let published = detail_publication(
        &[(
            "memory://comment_about.sysml",
            "package P {\n\
             \tmetadata def Role;\n\
             \tpart p {\n\
             \t\tcomment aboutP about p /* text */\n\
             \t\tmetadata role : Role about aboutP;\n\
             \t}\n\
             }",
        )],
        ConstructionSchedule::Sequential,
    );

    let comment = identity_of(&published, "memory://comment_about.sysml", "P::p::aboutP");
    let annotations = settled(published.metadata_annotations(comment));
    let annotation = annotations
        .iter()
        .find(|annotation| annotation.form == MetadataAnnotationForm::Usage)
        .expect("the metadata usage annotation binds to its about target, the named comment");
    assert_eq!(
        annotation.about.as_ref(),
        [RelationshipTarget::Resolved(comment)]
    );
}

/// Spec42 issue #201 (L-07): `metadata m : Tag;` nested inside an `item`/`attribute` body parses
/// as `AnnotatingMember::MetadataAnnotation` (`lower_metadata_annotation`), a different lowering
/// path than the identical syntax at package/part/action body level (`lower_metadata_usage`).
/// Only the latter pushed a `FeatureTyping` reference, so `family(id, Typing)` -- and so
/// `relationships.typing` in the export projection -- reported `NotApplicable` for the former,
/// even though `metadata_annotations()`'s own `definition` field (which reads the
/// `MetadataAnnotation`-kind reference, not `FeatureTyping`) resolved fine throughout.
#[test]
fn metadata_annotation_nested_in_an_item_body_exports_resolved_typing() {
    let published = detail_publication(
        &[(
            "memory://marker.sysml",
            "package P {\n\
             \tmetadata def Tag;\n\
             \titem holder {\n\
             \t\tmetadata role : Tag;\n\
             \t}\n\
             }",
        )],
        ConstructionSchedule::Sequential,
    );

    let holder = identity_of(&published, "memory://marker.sysml", "P::holder");
    let role = settled(published.document_symbols("memory://marker.sysml"))
        .iter()
        .find(|entry| published.symbol_name(entry.identity) == Some("role"))
        .expect("the nested metadata usage")
        .identity;

    let details = settled(published.element_details(role));
    assert_eq!(details.typing.outcome, RelationshipOutcome::Resolved);
    assert_eq!(names(&details.typing.targets), vec!["Tag"]);

    // The pre-existing `metadata_annotations()` consumer must keep working unchanged: it reads
    // the `MetadataAnnotation`-kind reference this fix leaves untouched, not `FeatureTyping`.
    let annotations = settled(published.metadata_annotations(holder));
    let annotation = annotations
        .iter()
        .find(|annotation| annotation.form == MetadataAnnotationForm::AnnotatingMember)
        .expect("the annotation is still published for its owner");
    assert!(matches!(
        annotation.definition,
        RelationshipTarget::Resolved(_)
    ));
}

/// Spec42 issue #201 (L-08): a `MetadataBodyUsage` (`order = 1;` inside a metadata usage body)
/// used to publish with an empty name and a qualified name ending in `::`, even though the
/// redefinition it authors resolves fine -- the token `order` is both the redefinition target
/// and, per this fix, the declaration's own name, matching what an export consumer needs to find
/// it by name at all.
#[test]
fn metadata_body_usage_redefinition_token_names_the_declaration() {
    let published = detail_publication(
        &[(
            "memory://order.sysml",
            "package P {\n\
             \tmetadata def Section {\n\
             \t\tattribute order : Integer;\n\
             \t}\n\
             \tpart def Component;\n\
             \tpart pump : Component {\n\
             \t\tmetadata section : Section {\n\
             \t\t\torder = 1;\n\
             \t\t}\n\
             \t}\n\
             }",
        )],
        ConstructionSchedule::Sequential,
    );

    let order = details_of(
        &published,
        "memory://order.sysml",
        "P::pump::section::order",
    );
    assert_eq!(order.redefinition.outcome, RelationshipOutcome::Resolved);
    assert_eq!(
        published.qualified_name(order.redefinition.targets[0].identity),
        Some("P::Section::order")
    );
}

/// Both directions are published, so an inspector never has to scan the model to find what
/// points at an element.
#[test]
fn relationships_are_published_in_both_directions() {
    let published = detail_publication(
        &[("memory://model.sysml", VEHICLE_MODEL)],
        ConstructionSchedule::Sequential,
    );
    let rover_def = details_of(&published, "memory://model.sysml", "P::Rover");
    assert!(
        rover_def
            .outgoing
            .iter()
            .any(|entry| entry.kind == "specialization"
                && entry.peer.name.as_deref() == Some("Vehicle")),
        "{:?}",
        rover_def.outgoing
    );
    assert!(
        rover_def
            .incoming
            .iter()
            .any(|entry| entry.kind == "typing" && entry.peer.name.as_deref() == Some("rover")),
        "{:?}",
        rover_def.incoming
    );
}

/// An explicit KerML relationship declaration authors both endpoints. It is not a relationship
/// from the enclosing classifier, and neither endpoint keyword is lowered as an expression name.
#[test]
fn explicit_kerml_relationship_declarations_publish_paired_endpoints() {
    let published = detail_publication(
        &[(
            "memory://relationships.kerml",
            "package P { class C { feature general; feature specific; subset specific subsets general; } }",
        )],
        ConstructionSchedule::Sequential,
    );
    let specific = details_of(&published, "memory://relationships.kerml", "P::C::specific");
    let general = details_of(&published, "memory://relationships.kerml", "P::C::general");
    assert!(
        specific.outgoing.iter().any(|relationship| {
            relationship.kind == "subsetting"
                && relationship.peer.name.as_deref() == Some("general")
                && relationship.provenance == RelationshipProvenance::Authored
        }),
        "{:?}",
        specific.outgoing
    );
    assert!(
        general.incoming.iter().any(|relationship| {
            relationship.kind == "subsetting"
                && relationship.peer.name.as_deref() == Some("specific")
                && relationship.provenance == RelationshipProvenance::Authored
        }),
        "{:?}",
        general.incoming
    );
    assert!(published.diagnostics().is_empty());
}

/// Repetition and query order cannot change a published answer.
#[test]
fn repeated_and_reordered_element_detail_queries_return_identical_answers() {
    let published = detail_publication(
        &[("memory://model.sysml", VEHICLE_MODEL)],
        ConstructionSchedule::Sequential,
    );
    let names = ["P::rover", "P::Rover", "P::Vehicle", "P::selected"];
    let forward = names
        .iter()
        .map(|name| {
            render_details(
                &published,
                &details_of(&published, "memory://model.sysml", name),
            )
        })
        .collect::<Vec<_>>();
    let mut reverse = names
        .iter()
        .rev()
        .map(|name| {
            render_details(
                &published,
                &details_of(&published, "memory://model.sysml", name),
            )
        })
        .collect::<Vec<_>>();
    reverse.reverse();
    assert_eq!(forward, reverse);
    // Asking a second time, after every other element has been asked for, must not differ.
    for (index, name) in names.iter().enumerate() {
        assert_eq!(
            forward[index],
            render_details(
                &published,
                &details_of(&published, "memory://model.sysml", name)
            )
        );
    }
}

#[test]
fn feature_membership_publishes_an_implied_type_featuring_fact() {
    let published = detail_publication(
        &[(
            "memory://model.sysml",
            "package Model { part def Vehicle { attribute mass; } }",
        )],
        ConstructionSchedule::Sequential,
    );
    let vehicle = identity_of(&published, "memory://model.sysml", "Model::Vehicle");
    let mass = identity_of(&published, "memory://model.sysml", "Model::Vehicle::mass");
    assert_eq!(
        type_featuring_relationships(&published, "memory://model.sysml", "Model::Vehicle::mass"),
        vec![ElementRelationship {
            kind: "typeFeaturing",
            provenance: RelationshipProvenance::Implied,
            authored: None,
            target: RelationshipTarget::Resolved(vehicle),
            location: None,
        }]
    );
    assert_eq!(
        settled(published.featuring_types(mass))
            .into_vec()
            .into_iter()
            .map(|value| (value.symbol, value.provenance))
            .collect::<Vec<_>>(),
        vec![(vehicle, RelationshipProvenance::Implied)]
    );
    assert_eq!(settled(published.featuring_type(mass)), Some(vehicle));
}

#[test]
fn authored_type_featuring_suppresses_the_membership_implication() {
    let published = detail_publication(
        &[(
            "memory://model.sysml",
            "package Model { classifier Vehicle { feature mass featured by Vehicle; } }",
        )],
        ConstructionSchedule::Sequential,
    );
    let vehicle = identity_of(&published, "memory://model.sysml", "Model::Vehicle");
    let mass = identity_of(&published, "memory://model.sysml", "Model::Vehicle::mass");
    let relationships =
        type_featuring_relationships(&published, "memory://model.sysml", "Model::Vehicle::mass");
    assert_eq!(relationships.len(), 1);
    assert_eq!(
        relationships[0].provenance,
        RelationshipProvenance::Authored
    );
    assert_eq!(relationships[0].authored.as_deref(), Some("Vehicle"));
    assert_eq!(
        relationships[0].target,
        RelationshipTarget::Resolved(vehicle)
    );
    assert_eq!(
        settled(published.featuring_types(mass))[0].provenance,
        RelationshipProvenance::Authored
    );
}

#[test]
fn feature_membership_type_featuring_is_canonical_across_cold_warm_and_parallel_publications() {
    let library = SourceInput::new(
        "memory://library.sysml",
        "standard library package Library { classifier Marker; }".to_string(),
        SourceKind::StandardLibrary,
    );
    let workspace = SourceInput::new(
        "memory://model.sysml",
        "package Model { part def Vehicle { attribute mass; } }".to_string(),
        SourceKind::Workspace,
    );
    let publish = |schedule| {
        build(
            BuildRequest::new(
                vec![library.clone(), workspace.clone()],
                schedule,
                "contract-v1",
            )
            .unwrap(),
        )
        .unwrap()
    };
    let cold = publish(ConstructionSchedule::Sequential);
    let parallel = publish(ConstructionSchedule::Parallel);
    let warm = build(
        BuildRequest::with_library(
            vec![workspace],
            ConstructionSchedule::Parallel,
            "contract-v1",
            std::sync::Arc::new(build_library_stratum(vec![library]).unwrap()),
        )
        .unwrap(),
    )
    .unwrap();
    let render = |published: &PublishedResolution| {
        let mass = identity_of(published, "memory://model.sysml", "Model::Vehicle::mass");
        settled(published.featuring_types(mass))
            .into_vec()
            .into_iter()
            .map(|reference| (reference.symbol, reference.provenance))
            .collect::<Vec<_>>()
    };
    assert_eq!(render(&cold), render(&parallel));
    assert_eq!(render(&cold), render(&warm));
    assert!(matches!(
        render(&cold).as_slice(),
        [(target, RelationshipProvenance::Implied)]
            if target == &identity_of(&cold, "memory://model.sysml", "Model::Vehicle")
    ));
}

#[test]
fn feature_membership_type_featuring_check_uses_the_manifest_scoped_canonical_outcome() {
    let published = detail_publication(
        &[(
            "memory://model.sysml",
            "package Model { classifier Vehicle { feature mass; var feature 'snapshot'; } }",
        )],
        ConstructionSchedule::Sequential,
    );
    let vehicle = identity_of(&published, "memory://model.sysml", "Model::Vehicle");
    let mass = identity_of(&published, "memory://model.sysml", "Model::Vehicle::mass");
    let snapshot = identity_of(
        &published,
        "memory://model.sysml",
        "Model::Vehicle::snapshot",
    );
    assert_eq!(
        settled(
            published.type_featuring_check(mass, TypeFeaturingCheckKind::FeatureFeatureMembership,)
        ),
        TypeFeaturingCheckOutcome::Satisfied,
    );
    assert_eq!(
        settled(
            published
                .type_featuring_check(snapshot, TypeFeaturingCheckKind::FeatureFeatureMembership,)
        ),
        TypeFeaturingCheckOutcome::Unsupported {
            prerequisite: TypeFeaturingCheckPrerequisite::VariableFeatureSnapshots,
        },
    );
    assert_eq!(
        settled(
            published
                .type_featuring_check(vehicle, TypeFeaturingCheckKind::FeatureFeatureMembership,)
        ),
        TypeFeaturingCheckOutcome::Unsupported {
            prerequisite: TypeFeaturingCheckPrerequisite::FeatureMembershipFacts,
        },
    );
}

#[test]
fn type_featuring_derives_through_authored_feature_chaining() {
    let published = detail_publication(
        &[(
            "memory://model.sysml",
            "package Model { classifier Vehicle { feature base featured by Vehicle; feature 'derived' chains base; } }",
        )],
        ConstructionSchedule::Sequential,
    );
    let vehicle = identity_of(&published, "memory://model.sysml", "Model::Vehicle");
    let derived = identity_of(
        &published,
        "memory://model.sysml",
        "Model::Vehicle::derived",
    );
    assert_eq!(
        settled(published.featuring_types(derived))
            .into_vec()
            .into_iter()
            .map(|value| (value.symbol, value.provenance))
            .collect::<Vec<_>>(),
        vec![(vehicle, RelationshipProvenance::Implied)]
    );
    assert!(settled(published.inspect(derived))
        .relationships
        .iter()
        .any(|relationship| relationship.kind == "featureChaining"));
}

#[test]
fn exact_feature_relationship_collections_project_canonical_authored_and_implied_facts() {
    let published = detail_publication(
        &[ (
            "memory://model.sysml",
            "package Model { classifier Base { feature base; } classifier Vehicle specializes Base { feature 'derived' : Vehicle redefines base chains base; } }",
        ) ],
        ConstructionSchedule::Sequential,
    );
    let vehicle = identity_of(&published, "memory://model.sysml", "Model::Vehicle");
    let base = identity_of(&published, "memory://model.sysml", "Model::Base::base");
    let derived = identity_of(
        &published,
        "memory://model.sysml",
        "Model::Vehicle::derived",
    );
    let values = |collection| {
        settled(published.feature_derived_relationships(derived, collection)).into_vec()
    };

    assert!(matches!(
        &values(FeatureDerivedRelationshipCollection::OwnedFeatureChaining)[0],
        ElementRelationship {
            kind: "featureChaining",
            provenance: RelationshipProvenance::Authored,
            target: RelationshipTarget::Resolved(target),
            ..
        } if target == &base
    ));
    assert!(matches!(
        &values(FeatureDerivedRelationshipCollection::OwnedRedefinition)[0],
        ElementRelationship {
            kind: "redefinition",
            provenance: RelationshipProvenance::Authored,
            target: RelationshipTarget::Resolved(target),
            ..
        } if target == &base
    ));
    assert!(matches!(
        &values(FeatureDerivedRelationshipCollection::OwnedSubsetting)[0],
        ElementRelationship {
            kind: "redefinition",
            provenance: RelationshipProvenance::Authored,
            target: RelationshipTarget::Resolved(target),
            ..
        } if target == &base
    ));
    assert!(matches!(
        &values(FeatureDerivedRelationshipCollection::OwnedTyping)[0],
        ElementRelationship {
            kind: "featureTyping",
            provenance: RelationshipProvenance::Authored,
            target: RelationshipTarget::Resolved(target),
            ..
        } if target == &vehicle
    ));
    assert!(matches!(
        &values(FeatureDerivedRelationshipCollection::OwnedTypeFeaturing)[0],
        ElementRelationship {
            kind: "typeFeaturing",
            provenance: RelationshipProvenance::Implied,
            authored: None,
            target: RelationshipTarget::Resolved(target),
            location: None,
        } if target == &vehicle
    ));
    assert!(matches!(
        published
            .feature_derived_relationships(
                vehicle,
                FeatureDerivedRelationshipCollection::OwnedTyping,
            )
            .answer,
        QueryAnswer::Unsupported
    ));
}

#[test]
fn feature_relationship_collections_have_sequential_parallel_and_warm_library_parity() {
    let library = SourceInput::new(
        "memory://library.sysml",
        "standard library package Lib { classifier Type; }".to_string(),
        SourceKind::StandardLibrary,
    );
    let workspace = SourceInput::new(
        "memory://model.sysml",
        "package Model { private import Lib::*; classifier Vehicle { feature base; feature 'derived' : Type redefines base chains base; } }".to_string(),
        SourceKind::Workspace,
    );
    let full = |schedule| {
        build(
            BuildRequest::new(
                vec![library.clone(), workspace.clone()],
                schedule,
                "contract-v1",
            )
            .unwrap(),
        )
        .unwrap()
    };
    let sequential = full(ConstructionSchedule::Sequential);
    let parallel = full(ConstructionSchedule::Parallel);
    let stratum = std::sync::Arc::new(build_library_stratum(vec![library]).unwrap());
    let warm = build(
        BuildRequest::with_library(
            vec![workspace],
            ConstructionSchedule::Parallel,
            "contract-v1",
            stratum,
        )
        .unwrap(),
    )
    .unwrap();
    let render = |published: &PublishedResolution| {
        let derived = identity_of(published, "memory://model.sysml", "Model::Vehicle::derived");
        [
            FeatureDerivedRelationshipCollection::OwnedFeatureChaining,
            FeatureDerivedRelationshipCollection::OwnedRedefinition,
            FeatureDerivedRelationshipCollection::OwnedSubsetting,
            FeatureDerivedRelationshipCollection::OwnedTyping,
            FeatureDerivedRelationshipCollection::OwnedTypeFeaturing,
            FeatureDerivedRelationshipCollection::ChainingFeature,
            FeatureDerivedRelationshipCollection::OwnedFeatureInverting,
            FeatureDerivedRelationshipCollection::OwnedReferenceSubsetting,
            FeatureDerivedRelationshipCollection::OwnedCrossSubsetting,
        ]
        .into_iter()
        .map(|collection| settled(published.feature_derived_relationships(derived, collection)))
        .collect::<Vec<_>>()
    };
    assert_eq!(render(&sequential), render(&parallel));
    assert_eq!(render(&sequential), render(&warm));
}

#[test]
fn type_relationship_collections_have_sequential_parallel_and_warm_library_parity() {
    let library = SourceInput::new(
        "memory://library.sysml",
        "standard library package Lib { classifier Base; }".to_string(),
        SourceKind::StandardLibrary,
    );
    let workspace = SourceInput::new(
        "memory://model.sysml",
        "package Model { private import Lib::*; classifier Derived specializes Base unions Base intersects Base differences Base disjoint from Base; }".to_string(),
        SourceKind::Workspace,
    );
    let full = |schedule| {
        build(
            BuildRequest::new(
                vec![library.clone(), workspace.clone()],
                schedule,
                "contract-v1",
            )
            .unwrap(),
        )
        .unwrap()
    };
    let sequential = full(ConstructionSchedule::Sequential);
    let parallel = full(ConstructionSchedule::Parallel);
    let stratum = std::sync::Arc::new(build_library_stratum(vec![library]).unwrap());
    let warm = build(
        BuildRequest::with_library(
            vec![workspace],
            ConstructionSchedule::Parallel,
            "contract-v1",
            stratum,
        )
        .unwrap(),
    )
    .unwrap();
    let render = |published: &PublishedResolution| {
        let derived = identity_of(published, "memory://model.sysml", "Model::Derived");
        [
            TypeDerivedRelationshipCollection::OwnedSpecialization,
            TypeDerivedRelationshipCollection::OwnedUnioning,
            TypeDerivedRelationshipCollection::OwnedIntersecting,
            TypeDerivedRelationshipCollection::OwnedDifferencing,
            TypeDerivedRelationshipCollection::OwnedDisjoining,
            TypeDerivedRelationshipCollection::UnioningType,
            TypeDerivedRelationshipCollection::IntersectingType,
            TypeDerivedRelationshipCollection::DifferencingType,
        ]
        .into_iter()
        .map(|collection| settled(published.type_derived_relationships(derived, collection)))
        .collect::<Vec<_>>()
    };
    assert_eq!(render(&sequential), render(&parallel));
    assert_eq!(render(&sequential), render(&warm));
}

#[test]
fn type_owned_feature_projects_canonical_direct_feature_members() {
    let published = detail_publication(
        &[(
            "memory://model.sysml",
            "package Model { type Container { feature owned; } type Empty; }",
        )],
        ConstructionSchedule::Sequential,
    );
    let container = identity_of(&published, "memory://model.sysml", "Model::Container");
    let owned = identity_of(
        &published,
        "memory://model.sysml",
        "Model::Container::owned",
    );
    let empty = identity_of(&published, "memory://model.sysml", "Model::Empty");
    assert_eq!(
        settled(
            published.type_derived_elements(container, TypeDerivedElementCollection::OwnedFeature,)
        )
        .as_ref(),
        std::slice::from_ref(&owned)
    );
    assert!(settled(
        published.type_derived_elements(empty, TypeDerivedElementCollection::OwnedFeature,)
    )
    .is_empty());
    assert!(matches!(
        published
            .type_derived_elements(owned, TypeDerivedElementCollection::OwnedFeature)
            .answer,
        QueryAnswer::Unsupported
    ));
}

#[test]
fn type_owned_feature_has_sequential_parallel_and_warm_parity() {
    let sources = [(
        "memory://model.sysml",
        "package Model { type Container { feature alpha; feature beta; } }",
    )];
    let sequential = detail_publication(&sources, ConstructionSchedule::Sequential);
    let parallel = detail_publication(&sources, ConstructionSchedule::Parallel);
    let warm = detail_publication(&sources, ConstructionSchedule::Sequential);
    let query = |published: &PublishedResolution| {
        let container = identity_of(published, "memory://model.sysml", "Model::Container");
        settled(
            published.type_derived_elements(container, TypeDerivedElementCollection::OwnedFeature),
        )
    };
    assert_eq!(query(&sequential), query(&parallel));
    assert_eq!(query(&sequential), query(&warm));
}

#[test]
fn type_owned_end_feature_projects_only_canonical_end_feature_members() {
    let published = detail_publication(
        &[ (
            "memory://model.sysml",
            "package Model { type Container { feature ordinary; end feature endpoint; } type Empty; }",
        ) ],
        ConstructionSchedule::Sequential,
    );
    let container = identity_of(&published, "memory://model.sysml", "Model::Container");
    let endpoint = identity_of(
        &published,
        "memory://model.sysml",
        "Model::Container::endpoint",
    );
    let empty = identity_of(&published, "memory://model.sysml", "Model::Empty");
    assert_eq!(
        settled(
            published
                .type_derived_elements(container, TypeDerivedElementCollection::OwnedEndFeature,)
        )
        .as_ref(),
        [endpoint]
    );
    assert!(settled(
        published.type_derived_elements(empty, TypeDerivedElementCollection::OwnedEndFeature,)
    )
    .is_empty());
}

#[test]
fn type_owned_end_feature_has_sequential_parallel_and_warm_parity() {
    let sources = [(
        "memory://model.sysml",
        "package Model { type Container { end feature alpha; feature beta; end feature gamma; } }",
    )];
    let sequential = detail_publication(&sources, ConstructionSchedule::Sequential);
    let parallel = detail_publication(&sources, ConstructionSchedule::Parallel);
    let warm = detail_publication(&sources, ConstructionSchedule::Sequential);
    let query = |published: &PublishedResolution| {
        let container = identity_of(published, "memory://model.sysml", "Model::Container");
        settled(
            published
                .type_derived_elements(container, TypeDerivedElementCollection::OwnedEndFeature),
        )
    };
    assert_eq!(query(&sequential), query(&parallel));
    assert_eq!(query(&sequential), query(&warm));
}

#[test]
fn definition_usage_derivations_use_canonical_members_and_membership_identities() {
    let sources = [(
        "memory://definition-usage.sysml",
        "package Model { part def Vehicle { part wheel; action service; } part vehicle; part def Base; part external : Base; variation part def Choice { variant part 'first' : Base; variant external; } variation part choice : Base { variant part second : Base; } }",
    )];
    let sequential = detail_publication(&sources, ConstructionSchedule::Sequential);
    let parallel = detail_publication(&sources, ConstructionSchedule::Parallel);
    let warm = detail_publication(&sources, ConstructionSchedule::Sequential);
    let vehicle = identity_of(
        &sequential,
        "memory://definition-usage.sysml",
        "Model::Vehicle",
    );
    let wheel = identity_of(
        &sequential,
        "memory://definition-usage.sysml",
        "Model::Vehicle::wheel",
    );
    let service = identity_of(
        &sequential,
        "memory://definition-usage.sysml",
        "Model::Vehicle::service",
    );
    assert!(matches!(
        sequential.definition_usage_derived(
            vehicle,
            DefinitionUsageDerivedKind::DefinitionOwnedPart,
        ).answer,
        QueryAnswer::Resolved(DefinitionUsageDerivedOutcome::Elements(values))
            if values.as_ref() == [wheel]
    ));
    assert!(matches!(
        sequential.definition_usage_derived(
            vehicle,
            DefinitionUsageDerivedKind::DefinitionOwnedAction,
        ).answer,
        QueryAnswer::Resolved(DefinitionUsageDerivedOutcome::Elements(values))
            if values.as_ref() == [service]
    ));
    // `usage` selects every usage in the effective feature membership, so both direct members
    // appear; `directedUsage` selects none of them, because neither is directed.
    assert!(matches!(
        sequential
            .definition_usage_derived(vehicle, DefinitionUsageDerivedKind::DefinitionUsage,).answer,
        QueryAnswer::Resolved(DefinitionUsageDerivedOutcome::Elements(values))
            if values.contains(&wheel) && values.contains(&service)
    ));
    assert!(matches!(
        sequential.definition_usage_derived(
            vehicle,
            DefinitionUsageDerivedKind::DefinitionDirectedUsage,
        ).answer,
        QueryAnswer::Resolved(DefinitionUsageDerivedOutcome::Elements(values))
            if values.is_empty()
    ));
    let choice = identity_of(
        &sequential,
        "memory://definition-usage.sysml",
        "Model::Choice",
    );
    let first = identity_of(
        &sequential,
        "memory://definition-usage.sysml",
        "Model::Choice::first",
    );
    let usage_choice = identity_of(
        &sequential,
        "memory://definition-usage.sysml",
        "Model::choice",
    );
    let second = identity_of(
        &sequential,
        "memory://definition-usage.sysml",
        "Model::choice::second",
    );
    let definition_variants = match sequential
        .definition_usage_derived(choice, DefinitionUsageDerivedKind::DefinitionVariant)
        .answer
    {
        QueryAnswer::Resolved(DefinitionUsageDerivedOutcome::Elements(values))
            if values.len() == 2 && values.contains(&first) =>
        {
            values
        }
        other => panic!("expected the typed and reference-form definition variants, got {other:?}"),
    };
    let reference_variant = definition_variants
        .iter()
        .copied()
        .find(|variant| *variant != first)
        .expect("reference-form variant usage");
    assert!(matches!(
        sequential.inspect(reference_variant).answer,
        QueryAnswer::Resolved(ElementInspection {
            kind: ElementKind::ReferenceUsage,
            role: Some(MembershipRole::Variant),
            ..
        })
    ));
    let definition_memberships = match sequential
        .definition_usage_derived(
            choice,
            DefinitionUsageDerivedKind::DefinitionVariantMembership,
        )
        .answer
    {
        QueryAnswer::Resolved(DefinitionUsageDerivedOutcome::Memberships(values))
            if values.len() == 2 =>
        {
            values
        }
        other => panic!("expected two definition VariantMemberships, got {other:?}"),
    };
    let definition_membership = definition_memberships
        .iter()
        .copied()
        .find(|identity| {
            matches!(
                sequential.membership(*identity).answer,
                QueryAnswer::Resolved(MembershipRelationship { member, .. }) if member == first
            )
        })
        .expect("typed variant membership");
    assert!(matches!(
        sequential.membership(definition_membership).answer,
        QueryAnswer::Resolved(MembershipRelationship {
            owning_namespace: Some(owner),
            member,
            facts: MembershipFacts { kind: MembershipKind::Owning, .. },
            role: Some(MembershipRole::Variant),
            ..
        }) if owner == choice && member == first
    ));
    let reference_membership = definition_memberships
        .iter()
        .copied()
        .find(|identity| *identity != definition_membership)
        .expect("reference-form variant membership");
    assert!(matches!(
        sequential.membership(reference_membership).answer,
        QueryAnswer::Resolved(MembershipRelationship {
            owning_namespace: Some(owner),
            member,
            facts: MembershipFacts { kind: MembershipKind::Owning, .. },
            role: Some(MembershipRole::Variant),
            ..
        }) if owner == choice && member == reference_variant
    ));
    assert!(matches!(
        sequential
            .definition_usage_derived(usage_choice, DefinitionUsageDerivedKind::UsageVariant)
            .answer,
        QueryAnswer::Resolved(DefinitionUsageDerivedOutcome::Elements(values))
            if values.as_ref() == [second]
    ));
    assert!(matches!(
        sequential
            .definition_usage_derived(
                vehicle,
                DefinitionUsageDerivedKind::DefinitionVariantMembership,
            )
            .answer,
        QueryAnswer::Resolved(DefinitionUsageDerivedOutcome::Memberships(values))
            if values.is_empty()
    ));
    assert!(matches!(
        sequential.definition_usage_derived(
            usage_choice,
            DefinitionUsageDerivedKind::UsageVariantMembership,
        ).answer,
        QueryAnswer::Resolved(DefinitionUsageDerivedOutcome::Memberships(values))
            if values.len() == 1
                && matches!(
                    sequential.membership(values[0]).answer,
                    QueryAnswer::Resolved(MembershipRelationship {
                        owning_namespace: Some(owner),
                        member,
                        role: Some(MembershipRole::Variant),
                        ..
                    }) if owner == usage_choice && member == second
                )
    ));
    let query = |published: &PublishedResolution| {
        let vehicle = identity_of(
            published,
            "memory://definition-usage.sysml",
            "Model::Vehicle",
        );
        published.definition_usage_derived(vehicle, DefinitionUsageDerivedKind::DefinitionOwnedPart)
    };
    assert_eq!(query(&sequential), query(&parallel));
    assert_eq!(query(&sequential), query(&warm));
    let variant_query = |published: &PublishedResolution| {
        let choice = identity_of(
            published,
            "memory://definition-usage.sysml",
            "Model::Choice",
        );
        published.definition_usage_derived(
            choice,
            DefinitionUsageDerivedKind::DefinitionVariantMembership,
        )
    };
    assert_eq!(variant_query(&sequential), variant_query(&parallel));
    assert_eq!(variant_query(&sequential), variant_query(&warm));
}

#[test]
fn usage_may_time_vary_uses_effective_library_and_portion_facts_with_schedule_parity() {
    let publish = |schedule| {
        build(
            BuildRequest::new(
                vec![
                    SourceInput::new(
                        "memory://occurrences.sysml",
                        "standard library package Occurrences { classifier Occurrence; classifier HappensLink; }".to_string(),
                        SourceKind::StandardLibrary,
                    ),
                    SourceInput::new(
                        "memory://links.sysml",
                        "standard library package Links { classifier SelfLink; }".to_string(),
                        SourceKind::StandardLibrary,
                    ),
                    SourceInput::new(
                        "memory://actions.sysml",
                        "standard library package Actions { action def Action; }".to_string(),
                        SourceKind::StandardLibrary,
                    ),
                    SourceInput::new(
                        "memory://model.sysml",
                        "package Model { part def Owner specializes Occurrences::Occurrence { part ordinary; snapshot occurrence slice; action behavior : Actions::Action; ref selfLink : Links::SelfLink; ref happensLink : Occurrences::HappensLink; } }".to_string(),
                        SourceKind::Workspace,
                    ),
                ],
                schedule,
                "contract-v1",
            )
            .unwrap(),
        )
        .unwrap()
    };
    let sequential = publish(ConstructionSchedule::Sequential);
    let parallel = publish(ConstructionSchedule::Parallel);
    let warm = publish(ConstructionSchedule::Sequential);
    let query = |published: &PublishedResolution, name: &str| {
        let usage = identity_of(published, "memory://model.sysml", name);
        published.definition_usage_derived(usage, DefinitionUsageDerivedKind::UsageMayTimeVary)
    };
    for (name, expected) in [
        ("Model::Owner::ordinary", true),
        ("Model::Owner::slice", false),
        ("Model::Owner::behavior", false),
        ("Model::Owner::selfLink", false),
        ("Model::Owner::happensLink", false),
    ] {
        assert_eq!(
            query(&sequential, name).answer,
            QueryAnswer::Resolved(DefinitionUsageDerivedOutcome::Boolean(expected)),
            "unexpected mayTimeVary result for {name}"
        );
        assert_eq!(query(&sequential, name), query(&parallel, name));
        assert_eq!(query(&sequential, name), query(&warm, name));
    }
    for (name, expected) in [
        ("Model::Owner::ordinary", false),
        ("Model::Owner::selfLink", true),
    ] {
        let usage = identity_of(&sequential, "memory://model.sysml", name);
        assert_eq!(
            sequential
                .definition_usage_derived(usage, DefinitionUsageDerivedKind::UsageIsReference,)
                .answer,
            QueryAnswer::Resolved(DefinitionUsageDerivedOutcome::Boolean(expected)),
        );
    }

    let without_libraries = detail_publication(
        &[(
            "memory://model.sysml",
            "package Model { part packageOwned; }",
        )],
        ConstructionSchedule::Sequential,
    );
    assert_eq!(
        query(&without_libraries, "Model::packageOwned").answer,
        QueryAnswer::Resolved(DefinitionUsageDerivedOutcome::Boolean(false))
    );

    let missing_negative_anchors = build(
        BuildRequest::new(
            vec![
                SourceInput::new(
                    "memory://occurrences.sysml",
                    "standard library package Occurrences { classifier Occurrence; }".to_string(),
                    SourceKind::StandardLibrary,
                ),
                SourceInput::new(
                    "memory://model.sysml",
                    "package Model { part def Owner specializes Occurrences::Occurrence { part ordinary; } }".to_string(),
                    SourceKind::Workspace,
                ),
            ],
            ConstructionSchedule::Sequential,
            "contract-v1",
        )
        .unwrap(),
    )
    .unwrap();
    assert_eq!(
        query(&missing_negative_anchors, "Model::Owner::ordinary").answer,
        QueryAnswer::Unresolved,
        "a missing standard-library anchor must not masquerade as a negative predicate"
    );
}

#[test]
fn exact_type_derived_facts_publish_closure_values() {
    let published = detail_publication(
        &[ (
            "memory://model.sysml",
            "package Model { classifier Parent { feature inherited; } classifier Child specializes Parent { in feature input; out feature output; end feature endpoint; } classifier Sized[1]; }",
        ) ],
        ConstructionSchedule::Sequential,
    );
    let child = identity_of(&published, "memory://model.sysml", "Model::Child");
    let sized = identity_of(&published, "memory://model.sysml", "Model::Sized");
    let values =
        |symbol: SymbolId, collection| match published.type_derived_fact(symbol, collection).answer
        {
            QueryAnswer::Resolved(TypeDerivedFactOutcome::Values(values)) => values,
            other => panic!("expected published values, got {other:?}"),
        };
    let inherited = identity_of(
        &published,
        "memory://model.sysml",
        "Model::Parent::inherited",
    );
    let input = identity_of(&published, "memory://model.sysml", "Model::Child::input");
    let output = identity_of(&published, "memory://model.sysml", "Model::Child::output");
    let endpoint = identity_of(&published, "memory://model.sysml", "Model::Child::endpoint");

    // `ownedFeatureMembership` publishes the canonical Membership relationship identity of each
    // owned feature, which resolves back to the relationship that owns that feature.
    let owned = values(child, TypeDerivedFactCollection::OwnedFeatureMembership);
    assert_eq!(owned.len(), 3);
    for value in owned.iter() {
        let TypeDerivedFactValue::FeatureMembership { membership, member } = value else {
            panic!("expected FeatureMembership values, got {value:?}");
        };
        let QueryAnswer::Resolved(relationship) = published.membership(*membership).answer else {
            panic!("expected a resolvable FeatureMembership identity");
        };
        assert_eq!(relationship.member, *member);
        assert_eq!(relationship.owning_namespace, Some(child));
    }
    assert!(!owned
        .iter()
        .any(|value| matches!(value, TypeDerivedFactValue::FeatureMembership { member, .. } if *member == inherited)));
    // `multiplicity` names the owned MultiplicityRange an authored `[1]` lowers to; a Type
    // that authors none has an empty value set.
    assert!(matches!(
        values(sized, TypeDerivedFactCollection::Multiplicity).as_ref(),
        [TypeDerivedFactValue::Multiplicity { element }] if *element != sized
    ));
    assert!(values(child, TypeDerivedFactCollection::Multiplicity).is_empty());
    // `ownedConjugator` is answered from the authored `conjugation` reference; a type that
    // declares none has an empty value set, not a missing prerequisite.
    assert!(
        values(child, TypeDerivedFactCollection::OwnedConjugator).is_empty(),
        "expected no owned conjugator for an unconjugated type"
    );

    assert_eq!(
        values(child, TypeDerivedFactCollection::InheritedMembership)
            .iter()
            .map(|value| match value {
                TypeDerivedFactValue::FeatureMembership { member, .. } => Some(*member),
                _ => None,
            })
            .collect::<Vec<_>>(),
        vec![Some(inherited)]
    );
    assert_eq!(
        values(child, TypeDerivedFactCollection::InheritedFeature).into_vec(),
        vec![TypeDerivedFactValue::Feature(inherited)]
    );
    for collection in [
        TypeDerivedFactCollection::FeatureMembership,
        TypeDerivedFactCollection::Feature,
    ] {
        let published_values = values(child, collection);
        assert!(published_values.iter().any(|value| match value {
            TypeDerivedFactValue::FeatureMembership { member, .. } => member == &inherited,
            TypeDerivedFactValue::Feature(feature) => feature == &inherited,
            _ => false,
        }));
        assert!(published_values.iter().any(|value| match value {
            TypeDerivedFactValue::FeatureMembership { member, .. } => member == &input,
            TypeDerivedFactValue::Feature(feature) => feature == &input,
            _ => false,
        }));
    }
    assert_eq!(
        values(child, TypeDerivedFactCollection::EndFeature).into_vec(),
        vec![TypeDerivedFactValue::Feature(endpoint)]
    );
    assert_eq!(
        values(child, TypeDerivedFactCollection::Input).into_vec(),
        vec![TypeDerivedFactValue::Feature(input)]
    );
    assert_eq!(
        values(child, TypeDerivedFactCollection::Output).into_vec(),
        vec![TypeDerivedFactValue::Feature(output)]
    );
    let directed = values(child, TypeDerivedFactCollection::DirectedFeature).into_vec();
    assert!(directed.contains(&TypeDerivedFactValue::Feature(input)));
    assert!(directed.contains(&TypeDerivedFactValue::Feature(output)));
}

/// `checkPartDefinitionSpecialization` is published as an implied relationship, then consumed
/// by the ordinary specialization query. The check never appears as an author warning.
#[test]
fn part_definition_specialization_is_implied_from_the_canonical_standard_library_anchor() {
    let library = part_definition_library();
    let workspace = part_definition_workspace();
    let published = build(
        BuildRequest::new(
            vec![library, workspace],
            ConstructionSchedule::Sequential,
            "contract-v1",
        )
        .unwrap(),
    )
    .unwrap();

    let part = identity_of(&published, "memory://parts.sysml", "Parts::Part");
    assert_eq!(
        settled(published.part_definition_specialization_anchor()),
        part
    );
    let component = identity_of(&published, "memory://model.sysml", "Model::Component");
    let relationships =
        specialization_relationships(&published, "memory://model.sysml", "Model::Component");
    assert_eq!(relationships.len(), 1);
    assert_eq!(relationships[0].provenance, RelationshipProvenance::Implied);
    assert_eq!(relationships[0].authored, None);
    assert_eq!(relationships[0].location, None);
    assert_eq!(relationships[0].target, RelationshipTarget::Resolved(part));
    assert_eq!(
        settled(published.direct_supertypes(component, SpecializationScope::Subclassification,))
            .as_ref(),
        &[part],
    );
    assert!(published.diagnostics().is_empty());
}

/// The generated rule table, rather than the compatibility `PartDefinition` query, owns
/// synthesis and publication. An unrelated generated rule therefore has the same semantic
/// contract: its rule-keyed anchor fact drives the implied edge and the public generic query.
#[test]
fn generated_library_specialization_rules_publish_generic_anchor_outcomes() {
    const ITEM_RULE: &str = "sysml-2.0:8.3.10.2:checkItemDefinitionSpecialization";
    let library = SourceInput::new(
        "memory://items.sysml",
        "standard library package Items { item def Item; }".to_string(),
        SourceKind::StandardLibrary,
    );
    let workspace = SourceInput::new(
        "memory://model.sysml",
        "package Model { item def Component; }".to_string(),
        SourceKind::Workspace,
    );
    let published = build(
        BuildRequest::new(
            vec![library, workspace],
            ConstructionSchedule::Sequential,
            "contract-v1",
        )
        .unwrap(),
    )
    .unwrap();

    let item = identity_of(&published, "memory://items.sysml", "Items::Item");
    assert_eq!(
        settled(published.library_specialization_anchor(ITEM_RULE)),
        item.clone()
    );
    assert_eq!(
        specialization_relationships(&published, "memory://model.sysml", "Model::Component"),
        vec![ElementRelationship {
            kind: "specialization",
            provenance: RelationshipProvenance::Implied,
            authored: None,
            target: RelationshipTarget::Resolved(item),
            location: None,
        }]
    );
    assert!(published.diagnostics().is_empty());
}

/// The exact flow predicates are evaluated from the canonical endpoint facts: positional
/// `end` declarations for a flow definition, and the typed `from`/`to` endpoint pair for an
/// anonymous flow usage. No consumer reconstructs either collection from source text.
#[test]
fn polarity_library_specialization_anchors_are_branch_keyed_and_schedule_stable() {
    const RULE: &str = "sysml-2.0:8.3.21.10:checkSatisfyRequirementUsageSpecialization";
    let sources = || {
        vec![
            SourceInput::new(
                "memory://requirements.sysml",
                "standard library package Requirements { constraint def satisfiedRequirementChecks; constraint def notSatisfiedRequirementChecks; }".to_string(),
                SourceKind::StandardLibrary,
            ),
            SourceInput::new(
                "memory://model.sysml",
                "package Model {}".to_string(),
                SourceKind::Workspace,
            ),
        ]
    };
    let publish = |schedule| {
        build(BuildRequest::new(sources(), schedule, "contract-v1").expect("polarity request"))
            .expect("polarity publication")
    };
    let sequential = publish(ConstructionSchedule::Sequential);
    let parallel = publish(ConstructionSchedule::Parallel);
    let default = identity_of(
        &sequential,
        "memory://requirements.sysml",
        "Requirements::satisfiedRequirementChecks",
    );
    let negated = identity_of(
        &sequential,
        "memory://requirements.sysml",
        "Requirements::notSatisfiedRequirementChecks",
    );
    assert_eq!(
        settled(sequential.library_specialization_anchor(RULE)),
        default
    );
    assert_eq!(
        settled(sequential.library_specialization_anchor_branch(
            RULE,
            LibrarySpecializationAnchorBranch::PredicateTrue,
        )),
        negated
    );
    assert_eq!(
        sequential.library_specialization_anchor_branch(
            RULE,
            LibrarySpecializationAnchorBranch::Default,
        ),
        sequential.library_specialization_anchor(RULE),
    );
    assert_eq!(
        parallel.library_specialization_anchor_branch(
            RULE,
            LibrarySpecializationAnchorBranch::PredicateTrue,
        ),
        sequential.library_specialization_anchor_branch(
            RULE,
            LibrarySpecializationAnchorBranch::PredicateTrue,
        ),
    );
}

#[test]
fn requirement_derived_facts_use_canonical_membership_roles() {
    let workspace = SourceInput::new(
        "memory://requirements-derived.sysml",
        "package Model { part def Component; concern def Safety; requirement def R { subject item : Component; actor operator : Component; frame concern framed : Safety; } }".to_string(),
        SourceKind::Workspace,
    );
    let publish = |schedule| {
        build(
            BuildRequest::new(vec![workspace.clone()], schedule, "contract-v1")
                .expect("requirements derived request"),
        )
        .expect("requirements derived publication")
    };
    let sequential = publish(ConstructionSchedule::Sequential);
    let parallel = publish(ConstructionSchedule::Parallel);
    let source = identity_of(
        &sequential,
        "memory://requirements-derived.sysml",
        "Model::R",
    );
    let actor = identity_of(
        &sequential,
        "memory://requirements-derived.sysml",
        "Model::R::operator",
    );
    let framed = identity_of(
        &sequential,
        "memory://requirements-derived.sysml",
        "Model::R::framed",
    );
    assert_eq!(
        sequential.requirement_derived_fact(
            source,
            RequirementDerivedFactCollection::DefinitionActorParameter,
        ),
        QueryOutcome::new(
            sequential.completeness(),
            QueryAnswer::Resolved(RequirementDerivedFactOutcome::Elements(
                vec![actor].into_boxed_slice()
            )),
        )
    );
    assert_eq!(
        sequential.requirement_derived_fact(
            source,
            RequirementDerivedFactCollection::DefinitionFramedConcern,
        ),
        QueryOutcome::new(
            sequential.completeness(),
            QueryAnswer::Resolved(RequirementDerivedFactOutcome::Elements(
                vec![framed].into_boxed_slice()
            )),
        )
    );
    assert_eq!(
        parallel.requirement_derived_fact(
            identity_of(&parallel, "memory://requirements-derived.sysml", "Model::R"),
            RequirementDerivedFactCollection::DefinitionActorParameter,
        ),
        QueryOutcome::new(
            parallel.completeness(),
            QueryAnswer::Resolved(RequirementDerivedFactOutcome::Elements(
                vec![identity_of(
                    &parallel,
                    "memory://requirements-derived.sysml",
                    "Model::R::operator",
                )]
                .into_boxed_slice()
            )),
        )
    );
}

#[test]
fn part_definition_authored_equivalent_and_more_specific_specializations_suppress_implication() {
    let published = build(
        BuildRequest::new(
            vec![part_definition_library(), part_definition_workspace()],
            ConstructionSchedule::Sequential,
            "contract-v1",
        )
        .unwrap(),
    )
    .unwrap();
    for qualified_name in ["Model::Equivalent", "Model::Specific"] {
        let relationships =
            specialization_relationships(&published, "memory://model.sysml", qualified_name);
        assert_eq!(
            relationships.len(),
            1,
            "{qualified_name}: {relationships:?}"
        );
        assert_eq!(
            relationships[0].provenance,
            RelationshipProvenance::Authored
        );
    }
}

/// A user-facing validation rule observes the settled specialization closure, including the
/// implied PartDefinition edge. This deliberately forms a cycle only after implication: if
/// validation re-walked authored syntax instead of consuming the canonical type facts, the
/// `specialization_cycle` diagnostic would be absent.
#[test]
fn specialization_cycle_validation_consumes_the_implied_part_definition_fact() {
    let published = build(
        BuildRequest::new(
            vec![
                SourceInput::new(
                    "memory://parts.sysml",
                    "standard library package Parts { part def Part specializes Model::Component; }"
                        .to_string(),
                    SourceKind::StandardLibrary,
                ),
                SourceInput::new(
                    "memory://model.sysml",
                    "package Model { part def Component; }".to_string(),
                    SourceKind::Workspace,
                ),
            ],
            ConstructionSchedule::Sequential,
            "contract-v1",
        )
        .unwrap(),
    )
    .unwrap();
    let part = identity_of(&published, "memory://parts.sysml", "Parts::Part");
    assert_eq!(
        specialization_relationships(&published, "memory://model.sysml", "Model::Component")
            .as_slice(),
        &[ElementRelationship {
            kind: "specialization",
            provenance: RelationshipProvenance::Implied,
            authored: None,
            target: RelationshipTarget::Resolved(part),
            location: None,
        }]
    );
    assert_eq!(
        published
            .diagnostics()
            .iter()
            .map(|diagnostic| diagnostic.code().as_str())
            .collect::<Vec<_>>(),
        vec!["specialization_cycle"]
    );
}

/// The implied fact is independent of construction schedule and whether the standard library
/// was freshly solved or supplied as a reusable stratum.
#[test]
fn part_definition_specialization_has_sequential_parallel_and_warm_library_parity() {
    let library = part_definition_library();
    let workspace = part_definition_workspace();
    let full = |schedule| {
        build(
            BuildRequest::new(
                vec![library.clone(), workspace.clone()],
                schedule,
                "contract-v1",
            )
            .unwrap(),
        )
        .unwrap()
    };
    let sequential = full(ConstructionSchedule::Sequential);
    let parallel = full(ConstructionSchedule::Parallel);
    let stratum = std::sync::Arc::new(build_library_stratum(vec![library]).unwrap());
    let warm = build(
        BuildRequest::with_library(
            vec![workspace],
            ConstructionSchedule::Parallel,
            "contract-v1",
            stratum,
        )
        .unwrap(),
    )
    .unwrap();
    let render = |published: &PublishedResolution| {
        let component = identity_of(published, "memory://model.sysml", "Model::Component");
        (
            specialization_relationships(published, "memory://model.sysml", "Model::Component"),
            settled(published.direct_supertypes(component, SpecializationScope::Subclassification)),
            published.diagnostics().iter().cloned().collect::<Vec<_>>(),
        )
    };
    assert_eq!(render(&sequential), render(&parallel));
    assert_eq!(render(&sequential), render(&warm));
}

/// Two documents that both declare `package P` declare two packages, not one.
///
/// The mutable graph merged them, so an unqualified name in one reached the other's members.
/// This layer keeps them apart -- which is what makes each declaration separately addressable
/// (see `duplicate_qualified_names`) -- so an unqualified cross-document name is unresolved
/// rather than silently bound to a sibling package that happens to share a spelling. Pinned
/// here because the element-details service is the surface where the difference is visible.
#[test]
fn same_named_packages_in_two_documents_do_not_share_an_unqualified_scope() {
    let published = detail_publication(
        &[
            ("memory://defs.sysml", "package R { part def Engine; }"),
            ("memory://usage.sysml", "package R { part motor : Engine; }"),
        ],
        ConstructionSchedule::Sequential,
    );
    let motor = details_of(&published, "memory://usage.sysml", "R::motor");
    assert_eq!(motor.typing.outcome, RelationshipOutcome::Unresolved);

    // The qualified form crosses the document boundary, because it names the package.
    let qualified = detail_publication(
        &[
            ("memory://defs.sysml", "package R { part def Engine; }"),
            (
                "memory://usage.sysml",
                "package S { part motor : R::Engine; }",
            ),
        ],
        ConstructionSchedule::Sequential,
    );
    let motor = details_of(&qualified, "memory://usage.sysml", "S::motor");
    assert_eq!(motor.typing.outcome, RelationshipOutcome::Resolved);
}

/// An anonymous member is addressed by its canonical owner-scoped identity: owner, metaclass and
/// anonymous ordinal. Missing members stay unresolved, a named member is never a candidate, and
/// two declaration forms sharing one metaclass and ordinal are ambiguous rather than guessed.
#[test]
fn anonymous_members_resolve_by_owner_kind_and_ordinal() {
    let document = "memory://anonymous.sysml";
    let publication = detail_publication(
        &[(
            document,
            "package P { action def A { action c; if c { action t; } if c { action u; } \
             while c { action w; } loop { action l; } } }",
        )],
        ConstructionSchedule::Sequential,
    );
    let owner = identity_of(&publication, document, "P::A");
    let resolve = |kind, ordinal| {
        publication.resolve_anonymous_member(&AnonymousElementReference {
            owner,
            kind,
            ordinal,
        })
    };
    let first = match resolve(ElementKind::IfActionUsage, 0) {
        QualifiedReferenceOutcome::Resolved(target) => target,
        other => panic!("expected the first if, got {other:?}"),
    };
    let second = match resolve(ElementKind::IfActionUsage, 1) {
        QualifiedReferenceOutcome::Resolved(target) => target,
        other => panic!("expected the second if, got {other:?}"),
    };
    assert_ne!(first.identity, second.identity);
    assert_eq!(first.kind, ElementKind::IfActionUsage);
    assert!(matches!(
        resolve(ElementKind::IfActionUsage, 2),
        QualifiedReferenceOutcome::Unresolved
    ));
    assert!(matches!(
        resolve(ElementKind::ActionUsage, 0),
        QualifiedReferenceOutcome::Unresolved
    ));
    match resolve(ElementKind::WhileLoopActionUsage, 0) {
        QualifiedReferenceOutcome::Ambiguous(candidates) => assert_eq!(candidates.len(), 2),
        other => panic!("expected while/loop ordinal collision to be ambiguous, got {other:?}"),
    }
}
#[test]
fn conjugated_port_usage_exports_a_conjugation_fact_distinct_from_its_type() {
    let published = build(
        BuildRequest::new(
            vec![SourceInput::new(
                "memory://model.sysml",
                concat!(
                    "package Model { ",
                    "port def Cmd { out item sig; } ",
                    "part def Box { port plain : Cmd; port flipped : ~Cmd; } ",
                    "}",
                )
                .to_owned(),
                SourceKind::Workspace,
            )],
            ConstructionSchedule::Sequential,
            "contract-v1",
        )
        .unwrap(),
    )
    .unwrap();
    let plain = details_of(&published, "memory://model.sysml", "Model::Box::plain");
    let flipped = details_of(&published, "memory://model.sysml", "Model::Box::flipped");
    assert!(!plain.conjugated);
    assert!(flipped.conjugated);
    assert_eq!(plain.typing.outcome, RelationshipOutcome::Resolved);
    assert_eq!(flipped.typing.outcome, RelationshipOutcome::Resolved);
    assert_eq!(
        plain.typing.targets[0].identity, flipped.typing.targets[0].identity,
        "conjugation does not change the resolved port definition"
    );
}

#[test]
fn dotted_constraint_operand_exports_a_resolved_comparison() {
    let published = build(
        BuildRequest::new(
            vec![SourceInput::new(
                "memory://model.sysml",
                concat!(
                    "package Model { ",
                    "part def Subject { attribute error; } ",
                    "requirement def Limit { ",
                    "subject s : Subject; ",
                    "attribute maximum; ",
                    "require constraint { s.error <= maximum } ",
                    "} ",
                    "}",
                )
                .to_owned(),
                SourceKind::Workspace,
            )],
            ConstructionSchedule::Sequential,
            "contract-v1",
        )
        .unwrap(),
    )
    .unwrap();
    let symbols = settled(published.document_symbols("memory://model.sysml"));
    let constraint = symbols
        .iter()
        .find(|entry| {
            matches!(
                entry.kind,
                ElementKind::ConstraintUsage | ElementKind::AssertConstraintUsage
            )
        })
        .expect("require constraint");
    let expression = settled(published.resolved_expression(constraint.identity));
    assert_eq!(expression.outcome, ExpressionOutcome::Resolved);
    let root = expression.root.expect("comparison root");
    match &expression.nodes[root as usize].kind {
        ExpressionNodeKind::Operator {
            operator: ExpressionOperator::LessOrEqual,
            operands,
        } => {
            assert_eq!(operands.len(), 2);
            for operand in operands.iter() {
                match &expression.nodes[*operand as usize].kind {
                    ExpressionNodeKind::FeatureReference {
                        symbol: Some(_), ..
                    } => {}
                    other => panic!("expected a resolved operand, got {other:?}"),
                }
            }
        }
        other => panic!("expected a <= operator, got {other:?}"),
    }
}

/// Two separate bare dotted-chain boolean expressions on one declaration used to collapse the
/// whole declaration to `Unsupported`: the root-expression lookup required *exactly one*
/// remaining `MemberAccessOperand` candidate across the whole declaration, so as soon as a second
/// bare chain existed anywhere on it, neither pending's root ever matched.
#[test]
fn multiple_bare_dotted_chain_operands_on_one_declaration_each_resolve() {
    let published = build(
        BuildRequest::new(
            vec![SourceInput::new(
                "memory://model.sysml",
                concat!(
                    "package Model { ",
                    "part def Subject { attribute enabled; } ",
                    "part def Trigger { attribute ready; } ",
                    "requirement def Check { ",
                    "subject s : Subject; ",
                    "ref t : Trigger; ",
                    "require constraint { s.enabled and t.ready } ",
                    "} ",
                    "}",
                )
                .to_owned(),
                SourceKind::Workspace,
            )],
            ConstructionSchedule::Sequential,
            "contract-v1",
        )
        .unwrap(),
    )
    .unwrap();
    let symbols = settled(published.document_symbols("memory://model.sysml"));
    let constraint = symbols
        .iter()
        .find(|entry| {
            matches!(
                entry.kind,
                ElementKind::ConstraintUsage | ElementKind::AssertConstraintUsage
            )
        })
        .expect("require constraint");
    // Both dotted operands belong to one legal result expression and resolve independently.
    let expression = settled(published.resolved_expression(constraint.identity));
    assert_eq!(
        expression.outcome,
        ExpressionOutcome::Resolved,
        "each bare dotted chain should resolve independently, not collapse the declaration"
    );
    let root = expression.root.expect("body root");
    match &expression.nodes[root as usize].kind {
        ExpressionNodeKind::Operator {
            operator: ExpressionOperator::And,
            operands,
        } => {
            assert_eq!(operands.len(), 2);
        }
        other => panic!("expected a resolved binary body, got {other:?}"),
    }
}

#[test]
fn redefined_derivation_ends_name_the_standard_features_and_prefix_metadata_invents_none() {
    let library = r#"
        standard library package DerivationConnections {
            requirement originalRequirements[*];
            requirement derivedRequirements[*];
            abstract connection def Derivation {
                ref requirement originalRequirement[1] :>> originalRequirements;
                ref requirement :>> derivedRequirements[1..*];
            }
        }
    "#;
    let workspace = r#"
        package Model {
            private import DerivationConnections::*;
            requirement def Need;
            requirement def Child;
            #derivation connection {
                end #original ::> Need;
                end #derive ::> Child;
            }
            connection placed : Derivation {
                end :>> originalRequirement ::> Need;
                end :>> derivedRequirements ::> Child;
            }
        }
    "#;
    let published = build(
        BuildRequest::new(
            vec![
                SourceInput::new(
                    "memory://library.sysml",
                    library.to_owned(),
                    SourceKind::StandardLibrary,
                ),
                SourceInput::new(
                    "memory://model.sysml",
                    workspace.to_owned(),
                    SourceKind::Workspace,
                ),
            ],
            ConstructionSchedule::Sequential,
            "contract-v1",
        )
        .unwrap(),
    )
    .unwrap();
    let derivation = identity_of(
        &published,
        "memory://library.sysml",
        "DerivationConnections::Derivation",
    );
    let original = identity_of(
        &published,
        "memory://library.sysml",
        "DerivationConnections::Derivation::originalRequirement",
    );
    let model = settled(published.document_symbols("memory://model.sysml"));
    // `#derivation`, `#original` and `#derive` are prefix metadata (SysML BNF 1699), not
    // grammar roles. This library has no `RequirementDerivation` metadata definitions, so they
    // resolve to nothing and imply nothing: the connection is a usage that specializes no
    // `Derivation`, and its anonymous ends are not renamed after the standard features.
    let specializes_derivation = model.iter().any(|entry| {
        settled(published.element_details(entry.identity))
            .outgoing
            .iter()
            .any(|edge| edge.kind == "specialization" && edge.peer.identity == derivation)
    });
    assert!(
        !specializes_derivation,
        "prefix metadata that does not resolve must not specialize Derivation"
    );
    let invented_names = model
        .iter()
        .filter(|entry| {
            matches!(
                published.symbol_name(entry.identity),
                Some("originalRequirement" | "derivedRequirements")
            ) && !published
                .qualified_name(entry.identity)
                .unwrap_or("")
                .contains("placed")
        })
        .count();
    assert_eq!(
        invented_names, 0,
        "no end is named after a standard feature"
    );

    let placed_original = details_of(
        &published,
        "memory://model.sysml",
        "Model::placed::originalRequirement",
    );
    assert_eq!(
        placed_original.redefinition.outcome,
        RelationshipOutcome::Resolved
    );
    assert_eq!(placed_original.redefinition.targets[0].identity, original);
    let placed_derived = details_of(
        &published,
        "memory://model.sysml",
        "Model::placed::derivedRequirements",
    );
    assert_eq!(
        placed_derived.redefinition.outcome,
        RelationshipOutcome::Resolved
    );
    assert!(
        placed_derived.redefinition.targets.iter().any(|target| {
            published.symbol_name(target.identity) == Some("derivedRequirements")
                || published.qualified_name(target.identity)
                    == Some("DerivationConnections::Derivation::")
        }),
        "redefined derived end target: {:?}",
        placed_derived.redefinition.targets
    );
}

/// A recursive import spanning documents brings the nested library members into the workspace
/// scope, the same as a same-document one.
#[test]
fn recursive_import_resolves_across_documents() {
    let published = publication_for(&[
        (
            "memory://lib.sysml",
            "package Lib { package Nested { part def CelestialBody; } }",
        ),
        (
            "memory://model.sysml",
            "package Model { private import Lib::**; part def Orbit { ref primary : CelestialBody; } }",
        ),
    ]);
    let mut output = String::new();
    published.debug().write_semantic_sexpr(&mut output).unwrap();
    assert!(
        output.contains("(authored-target \"CelestialBody\")\n      (outcome (status resolved) (target (node (document \"memory://lib.sysml\") (qualified-name \"Lib::Nested::CelestialBody\"))))"),
        "expected the cross-document recursive import to resolve `CelestialBody`, got:\n{output}"
    );
}

/// The header-level specialization clauses four lowerings used to drop.
///
/// `ItemUsage.subsets`, `KermlFeature.references`/`crosses`, `ViewpointUsage.subsets`/
/// `redefines` and `SubjectDecl.redefines` are all ordinary `SubsettingRelationship`s that the
/// shared `lower_subsetting_relationship` already maps; only the call was missing. `references`
/// and `crosses` publish as `unsupported` outcomes, which is the pre-existing treatment of
/// those two reference kinds -- the point here is that the authored clause reaches the model
/// at all instead of being silently discarded.
#[test]
fn header_specialization_clauses_reach_the_model() {
    let item = build_semantic_sexpr(
        "package Demo {\n\titem def Item;\n\titem objects : Item;\n\titem things : Item :> objects;\n}\n",
    );
    assert!(
        item.contains(
            "(kind subsetting) (source (node (document \"memory://test/enum.sysml\") (qualified-name \"Demo::things\"))) (target (node (document \"memory://test/enum.sysml\") (qualified-name \"Demo::objects\")))"
        ),
        "expected item usage `:>` to resolve to objects, got:\n{item}"
    );

    let feature = build_semantic_sexpr(
        "package Demo {\n\tclassifier C {\n\t\tfeature base;\n\t\tfeature aliased references base;\n\t}\n}\n",
    );
    assert!(
        feature.contains("(referenceSubsetting (reference \"base\"))"),
        "expected the KerML feature `references` clause to publish a reference, got:\n{feature}"
    );

    let viewpoint = build_semantic_sexpr(
        "package Demo {\n\tviewpoint base;\n\tviewpoint refined :> base;\n}\n",
    );
    assert!(
        viewpoint.contains(
            "(kind subsetting) (source (node (document \"memory://test/enum.sysml\") (qualified-name \"Demo::refined\"))) (target (node (document \"memory://test/enum.sysml\") (qualified-name \"Demo::base\")))"
        ),
        "expected viewpoint usage `:>` to resolve to base, got:\n{viewpoint}"
    );

    let subject = build_semantic_sexpr(
        "package Demo {\n\tpart def Vehicle;\n\trequirement def R {\n\t\tsubject vehicle : Vehicle;\n\t}\n\trequirement def S :> R {\n\t\tsubject subVehicle :>> vehicle;\n\t}\n}\n",
    );
    assert!(
        subject.contains("(redefinition (reference \"vehicle\"))"),
        "expected the subject `:>>` clause to publish a redefinition, got:\n{subject}"
    );
}

/// Derivations that select from `featureMembership` include inherited memberships, singular
/// parameters keep only the first membership, and kind selections use metaclass conformance
/// (KerML deriveFunctionResult; SysML deriveCaseDefinitionSubjectParameter,
/// deriveCalculationDefinitionCalculation, deriveViewDefinitionViewRendering).
#[test]
fn derived_facts_follow_feature_membership_and_conformance() {
    let source = "package Model {
        calc def A { return r; }
        calc def B :> A;
        case def C { subject primary; subject secondary; }
        case def D :> C;
        calc def F { calc nested; }
        rendering detail;
        view def V { render detail; }
    }";
    let published = detail_publication(
        &[("memory://model.sysml", source)],
        ConstructionSchedule::Sequential,
    );
    let id = |name: &str| identity_of(&published, "memory://model.sysml", name);
    let action_values = |symbol: SymbolId, collection| match published
        .action_derived_fact(symbol, collection)
        .answer
    {
        QueryAnswer::Resolved(ActionDerivedFactOutcome::Values(values)) => values.into_vec(),
        other => panic!("expected action-derived values, got {other:?}"),
    };
    let requirement_elements = |symbol: SymbolId, collection| match published
        .requirement_derived_fact(symbol, collection)
        .answer
    {
        QueryAnswer::Resolved(RequirementDerivedFactOutcome::Elements(values)) => values.into_vec(),
        other => panic!("expected requirement-derived elements, got {other:?}"),
    };

    // A result owned in a supertype is the subtype's result.
    assert_eq!(
        action_values(id("Model::B"), ActionDerivedFactCollection::FunctionResult),
        vec![id("Model::A::r")]
    );
    // The subject parameter is singular, and inherited.
    assert_eq!(
        requirement_elements(
            id("Model::C"),
            RequirementDerivedFactCollection::CaseDefinitionSubjectParameter
        ),
        vec![id("Model::C::primary")]
    );
    assert_eq!(
        requirement_elements(
            id("Model::D"),
            RequirementDerivedFactCollection::CaseDefinitionSubjectParameter
        ),
        vec![id("Model::C::primary")]
    );
    // Calculations are selected by conformance to CalculationUsage. Case and analysis usages
    // conform too, but the parser does not yet accept them in a calculation body.
    assert_eq!(
        action_values(
            id("Model::F"),
            ActionDerivedFactCollection::CalculationDefinitionCalculation,
        ),
        vec![id("Model::F::nested")]
    );
    // `render detail;` yields the referenced rendering, not the anonymous owned usage.
    assert_eq!(
        action_values(
            id("Model::V"),
            ActionDerivedFactCollection::ViewDefinitionViewRendering
        ),
        vec![id("Model::detail")]
    );
}

/// Library provenance is not expressible as a snapshot source role, so the export scope is
/// pinned on the typed projection: referenced definitions and their owned members are included,
/// and an unreferenced definition in the same library document is not.
#[test]
fn model_projection_includes_referenced_library_definitions_on_request() {
    let request = BuildRequest::new(
        vec![
            SourceInput::new(
                "memory://library.sysml",
                "package SharedInterfaces { port def ExampleExchangePort { item payload; } port def Unused; }".into(),
                SourceKind::Library,
            ),
            SourceInput::new(
                "memory://project.sysml",
                "package ExampleProject { private import SharedInterfaces::*; part def Device { port exchange : ExampleExchangePort; } }".into(),
                SourceKind::Workspace,
            ),
        ],
        ConstructionSchedule::Sequential,
        "contract-v1",
    )
    .unwrap();
    let published = build(request).unwrap();
    let names = |inclusion: LibraryElementInclusion| {
        let projection = settled(published.model_projection_including(usize::MAX, inclusion));
        projection
            .elements
            .iter()
            .map(|element| {
                (
                    element.source,
                    published
                        .qualified_name(element.identity)
                        .unwrap_or("")
                        .to_string(),
                )
            })
            .collect::<Vec<_>>()
    };
    let has = |inclusion: LibraryElementInclusion, source: ElementSource, name: &str| {
        names(inclusion)
            .iter()
            .any(|(element_source, element_name)| *element_source == source && element_name == name)
    };

    assert!(has(
        LibraryElementInclusion::None,
        ElementSource::Workspace,
        "ExampleProject::Device::exchange"
    ));
    assert!(!has(
        LibraryElementInclusion::None,
        ElementSource::Library,
        "SharedInterfaces::ExampleExchangePort"
    ));

    let referenced = names(LibraryElementInclusion::Referenced);
    let exchange = referenced
        .iter()
        .find(|(_, name)| name == "ExampleProject::Device::exchange");
    assert!(exchange.is_some(), "{referenced:?}");
    let projection = settled(
        published.model_projection_including(usize::MAX, LibraryElementInclusion::Referenced),
    );
    let exchange_id = projection
        .elements
        .iter()
        .find(|element| {
            published.qualified_name(element.identity) == Some("ExampleProject::Device::exchange")
        })
        .expect("exchange usage")
        .identity;
    let details = settled(published.element_details(exchange_id));
    assert!(
        details.typing.targets.iter().any(|target| {
            published.qualified_name(target.identity)
                == Some("SharedInterfaces::ExampleExchangePort")
        }),
        "typing did not resolve: {:?}",
        details.typing.targets
    );
    assert!(has(
        LibraryElementInclusion::Referenced,
        ElementSource::Library,
        "SharedInterfaces::ExampleExchangePort"
    ));
    assert!(has(
        LibraryElementInclusion::Referenced,
        ElementSource::Library,
        "SharedInterfaces::ExampleExchangePort::payload"
    ));
    assert!(!has(
        LibraryElementInclusion::Referenced,
        ElementSource::Library,
        "SharedInterfaces::Unused"
    ));
    assert!(has(
        LibraryElementInclusion::All,
        ElementSource::Library,
        "SharedInterfaces::Unused"
    ));
}

#[test]
fn referenced_projection_follows_library_types_and_specializations_transitively() {
    let published = build(
        BuildRequest::new(
            vec![
                SourceInput::new(
                    "memory://library.sysml",
                    "package Types { part def Base { part inherited : Payload; } part def Used :> Base { part payload : Payload; } part def Payload { part cycle : Used; } part def Unused; }".into(),
                    SourceKind::Library,
                ),
                SourceInput::new(
                    "memory://project.sysml",
                    "package App { part component : Types::Used; }".into(),
                    SourceKind::Workspace,
                ),
            ],
            ConstructionSchedule::Sequential,
            "contract-v1",
        )
        .unwrap(),
    )
    .unwrap();
    let projection = settled(
        published.model_projection_including(usize::MAX, LibraryElementInclusion::Referenced),
    );
    let mut names = projection
        .elements
        .iter()
        .map(|element| published.qualified_name(element.identity).unwrap())
        .collect::<Vec<_>>();
    names.sort_unstable();
    assert_eq!(
        names,
        vec![
            "App",
            "App::component",
            "Types::Base",
            "Types::Base::inherited",
            "Types::Payload",
            "Types::Payload::cycle",
            "Types::Used",
            "Types::Used::payload",
        ]
    );
}

/// Spec42 #625: the model projection lists each `bind` as a `binding` connector with its two
/// ends' resolved feature chains, so binds to the same-typed port of different sub-parts stay
/// distinguishable. The structural `connections` query keeps to `connect` / `interface`.
#[test]
fn model_projection_publishes_binding_connectors_with_their_feature_chains() {
    let published = publication_for(&[(
        "memory://binds.sysml",
        "package Repro {\n\
         \tport def P;\n\
         \tpart def Source { port o : P; }\n\
         \tpart def Box {\n\
         \t\tport o1 : P;\n\
         \t\tport o2 : P;\n\
         \t\tpart s1 : Source;\n\
         \t\tpart s2 : Source;\n\
         \t\tbind o1 = s1.o;\n\
         \t\tbind o2 = s2.o;\n\
         \t\tconnect s1.o to s2.o;\n\
         \t}\n\
         }",
    )]);
    let projection = settled(published.model_projection(usize::MAX));
    let kinds: Vec<_> = projection.connectors.iter().map(|c| c.kind).collect();
    assert_eq!(
        kinds
            .iter()
            .filter(|kind| **kind == ConnectorKind::Binding)
            .count(),
        2,
        "{kinds:?}"
    );
    assert_eq!(
        kinds
            .iter()
            .filter(|kind| **kind == ConnectorKind::Connection)
            .count(),
        1
    );

    let roots: Vec<_> = projection
        .connectors
        .iter()
        .filter(|connector| connector.kind == ConnectorKind::Binding)
        .map(|connector| {
            assert_eq!(connector.ends.len(), 2, "{connector:?}");
            // `bind o1 = s1.o`: the plain feature first, then the chain through the sub-part.
            assert!(matches!(
                connector.ends[0].endpoint,
                ConnectorEndpoint::Feature(RelationshipTarget::Resolved(_))
            ));
            let ConnectorEndpoint::FeatureChain {
                root,
                terminal,
                authored,
                path,
            } = &connector.ends[1].endpoint
            else {
                panic!("expected a feature chain, got {:?}", connector.ends);
            };
            assert!(matches!(terminal, RelationshipTarget::Resolved(_)));
            assert_eq!(path.len(), 2);
            let RelationshipTarget::Resolved(root) = root else {
                panic!("expected a resolved root, got {root:?}");
            };
            (
                published.qualified_name(*root).map(str::to_owned),
                authored.to_string(),
            )
        })
        .collect();
    assert_eq!(
        roots,
        [
            (Some("Repro::Box::s1".to_owned()), "s1::o".to_owned()),
            (Some("Repro::Box::s2".to_owned()), "s2::o".to_owned()),
        ]
    );

    // The structural query is unchanged: bindings are not wires.
    let box_def = identity_of(&published, "memory://binds.sysml", "Repro::Box");
    let graph = settled(published.connections(box_def));
    assert!(graph
        .connectors
        .iter()
        .all(|connector| connector.kind == ConnectorKind::Connection));
}
