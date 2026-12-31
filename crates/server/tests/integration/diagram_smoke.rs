//! Native diagram products, built the way the LSP and `spec42 diagram` build them: list the typed
//! view catalog, project one catalog handle, and normalize it with `diagram_product`.
//!
//! A standard view is typed by `StandardViewDefinitions::…`, so the catalog is only populated
//! with the standard library loaded -- as every host loads it. A view is selected by its
//! *catalog handle* (`h:<sha256>`), never a view-kind id such as `general-view`, and a handle is minted by
//! `GeneratorModelView::diagram_views` on the exact model view it is then projected on: it is not
//! transferable to another process or another view of the same publication. That is why this
//! smoke runs in-process against one `GeneratorModelView`, exactly as the LSP host does.
use std::path::{Path, PathBuf};
use std::sync::Arc;

use generator_api::{DiagramViewKind, GeneratorModelView, QueryLimits};
use spec42::cli::{Cli, DiagramArgs, DiagramFormat};
use spec42::host_snapshot::load_snapshot_for_paths;

use crate::common::with_isolated_data_dir;

fn repo_root() -> PathBuf {
    Path::new(env!("CARGO_MANIFEST_DIR")).join("../..")
}

/// `diagram.json` for the catalog view `handle`, as the LSP's `spec42/diagram` builds it.
fn native_product(model: &GeneratorModelView, handle: &str) -> String {
    let projection = model
        .diagram_view(handle)
        .unwrap_or_else(|error| panic!("the catalog view projects: {error}"));
    String::from_utf8(diagram_product::diagram_product_json(&projection).expect("product"))
        .expect("diagram.json is UTF-8")
}

fn stdlib_cli() -> Cli {
    Cli {
        config_path: None,
        library_paths: vec![],
        stdlib_path: None,
        kpar_library_paths: Vec::new(),
        project_libraries: Vec::new(),
        disabled_kpar_libraries: Vec::new(),
        no_stdlib: false,
        stdio: false,
        command: None,
    }
}

#[test]
fn an_authored_standard_view_projects_a_complete_scene_from_its_catalog_handle() {
    with_isolated_data_dir(|| {
        let workspace = repo_root().join("vscode/testFixture/workspaces/state-view");
        let views_document = workspace.join("Views.sysml");

        let cli = stdlib_cli();
        let snapshot = load_snapshot_for_paths(&cli, &views_document, Some(&workspace), false)
            .expect("the state-view fixture publishes");
        let publication = snapshot.published_model_arc();
        let model = Arc::new(
            GeneratorModelView::new(
                Arc::clone(&publication),
                publication.publication().model_digest().to_string(),
                env!("CARGO_PKG_VERSION"),
                QueryLimits::default(),
            )
            .expect("complete generator model"),
        );

        // The handle is minted by this catalog listing, on this model view.
        let views = model.diagram_views().expect("the view catalog lists");
        let view = views
            .iter()
            .find(|view| view.kind == DiagramViewKind::StateTransitionView)
            .unwrap_or_else(|| {
                panic!("the fixture authors a StateTransitionView; catalog: {views:?}")
            });
        assert!(
            view.handle.starts_with("h:"),
            "a catalog handle is opaque, got {}",
            view.handle
        );

        let diagram = native_product(&model, &view.handle);
        let product: serde_json::Value =
            serde_json::from_str(&diagram).expect("diagram.json is JSON");
        assert_eq!(product["selectedView"]["kind"], "state-transition-view");
        assert_eq!(product["projection"]["kind"], "state-transition-view");
        assert_eq!(
            product["completeness"]["status"], "complete",
            "the authored view of the fixture projects completely: {}",
            product["completeness"]
        );
        assert!(
            !product["projection"]["nodes"]
                .as_array()
                .expect("nodes")
                .is_empty(),
            "the exposed state machine yields nodes"
        );
    });
}

