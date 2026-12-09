# SigmaOS-mmdebstrap

SigmaOS component for building a Debian-compatible root filesystem (`#![forbid(unsafe_code)]`, GPL-3.0-or-later).

## Current scope

The executable validates the suite, architecture, mirror schemes, variant, package names, and target path. A normal run uses the host `apt-get` to refresh package indexes and download the selected packages with their dependencies, then uses `dpkg` to unpack and configure them inside a new target directory. Repository signature checks remain enabled. Command output is recorded in `var/log/apt/sigmaos-bootstrap.log` in the target.

Installation requires root privileges, a target architecture matching the host, and a target path that does not already exist. `--dry-run` prints the package plan without requiring root or making changes. Only `--mode=auto` is supported for installation; unshare, fakeroot, and chrootless modes fail explicitly. Service starts are blocked while packages configure. The target's `/proc` and `/sys` are not mounted, so packages that require live procfs or sysfs may fail. A failed run can leave a partial target for inspection; automatic rollback and boot validation are not implemented yet.

See [the component wiki](wiki/Home.md) for architecture, safety limits, and the next implementation milestone.

## See Also

- [SigmaOS-apt](https://github.com/AaryanSinghChauhan09/SigmaOS-apt) — declared package-source integration boundary.
- [SigmaOS-dpkg](https://github.com/AaryanSinghChauhan09/SigmaOS-dpkg) — declared package-state integration boundary.
- [Component wiki](wiki/Home.md)

## Build & Test

```sh
cargo fmt --all -- --check
cargo clippy --all-targets --all-features -- -D warnings
cargo build
cargo test
```
