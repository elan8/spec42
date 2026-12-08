//! Create View: the refactoring that declares a standard view of the element at the cursor, and
//! what the created view then shows.

use std::path::Path;

use serde_json::json;

use super::harness::TestSession;

const KIND: &str = "refactor.spec42.createView";

fn library(root: &Path) {
    let systems = root.join("SysML_Systems_Library-2.0.0");
    std::fs::create_dir_all(&systems).expect("standard-library root");
    std::fs::write(
        systems.join("StandardViewDefinitions.sysml"),
        concat!(
            "standard library package StandardViewDefinitions { ",
            "view def GeneralView; view def InterconnectionView; view def SequenceView; ",
            "view def StateTransitionView; view def ActionFlowView; view def GridView; ",
            "}\n",
        ),
    )
    .expect("standard view definitions");
    std::fs::write(
        systems.join("Views.sysml"),
        "standard library package Views { abstract rendering renderings; rendering asElementTable :> renderings; }",
    )
    .expect("table rendering definition");
}

struct Model {
    session: TestSession,
    uri: String,
    text: String,
    version: i32,
}

impl Model {
    fn open(
        text: &str,
        library_paths: serde_json::Value,
    ) -> (Self, tempfile::TempDir, tempfile::TempDir) {
        let stdlib = tempfile::tempdir().expect("standard-library fixture");
        library(stdlib.path());
        let root = tempfile::tempdir().expect("model workspace");
        let path = root.path().join("Model.sysml");
        std::fs::write(&path, text).expect("model source");
        let uri = url::Url::from_file_path(&path).unwrap().to_string();
        let root_uri = url::Url::from_directory_path(root.path()).unwrap();
        let mut session = TestSession::new_with_env(&[("SPEC42_LSP_TEST_STDLIB", stdlib.path())]);
        session.request("initialize", json!({
            "processId": null, "rootUri": root_uri,
            "initializationOptions": { "libraryPaths": library_paths },
            "capabilities": { "workspace": { "applyEdit": true, "workspaceEdit": { "documentChanges": true } } }
        }));
        session.notify("initialized", json!({}));
        session.did_open(&uri, text, 1);
        session.wait_for_publications(&[&uri]);
        (
            Self {
                session,
                uri,
                text: text.to_owned(),
                version: 1,
            },
            stdlib,
            root,
        )
    }

    /// The Create View actions on the name `name` declares, first occurrence.
    fn actions(&mut self, name: &str) -> Vec<serde_json::Value> {
        let (line, character) = self
            .text
            .lines()
            .enumerate()
            .find_map(|(line, text)| {
                let at = text.find(&format!(" {name}"))?;
                Some((line, at + 1))
            })
            .unwrap_or_else(|| panic!("{name} in the model"));
        let position = json!({ "line": line, "character": character });
        let response = self.session.request(
            "textDocument/codeAction",
            json!({
                "textDocument": { "uri": self.uri },
                "range": { "start": position, "end": position },
                "context": { "diagnostics": [], "only": [KIND] },
            }),
        );
        response["result"]
            .as_array()
            .unwrap_or_else(|| panic!("code actions: {response}"))
            .iter()
            .filter(|action| action["kind"] == KIND)
            .cloned()
            .collect()
    }

    /// The titles of the Create View actions where `text` starts on the line holding `line`:
    /// asked for by kind as **Create View...** does, or, with `light_bulb`, as the light bulb does.
    fn titles_at(&mut self, line: &str, text: &str, light_bulb: bool) -> Vec<String> {
        let (line, character) = self
            .text
            .lines()
            .enumerate()
            .find_map(|(number, content)| {
                content
                    .contains(line)
                    .then(|| (number, content.find(text).expect("text on the line")))
            })
            .unwrap_or_else(|| panic!("{line} in the model"));
        let position = json!({ "line": line, "character": character });
        let context = if light_bulb {
            json!({ "diagnostics": [] })
        } else {
            json!({ "diagnostics": [], "only": [KIND] })
        };
        let response = self.session.request(
            "textDocument/codeAction",
            json!({
                "textDocument": { "uri": self.uri },
                "range": { "start": position, "end": position },
                "context": context,
            }),
        );
        response["result"]
            .as_array()
            .unwrap_or_else(|| panic!("code actions: {response}"))
            .iter()
            .filter(|action| action["kind"] == KIND)
            .map(|action| action["title"].as_str().unwrap().to_owned())
            .collect()
    }

