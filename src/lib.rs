// SPDX-License-Identifier: GPL-3.0-or-later
//! Multi-mirror Debian-compatible rootfs and chroot bootstrapper.

#![forbid(unsafe_code)]
#![deny(clippy::all)]

use std::collections::BTreeSet;
use std::ffi::OsString;
use std::fmt;
use std::fs::{self, OpenOptions};
use std::io::Write;
use std::path::{Path, PathBuf};
use std::process::{Command, Stdio};

/// Supported bootstrap package selection variants.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum Variant {
    Essential,
    Minbase,
    Apt,
    Standard,
}

impl Variant {
    pub fn parse(s: &str) -> Result<Self, BootstrapError> {
        match s {
            "essential" => Ok(Self::Essential),
            "minbase" => Ok(Self::Minbase),
            "apt" => Ok(Self::Apt),
            "standard" => Ok(Self::Standard),
            other => Err(BootstrapError::InvalidOption(format!(
                "unsupported variant '{other}'"
            ))),
        }
    }

    pub fn base_packages(self) -> &'static [&'static str] {
        match self {
            Self::Essential => &["base-files", "bash", "coreutils", "dpkg"],
            Self::Minbase => &["base-files", "bash", "coreutils", "dpkg", "apt"],
            Self::Apt => &[
                "base-files",
                "bash",
                "coreutils",
                "dpkg",
                "apt",
                "ca-certificates",
            ],
            Self::Standard => &[
                "base-files",
                "bash",
                "coreutils",
                "dpkg",
                "apt",
                "ca-certificates",
                "systemd",
                "iproute2",
            ],
        }
    }
}

/// Execution privilege mode for rootfs creation.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum IsolationMode {
    Auto,
    Unshare,
    Fakeroot,
    Chrootless,
}

impl IsolationMode {
    pub fn parse(s: &str) -> Result<Self, BootstrapError> {
        match s {
            "auto" => Ok(Self::Auto),
            "unshare" => Ok(Self::Unshare),
            "fakeroot" => Ok(Self::Fakeroot),
            "chrootless" => Ok(Self::Chrootless),
            other => Err(BootstrapError::InvalidOption(format!(
                "unsupported mode '{other}'"
            ))),
        }
    }
}

/// Typed bootstrap error.
#[derive(Debug, Clone, PartialEq, Eq)]
pub enum BootstrapError {
    InvalidOption(String),
    UnsafePath(String),
    Io(String),
}

impl fmt::Display for BootstrapError {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        match self {
            Self::InvalidOption(m) => write!(f, "invalid option: {m}"),
            Self::UnsafePath(m) => write!(f, "unsafe path: {m}"),
            Self::Io(m) => write!(f, "I/O error: {m}"),
        }
    }
}

impl std::error::Error for BootstrapError {}

/// Validated configuration for a rootfs bootstrap run.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct BootstrapConfig {
    pub suite: String,
    pub target: PathBuf,
    pub mirrors: Vec<String>,
    pub arch: String,
    pub components: Vec<String>,
    pub variant: Variant,
    pub mode: IsolationMode,
    pub include: Vec<String>,
    pub exclude: Vec<String>,
    pub dry_run: bool,
}

impl BootstrapConfig {
    /// Validate suite, mirrors, architecture, and target path.
    pub fn validate(&self) -> Result<(), BootstrapError> {
        if self.suite.trim().is_empty()
            || !self
                .suite
                .chars()
                .all(|c| c.is_ascii_alphanumeric() || c == '-' || c == '_')
        {
            return Err(BootstrapError::InvalidOption("invalid suite name".into()));
        }
        if self.arch.trim().is_empty()
            || !self
                .arch
                .chars()
                .all(|c| c.is_ascii_alphanumeric() || c == '-' || c == '_')
        {
            return Err(BootstrapError::InvalidOption("invalid architecture".into()));
        }
        if self.mirrors.is_empty() {
            return Err(BootstrapError::InvalidOption(
                "at least one mirror is required".into(),
            ));
        }
        for m in &self.mirrors {
            if !valid_mirror(m) {
                return Err(BootstrapError::InvalidOption(format!(
                    "mirror '{m}' must use https:// or file:// without credentials or query parameters"
                )));
            }
        }
        for component in &self.components {
            if component.is_empty()
                || !component.chars().enumerate().all(|(index, c)| {
                    c.is_ascii_alphanumeric() || (index > 0 && matches!(c, '+' | '.' | '-'))
                })
            {
                return Err(BootstrapError::InvalidOption(format!(
                    "invalid package source component '{component}'"
                )));
            }
        }
        for package in self.include.iter().chain(&self.exclude) {
            if !valid_package_spec(package.trim()) {
                return Err(BootstrapError::InvalidOption(format!(
                    "invalid package name '{package}'"
                )));
            }
        }
        if self.target.as_os_str().is_empty() || self.target == Path::new("/") {
            return Err(BootstrapError::UnsafePath(
                "refusing empty or root '/' target".into(),
            ));
        }
        if self
            .target
            .components()
            .any(|c| matches!(c, std::path::Component::ParentDir))
        {
            return Err(BootstrapError::UnsafePath(
                "target path must not contain '..'".into(),
            ));
        }
        Ok(())
    }

