import { DIAGRAM_PRODUCT_SCHEMA_VERSION } from "../../src/generated/diagram-product/schemaVersion";
// @vitest-environment jsdom
import { readFileSync } from "node:fs";
import { dirname, join } from "node:path";
import { fileURLToPath } from "node:url";
import { describe, expect, it, vi } from "vitest";
import { renderVisualization } from "./renderer";
import type { RequestServerDraw } from "./render/types";

const LIGHT_THEME = { colorScheme: "light" as const };

function host(): HTMLElement {
  const target = document.createElement("div");
  Object.defineProperty(target, "clientWidth", { value: 1200, configurable: true });
  Object.defineProperty(target, "clientHeight", { value: 800, configurable: true });
  return target;
}

const SAMPLE_SVG = `<svg class="sysml-viz-svg" width="100%" height="100%" viewBox="0 0 200 100" role="img">
  <rect class="viz-bg" width="200" height="100" fill="#f6f7f9"></rect>
  <g class="viz-root">
    <g class="view-frame" style="pointer-events:none"><rect class="view-frame-border" x="0" y="0" width="200" height="100"></rect><text class="view-frame-name">«view» General</text></g>
    <g class="general-node viz-node" data-node-id="n:0">
      <g class="general-node-toggle sysml-disclosure" role="button" tabindex="0" aria-expanded="false"></g>
      <g class="sysml-compartment-toggle" data-compartment-key="parts" role="button" aria-expanded="true"></g>
    </g>
  </g>
</svg>`;