    fn titles(&mut self, name: &str) -> Vec<String> {
        self.actions(name)
            .iter()
            .map(|action| action["title"].as_str().unwrap().to_owned())
            .collect()
    }

    /// Apply the action titled `title` on `name`: the inserted text and the view it shows.
    fn create(&mut self, name: &str, title: &str) -> (String, String) {
        let action = self
            .actions(name)
            .into_iter()
            .find(|action| action["title"] == title)
            .unwrap_or_else(|| panic!("{title} on {name}"));
        let edits = action["edit"]["documentChanges"][0]["edits"]
            .as_array()
            .unwrap()
            .clone();
        let [edit] = edits.as_slice() else {
            panic!("one insertion: {edits:?}");
        };
        let start = &edit["range"]["start"];
        let offset = self
            .text
            .lines()
            .take(start["line"].as_u64().unwrap() as usize)
            .map(|line| line.len() + 1)
            .sum::<usize>()
            + start["character"].as_u64().unwrap() as usize;
        let inserted = edit["newText"].as_str().unwrap().to_owned();
        self.text.insert_str(offset, &inserted);
        self.version += 1;
        self.session
            .did_change_full(&self.uri, &self.text, self.version);
        self.session.wait_for_publications(&[&self.uri]);
        assert_eq!(action["command"]["command"], "spec42.diagram.showView");
        let view = action["command"]["arguments"][0]
            .as_str()
            .unwrap()
            .to_owned();
        (inserted, view)
    }

    /// The product of the view whose qualified name is `view`.
    fn product(&mut self, view: &str) -> serde_json::Value {
        let catalog = self
            .session
            .request("spec42/diagramViews", json!({ "modelUri": self.uri }));
        let digest = catalog["result"]["modelDigest"].clone();
        let name = view.rsplit("::").next().unwrap();
        let handle = catalog["result"]["views"]
            .as_array()
            .unwrap()
            .iter()
            .find(|candidate| candidate["name"] == name)
            .unwrap_or_else(|| panic!("view {view} in {catalog}"))["handle"]
            .clone();
        let projection = self.session.request(
            "spec42/diagram",
            json!({ "modelUri": self.uri, "handle": handle, "expectedModelDigest": digest }),
        );
        serde_json::from_str(projection["result"]["productJson"].as_str().unwrap()).unwrap()
    }

    fn node_names(&mut self, view: &str) -> Vec<String> {
        let product = self.product(view);
        product["projection"]["nodes"]
            .as_array()
            .unwrap()
            .iter()
            .filter_map(|node| node["name"].as_str().map(str::to_owned))
            .collect()
    }
}

const MODEL: &str = "package Shop {
    package Requirements {
        requirement fast;
        requirement cheap;
    }
    part def Engine {
        port output;
    }
    part def Car {
        part engine : Engine;
        part body;
    }
    state def Modes {
        entry; then idle;
        state idle;
        state running;
        transition idle then running;
    }
    action def Drive {
        action start;
        action steer;
        first start then steer;
    }
    use case def Buy {
        subject car : Car;
        actor customer;
    }
}
";

#[test]
fn each_kind_of_element_offers_the_views_that_fit_it() {
    let (mut model, _stdlib, _root) = Model::open(MODEL, json!([]));
    assert_eq!(
        model.titles("Requirements"),
        [
            "Create View of Requirements: Requirements table",
            "Create View of Requirements: General View of its contents"
        ]
    );
    assert_eq!(
        model.titles("Shop"),
        ["Create View of Shop: General View of its contents"]
    );
    assert_eq!(
        model.titles("Car"),
        [
            "Create View of Car: Interconnection View",
            "Create View of Car: General View of its structure"
        ]
    );
    assert_eq!(
        model.titles("Modes"),
        ["Create View of Modes: State Transition View"]
    );
    assert_eq!(
        model.titles("Drive"),
        ["Create View of Drive: Action Flow View"]
    );
    assert_eq!(
        model.titles("Buy"),
        ["Create View of Buy: General View of the use case"]
    );
    // On a port, which no view fits, Create View... offers the views of the part it is in.
    assert_eq!(
        model.titles("output"),
        [
            "Create View of Engine: Interconnection View",
            "Create View of Engine: General View of its structure"
        ]
    );
}

