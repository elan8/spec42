import { DIAGRAM_PRODUCT_SCHEMA_VERSION } from "../../generated/diagram-product/schemaVersion";
import assert from "node:assert/strict";
import { describe, it } from "node:test";
import {
  allDiagramViewOptions,
  authoredDiagramViewOptions,
  DEFAULT_VIEWS_GROUP,
  nonstandardViewLabel,
  nonstandardViewReason,
  diagramViewsForDocument,
  diagramViewKindForHandle,
  DIAGRAM_VIEWS,
  isPathInsideWorkspace,
  MAX_DIAGRAM_PRODUCT_BYTES,
  oversizedProductMessage,
  parseDiagramProduct,
  parseDiagramViewCatalog,
  parseLspDiagramResult,
  parseStateTransitionViewCatalog,
  parseSourceNavigation,
  productContainsSourceTarget,
  resolveDiagramSelection,
  visibleSourceColumn,
} from "../../diagram/diagramViewerCore";
import { isEmptyIncompleteDiagramProduct, remapDisclosureState } from "../../diagram/diagramProductState";
import { diagramLimitations } from "../../diagram/diagramLimitations";
import { DiagramRefreshQueue } from "../../diagram/diagramRefreshQueue";
import type { DiagramProduct } from "../../generated/diagram-product/DiagramProduct";
import { isPresentedFrame, parseRenderMeasurement, RenderMeasurementTracker, type RenderMeasurement } from "../../diagram/diagramPerformance";

describe("diagram request ownership", () => {
  it("coalesces wakes received during work and rejects the old completion", () => {
    const queue = new DiagramRefreshQueue();
    queue.request();
    const first = queue.begin()!;
    assert.ok(queue.isCurrent(first));
    queue.request(); queue.request();
    assert.equal(queue.begin(), undefined);
    assert.equal(queue.isCurrent(first), false);
    queue.finish(first);
    const next = queue.begin()!;
    assert.ok(queue.isCurrent(next));
    queue.finish(first);
    assert.ok(queue.isCurrent(next), "an obsolete completion cannot release its replacement");
    queue.finish(next);
    assert.equal(queue.begin(), undefined, "there is no periodic retry");
  });
  it("cancellation fences late completions while a new owner can start immediately", () => {
    const queue = new DiagramRefreshQueue(); queue.request(); const first = queue.begin()!;
    queue.cancel(); queue.request(); const next = queue.begin()!;
    queue.finish(first);
    assert.equal(queue.isCurrent(first), false);
    assert.ok(queue.isCurrent(next));
  });
});

describe("unsupported syntax provenance", () => {
  it("admits only exact canonical source targets outside the workspace", () => {
    const product = { documents: [{ uri: "file:///library/model.sysml" }], sources: [{ document: 0, range: [2, 1, 3, 4] }] } as unknown as DiagramProduct;
    const target = { uri: "file:///library/model.sysml", startLine: 2, startCharacter: 1, endLine: 3, endCharacter: 4 };
    assert.ok(productContainsSourceTarget(product, target));
    assert.equal(productContainsSourceTarget(product, { ...target, uri: "file:///elsewhere/private.sysml" }), false);
    assert.equal(productContainsSourceTarget(product, { ...target, startLine: 0 }), false);
  });
  it("links the compiler diagnostic rather than the selected view definition", () => {
    const product = {
      documents: [{ uri: "file:///workspace/model.sysml", sourceDomain: "workspace" }],
      sources: [{ document: 0, range: [2, 0, 2, 10] }, { document: 0, range: [15, 8, 17, 9] }],
      selectedView: { source: 0 },
      completeness: { status: "incomplete", reasons: [{ code: "unsupported-syntax", diagnostics: [{
        code: "unsupported_state_definition_member", message: "This member is parsed but not modelled by the semantic publication.", source: 1,
      }] }] },
    } as unknown as DiagramProduct;
    const [detail] = diagramLimitations(product);
    assert.equal(detail.explanation, "unsupported_state_definition_member: This member is parsed but not modelled by the semantic publication.");
    assert.deepEqual(detail.links, [{
      label: "unsupported_state_definition_member · model.sysml:16",
      target: { uri: "file:///workspace/model.sysml", startLine: 15, startCharacter: 8, endLine: 17, endCharacter: 9 },
    }]);
  });
});