#[test]
fn a_sequence_view_projects_lifelines_messages_and_their_order() {
    with_isolated_data_dir(|| {
        let workspace = repo_root().join("vscode/testFixture/workspaces/sequence-view");
        let model_document = workspace.join("Model.sysml");

        let cli = stdlib_cli();
        let snapshot = load_snapshot_for_paths(&cli, &model_document, Some(&workspace), false)
            .expect("the sequence-view fixture publishes");
        let publication = snapshot.published_model_arc();
        let model = Arc::new(
            GeneratorModelView::new(
                Arc::clone(&publication),
                publication.publication().model_digest().to_string(),
                env!("CARGO_PKG_VERSION"),
                QueryLimits::default(),
            )
            .expect("complete generator model"),
        );

        let views = model.diagram_views().expect("the view catalog lists");
        let view = views
            .iter()
            .find(|view| view.kind == DiagramViewKind::SequenceView)
            .unwrap_or_else(|| panic!("the fixture authors a SequenceView; catalog: {views:?}"));

        let diagram = native_product(&model, &view.handle);
        let product: serde_json::Value =
            serde_json::from_str(&diagram).expect("diagram.json is JSON");

        assert_eq!(product["selectedView"]["kind"], "sequence-view");
        assert_eq!(
            product["completeness"]["status"], "complete",
            "every message end and succession resolves: {}",
            product["completeness"]
        );

        let metadata = &product["projection"]["metadata"];
        assert_eq!(
            metadata["participants"].as_array().map(Vec::len),
            Some(3),
            "only the three lifelines are participants -- not the ports or nested parts of \
             their types: {metadata}"
        );
        assert_eq!(
            metadata["messages"].as_array().map(Vec::len),
            Some(4),
            "each `message` usage is classified as a message, not left unrecognised: {metadata}"
        );

        let edge_kinds: std::collections::BTreeSet<&str> = product["projection"]["edges"]
            .as_array()
            .expect("edges")
            .iter()
            .filter_map(|edge| edge["kind"].as_str())
            .collect();
        assert!(
            edge_kinds.contains("flow"),
            "message send/receive ends project as flow edges: {edge_kinds:?}"
        );
        assert!(
            edge_kinds.contains("succession"),
            "authored message order projects as succession edges: {edge_kinds:?}"
        );

        let scene = &product["projection"]["scene"];
        assert_eq!(scene["kind"], "sequence");
        assert_eq!(scene["lifelines"].as_array().map(Vec::len), Some(3));
        let messages = scene["messages"].as_array().expect("sequence messages");
        assert_eq!(messages.len(), 4);
        let mut orders = Vec::new();
        for message in messages {
            assert_eq!(message["source"]["status"], "resolved");
            assert!(message["source"]["lifeline"].is_number());
            assert_eq!(message["target"]["status"], "resolved");
            assert!(message["target"]["lifeline"].is_number());
            assert_eq!(message["order"]["status"], "resolved");
            orders.push(message["order"]["value"].as_u64().expect("numeric order"));
        }
        orders.sort_unstable();
        assert_eq!(orders, vec![1, 2, 3, 4]);

        let svg = spec42::headless_renderer::render_shared_svg(&diagram)
            .unwrap_or_else(|error| panic!("the generated SequenceView renders as SVG: {error}"));
        assert_eq!(svg.matches("class=\"sequence-lifeline\"").count(), 3);
        assert_eq!(
            svg.matches("<line class=\"sequence-message").count()
                + svg.matches("<path class=\"sequence-message").count(),
            4
        );
        for label in [
            "apiGateway",
            "storefront",
            "checkoutService",
            "submitCheckout",
            "forwardCheckout",
            "checkoutOutcome",
            "apiResponse",
        ] {
            assert!(svg.contains(label), "the SVG contains {label}: {svg}");
        }
        assert!(!svg.contains("NaN"), "the SVG has finite geometry: {svg}");

        // Lifelines stand in the order the scenario declares them (storefront, apiGateway,
        // checkoutService), not in semantic-ID (alphabetical) order.
        let nodes = product["projection"]["nodes"].as_array().expect("nodes");
        let lifeline_names = scene["lifelines"]
            .as_array()
            .expect("lifelines")
            .iter()
            .map(|index| nodes[index.as_u64().expect("node index") as usize]["name"].clone())
            .collect::<Vec<_>>();
        assert_eq!(
            lifeline_names,
            ["storefront", "apiGateway", "checkoutService"],
            "lifelines keep their authored order"
        );
        let column = |name: &str| {
            svg.find(&format!(">{name}<"))
                .unwrap_or_else(|| panic!("{name}"))
        };
        assert!(
            column("storefront") < column("apiGateway")
                && column("apiGateway") < column("checkoutService"),
            "the SVG draws the lifelines in authored order"
        );
        // SysML 8.2.3.25: a lifeline shows its type, and a typed message the item it carries.
        assert!(
            svg.contains(": Storefront"),
            "the lifeline is labelled with its type: {svg}"
        );
        assert!(
            svg.contains("submitCheckout : CheckoutRequest"),
            "the typed message is labelled with its payload: {svg}"
        );
        assert!(
            svg.contains(">forwardCheckout<"),
            "an untyped message keeps its plain name: {svg}"
        );
    });
}