#[test]
fn a_requirements_table_goes_after_its_package_and_lists_the_requirements() {
    let (mut model, _stdlib, _root) = Model::open(MODEL, json!([]));
    let (inserted, view) = model.create(
        "Requirements",
        "Create View of Requirements: Requirements table",
    );
    assert_eq!(
        inserted,
        concat!(
            "    view requirementsTable : StandardViewDefinitions::GeneralView {\n",
            "        expose Requirements::*;\n",
            "        render Views::asElementTable;\n",
            "    }\n",
        )
    );
    // Beside the package, so that the view is not one of the members it shows.
    assert!(model
        .text
        .contains("        requirement cheap;\n    }\n    view requirementsTable"));
    assert_eq!(view, "Shop::requirementsTable");
    let product = model.product(&view);
    let rows = product["elementTable"]["rows"]
        .as_array()
        .unwrap_or_else(|| panic!("an element table: {product}"))
        .iter()
        .map(|row| row["cells"][1].as_str().unwrap_or_default().to_owned())
        .collect::<Vec<_>>();
    assert_eq!(rows, ["fast", "cheap"]);
    // Now that it exists, it is opened instead of created again.
    let titles = model.titles("Requirements");
    assert!(
        titles.contains(&"Open View: Shop::requirementsTable".to_owned()),
        "{titles:?}"
    );
    assert!(!titles.contains(&"Create View of Requirements: Requirements table".to_owned()));
}

#[test]
fn a_package_view_shows_its_members() {
    let (mut model, _stdlib, _root) = Model::open(MODEL, json!([]));
    let (inserted, view) =
        model.create("Shop", "Create View of Shop: General View of its contents");
    assert_eq!(
        inserted,
        concat!(
            "view shopContents : StandardViewDefinitions::GeneralView {\n",
            "    expose Shop::*;\n",
            "}\n",
        )
    );
    let names = model.node_names(&view);
    for name in ["Requirements", "Engine", "Car", "Modes", "Drive", "Buy"] {
        assert!(names.iter().any(|node| node == name), "{name} in {names:?}");
    }
}

#[test]
fn a_part_gets_an_interconnection_and_a_structure_view_right_after_it() {
    let (mut model, _stdlib, _root) = Model::open(MODEL, json!([]));
    let (inserted, view) = model.create("Car", "Create View of Car: Interconnection View");
    assert_eq!(
        inserted,
        concat!(
            "    view carConnections : StandardViewDefinitions::InterconnectionView {\n",
            "        expose Car;\n",
            "    }\n",
        )
    );
    // Right after the part definition's closing line.
    assert!(model
        .text
        .contains("        part body;\n    }\n    view carConnections"));
    let names = model.node_names(&view);
    assert!(names.iter().any(|node| node == "engine"), "{names:?}");

    let (inserted, view) = model.create("Car", "Create View of Car: General View of its structure");
    assert_eq!(
        inserted,
        concat!(
            "    view carStructure : StandardViewDefinitions::GeneralView {\n",
            "        expose Car::**;\n",
            "    }\n",
        )
    );
    let names = model.node_names(&view);
    for name in ["Car", "engine", "body"] {
        assert!(names.iter().any(|node| node == name), "{name} in {names:?}");
    }
}

#[test]
fn a_view_of_an_element_closed_on_its_line_stays_in_its_package() {
    let text = "package Plant { part def Pump { part rotor; } }\n";
    let (mut model, _stdlib, _root) = Model::open(text, json!([]));
    let (_, view) = model.create("Pump", "Create View of Pump: Interconnection View");
    // Written before the package's `}`, not on the line after it, outside the package.
    assert!(model.text.trim_end().ends_with("}\n }"), "{}", model.text);
    assert_eq!(view, "Plant::pumpConnections");
    let names = model.node_names(&view);
    assert!(names.iter().any(|node| node == "rotor"), "{names:?}");
}

#[test]
fn behaviour_and_use_case_views_show_their_subject() {
    let (mut model, _stdlib, _root) = Model::open(MODEL, json!([]));
    let (inserted, view) = model.create("Modes", "Create View of Modes: State Transition View");
    assert_eq!(
        inserted,
        concat!(
            "    view modesStates : StandardViewDefinitions::StateTransitionView {\n",
            "        expose Modes;\n",
            "    }\n",
        )
    );
    let names = model.node_names(&view);
    assert!(names.iter().any(|node| node == "idle"), "{names:?}");

    let (_, view) = model.create("Drive", "Create View of Drive: Action Flow View");
    let names = model.node_names(&view);
    assert!(names.iter().any(|node| node == "steer"), "{names:?}");

    let (inserted, view) = model.create("Buy", "Create View of Buy: General View of the use case");
    assert_eq!(
        inserted,
        concat!(
            "    view buyView : StandardViewDefinitions::GeneralView {\n",
            "        expose Buy::**;\n",
            "    }\n",
        )
    );
    let names = model.node_names(&view);
    for name in ["Buy", "customer", "car"] {
        assert!(names.iter().any(|node| node == name), "{name} in {names:?}");
    }
}

