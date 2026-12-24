import { getDocument, PDFWorker } from "./pdf.min.mjs";

const vscode = acquireVsCodeApi();
const fitPage = document.getElementById("fit-page");
const zoomOut = document.getElementById("zoom-out");
const zoomIn = document.getElementById("zoom-in");
const zoomLevel = document.getElementById("zoom-level");
const status = document.getElementById("status");
const scrollView = document.getElementById("viewport");
const pageStack = document.getElementById("pages");
const goToSource = document.getElementById("go-to-source");
const findInPdf = document.getElementById("find-in-pdf");
findInPdf.onclick = () => vscode.postMessage("find-in-pdf");
const minZoom = 0.15;
const maxZoom = 4;
const renderMargin = 200;
const savePdf = document.getElementById("save");
const openPdf = document.getElementById("open");
savePdf.onclick = () => vscode.postMessage("save");
openPdf.onclick = () => vscode.postMessage("open");
const documentPicker = document.getElementById("switch-document");
documentPicker.onchange = () => vscode.postMessage({ type: "switch-document", name: documentPicker.value });
const buildIndicator = document.getElementById("build-indicator");
const buildMessage = document.getElementById("build-message");
const liveStatus = document.getElementById("live-status");
const buildStatusGroup = document.getElementById("build-status-group");
let generation = 0;
let closePreview;
let loadingUrl;
let navigate;

