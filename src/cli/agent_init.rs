use std::path::{Path, PathBuf};

use clap::Args;

use crate::config::{Config, init_bmo_dir};
use crate::db::{Repository, open_db};
use crate::model::{IssueFilter, IssueFilterOrder, Kind, Status};
use crate::output::{BoardColumns, OutputMode, make_printer};
use crate::planner::dag::{Dag, find_ready};
use crate::planner::topo::topological_levels;

#[derive(Args)]
pub struct AgentInitArgs {}

pub const CHEAT_SHEET: &str = r#"## BMO Quick Reference

### Claiming & Working Issues
  bmo claim BMO-N [--assignee <name>]  # atomically claim a ticket (exits 4 if already claimed)
  bmo show  BMO-N --json               # full details + comments
  bmo file conflicts BMO-N --json      # check for file overlaps with other in-progress work
  bmo comment add BMO-N --body "..."   # record findings, decisions, handoffs
  bmo move  BMO-N --status review      # advance status
  bmo close BMO-N                      # mark done

### Planning & Discovery
  bmo agent-init --json                # refresh board state (run once per session)
  bmo next --json                      # work-ready issues (no unresolved blockers)
  bmo plan --phase 1 --json            # all issues in phase 1 (iterate phases 1..N)
  bmo board --json                     # full kanban overview
  bmo link add BMO-N blocks BMO-M --json # declare a dependency between issues
  bmo file add BMO-N <PATH> --json # add a file to an issue

### Working Within an Epic (--parent takes BMO-N or N; matches descendants at any depth)
  bmo create --title "..." --parent BMO-E --json  # create a sub-issue of epic BMO-E
  bmo list --parent BMO-E --json                  # every issue under the epic, at any depth
  bmo next --parent BMO-E --json                  # work-ready issues under the epic
  bmo plan --parent BMO-E --phase 1 --json        # phase 1 of the epic's plan, including outside blockers

### JSON Parsing
  bmo next --json | jq '.data[] | {id: .id, title: .title}'
  bmo comment list BMO-N --json | jq '.data[] | select(.body | startswith("HANDOFF:")) | .body'

### Comment Tags (prefix every agent comment with the appropriate tag)
  BLOCKER:    — work cannot proceed without resolution (anyone)
  CONCERN:    — should be addressed, not a hard stop (reviewers)
  SUGGESTION: — optional improvement (reviewers)
  APPROVED:   — review complete, change accepted (reviewers)
  BUG:        — defect found; include reproduction steps (anyone)
  VERIFIED:   — acceptance criteria confirmed passing (whoever ran the checks)
  FINDING:    — information discovered while working (implementers)
  DECISION:   — approach chosen and rationale (implementers)
  HANDOFF:    — work complete, context for the next agent (anyone)"#;

/// Resolve where to bootstrap/find the bmo project for `agent-init`.
///
/// If an explicit `--db`/`BMO_DB` path is given, the project is initialized at
/// that exact file path instead of the CWD, creating the parent directory if
/// needed. Otherwise falls back to the existing CWD-based behavior.
fn resolve_bmo_paths(db: Option<&str>) -> anyhow::Result<(PathBuf, PathBuf)> {
    match db {
        Some(path) => {
            let db_path = PathBuf::from(path);
            let dir = db_path
                .parent()
                .map(Path::to_path_buf)
                .unwrap_or_else(|| PathBuf::from("."));
            std::fs::create_dir_all(&dir)?;
            Ok((dir, db_path))
        }
        None => {
            let bmo_dir = init_bmo_dir()?;
            let db_path = bmo_dir.join("issues.db");
            Ok((bmo_dir, db_path))
        }
    }
}