    /// Resolve the final sorted package set after include/exclude filters.
    pub fn resolved_packages(&self) -> Vec<String> {
        let mut set: BTreeSet<String> = self
            .variant
            .base_packages()
            .iter()
            .map(|s| (*s).to_string())
            .collect();
        for pkg in &self.include {
            if !pkg.trim().is_empty() {
                set.insert(pkg.trim().to_string());
            }
        }
        for pkg in &self.exclude {
            set.remove(pkg.trim());
        }
        set.into_iter().collect()
    }

    /// Render `/etc/apt/sources.list` content for the configured mirrors.
    pub fn render_sources_list(&self) -> String {
        let comps = if self.components.is_empty() {
            "main".to_string()
        } else {
            self.components.join(" ")
        };
        let mut out = String::new();
        for mirror in &self.mirrors {
            out.push_str(&format!(
                "deb [arch={}] {} {} {}\n",
                self.arch, mirror, self.suite, comps
            ));
        }
        out
    }
}

/// Summary of a staged or dry-run bootstrap execution.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct BootstrapReport {
    pub packages: Vec<String>,
    pub staged_dirs: usize,
    pub dry_run: bool,
}

struct ProcessOutput {
    success: bool,
    stdout: Vec<u8>,
}

trait ProcessRunner {
    fn output(&self, program: &str, args: &[OsString]) -> Result<ProcessOutput, BootstrapError>;
    fn run_logged(
        &self,
        program: &str,
        args: &[OsString],
        log_path: &Path,
    ) -> Result<(), BootstrapError>;
}

struct SystemProcessRunner;

/// Plan or stage the rootfs directory skeleton and package manifest.
///
/// This function does not acquire or install packages. Use [`install_rootfs`]
/// for a real bootstrap operation.
pub fn execute_bootstrap(cfg: &BootstrapConfig) -> Result<BootstrapReport, BootstrapError> {
    cfg.validate()?;
    let packages = cfg.resolved_packages();
    let skeleton = [
        "etc/apt",
        "var/lib/dpkg",
        "var/cache/apt/archives",
        "usr/bin",
        "usr/lib",
    ];
    if cfg.dry_run {
        return Ok(BootstrapReport {
            packages,
            staged_dirs: skeleton.len(),
            dry_run: true,
        });
    }

    let target = prepare_install_target(&cfg.target)?;
    let mut guard = InstallRollbackGuard::create_fresh(target)?;
    let target = guard.path().to_path_buf();
    for rel in &skeleton {
        let dir = target.join(rel);
        fs::create_dir_all(&dir).map_err(|e| BootstrapError::Io(e.to_string()))?;
    }
    fs::write(
        target.join("etc/apt/sources.list"),
        cfg.render_sources_list(),
    )
    .map_err(|e| BootstrapError::Io(e.to_string()))?;
    fs::write(
        target.join("var/lib/dpkg/status.plan"),
        format!("{}\n", packages.join("\n")),
    )
    .map_err(|e| BootstrapError::Io(e.to_string()))?;

    guard.commit();
    Ok(BootstrapReport {
        packages,
        staged_dirs: skeleton.len(),
        dry_run: false,
    })
}

/// Acquire, unpack, and configure the resolved package set in a new target.
///
/// This currently requires root privileges and supports only `Auto` mode,
/// which runs the host package tools directly. Package archive authentication
/// remains enabled by the package manager's default configuration.
pub fn install_rootfs(cfg: &BootstrapConfig) -> Result<BootstrapReport, BootstrapError> {
    install_rootfs_with_runner(cfg, &SystemProcessRunner)
}

