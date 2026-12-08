/** Export a real review from the JavaScript and WASM being shipped. */
import assert from "node:assert/strict";
import { readFileSync, writeFileSync } from "node:fs";
import { join } from "node:path";
import { pathToFileURL } from "node:url";

const [browser, receiver, output, version] = process.argv.slice(2);
const { default: init, Workspace, version: actualVersion } =
  await import(pathToFileURL(join(browser, "fun_refactor.js")));
await init({ module_or_path: readFileSync(join(browser, "fun_refactor_bg.wasm")) });
assert.equal(actualVersion(), version);

const source = readFileSync(join(receiver, "a.py"), "utf8");
const config = readFileSync(join(receiver, "config.py"), "utf8");
const browserWorkspace = new Workspace({ "a.py": source, "config.py": config });
const checkpoint = browserWorkspace.session();
const review = browserWorkspace.preview(JSON.stringify({
  operation: "rename", path: "a.py", line: 3, col: 5, name: "result",
}));
assert.equal(browserWorkspace.session(), checkpoint);
const reviewed = Workspace.from_session(checkpoint);
assert.equal(JSON.parse(reviewed.apply_review(review)).error, undefined);
assert.equal(reviewed.read("a.py"), source.replace("def leaf", "def result"));
assert.equal(reviewed.read("config.py"), config);
writeFileSync(join(output, "browser.patch"), JSON.parse(reviewed.patch()).patch, { flag: "wx" });
writeFileSync(join(output, "browser.fr-handoff.json"), reviewed.patch_handoff(), { flag: "wx" });
reviewed.free();
browserWorkspace.free();