pub fn run(_args: &AgentInitArgs, json: bool, db: Option<String>) -> anyhow::Result<()> {
    // ── Collect phase: run all sub-operations, fail fast on error ────────────

    // 1. init
    let (bmo_dir, db_path) = resolve_bmo_paths(db.as_deref())?;
    let already_existed = db_path.exists();
    let repo = open_db(&db_path)?;

    // 2. config
    let config = Config::load(&bmo_dir)?;

    // 3. board — active issues (non-done) + most recent 10 done
    let active_issues = repo.list_issues(IssueFilter::default())?;
    let done_issues = repo.list_issues(IssueFilter {
        status: Some(vec![Status::Done]),
        order_by: IssueFilterOrder::SrtIdDesc,
        limit: Some(10),
        ..Default::default()
    })?;

    // Most recent epic across all statuses
    let recent_epic = repo
        .list_issues(IssueFilter {
            include_done: true,
            kind: Some(vec![Kind::Epic]),
            order_by: IssueFilterOrder::SrtIdDesc,
            limit: Some(1),
            ..Default::default()
        })?
        .into_iter()
        .next();

    let board = BoardColumns {
        backlog: active_issues
            .iter()
            .filter(|i| i.status == Status::Backlog)
            .cloned()
            .collect(),
        todo: active_issues
            .iter()
            .filter(|i| i.status == Status::Todo)
            .cloned()
            .collect(),
        in_progress: active_issues
            .iter()
            .filter(|i| i.status == Status::InProgress)
            .cloned()
            .collect(),
        review: active_issues
            .iter()
            .filter(|i| i.status == Status::Review)
            .cloned()
            .collect(),
        done: done_issues,
    };

    // 4. next (unblocked, work-ready issues)
    let all_issues_for_next = repo.list_issues(IssueFilter::default())?;
    let all_relations = repo.list_all_relations()?;
    let dag = Dag::build(&all_issues_for_next, &all_relations);
    topological_levels(&dag)?;
    let next: Vec<_> = find_ready(&dag).into_iter().take(10).cloned().collect();

    // 5. stats
    let stats = repo.get_stats()?;

    // ── Emit phase: all data collected, now produce output ───────────────────

    if json {
        let data = serde_json::json!({
            "init": {
                "db_path": db_path.to_string_lossy(),
                "already_existed": already_existed,
            },
            "config": {
                "project_name": config.project_name,
                "default_assignee": config.default_assignee,
                "web_port": config.web_port(),
                "web_host": config.web_host(),
            },
            "recent_epic": recent_epic,
            "board": board,
            "next": next,
            "stats": stats,
        });
        let envelope = serde_json::json!({
            "ok": true,
            "data": data,
            "message": "Session initialized.",
            "cheat_sheet": CHEAT_SHEET,
        });
        println!("{}", serde_json::to_string_pretty(&envelope)?);
    } else {
        let printer = make_printer(OutputMode::Human);

        // init section
        println!("=== init ===");
        if already_existed {
            println!("Already initialized — database at {}", db_path.display());
        } else {
            println!("Initialized bmo project at {}", db_path.display());
        }
        println!();

        // config section
        println!("=== config ===");
        println!(
            "project_name     = {}",
            config.project_name.as_deref().unwrap_or("(not set)")
        );
        println!(
            "default_assignee = {}",
            config.default_assignee.as_deref().unwrap_or("(not set)")
        );
        println!("web_port         = {}", config.web_port());
        println!("web_host         = {}", config.web_host());
        println!();

        // recent epic section
        println!("=== recent epic ===");
        if let Some(ref epic) = recent_epic {
            printer.print_issue_list(std::slice::from_ref(epic));
        } else {
            println!("(none)");
        }
        println!();

        // board section
        println!("=== board ===");
        printer.print_board(&board);
        println!();

        // next section
        println!("=== next ===");
        printer.print_issue_list(&next);
        println!();

        // stats section
        println!("=== stats ===");
        printer.print_stats(&stats);
        println!();

        // cheat sheet
        println!("=== cheat sheet ===");
        println!("{CHEAT_SHEET}");
    }

    Ok(())
}

