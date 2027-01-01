//! Build script: bakes the short git commit SHA into the binary as
//! `KEHRKRAFT_GIT_SHA` (exposed as `kehrkraft::GIT_SHA`, next to the version
//! from Cargo.toml). The footer of every HTML page and of the PDF names both,
//! so a deployed instance can be matched to the commit it was built from.
//!
//! `KEHRKRAFT_GIT_SHA` in the environment wins (the container build passes
//! the commit in as a build argument, because `.dockerignore` excludes
//! `.git`); otherwise `git rev-parse` is asked, and "unknown" is used when
//! neither is available (e.g. building from an exported tarball).

use std::process::Command;

fn main() {
    println!("cargo:rerun-if-env-changed=KEHRKRAFT_GIT_SHA");
    println!("cargo:rerun-if-changed=.git/HEAD");
    // Follow a symbolic HEAD ("ref: refs/heads/main") so commits on the
    // branch trigger a rebuild of the crate that embeds the SHA too.
    if let Ok(head) = std::fs::read_to_string(".git/HEAD") {
        if let Some(reference) = head.trim().strip_prefix("ref:") {
            println!("cargo:rerun-if-changed=.git/{}", reference.trim());
        }
    }

    let sha = std::env::var("KEHRKRAFT_GIT_SHA")
        .ok()
        .filter(|sha| !sha.trim().is_empty())
        .or_else(git_sha)
        .unwrap_or_else(|| "unknown".to_string());
    println!("cargo:rustc-env=KEHRKRAFT_GIT_SHA={}", short(&sha));
}

/// Ask git for the checked-out commit, when this is a git checkout.
fn git_sha() -> Option<String> {
    let output = Command::new("git")
        .args(["rev-parse", "HEAD"])
        .output()
        .ok()?;
    if !output.status.success() {
        return None;
    }
    let sha = String::from_utf8(output.stdout).ok()?;
    let sha = sha.trim();
    (!sha.is_empty()).then(|| sha.to_string())
}

/// Abbreviate a full commit SHA to seven characters (git's default short
/// form); anything that is not a full hex SHA (e.g. "unknown") stays as is.
fn short(sha: &str) -> String {
    let sha = sha.trim();
    let looks_like_sha = sha.len() >= 7 && sha.bytes().all(|b| b.is_ascii_hexdigit());
    if looks_like_sha && sha.len() > 7 {
        sha[..7].to_string()
    } else {
        sha.to_string()
    }
}