describe("shared renderer", () => {
  it("restores a viewport and preserves it through disclosure redraws", async () => {
    const target=host();
    const requestDraw=vi.fn<RequestServerDraw>(async()=>SAMPLE_SVG);
    const viewport={x:125,y:-40,k:1.8};
    const controller=await renderVisualization(target, {title:"View",view:"general-view",nodes:[{id:"n:0",label:"Root",kind:"part"}],edges:[]}, {
      theme:LIGHT_THEME, productIdentity:{modelDigest:"m",viewHandle:"h"},product:{},requestDraw,viewport,
    });
    expect(controller.getViewport()).toEqual(viewport);
    target.querySelector(".general-node-toggle")?.dispatchEvent(new MouseEvent("click",{bubbles:true}));
    await vi.waitFor(()=>expect(requestDraw).toHaveBeenCalledTimes(2));
    await vi.waitFor(()=>expect(controller.getViewport()).toEqual(viewport));
    expect(target.querySelector(".viz-root")?.getAttribute("transform")).toBe("translate(125,-40) scale(1.8)");
    controller.destroy();
  });

  it("drags a general view's node in diagram units and does not open it on release", async () => {
    const target = host();
    document.body.append(target);
    const onNodeMove = vi.fn();
    const onNodeClick = vi.fn();
    const controller = await renderVisualization(target, {title:"View",view:"general-view",nodes:[{id:"n:0",label:"Root",kind:"part"}],edges:[]}, {
      theme: LIGHT_THEME, productIdentity: {modelDigest:"m",viewHandle:"h"}, product: {},
      requestDraw: async () => SAMPLE_SVG, viewport: {x:0, y:0, k:2}, onNodeMove, onNodeClick,
    });
    const node = target.querySelector<SVGGElement>("[data-node-id='n:0']")!;
    // The primary button is held from mousedown until mouseup.
    const press = (type: string, x: number, y: number, on: EventTarget = window) =>
      on.dispatchEvent(new MouseEvent(type, {bubbles: true, clientX: x, clientY: y, button: 0, buttons: type === "mouseup" ? 0 : 1}));
    press("mousedown", 10, 10, node);
    press("mousemove", 50, 30);
    expect(node.getAttribute("transform")).toBe("translate(20,10)");
    press("mouseup", 50, 30);
    node.dispatchEvent(new MouseEvent("click", {bubbles: true}));
    // Screen pixels at zoom 2 are half as many diagram units.
    expect(onNodeMove).toHaveBeenCalledWith("n:0", 20, 10);
    expect(onNodeClick).not.toHaveBeenCalled();
    // A press without movement is still a click.
    press("mousedown", 10, 10, node);
    press("mouseup", 10, 10);
    node.dispatchEvent(new MouseEvent("click", {bubbles: true}));
    expect(onNodeMove).toHaveBeenCalledTimes(1);
    expect(onNodeClick).toHaveBeenCalledTimes(1);
    // Released outside the view: the next move, with no button held, ends the drag there.
    press("mousedown", 10, 10, node);
    press("mousemove", 30, 10);
    window.dispatchEvent(new MouseEvent("mousemove", {clientX: 40, clientY: 10, buttons: 0}));
    expect(onNodeMove).toHaveBeenLastCalledWith("n:0", 10, 0);
    press("mousemove", 90, 90);
    expect(onNodeMove).toHaveBeenCalledTimes(2);
    controller.destroy();
    target.remove();
  });

  it("drags an interconnection view's container and its parts from where they are drawn", async () => {
    const svg = `<svg class="sysml-viz-svg" viewBox="0 0 400 200"><g class="viz-root">
      <g class="ibd-part viz-node viz-node--container" transform="translate(20,20)" data-node-id="n:0"><rect width="300" height="150"></rect></g>
      <g class="ibd-part viz-node" transform="translate(120,60)" data-node-id="n:1"><rect width="80" height="40"></rect></g>
    </g></svg>`;
    const target = host();
    document.body.append(target);
    const onNodeMove = vi.fn();
    const controller = await renderVisualization(target, {title:"View",view:"interconnection-view",nodes:[
      {id:"n:0",label:"drone",kind:"part"},
      {id:"n:1",label:"gimbal",kind:"part",attributes:{containerId:"n:0"}},
    ],edges:[]} as never, {
      theme: LIGHT_THEME, productIdentity: {modelDigest:"m",viewHandle:"h"}, product: {},
      requestDraw: async () => svg, viewport: {x:0, y:0, k:1}, onNodeMove,
    });
    const press = (type: string, x: number, y: number, on: EventTarget = window) =>
      on.dispatchEvent(new MouseEvent(type, {bubbles: true, clientX: x, clientY: y, button: 0, buttons: type === "mouseup" ? 0 : 1}));
    const container = target.querySelector<SVGGElement>("[data-node-id='n:0']")!;
    const part = target.querySelector<SVGGElement>("[data-node-id='n:1']")!;
    press("mousedown", 30, 30, container.querySelector("rect")!);
    press("mousemove", 45, 40);
    // Each keeps its own placement, moved by the drag; the part inside follows its container.
    expect(container.getAttribute("transform")).toBe("translate(15,10) translate(20,20)");
    expect(part.getAttribute("transform")).toBe("translate(15,10) translate(120,60)");
    press("mouseup", 45, 40);
    expect(onNodeMove).toHaveBeenCalledWith("n:0", 15, 10);
    controller.destroy();
    target.remove();
  });

  it("preserves each native view frame when mounting, fitting and exporting SVG", async () => {
    for (const [fixture, view] of [
      ["general-view", "general-view"],
      ["interconnection-view-fidelity", "interconnection-view"],
      ["action-flow-view", "action-flow-view"],
      ["state-transition-view", "state-transition-view"],
      ["sequence-view", "sequence-view"],
    ]) {
      const svg = readFileSync(join(dirname(fileURLToPath(import.meta.url)), "../../../crates/diagram_draw/tests/fixtures", `${fixture}.rendered.svg`), "utf8");
      const original = new DOMParser().parseFromString(svg, "image/svg+xml");
      const target = host();
      const controller = await renderVisualization(target, { title:"View", view, nodes:[], edges:[] }, {
        theme: LIGHT_THEME,
        productIdentity: {modelDigest:"blake3:test", viewHandle:view},
        product: {schemaVersion:5},
        requestDraw: async () => svg,
      });
      expect(target.querySelectorAll(".view-frame")).toHaveLength(1);
      expect(target.querySelector(".view-frame-name")?.textContent).toBe(original.querySelector(".view-frame-name")?.textContent);
      controller.reset();
      const exported = new DOMParser().parseFromString(controller.exportSvg(), "image/svg+xml");
      expect(exported.querySelectorAll(".view-frame")).toHaveLength(1);
      expect(exported.querySelector(".view-frame-name")?.textContent).toBe(original.querySelector(".view-frame-name")?.textContent);
      controller.destroy();
    }
  });

  it("does not draw Browser, Grid, or Geometry locally when the host has no requestDraw", async () => {
    for (const view of ["browser-view", "grid-view", "geometry-view"]) {
      const target = host();
      await renderVisualization(target, {
        title: view,
        view,
        nodes: [{ id: "system", label: "System", kind: "part def" }],
        edges: [],
      }, { theme: LIGHT_THEME });
      expect(target.querySelector("svg")).toBeNull();
      expect(target.textContent).toMatch(/language server/i);
    }
  });

  it("does not draw native views locally when the host has no requestDraw", async () => {
    const target = host();
    await renderVisualization(target, {
      title: "General",
      view: "general-view",
      nodes: [{ id: "n:0", label: "Root", kind: "part" }],
      edges: [],
    }, { theme: LIGHT_THEME });
    expect(target.querySelector("svg")).toBeNull();
    expect(target.textContent).toMatch(/language server/i);
  });

  it("mounts server SVG, refits, and re-requests on disclosure", async () => {
    const target = host();
    const requestDraw = vi.fn<RequestServerDraw>(async () => SAMPLE_SVG);
    const onNodeClick = vi.fn();
    const controller = await renderVisualization(
      target,
      {
        title: "General",
        view: "general-view",
        nodes: [{ id: "n:0", label: "Root", kind: "part", uri: "file:///model.sysml", range: { start: { line: 1 }, end: { line: 1 } } }],
        edges: [],
      },
      {
        theme: LIGHT_THEME,
        productIdentity: { modelDigest: "blake3:test", viewHandle: "general/root" },
        product: { schemaVersion: DIAGRAM_PRODUCT_SCHEMA_VERSION },
        requestDraw,
        onNodeClick,
      },
    );
    expect(requestDraw).toHaveBeenCalledTimes(1);
    expect(target.querySelector("svg.sysml-viz-svg")).toBeTruthy();
    expect(target.querySelector(".viz-root")).toBeTruthy();

    target.querySelector(".general-node-toggle")?.dispatchEvent(new MouseEvent("click", { bubbles: true }));
    await vi.waitFor(() => expect(requestDraw).toHaveBeenCalledTimes(2));
    expect(requestDraw).toHaveBeenCalledTimes(2);
    const second = requestDraw.mock.calls[1]?.[2];
    expect(second?.disclosure.expandedNodeIds).toContain("n:0");

    target.querySelector("[data-node-id='n:0']")?.dispatchEvent(new MouseEvent("click", { bubbles: true }));
    expect(onNodeClick).toHaveBeenCalledWith(expect.objectContaining({ id: "n:0" }));

    expect(controller.exportSvg()).toContain("<svg");
    controller.destroy();
    expect(target.innerHTML).toBe("");
  });

  it("asks the host to load an unloaded browser branch instead of toggling it locally", async () => {
    const browserSvg = `<svg class="sysml-viz-svg" width="100%" height="100%" viewBox="0 0 200 100" role="img">
  <g class="viz-root"><g class="browser-view-rows">
    <g class="browser-row" data-node-id="n:3">
      <g class="browser-toggle general-node-toggle sysml-disclosure" data-browser-load="3:element/zeta" role="button" tabindex="0" aria-expanded="false"></g>
    </g>
  </g></g>
</svg>`;
    const target = host();
    const requestDraw = vi.fn<RequestServerDraw>(async () => browserSvg);
    const loadBranch = vi.fn();
    const controller = await renderVisualization(
      target,
      { title: "Browse", view: "browser-view", nodes: [{ id: "n:3", label: "zeta", kind: "part" }], edges: [] },
      {
        theme: LIGHT_THEME,
        productIdentity: { modelDigest: "blake3:test", viewHandle: "browse" },
        product: { schemaVersion: DIAGRAM_PRODUCT_SCHEMA_VERSION },
        requestDraw,
        loadBranch,
      },
    );
    target.querySelector(".browser-toggle")?.dispatchEvent(new MouseEvent("click", { bubbles: true }));
    expect(loadBranch).toHaveBeenCalledWith("3:element/zeta");
    // Loading is the host's job: no local redraw with a toggled disclosure.
    expect(requestDraw).toHaveBeenCalledTimes(1);
    controller.destroy();
  });

    it("keeps the last SVG when a later draw request is declined", async () => {
      const target = host();
      const requestDraw = vi.fn<RequestServerDraw>()
        .mockResolvedValueOnce(SAMPLE_SVG)
        .mockResolvedValueOnce(null);
      await renderVisualization(
        target,
        { title: "General", view: "general-view", nodes: [{ id: "n:0", label: "Root", kind: "part" }], edges: [] },
        {
          theme: LIGHT_THEME,
          productIdentity: { modelDigest: "blake3:test", viewHandle: "general/root" },
          product: { schemaVersion: DIAGRAM_PRODUCT_SCHEMA_VERSION },
          requestDraw,
        },
      );
      target.querySelector(".general-node-toggle")?.dispatchEvent(new MouseEvent("click", { bubbles: true }));
      await vi.waitFor(() => expect(requestDraw).toHaveBeenCalledTimes(2));
      expect(target.querySelector("svg.sysml-viz-svg")).toBeTruthy();
    });

    it("does not let a previous controller clear a later mount on the same canvas", async () => {
      const target = host();
      const requestDraw = vi.fn<RequestServerDraw>(async () => SAMPLE_SVG);
      const options = {
        theme: LIGHT_THEME,
        productIdentity: { modelDigest: "blake3:test", viewHandle: "general/root" },
        product: { schemaVersion: DIAGRAM_PRODUCT_SCHEMA_VERSION },
        requestDraw,
      };
      const prepared = {
        title: "General",
        view: "general-view" as const,
        nodes: [{ id: "n:0", label: "Root", kind: "part" }],
        edges: [],
      };
      const first = await renderVisualization(target, prepared, options);
      const second = await renderVisualization(target, prepared, options);
      expect(target.querySelector("svg.sysml-viz-svg")).toBeTruthy();
      first.destroy();
      expect(target.querySelector("svg.sysml-viz-svg")).toBeTruthy();
      second.destroy();
      expect(target.innerHTML).toBe("");
    });

    it("does not mutate the canvas when the host aborts before draw returns", async () => {
      const target = host();
      target.innerHTML = "<div id='keep'>keep</div>";
      const abort = new AbortController();
      const requestDraw = vi.fn<RequestServerDraw>(async (_identity, _revision, _request, signal) => {
        abort.abort();
        return await new Promise((resolve) => {
          if (signal.aborted) {
            resolve(null);
            return;
          }
          signal.addEventListener("abort", () => resolve(null), { once: true });
        });
      });
      const pending = renderVisualization(
        target,
        { title: "General", view: "general-view", nodes: [{ id: "n:0", label: "Root", kind: "part" }], edges: [] },
        {
          theme: LIGHT_THEME,
          productIdentity: { modelDigest: "blake3:test", viewHandle: "general/root" },
          abortSignal: abort.signal,
          product: { schemaVersion: DIAGRAM_PRODUCT_SCHEMA_VERSION },
          requestDraw,
        },
      );
      const controller = await pending;
      expect(target.querySelector("#keep")?.textContent).toBe("keep");
      controller.destroy();
      expect(target.querySelector("#keep")?.textContent).toBe("keep");
    });
  });