#[test]
fn a_taken_name_is_numbered_and_the_matrix_renders_from_its_library() {
    let text = MODEL.replace(
        "    part def Engine {",
        "    part carConnections;\n    part def Engine {",
    );
    // The harness has no managed libraries; this path stands in for the bundled renderings.
    let renderings = Path::new(env!("CARGO_MANIFEST_DIR"))
        .join("../../libraries/diagram-renderings")
        .canonicalize()
        .expect("matrix renderings library");
    let (mut model, _stdlib, _root) = Model::open(&text, json!([renderings]));
    let (inserted, _) = model.create("Car", "Create View of Car: Interconnection View");
    assert!(
        inserted.starts_with("    view carConnections2 :"),
        "{inserted}"
    );
    assert_eq!(
        model.titles("Requirements"),
        [
            "Create View of Requirements: Requirements table",
            "Create View of Requirements: Satisfaction matrix",
            "Create View of Requirements: General View of its contents"
        ]
    );
    let (inserted, view) = model.create(
        "Requirements",
        "Create View of Requirements: Satisfaction matrix",
    );
    assert_eq!(
        inserted,
        concat!(
            "    view requirementsMatrix : StandardViewDefinitions::GridView {\n",
            "        expose Requirements::**;\n",
            "        render Spec42ViewRenderings::asSatisfactionMatrix;\n",
            "    }\n",
        )
    );
    // The qualified render target resolves without an import and the view draws as a matrix.
    let product = model.product(&view);
    assert_eq!(
        product["rendering"]["kind"], "relationship-matrix",
        "{}",
        product["rendering"]
    );
    assert_eq!(
        product["rendering"]["matrix"]["relationship"],
        "satisfaction"
    );
    // `expose Requirements::**` puts the package's requirements on the grid as its rows, not the
    // package alone: a grid draws no owner around its members.
    let nodes = product["projection"]["nodes"].as_array().unwrap();
    let rows = product["projection"]["metadata"]["rows"]
        .as_array()
        .unwrap_or_else(|| panic!("matrix rows: {}", product["projection"]["metadata"]))
        .iter()
        .map(|row| nodes[row.as_u64().unwrap() as usize]["name"].clone())
        .collect::<Vec<_>>();
    assert_eq!(rows, [json!("fast"), json!("cheap")]);
}

#[test]
fn a_model_suggests_views_of_its_top_level_elements_until_they_have_them() {
    let (mut model, _stdlib, _root) = Model::open(MODEL, json!([]));
    let names = |model: &mut Model| {
        let response = model
            .session
            .request("spec42/viewSuggestions", json!({ "projectUri": model.uri }));
        response["result"]["subjects"]
            .as_array()
            .unwrap_or_else(|| panic!("suggestions: {response}"))
            .iter()
            .map(|subject| subject["name"].as_str().unwrap().to_owned())
            .collect::<Vec<_>>()
    };
    // In source order, at most six.
    assert_eq!(
        names(&mut model),
        ["Shop", "Requirements", "Engine", "Car", "Modes", "Drive"]
    );
    model.create("Modes", "Create View of Modes: State Transition View");
    assert_eq!(
        names(&mut model),
        ["Shop", "Requirements", "Engine", "Car", "Drive", "Buy"]
    );
}

const FLEET: &str = "package Fleet {
    port def Plug;
    part def Cell {
        port plug : Plug;
    }
    part def Power {
        part battery : Cell;
        part distribution : Cell;
        attribute mass;
    }
    state def Modes {
        entry; then idle;
        state idle;
    }
    part def Drone {
        part power : Power;
        exhibit state modes : Modes;
        connect power.battery.plug to power.distribution.plug;
    }
}
";

#[test]
fn create_view_finds_the_element_anywhere_on_its_declaration() {
    let (mut model, _stdlib, _root) = Model::open(FLEET, json!([]));
    let power = [
        "Create View of power: Interconnection View",
        "Create View of power: General View of its structure",
    ];
    // The keyword, the name and the type all mean the usage declared on the line.
    for at in ["part", "power", "Power"] {
        assert_eq!(
            model.titles_at("part power : Power;", at, false),
            power,
            "on {at}"
        );
    }
    // The light bulb offers it on the declaration's line too.
    assert_eq!(model.titles_at("part power : Power;", "Power", true), power);
    // Inside a body, Create View... finds the innermost element a view fits ...
    assert_eq!(
        model.titles_at("attribute mass;", "mass", false),
        [
            "Create View of Power: Interconnection View",
            "Create View of Power: General View of its structure"
        ]
    );
    // ... while the light bulb, asking on every cursor move, stays quiet there.
    assert!(model.titles_at("attribute mass;", "mass", true).is_empty());
    // An `exhibit state` is a state: it gets a State Transition View.
    assert_eq!(
        model.titles_at("exhibit state modes", "modes", false),
        ["Create View of modes: State Transition View"]
    );
}

