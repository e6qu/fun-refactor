/** Render browser reports while keeping warnings and coverage visible. */

export function escapeHtml(text: string): string {
  return String(text).replace(
    /[&<>"]/g,
    (c) => ({ "&": "&amp;", "<": "&lt;", ">": "&gt;", '"': "&quot;" })[c] as string,
  );
}

/** A clickable location. */
function goto(file: string, line: number, col = 1, text?: string): string {
  const label = text ?? `${file}:${line}`;
  return `<a data-goto="${escapeHtml(file)}:${line}:${col}">${escapeHtml(label)}</a>`;
}

export function colourDiff(diff: string): string {
  return diff
    .split("\n")
    .map((line) => {
      const cls =
        line.startsWith("+++") || line.startsWith("---") || line.startsWith("@@")
          ? "meta"
          : line.startsWith("+")
            ? "add"
            : line.startsWith("-")
              ? "del"
              : "";
      return `<span class="${cls}">${escapeHtml(line)}</span>`;
    })
    .join("\n");
}

function list(items: string[]): string {
  return `<ul class="plain">${items.join("")}</ul>`;
}

function count(n: number, one: string, many = `${one}s`): string {
  return `<p class="count">${n} ${n === 1 ? one : many}</p>`;
}

/** A refactoring's result: what changed, and what it deliberately did not touch. */
function renderApplied(value: any, proposed = false): string {
  const files: any[] = value.files ?? [];
  const notes: string[] = value.notes ?? [];
  const warnings: any[] = value.warnings ?? [];

  const head = files.length
    ? count(files.length, proposed ? "file would change" : "file changed",
        proposed ? "files would change" : "files changed")
    : `<p class="hint">Nothing to change: the analysis found no site it was certain about.</p>`;

  const diffs = files
    .map(
      (f) =>
        `<details open><summary>${escapeHtml(f.path)}</summary>` +
        `<pre class="diff">${colourDiff(f.diff)}</pre></details>`,
    )
    .join("");

  const left = renderWarnings(warnings);

  const said = notes.length
    ? `<p class="warn">Notes:</p>` + list(notes.map((n) => `<li>${escapeHtml(n)}</li>`))
    : "";

  return head + diffs + left + said;
}

export function renderReview(value: any): string {
  return renderApplied(value, true);
}

function renderGraph(value: any): string {
  const graph = value.details;
  if (!graph) return '<p class="err">The graph report has no coverage details.</p>';
  const names = new Map(graph.nodes.map((node: any) => [node.id, node.name]));
  const rows = (title: string, entries: any[], row: (entry: any) => string) =>
    `<details><summary>${title}: ${entries.length}</summary>` +
    list(entries.slice(0, 50).map(entry => `<li>${row(entry)}</li>`)) +
    (entries.length > 50 ? '<p class="hint">Showing the first 50 entries.</p>' : '') + '</details>';
  return `<dl class="stats"><dt>functions</dt><dd>${graph.functions}</dd>` +
    `<dt>call edges</dt><dd>${graph.calls}</dd>` +
    `<dt>dispatch candidates</dt><dd>${graph.hierarchy_edges}</dd></dl>` +
    '<p class="hint">Coverage: indexed workspace. External callers and runtime dispatch remain unknown.</p>' +
    rows("Functions", graph.nodes, node =>
      goto(node.file, node.line ?? 1, 1, node.name)) +
    rows("Calls", graph.edges, edge =>
      `${escapeHtml(String(names.get(edge.from)))} → ${escapeHtml(String(names.get(edge.to)))} ` +
      `(${escapeHtml(edge.confidence)}, ${escapeHtml(edge.origin)}) ` +
      goto(edge.site.file, edge.site.line ?? 1, edge.site.column ?? 1)) +
    rows("Unresolved calls", graph.unresolved, call =>
      `${escapeHtml(call.name)} — ` + goto(call.site.file, call.site.line ?? 1, call.site.column ?? 1)) +
    rows("File-scope calls", graph.file_scope, call =>
      `${escapeHtml(call.name)} — ` + goto(call.site.file, call.site.line ?? 1, call.site.column ?? 1)) +
    rows("Coverage gaps", graph.coverage.gaps, gap =>
      `${escapeHtml(gap.file)}: ${escapeHtml(gap.reason ?? gap.kind)}`);
}

/**
 * What the refactoring deliberately did not touch.
 *
 * Grouped and capped. Renaming a YAML key called `path` in a repository with GitHub
 * workflows reports every comment and string in every language that contains the word
 * — twelve thousand of them in `psf/requests`. Rendered one to a list item that is
 * twelve thousand DOM nodes, and read as "the rename failed" instead of "the rename
 * worked and here is a very long footnote".
 *
 * The count is never rounded down or hidden: a summary that under-reports is worse
 * than a list that is too long.
 */
const WARNINGS_SHOWN = 25;

function renderWarnings(warnings: any[]): string {
  if (!warnings.length) return "";

  const byKind = new Map<string, any[]>();
  for (const w of warnings) {
    const kind = w.kind ?? "other";
    if (!byKind.has(kind)) byKind.set(kind, []);
    byKind.get(kind)!.push(w);
  }

  const explain: Record<string, string> = {
    "textual-occurrence":
      "the name appears in a string or comment, where nothing can prove it is a use",
    "weakly-resolved": "the reference resolved too weakly to rewrite",
    "incomplete-facts":
      "part of the file did not reach the index, so uses hidden there were not seen",
  };

  const sections = [...byKind.entries()].map(([kind, all]) => {
    const shown = all.slice(0, WARNINGS_SHOWN);
    const rest = all.length - shown.length;
    return (
      `<p class="count">${all.length} × ${escapeHtml(kind)}` +
      (explain[kind] ? ` <span class="dim">— ${escapeHtml(explain[kind])}</span>` : "") +
      `</p>` +
      list(
        shown.map(
          (w) =>
            `<li>${goto(w.file ?? "", w.line ?? 1, w.col ?? 1)}` +
            `<span class="hit-meta dim">${escapeHtml(w.detail ?? "")}</span></li>`,
        ),
      ) +
      (rest ? `<p class="hint">and ${rest} more, not listed.</p>` : "")
    );
  });

  return (
    `<p class="warn">Left alone — the change is complete, these are what it could not ` +
    `prove were uses:</p>` +
    sections.join("")
  );
}

function renderStats(s: any): string {
  return (
    `<dl class="stats">
       <dt>files</dt><dd>${s.files}</dd>
       <dt>symbols</dt><dd>${s.symbols}</dd>
       <dt>references</dt><dd>${s.references}</dd>
     </dl>` +
    list(
      s.languages.map(
        ([name, n]: [string, number]) =>
          `<li><span class="chip">${escapeHtml(name)}</span> <span class="dim">${n} file${
            n === 1 ? "" : "s"
          }</span></li>`,
      ),
    ) +
    (s.unparsed?.length
      ? `<p class="warn">${s.unparsed.length} file(s) did not parse, so references in them are not counted.</p>`
      : "") +
    (s.unsupported?.length
      ? `<p class="warn">${s.unsupported.length} file(s) left out: this build has no grammar for them.</p>`
      : "")
  );
}

/**
 * The capability matrix.
 *
 * Each language arrives as a `[name, support]` pair — the shape `Vec<(&str, Support)>`
 * serialises to — and `support` is `{support: "yes"}` or a tagged variant carrying
 * `because`. That reason is the interesting half: "not applicable" and "refused" are
 * different claims, and the sentence explaining which is why the matrix is generated
 * from the code and not written by hand. An earlier version of this reader
 * expected objects with a `language` key and rendered fifteen chips reading
 * "undefined" per row.
 */
function renderCapabilities(matrix: any): string {
  const rows: any[] = Array.isArray(matrix) ? matrix : (matrix.rows ?? []);
  if (!rows.length) return `<pre class="raw">${escapeHtml(JSON.stringify(matrix, null, 2))}</pre>`;

  const chipFor = (entry: any): string => {
    // `["rust", {support: "yes"}]`, or a bare string in the simplest shape.
    const [language, support] = Array.isArray(entry) ? entry : [entry, { support: "yes" }];
    const kind = typeof support === "string" ? support : (support?.support ?? "yes");
    const because = typeof support === "object" ? support?.because : undefined;
    const state = kind === "yes" ? "yes" : "no";
    const title = because
      ? `${kind.replace(/-/g, " ")}: ${because}`
      : kind.replace(/-/g, " ");
    return (
      `<span class="chip ${state}" title="${escapeHtml(title)}">${escapeHtml(String(language))}` +
      (kind === "yes" ? "" : ` <span class="dim">${kind === "not-applicable" ? "n/a" : "—"}</span>`) +
      `</span>`
    );
  };

  return rows
    .map((row: any) => {
      const languages: any[] = row.languages ?? row.supported ?? [];
      const supported = languages.filter((l) => {
        const support = Array.isArray(l) ? l[1] : null;
        return (typeof support === "string" ? support : support?.support) === "yes";
      }).length;
      return (
        `<p class="count">${escapeHtml(row.capability ?? row.name ?? "")} ` +
        `<span class="dim">${supported}/${languages.length}` +
        (row.command ? ` · ${escapeHtml(row.command)}` : "") +
        `</span></p>` +
        `<p class="chips">${languages.map(chipFor).join("")}</p>`
      );
    })
    .join("");
}

/** The same words the terminal prints for a definition's role. */
const ROLE: Record<string, string> = {
  primary: "definition",
  "same-entity": "also declared here",
  implementation: "implementation",
};

function renderDefinitions(value: any): string {
  const found: any[] = value.definitions ?? [];
  if (!found.length) return `<p class="hint">Nothing is defined at that position.</p>`;
  return (
    count(found.length, "definition") +
    list(
      found.map(
        (d) =>
          `<li>${goto(d.location.file, d.location.line, d.location.col)}` +
          ` <span class="chip">${escapeHtml(d.kind ?? "")}</span>` +
          ` <span class="dim">${escapeHtml(ROLE[d.role] ?? d.role ?? "")}</span></li>`,
      ),
    )
  );
}

function renderUsages(value: any): string {
  const here: any[] = value.usages ?? [];
  const elsewhere: any[] = value.same_name_elsewhere ?? [];
  // Two lines per hit: where, then how sure and inside what. On one line the three
  // wrap into each other and a location breaks across a line boundary.
  const one = (u: any) =>
    `<li class="hit">${goto(u.location.file, u.location.line, u.location.col)}` +
    `<span class="hit-meta"><span class="tier ${escapeHtml(u.confidence)}">` +
    `${escapeHtml(u.confidence)}</span>` +
    (u.within ? ` <span class="dim">in ${escapeHtml(u.within)}</span>` : "") +
    `</span></li>`;
  return (
    count(here.length, "use") +
    list(here.map(one)) +
    (elsewhere.length
      ? `<p class="warn">${elsewhere.length} occurrence(s) share the name but resolved
          elsewhere or not at all. They are not uses of this symbol.</p>` +
        list(elsewhere.map(one))
      : "")
  );
}

function renderReferences(refs: any[]): string {
  if (!refs.length) return `<p class="hint">No references resolve to that symbol.</p>`;
  return (
    count(refs.length, "reference") +
    list(
      refs.map(
        (r) =>
          `<li class="hit">${goto(r.path, r.line, r.col)}` +
          `<span class="hit-meta"><span class="tier ${escapeHtml(r.confidence)}">` +
          `${escapeHtml(r.confidence)}</span></span></li>`,
      ),
    )
  );
}

function renderUnused(dead: any[]): string {
  if (!dead.length) return `<p class="hint">Everything here is reachable.</p>`;
  const internal = dead.filter((d) => !d.exported);
  return (
    `<p class="count">${dead.length} with no detected use, ${internal.length} of them unexported</p>` +
    list(
      dead
        .slice(0, 120)
        .map(
          (d) =>
            `<li><span class="chip">${escapeHtml(d.kind)}</span> <strong>${escapeHtml(
              d.name,
            )}</strong> <span class="dim">${escapeHtml(d.path)}</span>` +
            (d.exported ? ` <span class="tier name-only">exported</span>` : "") +
            `</li>`,
        ),
    ) +
    `<p class="hint">An exported symbol nothing here uses may be a public API and not
      dead code — which it is, is not the tool's call.</p>`
  );
}

function renderDuplicates(classes: any[]): string {
  if (!classes.length) return `<p class="hint">No duplication at this threshold.</p>`;
  return classes
    .slice(0, 25)
    .map(
      (c) =>
        `<p class="count">${c.instances.length} copies, ${c.tokens} tokens each, ${escapeHtml(c.relation)}</p>` +
        (c.apart?.length
          ? `<p class="hint">The copies read different definitions of ${escapeHtml(c.apart.join(", "))}.</p>`
          : "") +
        list(
          c.instances.map(
            (i: any) =>
              `<li>${goto(i.file, i.start_line, 1, `${i.file}:${i.start_line}-${i.end_line}`)}</li>`,
          ),
        ),
    )
    .join("");
}

function renderEntrypoints(found: any[]): string {
  if (!found.length) {
    return `<p class="warn">No entry points at all. Everything unexported will read as dead.</p>`;
  }
  const byKind = new Map<string, any[]>();
  for (const e of found) {
    if (!byKind.has(e.kind)) byKind.set(e.kind, []);
    byKind.get(e.kind)!.push(e);
  }
  return [...byKind.entries()]
    .map(
      ([kind, entries]) =>
        `<p class="count">${escapeHtml(kind)} <span class="dim">${entries.length}</span></p>` +
        list(
          entries.map(
            (e: any) =>
              `<li>${goto(e.path, e.line, 1, e.name)} <span class="dim">${escapeHtml(
                e.path,
              )}</span></li>`,
          ),
        ),
    )
    .join("");
}

/** A file outline. The symbols carry a position but not a path: it is the open file. */
function renderSymbols(symbols: any[], path: string): string {
  if (!symbols.length) return `<p class="hint">Nothing is defined in this file.</p>`;
  return (
    count(symbols.length, "definition") +
    list(
      symbols.map(
        (s) =>
          `<li><span class="chip">${escapeHtml(s.kind)}</span> ` +
          goto(path, s.line, s.col, s.name) +
          (s.exported ? ` <span class="tier name-only">exported</span>` : "") +
          `</li>`,
      ),
    )
  );
}

/**
 * Render whatever came back.
 *
 * `path` is the open file, used where an answer gives a position without repeating
 * which file it is in. `empty` is what the caller wants said when the answer is an
 * empty list — the one shape that cannot say anything about itself.
 */
export function render(value: any, path: string, empty?: string): string {
  if (value === null || value === undefined) return "";

  if (Array.isArray(value)) {
    if (!value.length) {
      return `<p class="hint">${escapeHtml(empty ?? "Nothing to report.")}</p>`;
    }
    const first = value[0];
    if ("confidence" in first && "path" in first) return renderReferences(value);
    if ("exported" in first && "kind" in first && "path" in first) return renderUnused(value);
    if ("instances" in first) return renderDuplicates(value);
    if ("kind" in first && "line" in first && "path" in first) return renderEntrypoints(value);
    if ("kind" in first && "line" in first && "col" in first) return renderSymbols(value, path);
    if ("capability" in first || "languages" in first) return renderCapabilities(value);
    if ("name" in first && "describes" in first) {
      return (
        count(value.length, "transformation applies", "transformations apply") +
        list(
          value.map(
            (r: any) =>
              `<li><strong>${escapeHtml(r.name)}</strong> <span class="dim">${escapeHtml(
                r.describes,
              )}</span></li>`,
          ),
        )
      );
    }
    return `<pre class="raw">${escapeHtml(JSON.stringify(value, null, 2))}</pre>`;
  }

  if ("files" in value && Array.isArray(value.files) && "warnings" in value) {
    return renderApplied(value);
  }
  if ("tree" in value) {
    return `<pre class="tree">${escapeHtml(value.tree)}</pre>`;
  }
  if ("definitions" in value) return renderDefinitions(value);
  if ("usages" in value) return renderUsages(value);
  if ("symbols" in value && "references" in value && "languages" in value) {
    return renderStats(value);
  }
  if ("functions" in value && "edges" in value) {
    return renderGraph(value);
  }
  if ("rows" in value || "capability" in value) return renderCapabilities(value);

  return `<pre class="raw">${escapeHtml(JSON.stringify(value, null, 2))}</pre>`;
}