#[test]
fn the_diagram_command_lists_views_and_renders_one_by_qualified_name() {
    with_isolated_data_dir(|| {
        let workspace = repo_root().join("vscode/testFixture/workspaces/state-view");
        let output = tempfile::tempdir().expect("output directory");
        let run = |view: Option<&str>, format: DiagramFormat, file: &str| {
            let path = output.path().join(file);
            let _ = spec42::diagram::run_diagram(
                &stdlib_cli(),
                &DiagramArgs {
                    path: workspace.clone(),
                    workspace_root: Some(workspace.clone()),
                    view: view.map(str::to_owned),
                    default: false,
                    kind: None,
                    document: None,
                    format,
                    depth: diagram_draw::Nesting::Levels(1),
                    direction: None,
                    positions: None,
                    output: Some(path.clone()),
                    stats: false,
                },
            )
            .unwrap_or_else(|error| panic!("spec42 diagram: {error}"));
            std::fs::read_to_string(path).expect("command output")
        };

        let listing: serde_json::Value =
            serde_json::from_str(&run(None, DiagramFormat::Json, "views.json")).expect("JSON");
        let view = listing
            .as_array()
            .expect("view list")
            .iter()
            .find(|view| view["kind"] == "state-transition-view")
            .unwrap_or_else(|| panic!("the fixture lists its StateTransitionView: {listing}"));
        let name = view["qualifiedName"].as_str().expect("qualified name");
        assert!(run(None, DiagramFormat::Svg, "views.txt").contains(name));

        let product: serde_json::Value =
            serde_json::from_str(&run(Some(name), DiagramFormat::Json, "diagram.json"))
                .expect("product JSON");
        assert_eq!(product["schemaVersion"], diagram_product::SCHEMA_VERSION);
        assert_eq!(product["selectedView"]["kind"], "state-transition-view");

        let svg = run(Some(name), DiagramFormat::Svg, "diagram.svg");
        assert!(svg.starts_with("<svg"), "an SVG document: {svg}");
        assert!(!svg.contains("NaN"), "the SVG has finite geometry");

        let error = spec42::diagram::run_diagram(
            &stdlib_cli(),
            &DiagramArgs {
                path: workspace.clone(),
                workspace_root: Some(workspace.clone()),
                view: Some("No::such".to_owned()),
                default: false,
                kind: None,
                document: None,
                format: DiagramFormat::Svg,
                depth: diagram_draw::Nesting::Levels(1),
                direction: None,
                positions: None,
                output: None,
                stats: false,
            },
        )
        .expect_err("an unknown view is an error");
        assert!(
            error.contains(name),
            "the error lists the available views: {error}"
        );
    });
}

#[test]
fn the_diagram_command_selects_each_kind_of_a_view_typed_by_several_view_definitions() {
    with_isolated_data_dir(|| {
        let workspace = tempfile::tempdir().expect("workspace");
        std::fs::write(
            workspace.path().join("model.sysml"),
            "package Garage {\n\
             \tprivate import StandardViewDefinitions::*;\n\
             \tpart def Car { part engine; }\n\
             \tview both : GeneralView, InterconnectionView { expose Car; }\n\
             }\n",
        )
        .expect("model");
        let run = |kind: Option<&str>, document: Option<&str>| {
            let path = workspace.path().join("diagram.json");
            spec42::diagram::run_diagram(
                &stdlib_cli(),
                &DiagramArgs {
                    path: workspace.path().to_path_buf(),
                    workspace_root: Some(workspace.path().to_path_buf()),
                    view: Some("Garage::both".to_owned()),
                    default: false,
                    kind: kind.map(str::to_owned),
                    document: document.map(str::to_owned),
                    format: DiagramFormat::Json,
                    depth: diagram_draw::Nesting::Levels(1),
                    direction: None,
                    positions: None,
                    output: Some(path.clone()),
                    stats: false,
                },
            )
            .map(|_| {
                let product: serde_json::Value =
                    serde_json::from_str(&std::fs::read_to_string(path).expect("output"))
                        .expect("product JSON");
                product["projection"]["kind"]
                    .as_str()
                    .expect("projection kind")
                    .to_owned()
            })
        };

        let ambiguous = run(None, None).expect_err("two kinds of one view need --kind");
        assert!(
            ambiguous.contains("general-view") && ambiguous.contains("interconnection-view"),
            "the error lists both kinds: {ambiguous}"
        );
        assert!(
            ambiguous.contains("--kind"),
            "the error names the flag: {ambiguous}"
        );
        assert!(
            !ambiguous.contains("--document"),
            "both entries are in one document: {ambiguous}"
        );

        assert_eq!(run(Some("general-view"), None).unwrap(), "general-view");
        assert_eq!(
            run(Some("interconnection-view"), Some("model.sysml")).unwrap(),
            "interconnection-view",
            "the second kind is projected as that kind, not as the first"
        );
        let mismatch = run(Some("general-view"), Some("other.sysml"))
            .expect_err("no view matches that document");
        assert!(
            mismatch.contains("no `Garage::both` view matches"),
            "{mismatch}"
        );
    });
}

