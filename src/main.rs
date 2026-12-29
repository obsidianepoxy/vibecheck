//! vibecheck — a repo health check that talks like the timeline.
//!
//! Reads the git history of a directory, counts the usual smells, and prints
//! a verdict. No dependencies: everything comes from git and the filesystem.

use std::env;
use std::fs;
use std::path::{Path, PathBuf};
use std::process::Command;
use std::time::{SystemTime, UNIX_EPOCH};

const SKIP_DIRS: [&str; 8] = [".git", "node_modules", "target", "dist", "vendor", ".venv", "__pycache__", "build"];

fn git(repo: &Path, args: &[&str]) -> Option<String> {
    let out = Command::new("git")
        .arg("-C")
        .arg(repo)
        .args(args)
        .output()
        .ok()?;
    if !out.status.success() {
        return None;
    }
    Some(String::from_utf8_lossy(&out.stdout).trim().to_string())
}

fn now_secs() -> u64 {
    SystemTime::now()
        .duration_since(UNIX_EPOCH)
        .map(|d| d.as_secs())
        .unwrap_or(0)
}

fn walk(dir: &Path, out: &mut Vec<PathBuf>, depth: usize) {
    if depth > 8 {
        return;
    }
    let rd = match fs::read_dir(dir) {
        Ok(r) => r,
        Err(_) => return,
    };
    for entry in rd.flatten() {
        let path = entry.path();
        let name = entry.file_name().to_string_lossy().to_string();
        if SKIP_DIRS.contains(&name.as_str()) {
            continue;
        }
        if path.is_dir() {
            walk(&path, out, depth + 1);
        } else {
            out.push(path);
        }
    }
}

fn count_marks(text: &str) -> usize {
    text.lines()
        .filter(|l| l.contains("TODO") || l.contains("FIXME") || l.contains("XXX"))
        .count()
}

fn main() {
    let args: Vec<String> = env::args().skip(1).collect();
    let path = args.first().cloned().unwrap_or_else(|| ".".to_string());
    let repo = Path::new(&path);

    if git(repo, &["rev-parse", "--is-inside-work-tree"]).as_deref() != Some("true") {
        eprintln!("vibecheck: that is not a git repo, bestie. point me at one.");
        std::process::exit(1);
    }

    let commits: u64 = git(repo, &["rev-list", "--count", "HEAD"])
        .and_then(|s| s.parse().ok())
        .unwrap_or(0);
    let last_commit = git(repo, &["log", "-1", "--format=%cs"]).unwrap_or_else(|| "never".to_string());
    let dirty = git(repo, &["status", "--porcelain"]).map(|s| !s.is_empty()).unwrap_or(false);

    // branches + stale ones (no commit in 90 days)
    let branches: Vec<String> = git(repo, &["branch", "--format=%(refname:short)"])
        .map(|s| s.lines().map(|l| l.trim().to_string()).filter(|l| !l.is_empty()).collect())
        .unwrap_or_default();
    let cutoff = now_secs().saturating_sub(90 * 24 * 3600);
    let mut stale = 0usize;
    for b in &branches {
        if let Some(ts) = git(repo, &["log", "-1", "--format=%ct", b]).and_then(|s| s.parse::<u64>().ok()) {
            if ts < cutoff {
                stale += 1;
            }
        }
    }

    // files: TODOs and whether anything looks like a test
    let mut files: Vec<PathBuf> = Vec::new();
    walk(repo, &mut files, 0);
    let mut todos = 0usize;
    let mut has_tests = false;
    for f in &files {
        let name = f.file_name().map(|n| n.to_string_lossy().to_lowercase()).unwrap_or_default();
        if name.contains("test") || name.contains("spec") {
            has_tests = true;
        }
        let meta = match fs::metadata(f) {
            Ok(m) => m,
            Err(_) => continue,
        };
        if meta.len() > 400_000 {
            continue;
        }
        if let Ok(text) = fs::read_to_string(f) {
            todos += count_marks(&text);
        }
    }

    // churn over the last 30 days
    let churn = git(repo, &["log", "--since=30.days", "--numstat", "--format="]).unwrap_or_default();
    let churn_files = churn.lines().filter(|l| l.contains('\t')).count();

    // ---- score ----
    let mut score: i32 = 100;
    score -= std::cmp::min(todos as i32, 25);
    if !has_tests {
        score -= 15;
    }
    if stale > 0 {
        score -= std::cmp::min(stale as i32 * 5, 20);
    }
    if churn_files == 0 {
        score -= 15;
    }
    if dirty {
        score -= 5;
    }
    if commits < 3 {
        score -= 20;
    }
    let score = std::cmp::max(0, score);

    let (tier, verdict) = if score >= 85 {
        ("S", "ate. left no crumbs.")
    } else if score >= 70 {
        ("A", "solid. lowkey proud of you.")
    } else if score >= 50 {
        ("B", "mid, but salvageable.")
    } else if score >= 30 {
        ("C", "you're cooked. write a test.")
    } else {
        ("F", "delulu. this repo is not okay.")
    };

    // ---- output ----
    println!();
    println!("  vibecheck  {}", repo.display());
    println!("  {}", "-".repeat(46));
    println!("  {:14} {}", "commits", commits);
    println!("  {:14} {}", "last commit", last_commit);
    println!("  {:14} {}", "branches", format!("{} ({} stale)", branches.len(), stale));
    println!("  {:14} {}", "tests", if has_tests { "found" } else { "none" });
    println!("  {:14} {}", "todos", todos);
    println!("  {:14} {}", "churn 30d", format!("{} files", churn_files));
    println!("  {:14} {}", "dirty tree", if dirty { "yes" } else { "no" });
    println!("  {}", "-".repeat(46));

    // red flags
    let mut flags: Vec<String> = Vec::new();
    if !has_tests {
        flags.push("no tests in sight. not one.".to_string());
    }
    if todos > 10 {
        flags.push(format!("{} TODOs. that's not a plan, that's a graveyard.", todos));
    }
    if stale > 0 {
        flags.push(format!("{} branches haven't been touched in 3 months.", stale));
    }
    if churn_files == 0 {
        flags.push("nothing committed in 30 days. is it abandoned?".to_string());
    }
    if dirty {
        flags.push("uncommitted changes sitting there.".to_string());
    }
    if flags.is_empty() {
        println!("  red flags: none. actually impressive.");
    } else {
        println!("  red flags:");
        for f in &flags {
            println!("    - {}", f);
        }
    }

    println!();
    println!("  tier {}  ({} / 100)  {}", tier, score, verdict);
    println!();
}