/// Run agent-init against an explicit bmo_dir path.
/// Used in tests to avoid mutating CWD and in the test helper below.
fn run_with_dir_inner(bmo_dir: &std::path::Path, json: bool) -> anyhow::Result<()> {
    let db_path = bmo_dir.join("issues.db");
    let already_existed = db_path.exists();
    let repo = open_db(&db_path)?;

    let config = Config::load(bmo_dir)?;

    let active_issues = repo.list_issues(IssueFilter::default())?;
    let done_issues = repo.list_issues(IssueFilter {
        status: Some(vec![Status::Done]),
        order_by: IssueFilterOrder::SrtIdDesc,
        limit: Some(10),
        ..Default::default()
    })?;

    let recent_epic = repo
        .list_issues(IssueFilter {
            include_done: true,
            kind: Some(vec![Kind::Epic]),
            order_by: IssueFilterOrder::SrtIdDesc,
            limit: Some(1),
            ..Default::default()
        })?
        .into_iter()
        .next();

    let board = BoardColumns {
        backlog: active_issues
            .iter()
            .filter(|i| i.status == Status::Backlog)
            .cloned()
            .collect(),
        todo: active_issues
            .iter()
            .filter(|i| i.status == Status::Todo)
            .cloned()
            .collect(),
        in_progress: active_issues
            .iter()
            .filter(|i| i.status == Status::InProgress)
            .cloned()
            .collect(),
        review: active_issues
            .iter()
            .filter(|i| i.status == Status::Review)
            .cloned()
            .collect(),
        done: done_issues,
    };

    let all_issues_for_next = repo.list_issues(IssueFilter::default())?;
    let all_relations = repo.list_all_relations()?;
    let dag = Dag::build(&all_issues_for_next, &all_relations);
    topological_levels(&dag)?;
    let next: Vec<_> = find_ready(&dag).into_iter().take(10).cloned().collect();

    let stats = repo.get_stats()?;

    if json {
        let data = serde_json::json!({
            "init": {
                "db_path": db_path.to_string_lossy(),
                "already_existed": already_existed,
            },
            "config": {
                "project_name": config.project_name,
                "default_assignee": config.default_assignee,
                "web_port": config.web_port(),
                "web_host": config.web_host(),
            },
            "recent_epic": recent_epic,
            "board": board,
            "next": next,
            "stats": stats,
        });
        let envelope = serde_json::json!({
            "ok": true,
            "data": data,
            "message": "Session initialized.",
            "cheat_sheet": CHEAT_SHEET,
        });
        println!("{}", serde_json::to_string_pretty(&envelope)?);
    } else {
        let printer = make_printer(OutputMode::Human);

        println!("=== init ===");
        if already_existed {
            println!("Already initialized — database at {}", db_path.display());
        } else {
            println!("Initialized bmo project at {}", db_path.display());
        }
        println!();

        println!("=== config ===");
        println!(
            "project_name     = {}",
            config.project_name.as_deref().unwrap_or("(not set)")
        );
        println!(
            "default_assignee = {}",
            config.default_assignee.as_deref().unwrap_or("(not set)")
        );
        println!("web_port         = {}", config.web_port());
        println!("web_host         = {}", config.web_host());
        println!();

        println!("=== recent epic ===");
        if let Some(ref epic) = recent_epic {
            printer.print_issue_list(std::slice::from_ref(epic));
        } else {
            println!("(none)");
        }
        println!();

        println!("=== board ===");
        printer.print_board(&board);
        println!();

        println!("=== next ===");
        printer.print_issue_list(&next);
        println!();

        println!("=== stats ===");
        printer.print_stats(&stats);
        println!();

        println!("=== cheat sheet ===");
        println!("{CHEAT_SHEET}");
    }

    Ok(())
}

#[cfg(test)]
mod tests {
    use super::*;

    fn setup_bmo_dir() -> tempfile::TempDir {
        let tmp = tempfile::tempdir().unwrap();
        let bmo_dir = tmp.path().join(".bmo");
        std::fs::create_dir_all(&bmo_dir).unwrap();
        // Initialize the database
        let db_path = bmo_dir.join("issues.db");
        open_db(&db_path).unwrap();
        tmp
    }

    #[test]
    fn cheat_sheet_is_non_empty() {
        assert!(!CHEAT_SHEET.is_empty());
        assert!(CHEAT_SHEET.contains("bmo agent-init"));
        assert!(CHEAT_SHEET.contains("bmo claim"));
        assert!(CHEAT_SHEET.contains("bmo next --parent BMO-E"));
        assert!(CHEAT_SHEET.contains("bmo create --title \"...\" --parent BMO-E"));
        assert!(CHEAT_SHEET.contains("HANDOFF:"));
    }

    /// bmo serves any agent team, so the cheat sheet describes comment tags by
    /// generic roles. Team-specific names such as "staff-engineer" go stale when
    /// a team renames its agents, and stale names mislead every agent session.
    #[test]
    fn cheat_sheet_names_no_team_specific_roles() {
        for suffix in [
            "-engineer",
            "-architect",
            "-reviewer",
            "-designer",
            "-manager",
        ] {
            assert!(
                !CHEAT_SHEET.contains(suffix),
                "cheat sheet names a team-specific role ending in {suffix}"
            );
        }
    }

    #[test]
    fn json_output_does_not_error() {
        let tmp = setup_bmo_dir();
        let bmo_dir = tmp.path().join(".bmo");
        run_with_dir_inner(&bmo_dir, true).unwrap();
    }

    #[test]
    fn human_output_does_not_error() {
        let tmp = setup_bmo_dir();
        let bmo_dir = tmp.path().join(".bmo");
        run_with_dir_inner(&bmo_dir, false).unwrap();
    }
}