fn install_rootfs_with_runner(
    cfg: &BootstrapConfig,
    runner: &dyn ProcessRunner,
) -> Result<BootstrapReport, BootstrapError> {
    cfg.validate()?;
    if cfg.dry_run {
        return execute_bootstrap(cfg);
    }
    if cfg.mode != IsolationMode::Auto {
        return Err(BootstrapError::InvalidOption(
            "only --mode=auto is currently supported for installation".into(),
        ));
    }
    require_root(runner)?;
    let cross_emulator = resolve_arch_emulator(runner, &cfg.arch)?;

    let target = prepare_install_target(&cfg.target)?;
    let packages = cfg.resolved_packages();
    let skeleton = [
        "etc/apt",
        "var/lib/apt/lists/partial",
        "var/lib/dpkg/alternatives",
        "var/lib/dpkg/info",
        "var/lib/dpkg/parts",
        "var/lib/dpkg/triggers",
        "var/lib/dpkg/updates",
        "var/cache/apt/archives/partial",
        "var/log/apt",
        "usr/bin",
        "usr/lib",
    ];
    let mut guard = InstallRollbackGuard::create_fresh(target)?;
    let target = guard.path().to_path_buf();
    for relative in skeleton {
        fs::create_dir_all(target.join(relative))
            .map_err(|error| BootstrapError::Io(error.to_string()))?;
    }
    let sources = target.join("etc/apt/sources.list");
    fs::write(&sources, cfg.render_sources_list())
        .map_err(|error| BootstrapError::Io(error.to_string()))?;
    let status = target.join("var/lib/dpkg/status");
    if !status.exists() {
        fs::write(&status, "").map_err(|error| BootstrapError::Io(error.to_string()))?;
    }
    let extended_states = target.join("var/lib/apt/extended_states");
    if !extended_states.exists() {
        fs::write(&extended_states, "").map_err(|error| BootstrapError::Io(error.to_string()))?;
    }

    let log = target.join("var/log/apt/sigmaos-bootstrap.log");
    let apt_options = vec![
        "Dir::Etc::main=/dev/null".to_string(),
        "Dir::Etc::parts=-".to_string(),
        format!("Dir::Etc::sourcelist={}", sources.display()),
        "Dir::Etc::sourceparts=-".to_string(),
        "Dir::Etc::preferences=/dev/null".to_string(),
        "Dir::Etc::preferencesparts=-".to_string(),
        "Dir::Etc::netrc=/dev/null".to_string(),
        "Dir::Etc::netrcparts=-".to_string(),
        format!("Dir::State::status={}", status.display()),
        format!("Dir::State::extended_states={}", extended_states.display()),
        format!(
            "Dir::State::lists={}",
            target.join("var/lib/apt/lists").display()
        ),
        format!(
            "Dir::Cache::archives={}",
            target.join("var/cache/apt/archives").display()
        ),
        format!(
            "Dir::Cache::pkgcache={}",
            target.join("var/cache/apt/pkgcache.bin").display()
        ),
        format!(
            "Dir::Cache::srcpkgcache={}",
            target.join("var/cache/apt/srcpkgcache.bin").display()
        ),
        format!("Dir::Log={}", target.join("var/log/apt").display()),
        format!("APT::Architecture={}", cfg.arch),
        "APT::Install-Recommends=false".into(),
        "APT::Install-Suggests=false".into(),
        "Acquire::Languages=none".into(),
    ];

    let mut update_args = vec!["update".to_string()];
    append_apt_options(&mut update_args, &apt_options);
    runner.run_logged(
        "apt-get",
        &update_args
            .iter()
            .map(Into::into)
            .collect::<Vec<OsString>>(),
        &log,
    )?;

    let mut install_args = vec![
        "install".to_string(),
        "--download-only".to_string(),
        "--yes".to_string(),
        "--no-install-recommends".to_string(),
    ];
    append_apt_options(&mut install_args, &apt_options);
    install_args.push("--".into());
    install_args.extend(packages.iter().cloned());
    runner.run_logged(
        "apt-get",
        &install_args
            .iter()
            .map(Into::into)
            .collect::<Vec<OsString>>(),
        &log,
    )?;

    let archive_dir = target.join("var/cache/apt/archives");
    let mut archives = fs::read_dir(&archive_dir)
        .map_err(|error| BootstrapError::Io(error.to_string()))?
        .filter_map(Result::ok)
        .map(|entry| entry.path())
        .filter(|path| path.extension().is_some_and(|extension| extension == "deb"))
        .collect::<Vec<_>>();
    archives.sort();
    if archives.is_empty() {
        return Err(BootstrapError::Io(
            "package manager returned no package archives".into(),
        ));
    }

    for archive in &archives {
        runner.run_logged(
            "dpkg-deb",
            &[
                OsString::from("--extract"),
                archive.as_os_str().to_owned(),
                target.as_os_str().to_owned(),
            ],
            &log,
        )?;
    }
    prepare_chroot_support(runner, &target, &log, cross_emulator.as_deref())?;

    let mut unpack_args: Vec<OsString> = vec![
        format!("--root={}", target.display()).into(),
        "--unpack".into(),
    ];
    unpack_args.extend(archives.iter().map(|path| path.as_os_str().to_owned()));
    runner.run_logged("dpkg", &unpack_args, &log)?;
    let configure_args = [
        OsString::from(format!("--root={}", target.display())),
        OsString::from("--configure"),
        OsString::from("--pending"),
    ];
    runner.run_logged("dpkg", &configure_args, &log)?;
    let policy = target.join("usr/sbin/policy-rc.d");
    if fs::read(&policy).ok().as_deref() == Some(b"#!/bin/sh\nexit 101\n") {
        fs::remove_file(policy).map_err(|error| BootstrapError::Io(error.to_string()))?;
    }

    guard.commit();
    Ok(BootstrapReport {
        packages,
        staged_dirs: skeleton.len(),
        dry_run: false,
    })
}

