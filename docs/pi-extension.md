# bmo + pi-code Integration

[pi-code](https://pi.dev) is an AI coding agent that runs in the terminal. The `pi-bmo`
extension integrates bmo natively into pi, replacing raw shell commands with typed tools
the LLM can call directly and adding board-state awareness to every session.

## What the Extension Provides

| Feature | Description |
|---------|-------------|
| **`bmo_*` tools** | Typed wrappers for the bmo commands an agent needs — the LLM calls structured tools instead of constructing shell strings |
| **Context injection** | Each time you send a prompt, the current board counts and next work-ready issues are silently added to the context — no extra tool call needed |
| **Status widget** | Compact board counts (`bmo  3 backlog  2 todo  1 in-progress`) displayed above the pi editor, updated after every turn |
| **Slash commands** | `/bmo-board`, `/bmo-ls`, `/bmo-show`, `/bmo-next`, `/bmo-plan`, `/bmo-stats`, `/bmo-init`, `/bmo-widget` |

### Available Tools

| Tool | Equivalent bmo command |
|------|------------------------|
| `bmo_init` | `bmo init [--name]` |
| `bmo_agent_init` | `bmo agent-init` |
| `bmo_board` | `bmo board [--label] [--priority] [--assignee] [--parent]` |
| `bmo_plan` | `bmo plan [--phase N] [--parent] [--assignee] [--no-links]` |
| `bmo_next` | `bmo next [--assignee] [--parent] [--limit]` |
| `bmo_show` | `bmo show <id>` |
| `bmo_list` | `bmo list [--status] [--priority] [--kind] [--label] [--assignee] [--parent] [--search] [--sort] [--limit] [--include-done] [--all]` |
| `bmo_create` | `bmo create -t ... [-d] [-s] [-p] [-k] [-a] [--parent] [-l] [-f ...]` |
| `bmo_edit` | `bmo edit <id> ...` |
| `bmo_move` | `bmo move <id> -s ...` |
| `bmo_claim` | `bmo claim <id> [--assignee]` |
| `bmo_close` | `bmo close <id>` |
| `bmo_reopen` | `bmo reopen <id>` |
| `bmo_comment` | `bmo comment add/list` |
| `bmo_link` | `bmo link add/list/remove` |
| `bmo_file` | `bmo file add/rm/list/conflicts` |
| `bmo_label` | `bmo label add/rm/list/delete` |
| `bmo_graph` | `bmo graph <id>` |
| `bmo_stats` | `bmo stats` |

Every tool runs bmo with `--json` and passes bmo's JSON response to the LLM. If bmo
reports `"ok": false`, the tool call is marked as failed.

The extension leaves out commands meant for people rather than agents: `web`, `export`,
`import`, `truncate`, `config` and `delete`. It also leaves out `log`, because bmo does
not record issue activity yet.

The extension discovers the bmo project the same way the CLI does — by walking up from the
current working directory looking for `.bmo/issues.db`. No configuration needed.

## Installation

> **Prerequisite:** The `bmo` binary must already be installed and on your PATH before
> the extension will work. See [Requirements](#requirements) below.

Install the extension into pi's global configuration:

```bash
pi install git:github.com/erewok/pi-bmo
```

To try it without making it permanent:

```bash
pi -e git:github.com/erewok/pi-bmo
```

To update it later, run `pi update git:github.com/erewok/pi-bmo` (or
`pi update --extensions` for all packages), then `/reload` in pi. Plain `pi update`
updates only pi itself.

See the [pi-bmo repo](https://github.com/erewok/pi-bmo) for full installation,
update, and local development instructions.

## Dev-Team Extension

A companion extension, [pi-bmo-agents](https://github.com/erewok/bmo-agent-setup),
builds on `pi-bmo` to provide a full AI software development team that plans and
executes work through bmo. Install both:

```bash
pi install git:github.com/erewok/pi-bmo
pi install git:github.com/erewok/bmo-agent-setup
```

`pi-bmo-agents` provides a `subagent` tool, a set of agents (`staff-architect`,
`staff-reviewer`, `project-manager`, `senior-engineer`, `ux-designer`, `code-quality`,
`documentation-writer` and `distributed-systems-expert`), and orchestration skills such
as `pi-bmo-dev-team`. See the [bmo-agent-setup repo](https://github.com/erewok/bmo-agent-setup)
for the current list.

### How the dev-team uses bmo

The dev-team workflow is built around bmo's dependency graph and parallel execution
model. A typical Medium-complexity feature looks like this:

1. **Staff architect** explores the codebase and writes a TDD in `docs/tdd/`
2. **Project manager** decomposes the TDD into bmo issues with phases, dependencies,
   and file attachments — calling `bmo_create` (with each issue's `files`) and `bmo_link`
3. **Senior engineers** run in parallel within each phase. The orchestrator claims each
   issue for its engineer with `bmo_claim`, and the engineer moves it to `review` with
   `bmo_move` on completion
4. **Verification gate:** the orchestrator runs the project's build and test command
   for the phase before any review starts
5. **Code quality** reviews readability across the whole phase diff
6. **Staff reviewer** reviews architecture, security, operations, performance, and
   testing, and posts findings as `bmo_comment` calls — blockers prevent the issue
   from closing
7. **Orchestrator** confirms the `staff-reviewer` comment exists, then closes each issue
   with `bmo_close`. If review found blockers, it moves the issue back to `todo` and
   assigns a new engineer

Because bmo file attachments scope each issue to specific files, the orchestrator can
detect collisions before spawning parallel agents and serialize any conflicting work.
`bmo_claim` and `bmo_file` with `action=conflicts` both report files an issue shares
with other in-progress issues.

## Requirements

- **[bmo](https://github.com/erewok/bmo) 0.10 or later**, installed and available on your shell's `$PATH`
- **[pi-code](https://pi.dev) 1.x**, published on npm as `@earendil-works/pi-coding-agent`.
  The older `@mariozechner/pi-coding-agent` package is deprecated, and the extension does
  not load in it.

The extension has no additional TypeScript/npm runtime dependencies.

### Installing the bmo binary

`pi install` only installs the TypeScript extension — it does **not** install the `bmo`
binary for you. The extension calls `bmo` directly using Node's `execFile`, so the binary
must be on the PATH that pi inherits when it starts.

```bash
# From crates.io
cargo install bmo

# Or from source (inside the bmo repo)
cargo install --path . --locked
```

Verify with `which bmo`. If that prints nothing, the binary is not on PATH.

### PATH and shell environments

On macOS, `~/.cargo/bin` is added to `$PATH` by Cargo's installer and is available in
terminal shells. However, if you launch pi from a GUI launcher (Spotlight, Alfred, a
menu-bar app, etc.), the process may inherit a minimal `PATH` that does not include
`~/.cargo/bin`. The safest fix is to start pi from a terminal session where `which bmo`
works. If you must launch pi another way, add `~/.cargo/bin` to `/etc/paths` or to your
shell's login profile (`~/.zprofile` for zsh, `~/.bash_profile` for bash).

### What happens if bmo is missing

The extension will show a warning notification at session start if `bmo` cannot be found.
Every `bmo_*` tool call will also return a descriptive error rather than failing silently,
but the LLM will not be able to perform any issue-tracking operations until the binary is
installed and accessible.
