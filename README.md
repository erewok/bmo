# bmo

![bmo logo](https://raw.githubusercontent.com/erewok/bmo/main/assets/bmo-full.png)

![CI](https://github.com/erewok/bmo/actions/workflows/ci.yaml/badge.svg)
![crates.io](https://img.shields.io/crates/v/bmo)
![docs.rs](https://img.shields.io/docsrs/bmo)

`bmo` is a local-first command-line issue tracker backed by a single SQLite file, designed for use by both human developers and AI agents operating in a terminal. It requires no server, no network dependency, and no external services. Issues are identified by `BMO-N` IDs.

For an example of agents and skills that have been instructed to use `bmo` check out the [bmo-agent-setup project](https://github.com/erewok/bmo-agent-setup) (no need to run the program: the agents and skills are plain markdown files).

## Attribution

`bmo` was inspired by and adapted from [docket](https://github.com/ALT-F4-LLC/docket), an issue tracker for AI agents written by **ALT-F4-LLC**.

In addition, the code in this repository was written by repo contributors with significant contributions from [Claude Code](https://claude.ai/claude-code).

## Installation

**From crates.io (recommended):**

```bash
cargo install bmo
```

**From source:**

```bash
cargo install --path .
```

**Pre-built binaries:**

Download the latest binary for your platform from [GitHub Releases](https://github.com/erewok/bmo/releases).

## Quickstart

```bash
bmo init
bmo create --title "First issue" --priority medium --kind task
bmo list
bmo board
bmo web
```

Combine filters with comma-separated values; alternatively, repeat the flag for each value:

```bash
bmo ls --parent 1,2,3 -k epic,bug
```

This lists descendants of any of those parents whose kind is epic or bug.
See the [command reference](docs/commands.md#multi-value-options-and-filter-semantics)
for supported options and matching rules.

## pi-code Integration

If you use [pi-code](https://pi.dev), the `pi-bmo` extension integrates bmo natively
into pi. This extension adds typed `bmo_*` tools that the LLM calls directly, in addition to
a live board status widget, board state added to the context of every prompt, and
`/bmo-board` `/bmo-next` `/bmo-plan` slash commands (among others).

```bash
pi install git:github.com/erewok/pi-bmo
```

A companion pi-code extension, [pi-bmo-agents](https://github.com/erewok/bmo-agent-setup), adds a
full software development team of agents (staff-architect, staff-reviewer, project-manager,
senior-engineer, ux-designer, code-quality, and others) that plans and executes work through `bmo`.

```bash
pi install git:github.com/erewok/bmo-agent-setup
```

See [docs/pi-extension.md](docs/pi-extension.md) for the full integration guide.

## Documentation

- [docs/commands.md](docs/commands.md) — Complete command reference
- [docs/agents.md](docs/agents.md) — Integration guide for AI agents
- [docs/pi-extension.md](docs/pi-extension.md) — pi-code extension and dev-team suite
- [docs/web.md](docs/web.md) — Web interface
- [docs/data.md](docs/data.md) — Data storage and database location
- [docs/development.md](docs/development.md) — Building and running tests

## License

Apache-2.0. See [LICENSE](LICENSE) file.