describe("diagram performance correlation", () => {
  const frame = (identity: { renderId: number; modelDigest: string; viewHandle: string }): RenderMeasurement => ({
    ...identity, type: "renderComplete", outcome: "rendered",
    webviewTotalMs: 15, webviewPrepareMs: 2, webviewRenderMs: 8, frameWaitMs: 4,
    framesObserved: 2, visible: true, viewportReused: true, disclosureReused: false,
  });

  it("accepts one acknowledgement for the exact current render, product and view", () => {
    const tracker = new RenderMeasurementTracker();
    const old = tracker.begin("old", "general:one", 10);
    const current = tracker.begin("current", "general:one", 30);
    assert.equal(tracker.complete(frame(old), 60), undefined);
    assert.equal(tracker.complete({ ...frame(current), modelDigest: "other" }, 60), undefined);
    assert.equal(tracker.complete({ ...frame(current), viewHandle: "other" }, 60), undefined);
    assert.equal(tracker.complete(frame(current), 20), undefined);
    const accepted = tracker.complete(frame(current), 60);
    assert.ok(accepted);
    assert.equal(accepted.postToAckMs, 30);
    assert.ok(isPresentedFrame(accepted));
    assert.equal(tracker.complete(frame(current), 70), undefined);
  });

  it("drops pending render identity on publication replacement, hide or disposal", () => {
    const tracker = new RenderMeasurementTracker();
    const identity = tracker.begin("current", "general:one", 10);
    tracker.invalidate();
    assert.equal(tracker.complete(frame(identity), 60), undefined);
  });

  it("keeps hidden, incomplete and unavailable renders explicit instead of counting a frame", () => {
    const value = frame({ renderId: 1, modelDigest: "current", viewHandle: "general:one" });
    for (const outcome of ["empty", "failed", "unavailable"] as const) {
      assert.equal(isPresentedFrame({ ...value, outcome }), false);
    }
    assert.equal(isPresentedFrame({ ...value, visible: false }), false);
    assert.equal(isPresentedFrame({ ...value, framesObserved: 1 }), false);
  });

  it("rejects malformed durations and strips fields outside the measurement contract", () => {
    const value = frame({ renderId: 1, modelDigest: "current", viewHandle: "general:one" });
    for (const extra of [{ webviewRenderMs: NaN }, { webviewRenderMs: -1 }, { framesObserved: 3 },
      { renderId: 1.5 }, { visible: "yes" }, { outcome: "success" }, { webviewTotalMs: 1 }]) {
      assert.equal(parseRenderMeasurement({ ...value, ...extra }), undefined);
    }
    assert.equal(parseRenderMeasurement(null), undefined);
    const accepted = parseRenderMeasurement({ ...value, event: "backend:publication", extensionHostMs: -1 });
    assert.ok(accepted);
    assert.equal("event" in accepted, false);
    assert.equal("extensionHostMs" in accepted, false);
  });
});