/// The LSP sends a view's product to the editor as compact JSON. Most of a product used to be
/// implied library relationships and the references, sources and library documents they pull in;
/// schema 6 carries only authored relationships. The ceilings sit about 1.5x above the sizes
/// measured when that changed, so a projection that starts carrying bulk again fails here instead
/// of on an author's machine at the editor's 16 MiB limit.
#[test]
fn diagram_products_carry_only_authored_relationships_within_a_size_budget() {
    with_isolated_data_dir(|| {
        for (example, view_name, ceiling) in [
            ("drone", "flightModeStateMachine", 650_000),
            ("drone", "connections", 160_000),
            ("webshop", "structure", 260_000),
        ] {
            let workspace = repo_root().join("examples").join(example);
            let snapshot =
                load_snapshot_for_paths(&stdlib_cli(), &workspace, Some(&workspace), false)
                    .unwrap_or_else(|error| panic!("examples/{example} publishes: {error}"));
            let publication = snapshot.published_model_arc();
            let model = GeneratorModelView::new(
                Arc::clone(&publication),
                publication.publication().model_digest().to_string(),
                env!("CARGO_PKG_VERSION"),
                QueryLimits::default(),
            )
            .expect("complete generator model");
            let views = model.diagram_views().expect("the view catalog lists");
            let view = views
                .iter()
                .find(|view| view.name == view_name)
                .unwrap_or_else(|| panic!("examples/{example} authors {view_name}: {views:?}"));
            let projection = model.diagram_view(&view.handle).expect("the view projects");
            let compact =
                diagram_product::diagram_product_json_compact(&projection).expect("product");
            let pretty = diagram_product::diagram_product_json(&projection).expect("product");
            let product: serde_json::Value =
                serde_json::from_slice(&compact).expect("compact JSON");
            assert_eq!(
                product,
                serde_json::from_slice::<serde_json::Value>(&pretty).expect("pretty JSON"),
                "{example}/{view_name}: compact and pretty products differ only in layout"
            );
            assert_eq!(product["schemaVersion"], diagram_product::SCHEMA_VERSION);
            let implied = product["projection"]["relationships"]
                .as_array()
                .expect("relationships")
                .iter()
                .filter(|relationship| relationship["provenance"] != "authored")
                .count();
            assert_eq!(
                implied, 0,
                "{example}/{view_name} carries implied relationships"
            );
            assert!(
                compact.len() <= ceiling,
                "{example}/{view_name}: compact product is {} bytes, over its {ceiling}-byte budget",
                compact.len()
            );
        }
    });
}

