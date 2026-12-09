# SigmaOS-mmdebstrap

## Purpose

This component builds a Debian-compatible root filesystem by acquiring and installing a selected base package set. The implementation is in progress and has not yet passed an end-to-end installation run.

## Current behavior

The library validates a suite name, architecture, mirror schemes, package source components, package names, and target path. It derives a sorted package plan from the selected variant plus include and exclude lists, and renders one package source line per configured mirror.

`execute_bootstrap` remains the side-effect-light planner and staging API. The CLI calls `install_rootfs`: it requires root, a native-architecture target, and a target path that does not already exist. It creates the target, writes `etc/apt/sources.list`, runs `apt-get update`, downloads the package dependency closure with repository signature verification enabled, then uses `dpkg` to unpack and configure the downloaded packages. Apt output is logged to `var/log/apt/sigmaos-bootstrap.log` inside the target.

The CLI accepts a suite, target, and one or more mirrors. It defaults to `amd64` and the `main` source component; `--arch`, `--component`, `--include`, and `--exclude` override these values. `--dry-run` does not require root or make changes. Install mode currently supports only `--mode=auto`; other modes fail explicitly.

## Architecture

- `Variant` selects the initial package set.
- `IsolationMode` parses the requested execution mode. Installation currently accepts only `Auto` and requires root; namespace and fakeroot execution are future work.
- `BootstrapConfig` validates inputs and derives package and source-list data.
- `execute_bootstrap` performs dry-run reporting or writes the staging skeleton and plan.
- `install_rootfs` uses apt-get and dpkg to acquire, unpack, and configure the selected package closure.
- `BootstrapReport` returns the selected packages, directory count, and dry-run state.

## Safety and limits

- Empty targets, `/`, parent traversal, existing target paths, symbolic-link targets, unsupported mirror schemes, unsafe package names, and invalid suite or architecture strings are rejected.
- Dry-run does not create the target directory.
- Non-dry runs require root and do not accept a target architecture different from the host.
- APT's default package signature verification remains enabled; insecure sources are not enabled by the component. Host APT source, preference, auth, and package-state files are isolated from the bootstrap transaction; host trust keyrings remain the verification roots.
- Package service starts are blocked during configuration. The target has minimal `/dev` device nodes, but its `/proc` and `/sys` directories are not mounted.
- Packages whose configuration requires live procfs or sysfs may fail; the bootstrapper does not mount host kernel filesystems into the target.
- A failed installation can leave a partial target. Automatic transaction rollback and boot validation are not implemented.

Do not treat successful package configuration as proof that the resulting root filesystem boots; boot validation is still open.

## Integration

The component declares dependencies on [SigmaOS-apt](https://github.com/AaryanSinghChauhan09/SigmaOS-apt) and [SigmaOS-dpkg](https://github.com/AaryanSinghChauhan09/SigmaOS-dpkg). It currently invokes the host apt-get and dpkg tools directly; integration with these SigmaOS components remains future work.

## Development

The crate forbids unsafe Rust and uses GPL-3.0-or-later. Preserve fail-fast validation, restrict writes to a newly created target, and keep dry-run side-effect free. Before extending package acquisition or extraction, maintain archive integrity checks, target confinement, interruption recovery, and deterministic integration evidence.

The automated test suite includes a fake-runner install-path test. It verifies the privilege and native-architecture gates, isolated APT command options, archive extraction, dpkg unpack/configure ordering, log creation, and cleanup of the temporary service policy. This exercises command orchestration without contacting a mirror; it does not validate real package scripts, signed repository metadata, or a bootable result.

## Next milestone

Add isolated end-to-end verification using local signed package fixtures, recover safely after interrupted installs, and support cross-architecture targets with an explicit execution strategy before claiming ready-to-use status.