fn valid_package_spec(package: &str) -> bool {
    let mut parts = package.split(':');
    let name = parts.next().unwrap_or_default();
    let valid_name = !name.is_empty()
        && name.as_bytes()[0].is_ascii_lowercase()
        && name.bytes().all(|byte| {
            byte.is_ascii_lowercase() || byte.is_ascii_digit() || b"+.-".contains(&byte)
        });
    let valid_arch = parts.next().is_none_or(|arch| {
        !arch.is_empty()
            && arch.as_bytes()[0].is_ascii_alphanumeric()
            && arch.bytes().all(|byte| {
                byte.is_ascii_lowercase() || byte.is_ascii_digit() || b"-".contains(&byte)
            })
    });
    valid_name && valid_arch && package.matches(':').count() <= 1
}

fn valid_mirror(mirror: &str) -> bool {
    if mirror.chars().any(char::is_whitespace)
        || ["@", "?", "#"].iter().any(|part| mirror.contains(part))
    {
        return false;
    }
    if let Some(rest) = mirror.strip_prefix("https://") {
        let authority = rest.split('/').next().unwrap_or_default();
        !authority.is_empty() && !authority.bytes().any(|byte| byte.is_ascii_control())
    } else if let Some(path) = mirror.strip_prefix("file://") {
        path.starts_with('/') && !path.bytes().any(|byte| byte.is_ascii_control())
    } else {
        false
    }
}

fn require_root(runner: &dyn ProcessRunner) -> Result<(), BootstrapError> {
    let output = runner.output("id", &[OsString::from("-u")])?;
    if !output.success || String::from_utf8_lossy(&output.stdout).trim() != "0" {
        return Err(BootstrapError::InvalidOption(
            "installation requires root privileges; use --dry-run to plan without them".into(),
        ));
    }
    Ok(())
}

struct InstallRollbackGuard {
    target: Option<PathBuf>,
}

impl InstallRollbackGuard {
    fn create_fresh(target: PathBuf) -> Result<Self, BootstrapError> {
        fs::create_dir(&target).map_err(|error| {
            BootstrapError::UnsafePath(format!("could not create fresh target directory: {error}"))
        })?;
        Ok(Self {
            target: Some(target),
        })
    }

    fn path(&self) -> &Path {
        self.target
            .as_deref()
            .expect("rollback guard queried after commit")
    }

    fn commit(&mut self) {
        self.target = None;
    }
}

impl Drop for InstallRollbackGuard {
    fn drop(&mut self) {
        if let Some(dir) = self.target.take() {
            let _ = fs::remove_dir_all(dir);
        }
    }
}

fn qemu_emulator_for_arch(arch: &str) -> Option<&'static str> {
    match arch {
        "amd64" => Some("qemu-x86_64-static"),
        "arm64" => Some("qemu-aarch64-static"),
        "armhf" | "armel" => Some("qemu-arm-static"),
        "i386" => Some("qemu-i386-static"),
        "riscv64" => Some("qemu-riscv64-static"),
        "ppc64el" => Some("qemu-ppc64le-static"),
        "s390x" => Some("qemu-s390x-static"),
        _ => None,
    }
}

fn resolve_arch_emulator(
    runner: &dyn ProcessRunner,
    requested: &str,
) -> Result<Option<PathBuf>, BootstrapError> {
    let output = runner.output("dpkg", &[OsString::from("--print-architecture")])?;
    if !output.success {
        return Err(BootstrapError::Io(
            "dpkg could not report the host architecture".into(),
        ));
    }
    let native = String::from_utf8_lossy(&output.stdout).trim().to_string();
    if requested == native {
        return Ok(None);
    }
    let emulator = qemu_emulator_for_arch(requested).ok_or_else(|| {
        BootstrapError::InvalidOption(format!(
            "target architecture '{requested}' differs from host architecture '{native}' and has no known QEMU user-mode emulator"
        ))
    })?;
    let which_out = runner.output("which", &[OsString::from(emulator)])?;
    let resolved = String::from_utf8_lossy(&which_out.stdout)
        .trim()
        .to_string();
    if !which_out.success || resolved.is_empty() {
        return Err(BootstrapError::InvalidOption(format!(
            "target architecture '{requested}' differs from host architecture '{native}' and required emulator '{emulator}' was not found"
        )));
    }
    Ok(Some(PathBuf::from(resolved)))
}

