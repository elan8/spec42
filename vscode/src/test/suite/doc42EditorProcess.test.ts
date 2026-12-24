import assert from "node:assert/strict";
import { test } from "node:test";
import { Doc42EditorProcess, parseWatchEvent, WatchEvent } from "../../elan8Tools/doc42EditorProcess";

const event = {
  contract_version: 1, revision: 1, editor_revision: 3, published_editor_revision: 3,
  state: "current", documents: [], diagnostics: [],
};

test("editor status protocol requires a matching published revision", () => {
  assert.equal(parseWatchEvent(JSON.stringify(event)).editor_revision, 3);
  assert.throws(() => parseWatchEvent(JSON.stringify({ ...event, published_editor_revision: 2 })));
  assert.throws(() => parseWatchEvent(JSON.stringify({ ...event, contract_version: 2 })));
  const catalog = [{ qualified_name: "Docs::first" }, { qualified_name: "Docs::second" }];
  assert.deepEqual(parseWatchEvent(JSON.stringify({ ...event, document_catalog: catalog })).document_catalog, catalog);
  assert.throws(() => parseWatchEvent(JSON.stringify({ ...event, document_catalog: [{ title: "Missing name" }] })));
});

test("editor transport coalesces snapshots and ignores a late PDF from a superseded editor revision", { timeout: 10000 }, async t => {
  const script = `const readline = require('node:readline');
    readline.createInterface({input: process.stdin}).on('line', line => {
      const input = JSON.parse(line);
      const base = {contract_version: 1, revision: input.revision, editor_revision: input.revision,
        documents: [], diagnostics: [], document_catalog: [{qualified_name: input.document}]};
      console.log(JSON.stringify({...base, state: 'building'}));
      setTimeout(() => console.log(JSON.stringify({...base, state: 'current',
        published_editor_revision: input.revision, diagnostics: input.files.map(file => ({message: file.text}))})),
        input.revision === 1 ? 600 : 40);
    });`;
  let text = "old";
  let document = "Docs::first";
  let resolveFirst!: () => void;
  const first = new Promise<void>(resolve => { resolveFirst = resolve; });
  let resolveLatest!: (event: WatchEvent) => void;
  const latest = new Promise<WatchEvent>(resolve => { resolveLatest = resolve; });
  let close!: () => void;
  const closed = new Promise<void>(resolve => { close = resolve; });
  const accepted: number[] = [];
  const errors: unknown[] = [];
  const child = new Doc42EditorProcess(process.execPath, ["-e", script], process.cwd(), {
    files: () => [{ path: "A.sysml", text }, { path: "B.kerml", text: "other" }],
    document: () => document,
    updating: () => {},
    event: (event, current) => {
      assert.equal(current(), true);
      if (event.state === "building" && event.editor_revision === 1) resolveFirst();
      if (event.state === "current") { accepted.push(event.editor_revision); resolveLatest(event); }
    },
    failed: error => { errors.push(error); },
    closed: close,
  });
  t.after(() => child.dispose());
  child.request();
  await first;
  text = "intermediate";
  child.request();
  text = "latest";
  document = "Docs::second";
  child.request();
  const result = await latest;
  assert.equal(result.editor_revision, 3);
  assert.deepEqual(result.diagnostics.map(item => item.message), ["latest", "other"]);
  assert.deepEqual(result.document_catalog, [{ qualified_name: "Docs::second" }]);
  await new Promise(resolve => setTimeout(resolve, 650));
  assert.deepEqual(accepted, [3]);
  assert.deepEqual(errors, []);
  child.dispose();
  await closed;
});
