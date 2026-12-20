import { strict as assert } from "node:assert";
import { mkdir, mkdtemp, rm, writeFile } from "node:fs/promises";
import { tmpdir } from "node:os";
import { join } from "node:path";
import { Doc42InputWatcher } from "../../elan8Tools/doc42InputWatcher";

const delay = (milliseconds: number) => new Promise(resolve => setTimeout(resolve, milliseconds));

describe("Doc42 live preview input watcher", () => {
  it("external filesystem edits and newly created library roots notify the live session", async function () {
    this.timeout(20_000);
    const root = await mkdtemp(join(tmpdir(), "doc42-watcher-"));
    const project = join(root, "project");
    const external = join(root, "external library");
    const missing = join(root, "missing parent", "new library");
    await mkdir(project);
    await mkdir(external);
    let changes = 0;
    const signal = new AbortController().signal;
    const watcher = new Doc42InputWatcher(project, join(root, "output"), () => changes++);
    const expectChange = async (change: () => Promise<unknown>) => {
      const before = changes;
      const deadline = Date.now() + 5000;
      while (changes === before && Date.now() < deadline) {
        await change();
        await delay(250);
      }
      assert.ok(changes > before, "Expected a filesystem watcher notification");
    };
    try {
      await watcher.update([external], signal);
      await expectChange(() => writeFile(join(external, "External.sysml"), `package External { /* ${Date.now()} */ }`));
      await watcher.update([missing], signal);
      await delay(750);
      const before = changes;
      await writeFile(join(external, "External.sysml"), "package RemovedLibrary;");
      await delay(750);
      assert.equal(changes, before, "Removed library declarations must stop triggering builds");

      await expectChange(() => mkdir(missing, { recursive: true }));
      await watcher.update([missing], signal);
      await expectChange(() => writeFile(join(missing, "New.sysml"), `package New { /* ${Date.now()} */ }`));
    } finally {
      watcher.dispose();
      await rm(root, { recursive: true, force: true });
    }
  });
});