/// A browser view presents membership (SysML 9.2.20.2.2): owned members and, for a usage, the
/// members it inherits from its types. It loads the exposed roots' members; deeper branches load
/// when asked for by key, so a package does not become thousands of rows at once.
#[test]
fn a_browser_view_loads_membership_branches_on_demand() {
    with_isolated_data_dir(|| {
        let workspace = tempfile::tempdir().expect("workspace");
        let source = workspace.path().join("Browse.sysml");
        std::fs::write(
            &source,
            r#"package Browse {
    private import StandardViewDefinitions::*;
    private import ScalarValues::*;
    package Model {
        item def Signal;
        port def Out { out signal : Signal; }
        part def Zeta { port output : Out; attribute rating : Integer = 3; }
        part def Alpha { port input : ~Out; }
        part assembly {
            part zeta : Zeta;
            part alpha : Alpha;
            connect zeta.output to alpha.input;
            flow zeta.output.signal to alpha.input.signal;
        }
    }
    view tree : BrowserView { expose Model::*; }
}
"#,
        )
        .expect("write model");
        let cli = stdlib_cli();
        let snapshot = load_snapshot_for_paths(&cli, &source, Some(workspace.path()), false)
            .expect("the browser model publishes");
        let publication = snapshot.published_model_arc();
        let model = GeneratorModelView::new(
            Arc::clone(&publication),
            publication.publication().model_digest().to_string(),
            env!("CARGO_PKG_VERSION"),
            QueryLimits::default(),
        )
        .expect("complete generator model");
        let views = model.diagram_views().expect("the view catalog lists");
        let view = views
            .iter()
            .find(|view| view.kind == DiagramViewKind::BrowserView)
            .unwrap_or_else(|| panic!("the model authors a BrowserView: {views:?}"));
        let product = |expanded: &[String]| -> serde_json::Value {
            let projection = model
                .diagram_view_expanding(&view.handle, expanded)
                .expect("the browser projects");
            serde_json::from_slice(
                &diagram_product::diagram_product_json(&projection).expect("product"),
            )
            .expect("product JSON")
        };
        let row_of = |product: &serde_json::Value, parent: Option<&str>, name: &str| {
            let nodes = product["projection"]["nodes"]
                .as_array()
                .expect("nodes")
                .clone();
            let index = nodes
                .iter()
                .position(|node| {
                    node["name"] == name
                        && match parent {
                            None => node["owner"].is_null(),
                            Some(parent) => node["owner"]
                                .as_u64()
                                .is_some_and(|owner| nodes[owner as usize]["name"] == parent),
                        }
                })
                .unwrap_or_else(|| panic!("{parent:?}/{name} is a row"));
            product["projection"]["metadata"]["rows"]
                .as_array()
                .expect("rows")
                .iter()
                .find(|row| row["node"] == index)
                .cloned()
                .expect("every node has a row")
        };

        let initial = product(&[]);
        assert_eq!(initial["schemaVersion"], diagram_product::SCHEMA_VERSION);
        let nodes = initial["projection"]["nodes"].as_array().expect("nodes");
        let root_names = initial["projection"]["metadata"]["roots"]
            .as_array()
            .expect("roots")
            .iter()
            .map(|index| nodes[index.as_u64().expect("index") as usize]["name"].clone())
            .collect::<Vec<_>>();
        assert_eq!(
            root_names,
            ["Signal", "Out", "Zeta", "Alpha", "assembly"],
            "roots stand in declaration order"
        );
        assert_eq!(
            row_of(&initial, Some("Zeta"), "output")["membership"],
            "owned"
        );
        let zeta = row_of(&initial, Some("assembly"), "zeta");
        assert_eq!(
            zeta["members"], "unloaded",
            "a nested branch waits to be opened"
        );
        assert!(
            nodes.iter().all(|node| node["name"] != "rating"
                || node["owner"]
                    .as_u64()
                    .is_some_and(|owner| nodes[owner as usize]["name"] == "Zeta")),
            "the usage's inherited members are not loaded yet"
        );
        for node in nodes {
            let metaclass = node["metaclass"].as_str().unwrap_or("");
            assert!(
                metaclass != "FlowEnd" && !metaclass.starts_with("Literal"),
                "lowering structure is not browsed: {node}"
            );
        }

        let opened = product(&[zeta["key"].as_str().expect("row key").to_owned()]);
        assert_eq!(
            row_of(&opened, Some("assembly"), "zeta")["members"],
            "loaded"
        );
        for inherited in ["output", "rating"] {
            assert_eq!(
                row_of(&opened, Some("zeta"), inherited)["membership"],
                "inherited",
                "{inherited} is a member zeta has through Zeta"
            );
        }
    });
}