fn prepare_install_target(target: &Path) -> Result<PathBuf, BootstrapError> {
    if target.as_os_str().is_empty() || target == Path::new("/") {
        return Err(BootstrapError::UnsafePath(
            "refusing empty or root '/' target".into(),
        ));
    }
    let parent = target
        .parent()
        .filter(|path| !path.as_os_str().is_empty())
        .unwrap_or(Path::new("."));
    let parent = parent.canonicalize().map_err(|error| {
        BootstrapError::UnsafePath(format!("target parent must exist: {error}"))
    })?;
    let name = target
        .file_name()
        .ok_or_else(|| BootstrapError::UnsafePath("target must name a directory".into()))?;
    let canonical_target = parent.join(name);
    if canonical_target == Path::new("/") {
        return Err(BootstrapError::UnsafePath(
            "refusing root '/' target".into(),
        ));
    }

    match fs::symlink_metadata(&canonical_target) {
        Ok(metadata) if metadata.file_type().is_symlink() => Err(BootstrapError::UnsafePath(
            "target must not be a symbolic link".into(),
        )),
        Ok(_) => Err(BootstrapError::UnsafePath(
            "target already exists; choose a new path to avoid overwriting user data".into(),
        )),
        Err(error) if error.kind() == std::io::ErrorKind::NotFound => Ok(canonical_target),
        Err(error) => Err(BootstrapError::Io(error.to_string())),
    }
}

fn append_apt_options(args: &mut Vec<String>, options: &[String]) {
    for option in options {
        args.push("-o".into());
        args.push(option.clone());
    }
}

fn prepare_chroot_support(
    runner: &dyn ProcessRunner,
    target: &Path,
    log: &Path,
    cross_emulator: Option<&Path>,
) -> Result<(), BootstrapError> {
    let devices = [
        ("null", "c", "1", "3", "666"),
        ("zero", "c", "1", "5", "666"),
        ("full", "c", "1", "7", "666"),
        ("random", "c", "1", "8", "666"),
        ("urandom", "c", "1", "9", "666"),
        ("tty", "c", "5", "0", "666"),
        ("console", "c", "5", "1", "600"),
    ];
    ensure_real_directory(&target.join("dev"))?;
    ensure_real_directory(&target.join("dev/pts"))?;
    ensure_real_directory(&target.join("dev/shm"))?;
    ensure_real_directory(&target.join("proc"))?;
    ensure_real_directory(&target.join("sys"))?;
    ensure_real_directory(&target.join("run"))?;
    ensure_real_directory(&target.join("usr"))?;
    ensure_real_directory(&target.join("usr/bin"))?;
    ensure_real_directory(&target.join("usr/sbin"))?;
    if let Some(emu_src) = cross_emulator {
        let emu_name = emu_src.file_name().ok_or_else(|| {
            BootstrapError::InvalidOption("invalid cross-architecture emulator path".into())
        })?;
        let emu_dst = target.join("usr/bin").join(emu_name);
        fs::copy(emu_src, &emu_dst).map_err(|error| {
            BootstrapError::Io(format!(
                "could not stage cross-arch emulator {}: {error}",
                emu_src.display()
            ))
        })?;
        #[cfg(unix)]
        {
            use std::os::unix::fs::PermissionsExt;
            fs::set_permissions(&emu_dst, fs::Permissions::from_mode(0o755))
                .map_err(|error| BootstrapError::Io(error.to_string()))?;
        }
    }
    for (name, kind, major, minor, mode) in devices {
        let path = target.join("dev").join(name);
        runner.run_logged(
            "mknod",
            &[
                format!("--mode={mode}").into(),
                path.display().to_string().into(),
                kind.into(),
                major.into(),
                minor.into(),
            ],
            log,
        )?;
    }
    let policy = target.join("usr/sbin/policy-rc.d");
    OpenOptions::new()
        .write(true)
        .create_new(true)
        .open(&policy)
        .and_then(|mut file| file.write_all(b"#!/bin/sh\nexit 101\n"))
        .map_err(|error| BootstrapError::Io(error.to_string()))?;
    #[cfg(unix)]
    {
        use std::os::unix::fs::PermissionsExt;
        fs::set_permissions(&policy, fs::Permissions::from_mode(0o755))
            .map_err(|error| BootstrapError::Io(error.to_string()))?;
    }
    Ok(())
}

fn ensure_real_directory(path: &Path) -> Result<(), BootstrapError> {
    match fs::symlink_metadata(path) {
        Ok(metadata) if metadata.file_type().is_symlink() => Err(BootstrapError::UnsafePath(
            format!("refusing symbolic-link directory {}", path.display()),
        )),
        Ok(metadata) if metadata.is_dir() => Ok(()),
        Ok(_) => Err(BootstrapError::UnsafePath(format!(
            "expected a directory at {}",
            path.display()
        ))),
        Err(error) if error.kind() == std::io::ErrorKind::NotFound => fs::create_dir(path)
            .map_err(|create_error| BootstrapError::Io(create_error.to_string())),
        Err(error) => Err(BootstrapError::Io(error.to_string())),
    }
}

