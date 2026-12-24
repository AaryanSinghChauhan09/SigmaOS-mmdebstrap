# mmdebstrap — Current Working & Connection Status

## Component

- **Name:** mmdebstrap
- **Description:** Builds a Debian-compatible root filesystem by acquiring and installing a selected base package set
- **Manifest:** `COMPONENT.toml`
- **Agent rules:** `AGENTS.md`

## Working status

- Implementation: Rust crate (`src/lib.rs` + `src/main.rs`), real working code — no stubs.
- Verification gates: `cargo build`, `cargo test`, `cargo clippy -- -D warnings`, `cargo fmt --check`.
- Tests: AAA-pattern integration tests under `tests/`; where the component mirrors a standard Unix tool, output is verified byte-identical against the reference implementation.

## Contract

- Provides:  `mmdebstrap`, `debian-chroot-bootstrap`
- Depends on:  SigmaOS-apt  SigmaOS-dpkg
- Interconnect hook: `tools-sigmaos.sh`

## Connection status

- Part of the SigmaOS multi-repository component ecosystem; single `main` branch per repository.
- Cross-component wiring is declared in `COMPONENT.toml` ([contract] provides/depends_on) and exercised through `tools-sigmaos.sh`.
- Gaps and next milestones are tracked in `COMPONENT.toml` ([maturity]) and the project wiki.

## AI agent rules for future development

See `AGENTS.md` — it is the authoritative rule set (build/test gates, no-unsafe, AAA tests,
GPL-3.0-or-later, SigmaOS identity, no upstream references, fail-fast, secure defaults).

<!-- sigmaos-whats-next:begin -->

## What's next

- **Declared maturity:** `Beta`
- **Next milestone:** Extend variant coverage (buildd/fakechroot profiles) and wire into the SigmaOS-ISO live image bootstrap path
- **Test evidence:** cargo build, 16 unit tests (including RAII rollback on interrupted install, cross-arch QEMU emulator staging, merge-usr, and chroot path mapping) + 4 AAA CLI integration tests, fmt, and clippy -D warnings pass; live trixie essential bootstrap verified in a disposable Debian container producing a dpkg-clean 76-package rootfs (dpkg --audit clean, chroot shell/getent functional)
- Declared next milestone: Extend variant coverage (buildd/fakechroot profiles) and wire into the SigmaOS-ISO live image bootstrap path
- Harden edge cases, extend differential tests against the reference behavior, and wire the component into the ISO image / dependent suites.
- Agent entry points: `AGENTS.md` (rules), `STATUS.md` (current state + fleet connections), `COMPONENT.toml` (contract), `wiki/` (full docs).

<!-- sigmaos-whats-next:end -->