#[test]
fn the_diagram_command_lists_and_renders_the_default_view_of_a_document_without_views() {
    with_isolated_data_dir(|| {
        let workspace = tempfile::tempdir().expect("workspace");
        std::fs::write(
            workspace.path().join("model.sysml"),
            "package Garage {\n\
             \tpart def Car { part engine; }\n\
             \tpackage Tools { part def Jack; }\n\
             }\n\
             part def Trailer;\n",
        )
        .expect("model");
        let run = |default: bool, format: DiagramFormat| {
            let path = workspace.path().join("out");
            spec42::diagram::run_diagram(
                &stdlib_cli(),
                &DiagramArgs {
                    path: workspace.path().to_path_buf(),
                    workspace_root: Some(workspace.path().to_path_buf()),
                    view: None,
                    default,
                    kind: None,
                    document: None,
                    format,
                    depth: diagram_draw::Nesting::Levels(1),
                    direction: None,
                    positions: None,
                    output: Some(path.clone()),
                    stats: false,
                },
            )
            .map(|_| std::fs::read_to_string(path).expect("command output"))
        };

        let listing: serde_json::Value =
            serde_json::from_str(&run(false, DiagramFormat::Json).expect("listing")).expect("JSON");
        let [view] = listing.as_array().expect("view list").as_slice() else {
            panic!("the model authors no view, so only its default view is listed: {listing}");
        };
        assert_eq!(view["default"], true);
        assert_eq!(view["qualifiedName"], serde_json::Value::Null);
        assert_eq!(view["kind"], "general-view");
        assert!(view["document"].as_str().unwrap().ends_with("/model.sysml"));
        assert!(run(false, DiagramFormat::Svg)
            .expect("listing")
            .contains("(default)"));

        let product: serde_json::Value =
            serde_json::from_str(&run(true, DiagramFormat::Json).expect("default view"))
                .expect("product JSON");
        assert_eq!(product["selectedView"]["kind"], "general-view");
        let reference = &product["references"][product["selectedView"]["reference"]
            .as_u64()
            .expect("reference index") as usize];
        assert_eq!(reference["kind"], "default-view");
        assert_eq!(
            product["projection"]["exposedRoots"]
                .as_array()
                .expect("exposed roots")
                .len(),
            2,
            "the document's two named top-level members: {product}"
        );
        let svg = run(true, DiagramFormat::Svg).expect("default view");
        assert!(
            svg.contains(">Garage<") && svg.contains(">Trailer<"),
            "{svg}"
        );
    });
}

#[test]
fn generators_see_authored_views_only_and_hosts_get_the_default_views_beside_them() {
    with_isolated_data_dir(|| {
        let workspace = tempfile::tempdir().expect("workspace");
        let model_path = workspace.path().join("model.sysml");
        std::fs::write(&model_path, "package Garage { part def Car; }\n").expect("model");
        let snapshot =
            load_snapshot_for_paths(&stdlib_cli(), &model_path, Some(workspace.path()), false)
                .expect("the model publishes");
        let publication = snapshot.published_model_arc();
        let model = GeneratorModelView::new(
            Arc::clone(&publication),
            publication.publication().model_digest().to_string(),
            env!("CARGO_PKG_VERSION"),
            QueryLimits::default(),
        )
        .expect("complete generator model");
        // The catalog a generator walks names elements only, so `element` accepts every handle.
        let views = model.diagram_views().expect("the view catalog lists");
        assert!(views.is_empty(), "the model authors no view: {views:?}");
        let defaults = model
            .default_diagram_views()
            .expect("the default views list");
        let [default] = defaults.as_slice() else {
            panic!("one default view: {defaults:?}");
        };
        assert!(model.element(&default.handle).is_err());
        let projection = model
            .diagram_view(&default.handle)
            .expect("a default view projects");
        assert_eq!(projection.exposed_roots.len(), 1);
    });
}