#[test]
fn a_view_of_a_nested_part_goes_in_its_package_and_shows_its_connections() {
    let (mut model, _stdlib, _root) = Model::open(FLEET, json!([]));
    let (inserted, view) = model.create("power", "Create View of power: Interconnection View");
    // A package member after the definition that holds the part, not a feature of every drone.
    assert_eq!(
        inserted,
        concat!(
            "    view powerConnections : StandardViewDefinitions::InterconnectionView {\n",
            "        expose Drone::power;\n",
            "    }\n",
        )
    );
    assert!(model.text.contains("        connect power.battery.plug to power.distribution.plug;\n    }\n    view powerConnections"), "{}", model.text);
    assert_eq!(view, "Fleet::powerConnections");
    let names = model.node_names(&view);
    for name in ["battery", "distribution"] {
        assert!(names.iter().any(|node| node == name), "{name} in {names:?}");
    }
    // The connection the drone declares between them is drawn.
    let product = model.product(&view);
    assert!(
        product["projection"]["edges"]
            .as_array()
            .is_some_and(|edges| !edges.is_empty()),
        "{}",
        product["projection"]["edges"]
    );
    // Asked again, it opens the view instead of creating another.
    assert_eq!(
        model.titles_at("part power : Power;", "power", false),
        [
            "Open View: Fleet::powerConnections",
            "Create View of power: General View of its structure"
        ]
    );
}

#[test]
fn a_requirements_table_reads_a_usage_without_documentation_as_its_definition() {
    let text = "package Specs {
    requirement def EnduranceReq {
        doc /* Fly for at least 25 minutes. */
    }
    package Needs {
        requirement endurance : EnduranceReq;
        requirement custom : EnduranceReq {
            doc /* Its own words. */
        }
    }
}
";
    let (mut model, _stdlib, _root) = Model::open(text, json!([]));
    let (_, view) = model.create("Needs", "Create View of Needs: Requirements table");
    let product = model.product(&view);
    let rows = product["elementTable"]["rows"]
        .as_array()
        .unwrap_or_else(|| panic!("an element table: {product}"))
        .iter()
        .map(|row| {
            (
                row["cells"][1].as_str().unwrap_or_default().to_owned(),
                row["cells"][2].as_str().unwrap_or_default().to_owned(),
            )
        })
        .collect::<Vec<_>>();
    // In source order; a usage that documents nothing shows its definition's documentation.
    assert_eq!(
        rows,
        [
            (
                "endurance".to_owned(),
                "Fly for at least 25 minutes.".to_owned()
            ),
            ("custom".to_owned(), "Its own words.".to_owned()),
        ]
    );
}

/// SysML Table 23: a use case draws its objective in an `objective` compartment, and its subject
/// as `«subject» car : Car`, not as the structure of `Car`.
#[test]
fn a_use_case_view_draws_its_objective_in_a_compartment_and_its_subject_unexpanded() {
    let text = "package Shop {
    part def Car {
        part engine;
    }
    use case def Buy {
        subject car : Car;
        actor customer;
        objective {
            doc /* Own a car that runs. */
        }
    }
    view buyView : StandardViewDefinitions::GeneralView {
        expose Buy::**;
    }
}
";
    let (mut model, _stdlib, _root) = Model::open(text, json!([]));
    let product = model.product("Shop::buyView");
    let nodes = product["projection"]["nodes"].as_array().unwrap();
    let named = |name: &str| nodes.iter().find(|node| node["name"] == name);
    assert_eq!(
        named("Buy").expect("the use case")["objective"],
        "Own a car that runs.",
        "{nodes:#?}"
    );
    assert!(
        named("objective").is_none(),
        "no objective node: {nodes:#?}"
    );
    for parameter in ["car", "customer"] {
        assert!(named(parameter).is_some(), "{parameter} in {nodes:#?}");
    }
    assert!(
        named("engine").is_none(),
        "the subject is not expanded: {nodes:#?}"
    );
}