async function openPreview(url, revision, resetPage) {
  // VS Code webviews load workers from blob URLs. PDF.js ships a standalone worker module.
  const workerResponse = await fetch(new URL("./pdf.worker.min.mjs", import.meta.url));
  if (!workerResponse.ok) throw new Error("The PDF worker could not be loaded.");
  const workerUrl = URL.createObjectURL(new Blob([await workerResponse.arrayBuffer()], { type: "text/javascript" }));
  const port = new Worker(workerUrl, { type: "module" });
  const worker = new PDFWorker({ port });
  const task = getDocument({
    url,
    worker,
    isEvalSupported: false,
    useWasm: false,
    disableRange: true,
  });
  const destroy = () => {
    void task.destroy().catch(() => {}).finally(() => {
      worker.destroy();
      port.terminate();
      URL.revokeObjectURL(workerUrl);
    });
  };
  let pdf, pages;
  try {
    pdf = await task.promise;
    pages = await Promise.all(Array.from({ length: pdf.numPages }, async (_, index) => {
      const page = await pdf.getPage(index + 1);
      const { width, height } = page.getViewport({ scale: 1 });
      const element = document.createElement("section");
      element.className = "pdf-page";
      element.setAttribute("aria-label", `Page ${index + 1} of ${pdf.numPages}`);
      return { page, width, height, element };
    }));
  } catch (error) {
    destroy();
    throw error;
  }
  if (revision !== generation) {
    destroy();
    return;
  }
  closePreview?.();
  const fragment = document.createDocumentFragment();
  for (const { element } of pages) fragment.append(element);
  pageStack.replaceChildren(fragment);

  const saved = vscode.getState();
  const clamp = (number, minimum, maximum) => Math.min(Math.max(number, minimum), maximum);
  let manualZoom = Number.isFinite(saved?.zoom) ? clamp(saved.zoom, minZoom, maxZoom) : null;
  let scale = 0;
  let nextFrame;
  let saveTimer;
  let deferredAnchor;
  let clickedSource;
  const rendered = new Map();

  function pageIndexAt(top) {
    let low = 0;
    let high = pages.length - 1;
    while (low < high) {
      const middle = Math.ceil((low + high) / 2);
      if (pages[middle].element.offsetTop <= top) low = middle;
      else high = middle - 1;
    }
    return low;
  }

  function position() {
    const center = scrollView.scrollTop + scrollView.clientHeight / 2;
    const index = pageIndexAt(center);
    const element = pages[index].element;
    const offset = clamp((center - element.offsetTop) / Math.max(element.offsetHeight, 1), 0, 1);
    return { index, offset };
  }

  function pdfPosition(index, clientX, clientY) {
    const page = pages[index];
    const bounds = page.element.getBoundingClientRect();
    return {
      page: index + 1,
      x: clamp((clientX - bounds.left) / Math.max(bounds.width, 1), 0, 1) * page.width,
      y: clamp((clientY - bounds.top) / Math.max(bounds.height, 1), 0, 1) * page.height,
    };
  }

  function rememberSourcePosition(event) {
    const element = event.target.closest(".pdf-page");
    const index = pages.findIndex(page => page.element === element);
    if (index >= 0) clickedSource = pdfPosition(index, event.clientX, event.clientY);
  }

  goToSource.onclick = () => {
    const bounds = scrollView.getBoundingClientRect();
    const visible = pdfPosition(position().index, bounds.left + bounds.width / 2, bounds.top + bounds.height / 2);
    vscode.postMessage({ type: "source-position", ...(clickedSource ?? visible) });
  };
  navigate = (page, y) => {
    const index = page - 1;
    if (!Number.isInteger(index) || !pages[index] || !Number.isFinite(y)) return;
    layout({ index, offset: clamp(y / pages[index].height, 0, 1) }, true);
  };

  function release(index, render) {
    rendered.delete(index);
    render.cancel();
    pages[index].element.replaceChildren();
  }

  function paint(index) {
    const { page, element, width, height } = pages[index];
    const density = Math.min(scale * window.devicePixelRatio, 4096 / Math.max(width, height),
      Math.sqrt(8_000_000 / (width * height)));
    const viewport = page.getViewport({ scale: density });
    const canvas = document.createElement("canvas");
    canvas.width = Math.ceil(viewport.width);
    canvas.height = Math.ceil(viewport.height);
    element.append(canvas);
    const render = page.render({ canvas, viewport });
    rendered.set(index, render);
    void render.promise.catch(() => {
      if (rendered.get(index) !== render) return;
      const error = document.createElement("p");
      error.textContent = "This page could not be rendered. You can open the PDF externally.";
      element.replaceChildren(error);
    }).finally(() => page.cleanup());
  }

  function savePosition() {
    if (!scrollView.clientHeight || !scale) return;
    const { index, offset } = position();
    vscode.setState({ page: index + 1, offset, zoom: manualZoom,
      horizontal: scrollView.scrollLeft / Math.max(scrollView.scrollWidth - scrollView.clientWidth, 1) });
  }

  function updateViewport() {
    nextFrame = undefined;
    if (!scrollView.clientHeight) return;
    const top = scrollView.scrollTop;
    const first = pageIndexAt(top - renderMargin);
    const last = pageIndexAt(top + scrollView.clientHeight + renderMargin);
    for (const [index, render] of rendered) {
      if (index < first || index > last) release(index, render);
    }
    for (let index = first; index <= last; index++) {
      if (!rendered.has(index)) paint(index);
    }
    const page = position().index + 1;
    const label = `Page ${page} of ${pdf.numPages}`;
    const compact = `${page}/${pdf.numPages}`;
    if (status.textContent !== compact) {
      status.textContent = compact;
      status.title = label;
      status.setAttribute("aria-label", label);
    }
    clearTimeout(saveTimer);
    saveTimer = setTimeout(savePosition, 150);
  }

  function scheduleViewportUpdate() {
    nextFrame ??= requestAnimationFrame(updateViewport);
  }

  function layout(anchor, reposition = false) {
    if (!scrollView.clientHeight || !scrollView.clientWidth) {
      deferredAnchor ??= anchor;
      return;
    }
    const firstLayout = scale === 0;
    anchor = deferredAnchor ?? anchor;
    deferredAnchor = undefined;
    const padding = getComputedStyle(pageStack);
    const availableWidth = scrollView.clientWidth - parseFloat(padding.paddingLeft) - parseFloat(padding.paddingRight);
    const availableHeight = scrollView.clientHeight - parseFloat(padding.paddingTop) - parseFloat(padding.paddingBottom);
    const active = pages[anchor.index];
    const fit = Math.max(0.01, Math.min(availableWidth / active.width, availableHeight / active.height));
    const nextScale = manualZoom ?? fit;
    const changed = nextScale !== scale;
    if (changed) {
      scale = nextScale;
      for (const [index, render] of rendered) release(index, render);
      for (const { element, width, height } of pages) {
        element.style.width = `${width * scale}px`;
        element.style.height = `${height * scale}px`;
      }
    }
    if (changed || reposition) {
      scrollView.scrollTop = active.element.offsetTop + active.height * scale * anchor.offset - scrollView.clientHeight / 2;
      const horizontal = firstLayout && Number.isFinite(saved?.horizontal) ? clamp(saved.horizontal, 0, 1) : 0.5;
      scrollView.scrollLeft = (scrollView.scrollWidth - scrollView.clientWidth) * horizontal;
    }
    fitPage.disabled = false;
    fitPage.setAttribute("aria-pressed", String(manualZoom === null));
    zoomOut.disabled = scale <= minZoom;
    zoomIn.disabled = scale >= maxZoom;
    zoomLevel.textContent = `${Math.round(scale * 100)}%`;
    scheduleViewportUpdate();
  }

  function zoom(multiplier) {
    const anchor = position();
    manualZoom = clamp(scale * multiplier, minZoom, maxZoom);
    layout(anchor);
  }

  zoomOut.onclick = () => zoom(1 / 1.25);
  zoomIn.onclick = () => zoom(1.25);
  fitPage.onclick = () => {
    const { index } = position();
    manualZoom = null;
    layout({ index, offset: 0.5 }, true);
  };
  function onScroll() {
    clickedSource = undefined;
    scheduleViewportUpdate();
  }
  pageStack.addEventListener("click", rememberSourcePosition);
  scrollView.addEventListener("scroll", onScroll, { passive: true });
  const resize = new ResizeObserver(() => layout(deferredAnchor ?? position()));
  resize.observe(scrollView);
  closePreview = () => {
    navigate = undefined;
    clearTimeout(saveTimer);
    if (nextFrame !== undefined) cancelAnimationFrame(nextFrame);
    savePosition();
    resize.disconnect();
    pageStack.removeEventListener("click", rememberSourcePosition);
    scrollView.removeEventListener("scroll", onScroll);
    for (const [index, render] of rendered) release(index, render);
    destroy();
  };
  layout({
    index: resetPage ? 0 : clamp((saved?.page ?? 1) - 1, 0, pages.length - 1),
    offset: resetPage ? 0.5 : clamp(saved?.offset ?? 0.5, 0, 1),
  });
  vscode.postMessage({ type: "displayed", url });
}

