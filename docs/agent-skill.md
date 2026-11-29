# Give an agent a short guide to fr

Install this skill for refactoring, targeted code changes and Lean proof writing.
Its entry page selects the relevant reference so the model can read what its task needs.
For example, an agent asked to fix checkout should load the relevant guide when it needs it, rather than read every command first.

A skill is an instruction bundle an agent can read. It contains a short entry page and task-specific references.
Installing the bundle makes instructions available; it does not run commands or grant write permission by itself.
For a bug fix, the agent loads the editing reference when it reaches the edit, then the check reference before testing.
Skill text counts toward what the agent reads; comparisons must count that text too.

The portable [`fr` skill](../skills/fr/SKILL.md) routes to task-specific references.
Native release archives include the complete `skills/fr/` directory beside the binary.
Evaluation profiles and outcomes belong in the [roadmap](../PLAN.md#target-agents) and [evaluation index](evaluations.md).

## Install the handoff

This repository already exposes the shared bundle through [.claude/skills/fr](../.claude/skills/fr)
and [.agents/skills/fr](../.agents/skills/fr). Claude Code reads the first; Codex reads the second; OpenCode discovers both.
The entries are relative links to `skills/fr`, so instructions and examples have one maintained source.
Keep the links and their target when checking out the project. `fr` must still be on the agent's `PATH`.

Use the steps below to install the skill for other projects.
Put the matching `fr` binary on the agent's `PATH`. Run the copy commands from the source checkout
or unpacked release directory containing `skills/fr`. Choose the block for your agent.
Copy the whole directory so its internal references remain available.

For [Claude Code](https://code.claude.com/docs/en/skills):

```sh
mkdir -p "$HOME/.claude/skills/fr"
cp -R skills/fr/. "$HOME/.claude/skills/fr/"
```

For [Codex](https://learn.chatgpt.com/docs/build-skills):

```sh
mkdir -p "$HOME/.agents/skills/fr"
cp -R skills/fr/. "$HOME/.agents/skills/fr/"
```

For [OpenCode](https://docs.opencode.ai/docs/skills/):

```sh
mkdir -p "$HOME/.config/opencode/skills/fr"
cp -R skills/fr/. "$HOME/.config/opencode/skills/fr/"
```

OpenCode also discovers the Claude Code and Codex locations above. Install one copy visible to OpenCode to avoid duplicate names.
For a project-only installation, use `.claude/skills/fr/`, `.agents/skills/fr/` or `.opencode/skills/fr/`, respectively.
The source directory `skills/fr/` alone is not a documented discovery location for these agents.

Open a new local agent session and check that `fr` appears among its available skills.
In Claude Code, invoke `/fr`; in Codex, select it with `$fr` or `/skills`.
In OpenCode, ask the agent to load the `fr` skill with its skill tool.
Then ask it to find a known function using `fr project find NAME --signature` and explain the result.
Check the recorded tool call: listing a skill does not establish that the agent used `fr`.
Our [native discovery checks](https://github.com/e6qu/fun-refactor/actions/runs/39752380161) pass for all three applications on GitHub's Linux runners.
They check an absent skill, project installation, user installation and the repository's linked bundle in isolated settings.
Claude Code uses a local scripted response; no paid model or live credentials take part.
Discovery establishes that instructions are available. It does not establish that an agent chooses or follows them during an unfamiliar task.

Start with [your first checked change](../skills/fr/references/first-change.md).
It creates a small greeting program and test, finds the function and caller, previews a rename, runs the test and undoes the change.
The [introductory lesson check](https://github.com/e6qu/fun-refactor/actions/runs/39752380161) executes those commands against the pinned released `fr`.

Ordinary inspection and source history need only `fr`. Git actions need Git, and strict Lean verification needs the target project's Lean and Lake toolchain.

## Choose the task reference

The skill owns the concise agent instructions. Read only the relevant route:

| Task | Reference |
| --- | --- |
| Find code, callers and exact source | [Explore](../skills/fr/references/explore.md) |
| Rename or restructure | [Change](../skills/fr/references/change.md) |
| Edit an implementation or coordinate a batch | [Author](../skills/fr/references/author.md) |
| Apply a reviewed plan, check and deliver | [Workflow](../skills/fr/references/workflow.md) |
| Write or repair a proof | [Lean](../skills/fr/references/lean.md) |
| Recover an interrupted write | [Recovery](../skills/fr/references/recovery.md) |

For structured goal and action schemas, use the [workflow reference](agent-workflow-guide.md).
The skill stays portable: its internal links resolve within the copied bundle.
Repository maintenance follows [development instructions](development.md#working-on-a-shared-desktop), including the local guard and hosted checks.

## Use the Python runtime

The optional zero-dependency package mirrors the wire IR with typed Python values. It retains
intermediate reports locally, verifies identities and can store Merkle objects outside the project.

```sh
python3 -m venv .venv
.venv/bin/python -m pip install ./sdk/python
```

Read the [runtime guide](agent-runtime-sdk.md) for constructors and local guide completion. The
[context workspace](agent-context-workspace.md) explains transcript boundaries.

## Validate the skill

The checker executes every shell example in the skill against temporary projects. It substitutes
real handles and transaction IDs, checks stale-basis refusals, compiles authored Rust, builds the
Lean fixture and verifies patch application in a separate Git receiver.

```sh
python3 tools/check-agent-skill.py --fr target/debug/fr
cargo test --test agent_skill
```

Run the complete exercise on GitHub under the [development rules](development.md#working-on-a-shared-desktop).
The test also enforces size limits for the entrypoint, references and task routes. Historical agent
results and context measurements live in the [evaluation evidence guide](evaluations.md).