fn run_logged<I>(program: &str, args: &[I], log_path: &Path) -> Result<(), BootstrapError>
where
    I: AsRef<std::ffi::OsStr>,
{
    let mut log = OpenOptions::new()
        .create(true)
        .append(true)
        .open(log_path)
        .map_err(|error| BootstrapError::Io(error.to_string()))?;
    let rendered_args = args
        .iter()
        .map(|argument| argument.as_ref().to_string_lossy())
        .collect::<Vec<_>>()
        .join(" ");
    writeln!(log, "$ {program} {rendered_args}")
        .map_err(|error| BootstrapError::Io(error.to_string()))?;
    let stdout = log
        .try_clone()
        .map_err(|error| BootstrapError::Io(error.to_string()))?;
    let stderr = log
        .try_clone()
        .map_err(|error| BootstrapError::Io(error.to_string()))?;
    let mut command = Command::new(program);
    command
        .args(args.iter().map(AsRef::as_ref))
        .stdout(Stdio::from(stdout))
        .stderr(Stdio::from(stderr));
    if program == "apt-get" {
        command.env("APT_CONFIG", "/dev/null");
    }
    let status = command
        .status()
        .map_err(|error| BootstrapError::Io(format!("could not start {program}: {error}")))?;
    writeln!(log, "[exit: {status}]").map_err(|error| BootstrapError::Io(error.to_string()))?;
    if !status.success() {
        return Err(BootstrapError::Io(format!(
            "{program} failed with {}; see {}",
            status,
            log_path.display()
        )));
    }
    Ok(())
}

impl ProcessRunner for SystemProcessRunner {
    fn output(&self, program: &str, args: &[OsString]) -> Result<ProcessOutput, BootstrapError> {
        let output = Command::new(program)
            .args(args)
            .output()
            .map_err(|error| BootstrapError::Io(format!("could not run {program}: {error}")))?;
        Ok(ProcessOutput {
            success: output.status.success(),
            stdout: output.stdout,
        })
    }

