//! Experimental capability-surface integration tests.

use super::harness::TestSession;

#[test]
fn lsp_initialize_advertises_remaining_feature_capabilities() {
    let mut session = TestSession::new();
    let init_json = session.request(
        "initialize",
        serde_json::json!({"processId": null, "rootUri": null, "capabilities": {}}),
    );
    let caps = &init_json["result"]["capabilities"];
    assert!(caps["signatureHelpProvider"].is_null());
    assert!(caps["selectionRangeProvider"].as_bool().unwrap_or(false));
    assert!(caps["documentLinkProvider"].is_object());
    assert!(caps["codeLensProvider"].is_null());
    assert_eq!(caps["inlayHintProvider"], true);
    assert!(caps["linkedEditingRangeProvider"].is_null());
    assert!(caps["monikerProvider"].is_null());
    assert!(caps["callHierarchyProvider"].is_null());
    assert!(
        caps["codeActionProvider"]["codeActionKinds"]
            .as_array()
            .is_some_and(|kinds| kinds
                .iter()
                .any(|kind| kind == "refactor.spec42.createView")),
        "Create View must be advertised for clients that filter code action providers by kind"
    );
    assert_eq!(
        caps["experimental"]["typeHierarchyProvider"].as_bool(),
        Some(true),
        "type hierarchy capability is advertised through experimental surface for current tower-lsp compatibility"
    );
    assert_eq!(
        caps["experimental"]["host"]["extraCustomMethods"]
            .as_array()
            .map(|a| a.len()),
        Some(0),
        "default OSS config should not advertise extra host custom methods"
    );
}