function load(url, resetPage = false) {
  if (loadingUrl === url) return;
  loadingUrl = url;
  const revision = ++generation;
  void openPreview(url, revision, resetPage).catch(() => {
    if (revision !== generation) return;
    if (!closePreview) {
      status.textContent = "!";
      status.title = "The PDF could not be previewed. You can open it externally.";
      status.setAttribute("aria-label", status.title);
      buildIndicator.hidden = false;
      buildIndicator.dataset.state = "failed";
      buildMessage.textContent = "PDF could not be displayed";
    }
    vscode.postMessage({ type: "display-error", url });
  });
}

window.addEventListener("message", ({ data }) => {
  if (data.type === "pdf") load(data.url, data.resetPage);
  else if (data.type === "navigate") navigate?.(data.page, data.y);
  else if (data.type === "live-status") {
    goToSource.disabled = !data.navigation;
    findInPdf.disabled = !data.navigation;
    const updating = data.status.startsWith("Updating") || data.status.startsWith("Displaying");
    const failed = data.status.startsWith("Stale");
    const current = data.status.startsWith("Current");
    buildStatusGroup.hidden = current;
    liveStatus.dataset.state = failed ? "failed" : updating ? "building" : "waiting";
    liveStatus.textContent = failed ? "Stale" : updating ? "Building" : "Waiting";
    liveStatus.title = data.status;
    liveStatus.setAttribute("aria-label", data.status);
    savePdf.disabled = !current || !closePreview;
    openPdf.disabled = savePdf.disabled;
    savePdf.title = savePdf.disabled ? "Save PDF as… (waiting for a current PDF)" : "Save PDF as…";
    openPdf.title = openPdf.disabled ? "Open PDF externally (waiting for a current PDF)" : "Open PDF externally";
    buildIndicator.hidden = !updating && !failed;
    buildIndicator.dataset.state = failed ? "failed" : "building";
    buildIndicator.title = failed ? data.status : "";
    buildMessage.textContent = failed ? (closePreview ? "Update failed · showing last PDF" : "PDF generation failed") : data.status.startsWith("Displaying") ? "Rendering PDF…" : "Building PDF…";
    scrollView.setAttribute("aria-busy", String(updating));
    const options = data.documents?.length ? data.documents : [{ name: "", label: data.documentsReady ? "No documents found" : failed ? "Documents unavailable" : "Finding documents…" }];
    if (JSON.stringify(options) !== documentPicker.dataset.options) {
      documentPicker.replaceChildren(...options.map(document => new Option(document.label, document.name)));
      documentPicker.dataset.options = JSON.stringify(options);
    }
    documentPicker.value = data.selected ?? "";
    documentPicker.title = documentPicker.selectedOptions[0]?.textContent || "Switch Doc42 document";
    documentPicker.disabled = options.length < 2;
  }
});
window.addEventListener("pagehide", () => {
  generation++;
  closePreview?.();
}, { once: true });
if (document.body.dataset.pdf) load(document.body.dataset.pdf);
vscode.postMessage("ready");
