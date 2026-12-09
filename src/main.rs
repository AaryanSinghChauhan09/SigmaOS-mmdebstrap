// SPDX-License-Identifier: GPL-3.0-or-later
#![forbid(unsafe_code)]

use sigmaos_mmdebstrap::{execute_bootstrap, BootstrapConfig, IsolationMode, Variant};
use std::path::PathBuf;
use std::process::ExitCode;

fn main() -> ExitCode {
    let args: Vec<String> = std::env::args().skip(1).collect();
    if args.is_empty() || args.iter().any(|a| a == "-h" || a == "--help") {
        eprintln!("usage: sigmaos-mmdebstrap [--dry-run] [--variant=minbase] [--mode=unshare] <suite> <target> <mirror>");
        return ExitCode::from(2);
    }

    let mut dry_run = false;
    let mut variant = Variant::Minbase;
    let mut mode = IsolationMode::Auto;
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
        arch: "amd64".into(),
        components: vec!["main".into()],
        variant,
        mode,
        include: Vec::new(),
        exclude: Vec::new(),
        dry_run,
    };

    match execute_bootstrap(&cfg) {
        Ok(rep) => {
            println!(
                "mmdebstrap: {} ({} packages, {} dirs, dry_run={})",
                cfg.suite,
                rep.packages.len(),
                rep.staged_dirs,
                rep.dry_run
            );
            ExitCode::SUCCESS
        }
        Err(e) => {
            eprintln!("sigmaos-mmdebstrap: {e}");
            ExitCode::FAILURE
        }
    }
}
