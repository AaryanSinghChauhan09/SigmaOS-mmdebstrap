// SPDX-License-Identifier: GPL-3.0-or-later
//! Multi-mirror Debian-compatible rootfs and chroot bootstrapper.

#![forbid(unsafe_code)]
#![deny(clippy::all)]

use std::collections::BTreeSet;
use std::fmt;
use std::fs;
use std::path::{Path, PathBuf};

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
            if !(m.starts_with("https://") || m.starts_with("http://") || m.starts_with("file://"))
            {
                return Err(BootstrapError::InvalidOption(format!(
                    "mirror '{m}' must use https://, http://, or file://"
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

/// Stage the rootfs directory skeleton, `sources.list`, and package manifest.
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

    for rel in &skeleton {
        let dir = cfg.target.join(rel);
        fs::create_dir_all(&dir).map_err(|e| BootstrapError::Io(e.to_string()))?;
    }
    fs::write(
        cfg.target.join("etc/apt/sources.list"),
        cfg.render_sources_list(),
    )
    .map_err(|e| BootstrapError::Io(e.to_string()))?;
    fs::write(
        cfg.target.join("var/lib/dpkg/status.plan"),
        format!("{}\n", packages.join("\n")),
    )
    .map_err(|e| BootstrapError::Io(e.to_string()))?;

    Ok(BootstrapReport {
        packages,
        staged_dirs: skeleton.len(),
        dry_run: false,
    })
}

#[cfg(test)]
mod tests {
    use super::*;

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
}
