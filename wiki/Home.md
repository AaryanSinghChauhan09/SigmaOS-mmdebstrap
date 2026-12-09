# SigmaOS-mmdebstrap

## Purpose

This component is planned as the SigmaOS root-filesystem bootstrapper for Debian-compatible package sources. Its current implementation is a configuration planner and filesystem staging prototype; it does not yet create an installed root filesystem.

## Current behavior

The library validates a suite name, architecture, mirror schemes, package variant, and target path. It derives a sorted package plan from the selected variant plus include and exclude lists, and renders one package source line per configured mirror.

With `dry_run` enabled, `execute_bootstrap` returns the package plan and expected directory count without creating the target. With `dry_run` disabled, it creates five target directories, writes `etc/apt/sources.list`, and writes package names to `var/lib/dpkg/status.plan`.

The CLI currently accepts a suite, target, and one or more mirrors. It fixes the architecture to `amd64`, uses the `main` source component, and exposes variant, mode, and dry-run options.

## Architecture

- `Variant` selects the initial package set.
- `IsolationMode` parses the requested execution mode. The mode is not yet used to isolate commands.
- `BootstrapConfig` validates inputs and derives package and source-list data.
- `execute_bootstrap` performs dry-run reporting or writes the staging skeleton and plan.
- `BootstrapReport` returns the selected packages, directory count, and dry-run state.

## Safety and limits

- Empty targets, `/`, parent traversal, unsupported mirror schemes, and invalid suite or architecture strings are rejected.
- Dry-run does not create the target directory.
- A non-dry run writes only the staging files described above; it does not acquire, authenticate, unpack, or configure packages.
- Symbolic-link target confinement and transaction rollback are not implemented.
- Isolation modes are accepted but not enforced.

Do not use the current prototype as an installer or as evidence of a bootable system.

## Integration

The component declares dependencies on [SigmaOS-apt](https://github.com/AaryanSinghChauhan09/SigmaOS-apt) and [SigmaOS-dpkg](https://github.com/AaryanSinghChauhan09/SigmaOS-dpkg). These are intended integration boundaries; the current code does not invoke either component.

## Development

The crate forbids unsafe Rust and uses GPL-3.0-or-later. Preserve fail-fast validation and keep dry-run side-effect free. Before changing package acquisition or extraction, define archive integrity checks, target confinement, interruption recovery, and deterministic integration evidence.

## Next milestone

Implement package index acquisition and archive verification, extract the selected package closure into the target, initialize package state, and configure the base system. Add integration coverage using isolated local package fixtures before claiming bootstrap support.