describe("diagram viewer core", () => {
  it("remaps disclosure through inserted/reordered nodes using only opaque occurrence keys", () => {
    const product = (keys: string[]) => ({ projection: { nodes: keys.map(presentationKey => ({ presentationKey })) } });
    const state = { expandedNodeIds: ["n:0", "n:2", "n:99"], sectionStates: [
      { nodeId: "n:0", sectionKey: "parts", expanded: false },
      { nodeId: "n:1", sectionKey: "attributes", expanded: true },
    ] };
    assert.deepEqual(remapDisclosureState(product(["a", "b", "deleted"]), product(["new", "b", "a"]), state), {
      expandedNodeIds: ["n:2"], sectionStates: [
        { nodeId: "n:2", sectionKey: "parts", expanded: false },
        { nodeId: "n:1", sectionKey: "attributes", expanded: true },
      ],
    });
    assert.deepEqual(state.expandedNodeIds, ["n:0", "n:2", "n:99"], "Previous publication state is immutable");
    assert.equal(remapDisclosureState(undefined, product(["a"]), state), undefined);
    assert.equal(remapDisclosureState(product(["a"]), product(["a"]), undefined), undefined);
    for (const [before, after] of [[["a", "a"], ["a"]], [["a"], ["a", "a"]], [["a"], ["other"]], [[""], [""]]]) {
      assert.deepEqual(remapDisclosureState(product(before), product(after), {expandedNodeIds:["n:0"],sectionStates:[]}),
        {expandedNodeIds:[],sectionStates:[]});
    }
  });

  it("reuses an already-visible source column and otherwise requests a new one", () => {
    const editors = [
      { uri: "file:///workspace/other.sysml", viewColumn: 1 },
      { uri: "file:///workspace/model.sysml", viewColumn: 3 },
    ];
    assert.equal(visibleSourceColumn("file:///workspace/model.sysml", editors), 3);
    assert.equal(visibleSourceColumn("file:///workspace/missing.sysml", editors), undefined);
  });

  it("declares all renderer views", () => {
    assert.deepEqual(DIAGRAM_VIEWS.map((view) => view.id), [
      "general-view", "interconnection-view", "action-flow-view", "state-transition-view",
      "sequence-view", "browser-view", "grid-view", "geometry-view",
    ]);
  });

  it("validates the native diagram result", () => {
    const value = { modelDigest: "blake3:model", productJson: "{}", durationUs: 1000 };
    assert.deepEqual(parseLspDiagramResult(value), value);
    assert.throws(() => parseLspDiagramResult({ modelDigest: "blake3:model", durationUs: 1 }));
    assert.throws(() => parseLspDiagramResult(null));
  });

  it("validates typed state-transition view choices", () => {
    const value = {
      modelDigest: "blake3:model",
      views: [{
        handle: "view:one",
        semanticId: "semantic:one",
        name: "operations",
        exposedMachine: { semanticId: "machine:one", label: "Operations" },
        source: { uri: "file:///workspace/model.sysml", range: {} },
      }],
    };
    assert.deepEqual(parseStateTransitionViewCatalog(value), {
      modelDigest: value.modelDigest,
      views: [{ ...value.views[0], source: { uri: value.views[0].source.uri } }],
    });
    assert.equal(parseStateTransitionViewCatalog({
      modelDigest: value.modelDigest,
      views: [{
        handle: "view:legacy",
        semantic_id: "semantic:legacy",
        name: "legacy",
        exposed_machine: { semantic_id: "machine:legacy", label: "Legacy" },
        source: { uri: "file:///workspace/model.sysml" },
      }],
    }).views[0].exposedMachine.label, "Legacy");
    assert.throws(() => parseStateTransitionViewCatalog({ ...value, views: [{ name: "missing identity" }] }));
  });

  it("offers only diagram capabilities authored by the active document", () => {
    const catalog = parseDiagramViewCatalog({
      modelDigest: "blake3:model",
      views: [{
        handle: "view:state",
        kind: "state-transition-view",
        reference: { kind: "qualified-name", document: "file:///workspace/views.sysml", qualifiedName: "P::lifecycle", sourceDomain: "workspace" },
        name: "lifecycle",
        source: { uri: "file:///workspace/views.sysml" },
      }, {
        handle: "view:general",
        kind: "general-view",
        reference: { kind: "qualified-name", document: "file:///workspace/views.sysml", qualifiedName: "P::structure", sourceDomain: "workspace" },
        name: "structure",
        source: { uri: "file:///workspace/views.sysml" },
      }, {
        handle: "view:grid",
        kind: "grid-view",
        reference: { kind: "qualified-name", document: "file:///workspace/other.sysml", qualifiedName: "Q::matrix", sourceDomain: "workspace" },
        name: "matrix",
        source: { uri: "file:///workspace/other.sysml" },
      }],
    });
    assert.deepEqual(
      diagramViewsForDocument(catalog, "file:///workspace/views.sysml").map((view) => view.id),
      ["general-view", "state-transition-view"]
    );
    assert.deepEqual(diagramViewsForDocument(catalog, "file:///workspace/structure.sysml"), []);
  });

  it("explains an oversized product by its size and element counts", () => {
    const message = oversizedProductMessage(JSON.stringify({
      projection: { nodes: [{}, {}], edges: [{}], relationships: [] },
    }), 20 * 1024 * 1024);
    assert.match(message, /20\.0 MiB \(2 elements, 1 edges, 0 relationships\), over the 16\.0 MiB viewer limit/);
    assert.match(oversizedProductMessage("{", 17 * 1024 * 1024), /^This view's diagram product is 17\.0 MiB, over/);
    assert.throws(
      () => parseDiagramProduct(" ".repeat(MAX_DIAGRAM_PRODUCT_BYTES + 1)),
      /over the 16\.0 MiB viewer limit/,
    );
  });

  it("validates the versioned render product and explicit incompleteness", () => {
    const value = {
      schemaVersion: DIAGRAM_PRODUCT_SCHEMA_VERSION,
      modelDigest: "blake3:model",
      documents: [{ uri: "file:///workspace/model.sysml", sourceDomain: "workspace" }],
      sources: [{ document: 0, range: [0, 0, 0, 1] }],
      references: [{ kind: "qualified-name", document: 0, qualifiedName: "P::general" }],
      selectedView: {
        reference: 0,
        kind: "general-view",
        name: "General View",
        source: 0,
      },
      completeness: {
        status: "incomplete",
        reasons: [{ code: "parse-recovery" }],
      },
      projection: {
        kind: "general-view",
        exposedRoots: [],
        nodes: [],
        relationships: [],
        edges: [],
        metadata: { roots: [] },
        scene: { kind: "general" },
      },
    };
    const product = parseDiagramProduct(JSON.stringify(value));
    assert.deepEqual(product, value);
    const rendering = { status: "unsupported", target: 0, kind: "tree-diagram" };
    const withRendering = JSON.stringify({
      ...value,
      rendering,
      completeness: { status: "incomplete", reasons: [{ code: "view-rendering-unsupported" }] },
    });
    const unavailable = parseDiagramProduct(withRendering);
    assert.deepEqual(unavailable.rendering, rendering);
    assert.match(diagramLimitations(unavailable)[0].explanation, /unsupported for general-view/);
    assert.throws(() => parseDiagramProduct(JSON.stringify({
      ...value,
      rendering: { ...rendering, target: 1 },
    })));
    assert.equal(isEmptyIncompleteDiagramProduct(product), true);
    assert.equal(isEmptyIncompleteDiagramProduct({
      ...product,
      projection: {
        ...product.projection,
        nodes: [{ reference: 0, metaclass: "PartUsage", name: "visible", owner: null, source: 0 }],
      },
    }), false);
    const node = {
      presentationKey: "p:root",
      reference: 0,
      metaclass: "PartUsage",
      notationRole: "usage",
      name: "visible",
      owner: null,
      source: 0,
      typing: { status: "absent" },
      compartments: [{ kind: "parts", provenance: "direct", members: [0] }],
    };
    assert.equal(parseDiagramProduct(JSON.stringify({
      ...value,
      projection: { ...value.projection, exposedRoots: [0], nodes: [node] },
    })).projection.nodes.length, 1);
    for (const nodes of [[{...node,presentationKey:""}], [{...node,presentationKey:undefined}], [node,node]]) {
      assert.throws(() => parseDiagramProduct(JSON.stringify({...value,projection:{...value.projection,nodes}})));
    }
    const typedNodes = {
      ...value,
      projection: {
        ...value.projection,
        exposedRoots: [0],
        nodes: [{ ...node, typing: { status: "resolved", types: [{ reference: 0, label: "P" }] } }],
      },
    };
    assert.equal(parseDiagramProduct(JSON.stringify(typedNodes)).projection.nodes.length, 1);
    assert.throws(() => parseDiagramProduct(JSON.stringify({
      ...typedNodes,
      projection: { ...typedNodes.projection, nodes: [{ ...node, typing: undefined }] },
    })));
    assert.throws(() => parseDiagramProduct(JSON.stringify({
      ...typedNodes,
      projection: {
        ...typedNodes.projection,
        nodes: [{ ...node, typing: { status: "resolved", types: [] } }],
      },
    })));
    assert.throws(() => parseDiagramProduct(JSON.stringify({
      ...value,
      projection: { ...value.projection, nodes: [{ ...node, compartments: undefined }] },
    })));
    assert.throws(() => parseDiagramProduct(JSON.stringify({ ...value, schemaVersion: 4 })));
    assert.throws(() => parseDiagramProduct(JSON.stringify({ ...value, schemaVersion: 5 })));
    assert.throws(() => parseDiagramProduct(JSON.stringify({ ...value, schemaVersion: 6 })));
    assert.throws(() => parseDiagramProduct(JSON.stringify({ ...value, schemaVersion: 8 })));
    assert.throws(() => parseDiagramProduct(JSON.stringify({ ...value, schemaVersion: 9 })));
    assert.throws(() => parseDiagramProduct(JSON.stringify({ ...value, projection: { ...value.projection, kind: "grid-view" } })));
    assert.throws(() => parseDiagramProduct(JSON.stringify({ ...value, selectedView: { ...value.selectedView, reference: 1 } })));
    assert.throws(() => parseDiagramProduct(JSON.stringify({ ...value, sources: [{ document: 1, range: [0, 0, 0, 1] }] })));
    const withReason = (reason: unknown) => JSON.stringify({
      ...value,
      completeness: { status: "incomplete", reasons: [reason] },
      projection: { ...value.projection, exposedRoots: [0], nodes: [node] },
    });
    assert.equal(parseDiagramProduct(withReason({ code: "sequence-content-omitted", elements: [0] })).completeness.reasons.length, 1);
    assert.equal(parseDiagramProduct(withReason({
      code: "sequence-ordering-cycle",
      witness: [{ source: 0, target: 0, events: [0], provenance: "implied" }],
    })).completeness.reasons.length, 1);
    assert.throws(() => parseDiagramProduct(withReason({ code: "sequence-content-omitted", elements: [1] })));
    assert.throws(() => parseDiagramProduct(withReason({ code: "sequence-content-omitted" })));
    assert.throws(() => parseDiagramProduct(withReason({ code: "sequence-ordering-cycle" })));
    assert.throws(() => parseDiagramProduct(withReason({
      code: "sequence-ordering-cycle",
      witness: [{ source: 0, target: 3, events: [], provenance: "authored" }],
    })));
    assert.throws(() => parseDiagramProduct(withReason({
      code: "sequence-ordering-cycle",
      witness: [{ source: 0, target: 0, provenance: "authored" }],
    })));
  });

  it("lists every authored view in the model, grouped by canonical namespace and keyed by handle", () => {
    const catalog = parseDiagramViewCatalog({
      modelDigest: "blake3:model",
      views: [{
        handle: "view:b",
        kind: "sequence-view",
        reference: { kind: "qualified-name", document: "file:///w/views.sysml", qualifiedName: "P::flow", sourceDomain: "workspace" },
        namespace: "P",
        name: "checkoutFlow",
        source: { uri: "file:///w/views.sysml" },
      }, {
        handle: "view:a",
        kind: "general-view",
        reference: { kind: "qualified-name", document: "file:///w/views.sysml", qualifiedName: "P::structure", sourceDomain: "workspace" },
        namespace: "P",
        name: "structure",
        source: { uri: "file:///w/views.sysml" },
      }, {
        handle: "view:elsewhere",
        kind: "grid-view",
        reference: { kind: "qualified-name", document: "file:///w/aaa.sysml", qualifiedName: "Q::matrix", sourceDomain: "workspace" },
        namespace: "Q",
        name: "matrix",
        source: { uri: "file:///w/aaa.sysml" },
      }],
    });
    const all = allDiagramViewOptions(catalog);
    // Namespace and view-name order take precedence over file and kind.
    assert.deepEqual(all.map((option) => option.handle), ["view:b", "view:a", "view:elsewhere"]);
    assert.deepEqual(all.map((option) => option.group), ["P", "P", "Q"]);
    assert.equal(all[1].label, "structure");

    const authored = authoredDiagramViewOptions(catalog, "file:///w/views.sysml");
    assert.deepEqual(authored.map((option) => option.handle), ["view:b", "view:a"]);
    assert.equal(diagramViewKindForHandle(catalog, "view:b"), "sequence-view");
    assert.equal(diagramViewKindForHandle(catalog, "missing"), undefined);
  });

  it("lists default views after the authored views, in their own group", () => {
    const catalog = parseDiagramViewCatalog({
      modelDigest: "digest",
      views: [{
        handle: "default:model",
        kind: "general-view",
        reference: { kind: "default-view", document: "file:///w/My%20Model.sysml" },
        namespace: null,
        name: "General View",
        source: { uri: "file:///w/My%20Model.sysml", range: { startLine: 0, startCharacter: 0, endLine: 3, endCharacter: 1 } },
      }, {
        handle: "view:z",
        kind: "general-view",
        reference: { kind: "qualified-name", document: "file:///w/views.sysml", qualifiedName: "Z::structure", sourceDomain: "workspace" },
        namespace: "Z",
        name: "structure",
        source: { uri: "file:///w/views.sysml" },
      }],
    });
    const options = allDiagramViewOptions(catalog);
    assert.deepEqual(options.map((option) => option.handle), ["view:z", "default:model"]);
    assert.deepEqual(options.map((option) => option.group), ["Z", DEFAULT_VIEWS_GROUP]);
    assert.equal(options[1].isDefault, true);
    assert.equal(options[1].label, "General View · My Model.sysml");
    assert.equal(options[1].definition, undefined, "a default view has no declaration to navigate to");
  });

  it("tells default views of same-named files apart by their folders", () => {
    const view = (folder: string) => ({
      handle: `default:${folder}`, kind: "general-view",
      reference: { kind: "default-view", document: `file:///w/${folder}/model.sysml` },
      namespace: null, name: "General View",
      source: { uri: `file:///w/${folder}/model.sysml`, range: { startLine: 0, startCharacter: 0, endLine: 1, endCharacter: 1 } },
    });
    const options = allDiagramViewOptions(parseDiagramViewCatalog({ modelDigest: "digest", views: [view("a"), view("b")] }));
    assert.deepEqual(options.map((option) => option.label).sort(), ["General View · a/model.sysml", "General View · b/model.sysml"]);
  });

  it("reports authored views no standard view definition types, with the definitions", () => {
    const catalog = parseDiagramViewCatalog({
      modelDigest: "digest",
      views: [],
      nonstandardViews: [{
        reference: { kind: "qualified-name", document: "file:///w/a.sysml", qualifiedName: "V::tree", sourceDomain: "workspace" },
        name: "tree", namespace: "V",
        source: { uri: "file:///w/a.sysml", range: { startLine: 3, startCharacter: 4, endLine: 5, endCharacter: 5 } },
        definitions: ["V::PartsTreeView"],
      }],
    });
    assert.deepEqual(catalog.nonstandardViews, [{ name: "tree", namespace: "V", documentUri: "file:///w/a.sysml", definitions: ["V::PartsTreeView"] }]);
    assert.match(nonstandardViewReason(catalog.nonstandardViews[0]), /^tree is typed by V::PartsTreeView, which is not a standard view definition/);
    assert.equal(nonstandardViewLabel(catalog.nonstandardViews[0]), "V::tree · not a standard view kind");
    assert.match(nonstandardViewReason({ ...catalog.nonstandardViews[0], definitions: [] }), /^tree has no view definition that types it/);
    // An older server reports none.
    assert.deepEqual(parseDiagramViewCatalog({ modelDigest: "digest", views: [] }).nonstandardViews, []);
    assert.throws(() => parseDiagramViewCatalog({ modelDigest: "digest", views: [], nonstandardViews: [{ name: 1 }] }));
  });

  it("keeps the remembered view when it survives a catalog refresh, else falls back", () => {
    const options = [
      { handle: "h1", kind: "general-view" as const, name: "a", label: "a · General View", documentUri: "file:///w/x.sysml", group: "x.sysml", isDefault: false },
      { handle: "h2", kind: "sequence-view" as const, name: "b", label: "b · Sequence View", documentUri: "file:///w/x.sysml", group: "x.sysml", isDefault: false },
    ];
    assert.equal(resolveDiagramSelection(options, "h2")?.handle, "h2");
    assert.equal(resolveDiagramSelection(options, "gone")?.handle, "h1");
    assert.equal(resolveDiagramSelection([], "h1"), undefined);
  });

  it("uses canonical namespace and source ranges without splitting quoted qualified names", () => {
    const catalog = parseDiagramViewCatalog({modelDigest:"m", views:[{
      handle:"h",kind:"general-view",name:"A::quoted name",namespace:"P::'Namespace::with separators'",
      reference:{kind:"qualified-name",document:"file:///w/views.sysml",qualifiedName:"opaque",sourceDomain:"workspace"},
      source:{uri:"file:///w/views.sysml",range:{startLine:10,startCharacter:4,endLine:12,endCharacter:5}},
    }]});
    const [view] = allDiagramViewOptions(catalog);
    assert.equal(view.group, "P::'Namespace::with separators'");
    assert.equal(view.label, "A::quoted name");
    assert.equal(view.kindLabel, "General View");
    assert.deepEqual(view.definition, {uri:"file:///w/views.sysml",startLine:10,startCharacter:4,endLine:12,endCharacter:5});
    const root = allDiagramViewOptions({...catalog, views:[{...catalog.views[0], namespace:null}]});
    assert.equal(root[0].group,"(Root namespace)");
    assert.equal(allDiagramViewOptions({...catalog, views:[{...catalog.views[0], namespace:""}]} )[0].group, "(Unnamed namespace)");
    const legacy = allDiagramViewOptions({...catalog, views:[{...catalog.views[0], namespace:undefined, source:{uri:"file:///w/views.sysml"}}]});
    assert.equal(legacy[0].group,"(Namespace unavailable)");
    assert.equal(legacy[0].definition, undefined);
    assert.throws(()=>parseDiagramViewCatalog({...catalog, views:[{...catalog.views[0], namespace:42}]}));
    assert.throws(()=>parseDiagramViewCatalog({...catalog, views:[{...catalog.views[0], source:{uri:"file:///w/views.sysml",range:{startLine:-1}}}]}));
    const multiple = allDiagramViewOptions({...catalog, views:[catalog.views[0], {...catalog.views[0],handle:"h2",kind:"sequence-view"}]});
    assert.deepEqual(multiple.map(view=>view.label),["A::quoted name · General View", "A::quoted name · Sequence View"]);
  });

  it("validates bounded source navigation", () => {
    const valid = { uri: "file:///w/model.sysml", startLine: 1, startCharacter: 2, endLine: 1, endCharacter: 4 };
    assert.deepEqual(parseSourceNavigation(valid), valid);
    assert.equal(parseSourceNavigation({ ...valid, startLine: -1 }), undefined);
    assert.equal(parseSourceNavigation({ ...valid, endCharacter: 1 }), undefined);
  });

  it("confines source paths to workspace roots", () => {
    assert.equal(isPathInsideWorkspace("/workspace/model.sysml", ["/workspace"]), true);
    assert.equal(isPathInsideWorkspace("/workspace-other/model.sysml", ["/workspace"]), false);
    assert.equal(isPathInsideWorkspace("/outside/model.sysml", ["/workspace"]), false);
  });
});
