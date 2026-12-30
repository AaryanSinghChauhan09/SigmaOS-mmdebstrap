// SPDX-License-Identifier: GPL-3.0-or-later
#![forbid(unsafe_code)]

use std::fs;
use std::process::Command;

fn bin_path() -> &'static str {
    env!("CARGO_BIN_EXE_sigmaos-mmdebstrap")
}

#[test]
fn help_prints_usage_and_exits_zero_aaa() {
    // Arrange
    let mut cmd = Command::new(bin_path());
    cmd.arg("--help");

    // Act
    let out = cmd.output().expect("spawn sigmaos-mmdebstrap");

    // Assert
    assert_eq!(out.status.code(), Some(0));
    let stdout = String::from_utf8_lossy(&out.stdout);
    assert!(stdout.contains("usage: sigmaos-mmdebstrap"));
}

#[test]
fn version_prints_and_exits_zero_aaa() {
    // Arrange
    let mut cmd = Command::new(bin_path());
    cmd.arg("--version");

    // Act
    let out = cmd.output().expect("spawn sigmaos-mmdebstrap");

    // Assert
    assert_eq!(out.status.code(), Some(0));
    let stdout = String::from_utf8_lossy(&out.stdout);
    assert!(stdout.starts_with("sigmaos-mmdebstrap "));
}

#[test]
fn invalid_variant_fails_fast_with_exit_two_aaa() {
    // Arrange
    let mut cmd = Command::new(bin_path());
    cmd.args([
        "--variant=nonexistent",
        "bookworm",
        "/tmp/unused",
        "https://deb.debian.org/debian",
    ]);

    // Act
    let out = cmd.output().expect("spawn sigmaos-mmdebstrap");

    // Assert
    assert_eq!(out.status.code(), Some(2));
    assert!(String::from_utf8_lossy(&out.stderr).contains("unsupported variant"));
}

#[test]
fn dry_run_plans_bootstrap_without_creating_target_aaa() {
    // Arrange
    let target = std::env::temp_dir().join(format!("mmdeb-cli-dry-{}", std::process::id()));
    let _ = fs::remove_dir_all(&target);
    let mut cmd = Command::new(bin_path());
    cmd.args([
        "--dry-run",
        "--variant=apt",
        "--arch=arm64",
        "--include=curl",
        "--exclude=bash",
        "bookworm",
        target.to_str().expect("utf8 path"),
        "https://deb.debian.org/debian",
    ]);

    // Act
    let out = cmd.output().expect("spawn sigmaos-mmdebstrap");

    // Assert
    assert!(out.status.success());
    let stdout = String::from_utf8_lossy(&out.stdout);
    assert!(stdout.contains("bootstrap plan: bookworm"));
    assert!(!target.exists());
}

#[test]
fn unsafe_root_target_fails_on_purpose_aaa() {
    // Arrange
    let mut cmd = Command::new(bin_path());
    cmd.args([
        "--dry-run",
        "bookworm",
        "/",
        "https://deb.debian.org/debian",
    ]);

    // Act
    let out = cmd.output().expect("spawn sigmaos-mmdebstrap");

    // Assert
    assert!(!out.status.success());
    assert!(String::from_utf8_lossy(&out.stderr).contains("unsafe path"));
}
