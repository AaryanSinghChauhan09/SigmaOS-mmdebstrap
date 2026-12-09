# SigmaOS-mmdebstrap — Status, Connections & AI Agent Development Rules

> **Last Inspected:** 2026-12-09 | **Component ID:** `sigmaos-mmdebstrap` | **License:** `GPL-3.0-or-later`

## 1. Current Working Status

- **Description:** Builds a Debian-compatible root filesystem by acquiring and installing a selected base package set
- **Working State:** **In progress; native-architecture package acquisition, unpacking, and configuration are implemented**
- **Component Metadata:** Name `mmdebstrap` · Version `0.1.0` · Kind `package_manager` · Category `sigmaos`
- **Declared Maturity:** `In Progress` | **Active Registry (`COMPONENTS-ACTIVE.toml`):** No
- **Verification Evidence:** `cargo build --all-targets --all-features`, 9 unit tests, `cargo fmt --check`, and `cargo clippy --all-targets --all-features -- -D warnings` pass. End-to-end package acquisition and installation have not been exercised.
- **Next Milestone:** Add isolated end-to-end verification, rollback for interrupted installs, and cross-architecture support.
- **Primary Language & Build:** `Rust` (`Cargo.toml`)
- **Codebase Footprint:** 2 Rust source files, 912 lines, 0 dedicated test files, inline unit tests present
- **Rust Safety Guard:** Yes (`#![forbid(unsafe_code)]` present)
- **CI Workflows:** None found in `.github/workflows/`
- **Git State:** See generated [AI agent status](AI-AGENT-STATUS.md) for the current branch, remote, and working-tree snapshot.

## 2. Connection Status (SigmaOS Fleet Interconnectivity)

- **Provides:** `mmdebstrap`, `debian-chroot-bootstrap`
- **Consolidation / Suite Status:** Standalone (not part of a consolidated suite in `CONSOLIDATION.toml`)
- **Fleet Control Plane (`SigmaOS`):** `tools-sigmaos.sh` Present · `AGENTS.md` Present · `COMPONENTS.toml` Registered
- **GitHub Wiki Staging (`wiki/`):** Present
- **Reverse Dependents (0):** None
- **Declared Dependencies (2, 0 unresolved):**
- `SigmaOS-apt` -> Resolved to sibling `SigmaOS-apt` (Maturity: `Stable`, LOC: 1216)
- `SigmaOS-dpkg` -> Resolved to sibling `SigmaOS-dpkg` (Maturity: `Unspecified`, LOC: 4943)

## 3. AI Agent Rules for Future Development

### 3.1 Core SigmaOS Engineering Rules (Mandatory)

- **No Demo & No Stub:** Every scaffold or placeholder must be upgraded to real, tested, production-ready code. Never leave `todo!()`, `unimplemented!()`, or dummy outputs.
- **SigmaOS Identity Only:** Shipped code, comments, UI strings, and docs must carry SigmaOS identity only — never reference upstream/external project names in shipped code or UI.
- **Verification Gate:** Before marking any change done:
  - Enforce `#![forbid(unsafe_code)]` in crate root (`src/lib.rs` / `src/main.rs`).
  - Run `cargo fmt --all -- --check`, `cargo clippy --all-targets --all-features -- -D warnings`, `cargo build`, and `cargo test`.
- **Testing Standard (AAA + FIRST):** Write Fast, Isolated, Repeatable, Self-Validating, Timely tests using Arrange-Act-Assert, including deterministic failure-path tests.
- **Security & Git Hygiene:** Single `main` branch (feature branches only for tested work, merged after tests pass). Never commit secrets/keys/tokens; use env vars or SigmaOS secret manager. Maintain `GPL-3.0-or-later` licensing and SOLID/DRY/KISS/YAGNI principles.
- **Registry Sync:** Keep `COMPONENT.toml` truthful and run `make verify` in `SigmaOS` when changing `[contract]` `provides` or `depends_on`.

### 3.2 Domain-Specific Rules (Package Management, Build Systems & ISO/Installer)

Architectural and reliability patterns inspired by mature open-source components in this domain:

- **Comparable Open-Source Inspirations:** pacman & libalpm (atomic package transactions & lockfiles); Nix & Cargo (reproducible, content-addressed build graphs); archiso & Calamares (live-ISO pipelines & defensive installers).

- Guard all destructive disk/package operations behind explicit `--dry-run` / confirmation checks and transaction lockfiles.
- Verify cryptographic signatures/checksums before extracting or installing artifacts; fail closed on mismatch.
- Keep builds reproducible and chroot-clean without relying on host-mutable global state.
- Validate shell pipelines with `bash -n`, `set -euo pipefail`, and QEMU/container smoke tests where applicable.

## 4. Future Development Plan (Open-Source Inspired Roadmap)

### 4.1 Immediate Actions (Stabilize & Verify)

- [ ] Add `.github/workflows/` CI validation workflow.
- [ ] Generate clean component documentation in `wiki/` and sync to the SigmaOS GitHub Wiki.
- [ ] Deliver declared next milestone: Integrate with SigmaOS-ISO rootfs staging.

### 4.2 Architecture & Feature Roadmap (Package Management, Build Systems & ISO/Installer)

1. Implement atomic, lockfile-guarded transactions with pre/post-transaction hooks and rollback snapshots (pacman/Nix pattern).
2. Enforce cryptographic signature + SHA-256/BLAKE3 manifest verification across all build and install pipelines.
3. Wire reproducible chroot/container builds and QEMU boot/install smoke tests into CI.
