/** Review, restart and deliver a browser edit using the shipped WASM bindings. */
import assert from "node:assert/strict";
import { readFileSync, writeFileSync, mkdtempSync, rmSync } from "node:fs";
import { tmpdir } from "node:os";
import { join } from "node:path";
import { execFileSync } from "node:child_process";
import { ACTIONS } from "../src/actions.ts";
import { render, renderReview } from "../src/render.ts";
import init, { Workspace } from "../src/wasm/fun_refactor.js";

await init({ module_or_path: readFileSync(new URL("../src/wasm/fun_refactor_bg.wasm", import.meta.url)) });
const source = "def leaf():\n    return 7\ndef main():\n    return leaf()\n";
const workspace = new Workspace({ "a.py": source });
const checkpoint = workspace.session();
const context = { path: "a.py", line: 1, col: 5, range: "2:5-2:13",
  subject: "leaf", answer: "renamed", language: "python" };
const rename = ACTIONS.find(action => action.id === "rename");
const review = rename.run(workspace, context);
assert.equal(JSON.parse(review).review.schema, "fr-browser-review-1");
assert.equal(workspace.session(), checkpoint);
assert.match(renderReview(JSON.parse(review).review.result), /file would change/);
const restarted = Workspace.from_session(checkpoint);
const applied = JSON.parse(restarted.apply_review(review));
assert.equal(applied.error, undefined, JSON.stringify(applied));
assert.equal(restarted.read("a.py"), source.replaceAll("leaf", "renamed"));
assert.equal(JSON.parse(restarted.graph()).details.coverage.external_callers_known, false);
assert.match(JSON.parse(restarted.graph()).details.source_digests["a.py"], /^[0-9a-f]{64}$/);
assert.deepEqual(JSON.parse(restarted.graph()).details.coverage.gaps, []);
const unresolved = new Workspace({ "a.py": "def entry():\n    unknown()\n" });
const drawing = JSON.parse(unresolved.graph_around("a.py", 1, 5, 2));
assert.equal(drawing.unresolved[0].name, "unknown");
assert.equal(drawing.coverage.all_visible_calls_resolved, false);
const rendered = render(JSON.parse(unresolved.graph()), "a.py");
assert.match(rendered, /Unresolved calls: 1/);
assert.match(rendered, /unknown/);
assert.match(rendered, /External callers and runtime dispatch remain unknown/);
unresolved.free();
const routePath = "app/api/users/[id]/route.ts";
const route = new Workspace({ [routePath]:
  'import { NextResponse } from "next/server";\n' +
  'export async function GET(request: Request, context: { params: { id: string } }) {\n' +
  '  const user = await db.users.find(context.params.id);\n' +
  '  return NextResponse.json(user);\n}\n' });
const routeBefore = route.session();
const translation = route.preview(JSON.stringify({
  operation: "translate", path: routePath, language: "fastapi",
}));
assert.equal(route.session(), routeBefore);
const translated = JSON.parse(route.apply_review(translation));
assert.equal(translated.error, undefined, JSON.stringify(translated));
const created = translated.files[0].path;
assert.ok(created.endsWith("users_id.py"));
assert.ok(translated.notes.some(note => note.includes("/users/{id}")));
assert.equal(JSON.parse(route.undo(translated.transaction)).error, undefined);
assert.ok(!JSON.parse(route.files()).some(file => file.path === created));
assert.equal(JSON.parse(route.redo(translated.transaction)).error, undefined);
assert.ok(JSON.parse(route.files()).some(file => file.path === created));
route.free();
const accepted = restarted.session();
assert.ok(JSON.parse(restarted.apply_review(review)).error);
assert.equal(restarted.session(), accepted);
assert.equal(JSON.parse(restarted.undo(applied.transaction)).error, undefined);
assert.equal(restarted.read("a.py"), source);
assert.equal(JSON.parse(restarted.redo(applied.transaction)).error, undefined);

// Every editing action must preview or refuse without touching the live workspace.
for (const action of ACTIONS.filter(action => action.mutates)) {
  const before = workspace.session();
  const result = JSON.parse(action.run(workspace, context));
  assert.ok(result.error || result.review?.schema === "fr-browser-review-1", action.id);
  assert.equal(workspace.session(), before, action.id);
}

const dir = mkdtempSync(join(tmpdir(), "fr-reviewed-patch-"));
try {
  const git = (...args) => execFileSync("git", args, { cwd: dir, encoding: "utf8" });
  writeFileSync(join(dir, "a.py"), source);
  git("init", "-q");
  const patch = JSON.parse(review).review.patch.patch;
  writeFileSync(join(dir, "change.patch"), patch);
  git("apply", "--check", "change.patch");
  git("apply", "change.patch");
  assert.equal(readFileSync(join(dir, "a.py"), "utf8"), restarted.read("a.py"));
  assert.equal(execFileSync("python3", ["-I", "-c",
    "import runpy; assert runpy.run_path('a.py')['main']() == 7"],
    { cwd: dir, encoding: "utf8" }), "");
  git("apply", "--reverse", "change.patch");
  assert.equal(readFileSync(join(dir, "a.py"), "utf8"), source);
  writeFileSync(join(dir, "a.py"), "def leaf():\n    return 99\n");
  assert.throws(() => git("apply", "--check", "change.patch"));
} finally {
  rmSync(dir, { recursive: true, force: true });
  workspace.free();
  restarted.free();
}

const helper = "value = 7\n";
const handoff = new Workspace({ "a.py": source, "value.py": helper });
const handoffReview = rename.run(handoff, context);
assert.equal(JSON.parse(handoff.apply_review(handoffReview)).error, undefined);
const handoffSnapshot = handoff.session();
const handoffText = handoff.patch_handoff();
const bundle = JSON.parse(handoffText);
assert.equal(bundle.body.schema, "fr-browser-handoff-1");
assert.deepEqual(bundle.body.sources.map(file => file.path), ["a.py", "value.py"]);
assert.deepEqual(bundle.body.changes.map(file => file.path), ["a.py"]);
assert.equal(bundle.body.patch_sha256, JSON.parse(handoff.patch()).patch_sha256);
assert.ok(!handoffText.includes(JSON.stringify(helper).slice(1, -1)));
assert.equal(handoff.session(), handoffSnapshot);
assert.equal(JSON.parse(handoff.compact_history(0)).error, undefined);
assert.equal(handoff.patch_handoff(), handoffText);
const retainedHandoff = Workspace.from_session(handoff.session());
assert.equal(retainedHandoff.patch_handoff(), handoffText);
retainedHandoff.free();
handoff.free();
console.log("Browser reviews, restart, action coverage and independent patch replay passed.");
