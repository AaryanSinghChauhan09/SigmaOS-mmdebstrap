// SPDX-License-Identifier: GPL-3.0-or-later
#![forbid(unsafe_code)]

use sigmaos_mmdebstrap::{install_rootfs, BootstrapConfig, IsolationMode, Variant};
use std::path::PathBuf;
use std::process::ExitCode;

fn main() -> ExitCode {
    let args: Vec<String> = std::env::args().skip(1).collect();
    const USAGE: &str = "usage: sigmaos-mmdebstrap [--dry-run] [--variant=minbase] [--arch=amd64] [--component=main] [--include=pkg,...] [--exclude=pkg,...] [--mode=auto] <suite> <target> <mirror> [mirror ...]";
    if args.is_empty() {
        eprintln!("{USAGE}");
        return ExitCode::from(2);
    }
    if args.iter().any(|a| a == "-h" || a == "--help") {
        println!("{USAGE}");
        return ExitCode::SUCCESS;
    }
    if args.iter().any(|a| a == "-V" || a == "--version") {
        println!("sigmaos-mmdebstrap {}", env!("CARGO_PKG_VERSION"));
        return ExitCode::SUCCESS;
    }

    let mut dry_run = false;
    let mut variant = Variant::Minbase;
    let mut mode = IsolationMode::Auto;
    let mut arch = "amd64".to_string();
    let mut components = vec!["main".to_string()];
    let mut include = Vec::new();
    let mut exclude = Vec::new();
    let mut pos: Vec<String> = Vec::new();

    for a in &args {
        if a == "--dry-run" {
            dry_run = true;
        } else if let Some(v) = a.strip_prefix("--variant=") {
            match Variant::parse(v) {
                Ok(parsed) => variant = parsed,
                Err(e) => {
                    eprintln!("sigmaos-mmdebstrap: {e}");
                    return ExitCode::from(2);
                }
            }
        } else if let Some(m) = a.strip_prefix("--mode=") {
            match IsolationMode::parse(m) {
                Ok(parsed) => mode = parsed,
                Err(e) => {
                    eprintln!("sigmaos-mmdebstrap: {e}");
                    return ExitCode::from(2);
                }
            }
        } else if let Some(value) = a.strip_prefix("--arch=") {
            arch = value.to_string();
        } else if let Some(value) = a.strip_prefix("--component=") {
            components = value.split(',').map(str::to_string).collect();
        } else if let Some(value) = a.strip_prefix("--include=") {
            include.extend(value.split(',').map(str::to_string));
        } else if let Some(value) = a.strip_prefix("--exclude=") {
            exclude.extend(value.split(',').map(str::to_string));
        } else {
            pos.push(a.clone());
        }
    }

    if pos.len() < 3 {
        eprintln!("sigmaos-mmdebstrap: expected <suite> <target> <mirror>");
        return ExitCode::from(2);
    }

    let cfg = BootstrapConfig {
        suite: pos[0].clone(),
        target: PathBuf::from(&pos[1]),
        mirrors: pos[2..].to_vec(),
        arch,
        components,
        variant,
        mode,
        include,
        exclude,
        dry_run,
    };

    match install_rootfs(&cfg) {
        Ok(rep) => {
            if rep.dry_run {
                println!(
                    "bootstrap plan: {} ({} requested packages, {} directories)",
                    cfg.suite,
                    rep.packages.len(),
                    rep.staged_dirs
                );
            } else {
                println!(
                    "bootstrap complete: {} ({} requested packages; see target log for package-manager details)",
                    cfg.suite,
                    rep.packages.len()
                );
            }
            ExitCode::SUCCESS
        }
        Err(e) => {
            eprintln!("sigmaos-mmdebstrap: {e}");
            ExitCode::FAILURE
        }
    }
}
