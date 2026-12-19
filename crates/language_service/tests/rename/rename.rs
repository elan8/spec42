use language_service::{apply_rename, prepare_rename, rename_target};

use super::support::{multi_doc, position_for_within, single_doc};

#[test]
fn rename_cross_file_updates_definition_and_use() {
    let def_path = "rename/def.sysml";
    let use_path = "rename/use.sysml";
    let def_content = "package P { part def Foo; }";
    let use_content = "package Q { private import P::*; part f : Foo; }";
    let workspace = multi_doc(&[(def_path, def_content), (use_path, use_content)]);

    let pos = position_for_within(def_content, "part def Foo", "Foo");
    let range = prepare_rename(&workspace, def_path, pos).expect("prepare rename range");
    assert_eq!(range.start.line, 0);

    let edits = apply_rename(&workspace, def_path, pos, "Bar").expect("valid rename");
    assert!(!edits.is_empty(), "expected rename edits");
    assert!(
        edits
            .iter()
            .any(|e| e.path == def_path && e.replacement == "Bar"),
        "expected definition edit: {:?}",
        edits
    );
    assert!(
        edits
            .iter()
            .any(|e| e.path == use_path && e.replacement == "Bar"),
        "expected use-site edit: {:?}",
        edits
    );
}

#[test]
fn rename_cross_file_from_usage_with_long_identity_updates_both_files() {
    let def_path = "rename/long_def.sysml";
    let use_path = "rename/long_use.sysml";
    let def_content = "package Spec42MultiFileDefinitions { part def Spec42SmokeWidget; }";
    let use_content = "package Spec42MultiFileUsages { private import Spec42MultiFileDefinitions::*; part 'item' : Spec42SmokeWidget; }";
    let workspace = multi_doc(&[(def_path, def_content), (use_path, use_content)]);

    let pos = position_for_within(
        use_content,
        "part 'item' : Spec42SmokeWidget",
        "Spec42SmokeWidget",
    );
    let edits = apply_rename(&workspace, use_path, pos, "Spec42RenamedSmokeWidget")
        .expect("valid rename from usage");

    assert!(edits.iter().any(|edit| edit.path == def_path));
    assert!(edits.iter().any(|edit| edit.path == use_path));
}

#[test]
fn rename_target_lists_definition_and_references() {
    let def_path = "rename/def.sysml";
    let use_path = "rename/use.sysml";
    let def_content = "package P { part def Foo; }";
    let use_content = "package Q { private import P::*; part f : Foo; }";
    let workspace = multi_doc(&[(def_path, def_content), (use_path, use_content)]);

    let pos = position_for_within(def_content, "part def Foo", "Foo");
    let target = rename_target(&workspace, def_path, pos).expect("rename target");
    assert_eq!(target.name, "Foo");
    assert_eq!(target.definition.path, def_path);
    assert!(
        target.references.iter().any(|loc| loc.path == use_path),
        "expected reference in use file: {:?}",
        target.references
    );
}

#[test]
fn rename_rejects_a_same_scope_collision() {
    let path = "rename/collision.sysml";
    let content = "package P { part def Foo; part def Bar; part f : Foo; }";
    let workspace = single_doc(path, content);
    let pos = position_for_within(content, "part f : Foo", "Foo");
    assert!(
        apply_rename(&workspace, path, pos, "Bar").is_none(),
        "the owning rename query must reject a same-scope collision"
    );
}

#[test]
fn rename_does_not_touch_same_file_homonyms() {
    let path = "rename/homonyms.sysml";
    let content = r#"package IT {
    part def Laptop {
        port hdmi;
    }
    part def Monitor {
        port hdmi;
    }
    part def Room {
        part laptop : Laptop;
        part monitor : Monitor;
        connect laptop.hdmi to monitor.hdmi;
    }
}"#;
    let workspace = single_doc(path, content);
    let pos = position_for_within(content, "port hdmi;", "hdmi");
    let edits = apply_rename(&workspace, path, pos, "display").expect("valid rename");

    assert!(
        edits.iter().any(|e| e.range.start.line == 2),
        "should rename Laptop::hdmi declaration: {:?}",
        edits
    );
    assert!(
        !edits.iter().any(|e| e.range.start.line == 5),
        "should not rename Monitor::hdmi declaration: {:?}",
        edits
    );
    assert_eq!(
        edits.iter().filter(|e| e.range.start.line == 10).count(),
        1,
        "should rename only laptop.hdmi on connect line: {:?}",
        edits
    );
}

#[test]
fn rename_ignores_comments_and_strings() {
    let path = "rename/comments.sysml";
    let content = r#"package Demo {
    part def Engine;
    part vehicle : Engine;
    // Engine should stay in this comment
    attribute label = "Engine should stay in this string";
}"#;
    let workspace = single_doc(path, content);
    let pos = position_for_within(content, "part def Engine;", "Engine");
    let edits = apply_rename(&workspace, path, pos, "Motor").expect("valid rename");

    assert!(
        edits.iter().any(|e| e.range.start.line == 1),
        "should include declaration: {:?}",
        edits
    );
    assert!(
        edits.iter().any(|e| e.range.start.line == 2),
        "should include typed usage: {:?}",
        edits
    );
    assert!(
        edits
            .iter()
            .all(|e| e.range.start.line != 3 && e.range.start.line != 4),
        "should not edit comments or strings: {:?}",
        edits
    );
}