    fn run_logged(
        &self,
        program: &str,
        args: &[OsString],
        log_path: &Path,
    ) -> Result<(), BootstrapError> {
        run_logged(program, args, log_path)
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use std::cell::RefCell;

    #[derive(Default)]
    struct FakeRunner {
        commands: RefCell<Vec<(String, Vec<String>)>>,
        fail_program: Option<String>,
        emulator_path: Option<PathBuf>,
    }

    impl ProcessRunner for FakeRunner {
        fn output(
            &self,
            program: &str,
            args: &[OsString],
        ) -> Result<ProcessOutput, BootstrapError> {
            let args = args
                .iter()
                .map(|arg| arg.to_string_lossy().into_owned())
                .collect();
            self.commands.borrow_mut().push((program.into(), args));
            if program == "which" {
                return match &self.emulator_path {
                    Some(path) => Ok(ProcessOutput {
                        success: true,
                        stdout: path.display().to_string().into_bytes(),
                    }),
                    None => Ok(ProcessOutput {
                        success: false,
                        stdout: Vec::new(),
                    }),
                };
            }
            let stdout = if program == "id" {
                b"0".to_vec()
            } else {
                b"amd64".to_vec()
            };
            Ok(ProcessOutput {
                success: true,
                stdout,
            })
        }

        fn run_logged(
            &self,
            program: &str,
            args: &[OsString],
            log: &Path,
        ) -> Result<(), BootstrapError> {
            let rendered = args
                .iter()
                .map(|arg| arg.to_string_lossy().into_owned())
                .collect::<Vec<_>>();
            self.commands
                .borrow_mut()
                .push((program.into(), rendered.clone()));
            if self.fail_program.as_deref() == Some(program) {
                return Err(BootstrapError::Io(format!("{program} simulated failure")));
            }
            if program == "apt-get" && rendered.first().is_some_and(|arg| arg == "install") {
                let archive_dir = rendered
                    .iter()
                    .find_map(|arg| arg.strip_prefix("Dir::Cache::archives="));
                fs::write(
                    Path::new(archive_dir.expect("archive dir option")).join("demo_1_amd64.deb"),
                    b"fake deb",
                )
                .map_err(|error| BootstrapError::Io(error.to_string()))?;
            }
            if program == "dpkg-deb" {
                fs::create_dir_all(Path::new(&rendered[2]).join("usr/bin"))
                    .map_err(|error| BootstrapError::Io(error.to_string()))?;
            }
            if program == "mknod" {
                fs::write(&rendered[1], b"fake device")
                    .map_err(|error| BootstrapError::Io(error.to_string()))?;
            }
            OpenOptions::new()
                .create(true)
                .append(true)
                .open(log)
                .and_then(|mut file| {
                    writeln!(file, "$ {program} {}\n[exit: 0]", rendered.join(" "))
                })
                .map_err(|error| BootstrapError::Io(error.to_string()))?;
            Ok(())
        }
    }

    #[test]
    fn install_path_runs_isolated_package_sequence_with_fake_tools() {
        let dir = std::env::temp_dir().join(format!("mmdeb-install-{}", std::process::id()));
        let _ = fs::remove_dir_all(&dir);
        let runner = FakeRunner::default();
        let mut cfg = sample_config(dir.clone());
        cfg.mode = IsolationMode::Auto;
        cfg.dry_run = false;

        let report = install_rootfs_with_runner(&cfg, &runner).expect("fake install succeeds");

        let commands = runner.commands.borrow();
        assert_eq!(commands[0], ("id".into(), vec!["-u".into()]));
        assert_eq!(
            commands[1],
            ("dpkg".into(), vec!["--print-architecture".into()])
        );
        assert!(commands.iter().any(|(program, args)| program == "apt-get"
            && args.first().is_some_and(|arg| arg == "update")));
        assert!(commands.iter().any(|(program, args)| program == "apt-get"
            && args.first().is_some_and(|arg| arg == "install")
            && args.contains(&"--download-only".into())));
        assert!(commands.iter().any(
            |(program, args)| program == "dpkg" && args.iter().any(|arg| arg == "--configure")
        ));
        assert!(!dir.join("var/lib/dpkg/status.plan").exists());
        assert!(dir.join("etc/apt/sources.list").is_file());
        assert!(dir.join("var/log/apt/sigmaos-bootstrap.log").is_file());
        assert!(!dir.join("usr/sbin/policy-rc.d").exists());
        assert!(!report.dry_run);
        drop(commands);
        let _ = fs::remove_dir_all(&dir);
    }

    fn sample_config(target: PathBuf) -> BootstrapConfig {
        BootstrapConfig {
            suite: "bookworm".into(),
            target,
            mirrors: vec!["https://deb.debian.org/debian".into()],
            arch: "amd64".into(),
            components: vec!["main".into(), "contrib".into()],
            variant: Variant::Minbase,
            mode: IsolationMode::Unshare,
            include: vec!["curl".into()],
            exclude: vec!["bash".into()],
            dry_run: true,
        }
    }

    #[test]
    fn resolves_packages_with_include_and_exclude() {
        // Arrange
        let cfg = sample_config(PathBuf::from("/tmp/sigmaos-mmdebstrap-test"));
        // Act
        let pkgs = cfg.resolved_packages();
        // Assert
        assert!(pkgs.contains(&"curl".to_string()));
        assert!(pkgs.contains(&"apt".to_string()));
        assert!(!pkgs.contains(&"bash".to_string()));
    }

    #[test]
    fn renders_multi_mirror_sources_list() {
        // Arrange
        let mut cfg = sample_config(PathBuf::from("/tmp/sigmaos-mmdebstrap-src"));
        cfg.mirrors
            .push("https://security.debian.org/debian-security".into());
        // Act
        let text = cfg.render_sources_list();
        // Assert
        assert!(
            text.contains("deb [arch=amd64] https://deb.debian.org/debian bookworm main contrib")
        );
        assert!(text.contains(
            "deb [arch=amd64] https://security.debian.org/debian-security bookworm main contrib"
        ));
    }

    #[test]
    fn dry_run_does_not_create_target_directory() {
        // Arrange
        let dir = std::env::temp_dir().join(format!("mmdeb-dry-{}", std::process::id()));
        let _ = fs::remove_dir_all(&dir);
        let cfg = sample_config(dir.clone());
        // Act
        let report = execute_bootstrap(&cfg).expect("dry-run should succeed");
        // Assert
        assert!(report.dry_run);
        assert!(!dir.exists());
    }

    #[test]
    fn non_dry_run_stages_skeleton_and_sources_list() {
        // Arrange
        let dir = std::env::temp_dir().join(format!("mmdeb-real-{}", std::process::id()));
        let _ = fs::remove_dir_all(&dir);
        let mut cfg = sample_config(dir.clone());
        cfg.dry_run = false;
        // Act
        let report = execute_bootstrap(&cfg).expect("staging should succeed");
        // Assert
        assert!(!report.dry_run);
        assert!(dir.join("etc/apt/sources.list").is_file());
        assert!(dir.join("var/lib/dpkg/status.plan").is_file());
        let _ = fs::remove_dir_all(&dir);
    }

    #[test]
    fn rejects_root_and_parent_traversal_paths() {
        // Arrange
        let root_cfg = sample_config(PathBuf::from("/"));
        let trav_cfg = sample_config(PathBuf::from("/tmp/../etc/evil"));
        // Act & Assert
        assert!(matches!(
            root_cfg.validate(),
            Err(BootstrapError::UnsafePath(_))
        ));
        assert!(matches!(
            trav_cfg.validate(),
            Err(BootstrapError::UnsafePath(_))
        ));
    }

    #[test]
    fn rejects_invalid_mirror_scheme_and_variant() {
        // Arrange
        let mut cfg = sample_config(PathBuf::from("/tmp/sigmaos-mmdebstrap-bad"));
        cfg.mirrors = vec!["ftp://insecure.example/debian".into()];
        // Act & Assert
        assert!(matches!(
            cfg.validate(),
            Err(BootstrapError::InvalidOption(_))
        ));
        assert!(matches!(
            Variant::parse("unknown"),
            Err(BootstrapError::InvalidOption(_))
        ));
        assert!(matches!(
            IsolationMode::parse("root"),
            Err(BootstrapError::InvalidOption(_))
        ));
    }

    #[test]
    fn validates_package_specs_without_accepting_options_or_shell_syntax() {
        assert!(valid_package_spec("curl"));
        assert!(valid_package_spec("libc6:amd64"));
        assert!(valid_package_spec("lib+example.1-2"));
        assert!(!valid_package_spec(""));
        assert!(!valid_package_spec("-oAPT::Get::AllowUnauthenticated=true"));
        assert!(!valid_package_spec("package;touch /tmp/unsafe"));
        assert!(!valid_package_spec("Package"));
        assert!(!valid_package_spec("package:"));
    }

    #[test]
    fn accepts_only_https_or_local_mirrors_without_credentials() {
        assert!(valid_mirror("https://packages.example/repository"));
        assert!(valid_mirror("file:///srv/packages"));
        assert!(!valid_mirror("http://packages.example/repository"));
        assert!(!valid_mirror("https:///repository"));
        assert!(!valid_mirror(
            "https://user:password@packages.example/repository"
        ));
        assert!(!valid_mirror(
            "https://packages.example/repository?token=secret"
        ));
        assert!(!valid_mirror(
            "https://packages.example/repository\nmalicious"
        ));
    }

    #[test]
    fn install_target_must_not_exist() {
        let parent = std::env::temp_dir().join(format!(
            "mmdeb-target-{}-{}",
            std::process::id(),
            std::thread::current().name().unwrap_or("test")
        ));
        let _ = fs::remove_dir_all(&parent);
        fs::create_dir_all(&parent).expect("create test parent");
        let target = parent.join("existing");
        fs::create_dir(&target).expect("create existing target");
        fs::write(target.join("keep"), "user data").expect("write sentinel");

        let result = prepare_install_target(&target);

        assert!(matches!(result, Err(BootstrapError::UnsafePath(_))));
        assert_eq!(
            fs::read_to_string(target.join("keep")).expect("read sentinel"),
            "user data"
        );
        fs::remove_dir_all(parent).expect("remove test parent");
    }

    #[test]
    fn interrupted_install_rolls_back_partial_target_directory() {
        // Arrange
        let dir = std::env::temp_dir().join(format!("mmdeb-rollback-{}", std::process::id()));
        let _ = fs::remove_dir_all(&dir);
        let runner = FakeRunner {
            fail_program: Some("dpkg".into()),
            ..Default::default()
        };
        let mut cfg = sample_config(dir.clone());
        cfg.mode = IsolationMode::Auto;
        cfg.dry_run = false;

        // Act
        let result = install_rootfs_with_runner(&cfg, &runner);

        // Assert
        assert!(matches!(result, Err(BootstrapError::Io(_))));
        assert!(
            !dir.exists(),
            "partial target directory must be removed on interrupted install"
        );
    }

    #[test]
    fn cross_arch_install_stages_qemu_emulator_when_available() {
        // Arrange
        let base = std::env::temp_dir().join(format!("mmdeb-cross-{}", std::process::id()));
        let _ = fs::remove_dir_all(&base);
        fs::create_dir_all(&base).expect("create temp base");
        let emu_src = base.join("qemu-aarch64-static");
        fs::write(&emu_src, b"#!/bin/sh\n").expect("write fake qemu");
        let target = base.join("rootfs");
        let runner = FakeRunner {
            emulator_path: Some(emu_src),
            ..Default::default()
        };
        let mut cfg = sample_config(target.clone());
        cfg.arch = "arm64".into();
        cfg.mode = IsolationMode::Auto;
        cfg.dry_run = false;

        // Act
        let report =
            install_rootfs_with_runner(&cfg, &runner).expect("cross-arch install succeeds");

        // Assert
        assert!(!report.dry_run);
        assert!(target.join("usr/bin/qemu-aarch64-static").is_file());
        let _ = fs::remove_dir_all(&base);
    }

    #[test]
    fn cross_arch_install_fails_fast_when_emulator_missing() {
        // Arrange
        let target = std::env::temp_dir().join(format!("mmdeb-noemu-{}", std::process::id()));
        let _ = fs::remove_dir_all(&target);
        let runner = FakeRunner::default();
        let mut cfg = sample_config(target.clone());
        cfg.arch = "arm64".into();
        cfg.mode = IsolationMode::Auto;
        cfg.dry_run = false;

        // Act
        let result = install_rootfs_with_runner(&cfg, &runner);

        // Assert
        assert!(matches!(result, Err(BootstrapError::InvalidOption(_))));
        assert!(!target.exists());
    }
}