#[test]
fn the_diagram_command_explains_a_view_no_standard_view_definition_types() {
    with_isolated_data_dir(|| {
        let workspace = tempfile::tempdir().expect("workspace");
        std::fs::write(
            workspace.path().join("model.sysml"),
            "package Views {\n\
             \tpart def Car;\n\
             \tview def TreeView;\n\
             \tview tree : TreeView { expose Car; }\n\
             }\n",
        )
        .expect("model");
        let run_as = |view: Option<&str>, format: DiagramFormat| {
            let path = workspace.path().join("out");
            spec42::diagram::run_diagram(
                &stdlib_cli(),
                &DiagramArgs {
                    path: workspace.path().to_path_buf(),
                    workspace_root: Some(workspace.path().to_path_buf()),
                    view: view.map(str::to_owned),
                    default: false,
                    kind: None,
                    document: None,
                    format,
                    depth: diagram_draw::Nesting::Levels(1),
                    direction: None,
                    positions: None,
                    output: Some(path.clone()),
                    stats: false,
                },
            )
            .map(|_| std::fs::read_to_string(path).expect("command output"))
        };
        let run = |view: Option<&str>| run_as(view, DiagramFormat::Svg);
        let listing = run(None).expect("listing");
        assert!(
            listing.contains("not-drawable") && listing.contains("Views::tree"),
            "{listing}"
        );
        let json: serde_json::Value =
            serde_json::from_str(&run_as(None, DiagramFormat::Json).expect("JSON listing"))
                .expect("JSON");
        let tree = json
            .as_array()
            .unwrap()
            .iter()
            .find(|view| view["qualifiedName"] == "Views::tree")
            .unwrap_or_else(|| panic!("the JSON listing reports the view: {json}"));
        assert_eq!(tree["kind"], "not-drawable");
        assert_eq!(tree["typedBy"], serde_json::json!(["Views::TreeView"]));
        let error = run(Some("Views::tree")).expect_err("the view cannot be drawn");
        assert!(
            error.contains("cannot be drawn") && error.contains("Views::TreeView"),
            "{error}"
        );
    });
}

#[test]
fn the_diagram_command_draws_a_depth_and_a_direction_and_places_nodes_from_a_file() {
    with_isolated_data_dir(|| {
        let workspace = tempfile::tempdir().expect("workspace");
        std::fs::write(
            workspace.path().join("Steps.sysml"),
            "package Steps {
                private import StandardViewDefinitions::*;
                action def Inner { action a1; then action a2; }
                action def Chain { action s1 : Inner; then action s2 : Inner; then action s3; }
                view overview : ActionFlowView { expose Chain; }
            }",
        )
        .expect("model");
        let output = tempfile::tempdir().expect("output directory");
        let positions = output.path().join("positions.json");
        let svg = output.path().join("flow.svg");
        let run = |depth, direction, positions: Option<&std::path::Path>| {
            spec42::diagram::run_diagram(
                &stdlib_cli(),
                &DiagramArgs {
                    path: workspace.path().to_path_buf(),
                    workspace_root: Some(workspace.path().to_path_buf()),
                    view: Some("Steps::overview".to_owned()),
                    default: false,
                    kind: None,
                    document: None,
                    format: DiagramFormat::Svg,
                    depth,
                    direction,
                    positions: positions.map(std::path::Path::to_path_buf),
                    output: Some(svg.clone()),
                    stats: false,
                },
            )
            .map(|_| std::fs::read_to_string(&svg).expect("command output"))
        };
        use diagram_draw::Nesting;
        use spec42::cli::DiagramDirection;

        let all = run(Nesting::All, None, None).expect("every level");
        assert!(all.contains(">a1<"));
        let one = run(Nesting::Levels(1), None, None).expect("one level");
        assert!(one.contains(">s1<") && !one.contains(">a1<"));

        let right = run(Nesting::Levels(1), Some(DiagramDirection::Right), None).expect("right");
        let down = run(Nesting::Levels(1), Some(DiagramDirection::Down), None).expect("down");
        assert_ne!(right, down);

        std::fs::write(
            &positions,
            r#"{"version":1,"views":{"Steps::overview":{"nodes":{
                "Steps::Chain":{"x":300,"y":200},
                "Steps::Chain/s1":{"x":400,"y":300}
            }}}}"#,
        )
        .expect("positions");
        let placed = run(Nesting::Levels(1), None, Some(&positions)).expect("placed");
        assert!(placed.contains("translate(300,200)"), "{placed}");
        assert!(placed.contains("translate(700,500)"), "{placed}");

        std::fs::write(&positions, r#"{"version":1,"views":{"Steps::other":{}}}"#)
            .expect("positions");
        let error = run(Nesting::Levels(1), None, Some(&positions)).expect_err("another view");
        assert!(
            error.contains("no positions for the view `Steps::overview`")
                && error.contains("Steps::other"),
            "{error}"
        );
        std::fs::write(&positions, r#"{"version":9}"#).expect("positions");
        let error = run(Nesting::Levels(1), None, Some(&positions)).expect_err("a later format");
        assert!(error.contains("layout version 9"), "{error}");
    });
}