#[test]
fn prepare_rename_rejects_comments() {
    let path = "rename/comment-prepare.sysml";
    let content = "package Demo {\n  part def Engine;\n  // Engine comment\n}\n";
    let workspace = single_doc(path, content);
    let pos = super::support::position_at(2, 6);
    assert!(
        prepare_rename(&workspace, path, pos).is_none(),
        "prepareRename should reject comment positions"
    );
}

const CONNECTED_PRINTER: &str = "package PrinterDemo {
    port def TemperatureLink;
    port def PowerLink;
    part def Hotend {
        port sensor : TemperatureLink;
        port heatCommand : ~PowerLink;
    }
    part def Controller {
        port sensor : ~TemperatureLink;
        port heatCommand : PowerLink;
    }
    part def Printer {
        part hotend : Hotend;
        part controller : Controller;
        connect hotend.sensor to controller.sensor;
        connect controller.heatCommand to hotend.heatCommand;
    }
}";

fn renamed(content: &str, edits: &[language_service::TextEditDto]) -> String {
    let lines: Vec<&str> = content.lines().collect();
    let mut sorted: Vec<_> = edits.iter().collect();
    sorted
        .sort_by_key(|edit| std::cmp::Reverse((edit.range.start.line, edit.range.start.character)));
    let mut out: Vec<String> = lines.iter().map(|line| line.to_string()).collect();
    for edit in sorted {
        let line = &mut out[edit.range.start.line as usize];
        let (start, end) = (
            edit.range.start.character as usize,
            edit.range.end.character as usize,
        );
        line.replace_range(start..end, &edit.replacement);
    }
    out.join("\n")
}

#[test]
fn rename_usage_from_declaration_updates_connection_endpoint_chains() {
    let path = "rename/printer.sysml";
    let workspace = single_doc(path, CONNECTED_PRINTER);

    let pos = position_for_within(
        CONNECTED_PRINTER,
        "part controller : Controller",
        "controller",
    );
    let edits = apply_rename(&workspace, path, pos, "temperatureController").expect("valid rename");

    let result = renamed(CONNECTED_PRINTER, &edits);
    assert!(
        result.contains("part temperatureController : Controller;"),
        "{result}"
    );
    assert!(
        result.contains("connect hotend.sensor to temperatureController.sensor;"),
        "{result}"
    );
    assert!(
        result.contains("connect temperatureController.heatCommand to hotend.heatCommand;"),
        "{result}"
    );
}

#[test]
fn rename_usage_from_connection_chain_occurrence_updates_declaration_and_chains() {
    let path = "rename/printer.sysml";
    let workspace = single_doc(path, CONNECTED_PRINTER);

    let pos = position_for_within(CONNECTED_PRINTER, "to controller.sensor", "controller");
    let edits = apply_rename(&workspace, path, pos, "temperatureController").expect("valid rename");

    let result = renamed(CONNECTED_PRINTER, &edits);
    assert!(
        result.contains("part temperatureController : Controller;"),
        "{result}"
    );
    assert!(
        result.contains("connect hotend.sensor to temperatureController.sensor;"),
        "{result}"
    );
    assert!(
        result.contains("connect temperatureController.heatCommand to hotend.heatCommand;"),
        "{result}"
    );
    // The definition `Controller` and the unrelated `sensor` features keep their names.
    assert!(result.contains("part def Controller {"), "{result}");
}

#[test]
fn rename_package_updates_qualified_name_prefixes_from_declaration_and_qualifier() {
    let path = "rename/qualified.sysml";
    let content = "package P { part def Foo; package Inner { part def Foo; } }\n\
                   package Q { part f : P::Foo; part g : P::Inner::Foo; }\n\
                   package R { private import P::Inner::*; part h : Foo; }";
    let workspace = single_doc(path, content);

    for (anchor, needle) in [("package P", "P"), ("part f : P::Foo", "P")] {
        let pos = position_for_within(content, anchor, needle);
        let edits = apply_rename(&workspace, path, pos, "Z")
            .unwrap_or_else(|| panic!("no rename at {anchor}"));
        let result = renamed(content, &edits);
        assert!(result.contains("package Z {"), "{result}");
        assert!(result.contains("part f : Z::Foo;"), "{result}");
        assert!(result.contains("part g : Z::Inner::Foo;"), "{result}");
        assert!(result.contains("private import Z::Inner::*;"), "{result}");
    }
}

#[test]
fn rename_middle_qualifier_leaves_outer_and_same_named_elements() {
    let path = "rename/qualified.sysml";
    let content = "package P { package Inner { part def Foo; } }\n\
                   package Other { package Inner { part def Foo; } }\n\
                   package Q { part g : P::Inner::Foo; part k : Other::Inner::Foo; }";
    let workspace = single_doc(path, content);

    let pos = position_for_within(content, "part g : P::Inner::Foo", "Inner");
    let edits = apply_rename(&workspace, path, pos, "Core").expect("valid rename");
    let result = renamed(content, &edits);
    assert!(result.contains("package P { package Core {"), "{result}");
    assert!(result.contains("part g : P::Core::Foo;"), "{result}");
    assert!(
        result.contains("package Other { package Inner {"),
        "{result}"
    );
    assert!(result.contains("part k : Other::Inner::Foo;"), "{result}");
}
