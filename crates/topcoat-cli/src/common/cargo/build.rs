use std::{
    fmt, io,
    path::{Path, PathBuf},
    process::Stdio,
    time::SystemTime,
};

use clap::Args;
use console::style;
use tokio::{io::AsyncReadExt, process::Command};

use super::{
    messages::Messages, metadata::Metadata, progress::ProgressScanner, stderr::StderrTail,
};

/// Which target `cargo build` compiles, with which profile, features and target triple.
#[derive(Clone, Default)]
pub struct BuildOpts {
    pub bin: Option<String>,
    pub package: Option<String>,
    /// The cargo profile to build with, or `None` for the default (`dev`).
    pub profile: Option<String>,
    /// Feature lists to activate, each passed to cargo as one `--features` value.
    pub features: Vec<String>,
    pub all_features: bool,
    pub no_default_features: bool,
    /// The target triple to build for, or `None` for the host.
    pub target: Option<String>,
}

impl BuildOpts {
    /// Builds the selected target and returns its linked output path. Reports Cargo's
    /// progress counts through `on_progress`.
    ///
    /// Accepts executables and dynamic libraries as outputs.
    pub async fn build(
        &self,
        mut on_progress: impl FnMut(u64, u64) + Send + 'static,
    ) -> Result<PathBuf, BuildError> {
        let bin = self.bin().await;
        let mut child = self
            .command(bin.as_deref())
            .stdout(Stdio::piped())
            .stderr(Stdio::piped())
            .kill_on_drop(true)
            .spawn()
            .map_err(BuildError::Spawn)?;

        let mut stdout = child.stdout.take().expect("stdout piped");
        let mut stderr = child.stderr.take().expect("stderr piped");

        let stderr_task = tokio::spawn(async move {
            let mut captured = StderrTail::new();
            let mut progress = ProgressScanner::new();
            let mut buf = [0u8; 1024];
            loop {
                match stderr.read(&mut buf).await {
                    Ok(0) | Err(_) => break,
                    Ok(n) => {
                        captured.push(&buf[..n]);
                        if let Some((current, total)) = progress.push(&buf[..n]) {
                            on_progress(current, total);
                        }
                    }
                }
            }
            captured
        });

        let stdout_task = tokio::spawn(async move {
            let mut out = Vec::new();
            let _ = stdout.read_to_end(&mut out).await;
            out
        });

        let status = child.wait().await.map_err(BuildError::Wait)?;
        let stdout_bytes = stdout_task.await.unwrap_or_default();
        let stderr = stderr_task.await.unwrap_or_default();

        let messages = Messages::parse(&String::from_utf8_lossy(&stdout_bytes));

        if !status.success() {
            return Err(BuildError::Failed {
                diagnostics: messages.failure_diagnostics(&stderr),
            });
        }

        let mut artifacts = messages.artifacts();
        match artifacts.len() {
            0 => Err(BuildError::NoArtifact),
            1 => Ok(artifacts.remove(0)),
            _ => Err(BuildError::Multiple(artifacts)),
        }
    }

    /// [`Self::build`], plus the contents of the produced file.
    pub async fn build_and_read(
        &self,
        on_progress: impl FnMut(u64, u64) + Send + 'static,
    ) -> Result<(PathBuf, Vec<u8>), BuildError> {
        let path = self.build(on_progress).await?;
        let bytes = std::fs::read(&path).map_err(BuildError::Read)?;
        Ok((path, bytes))
    }

    /// The bin target to build: the one `--bin` names, or else the `[package]
    /// default-run` of the package being built, the same one a bare `cargo run` picks.
    /// Without either, `cargo build` links every bin target of the package.
    async fn bin(&self) -> Option<String> {
        if let Some(bin) = &self.bin {
            return Some(bin.clone());
        }
        Metadata::workspace()
            .await?
            .default_run_for_build(self.package.as_deref())
    }

    /// The `cargo build` invocation for these options, building `bin` when given.
    fn command(&self, bin: Option<&str>) -> Command {
        let mut cmd = Command::new("cargo");
        cmd.args(["build", "--message-format=json-diagnostic-rendered-ansi"]);
        cmd.env("CARGO_TERM_PROGRESS_WHEN", "always");
        cmd.env("CARGO_TERM_PROGRESS_WIDTH", "80");
        if let Some(bin) = bin {
            cmd.args(["--bin", bin]);
        }
        if let Some(package) = &self.package {
            cmd.args(["--package", package]);
        }
        // `--profile <name>` covers every profile: `--profile release` is
        // exactly equivalent to `--release`, and `--profile dev` to passing
        // nothing.
        if let Some(profile) = &self.profile {
            cmd.args(["--profile", profile]);
        }
        for features in &self.features {
            cmd.args(["--features", features]);
        }
        if self.all_features {
            cmd.arg("--all-features");
        }
        if self.no_default_features {
            cmd.arg("--no-default-features");
        }
        if let Some(target) = &self.target {
            cmd.args(["--target", target]);
        }
        cmd
    }
}

/// Command-line flags for choosing a build target, profile, features and target
/// triple. Convert to [`BuildOpts`] before building.
#[derive(Args)]
pub struct BuildFlags {
    /// Build the named binary target
    #[arg(long)]
    pub bin: Option<String>,
    /// Build the named package
    #[arg(short, long)]
    pub package: Option<String>,
    /// Build with the `release` profile
    #[arg(short, long, conflicts_with = "profile")]
    pub release: bool,
    /// Build with the named cargo profile
    #[arg(long, value_name = "NAME")]
    pub profile: Option<String>,
    /// Space or comma separated list of features to activate
    #[arg(short = 'F', long, value_name = "FEATURES")]
    pub features: Vec<String>,
    /// Activate all available features
    #[arg(long)]
    pub all_features: bool,
    /// Do not activate the `default` feature
    #[arg(long)]
    pub no_default_features: bool,
    /// Build for the target triple
    #[arg(long, value_name = "TRIPLE")]
    pub target: Option<String>,
}

impl From<BuildFlags> for BuildOpts {
    fn from(flags: BuildFlags) -> Self {
        // `--release` is shorthand for `--profile release`; the two are
        // mutually exclusive, so at most one of these is set.
        let profile = flags
            .profile
            .or_else(|| flags.release.then(|| "release".to_string()));
        Self {
            bin: flags.bin,
            package: flags.package,
            profile,
            features: flags.features,
            all_features: flags.all_features,
            no_default_features: flags.no_default_features,
            target: flags.target,
        }
    }
}

pub enum BuildError {
    Spawn(io::Error),
    Wait(io::Error),
    /// Cargo reported a failed build. `diagnostics` is the error output to
    /// show, from [`Messages::failure_diagnostics`].
    Failed {
        diagnostics: String,
    },
    NoArtifact,
    Multiple(Vec<PathBuf>),
    Read(io::Error),
}

impl BuildError {
    pub fn print_and_exit(self) -> ! {
        eprintln!("{}", style(self.to_string()).red().bold());
        if let Self::Failed { diagnostics } = &self
            && !diagnostics.is_empty()
        {
            eprintln!();
            eprintln!("{diagnostics}");
        }
        std::process::exit(1);
    }
}

impl fmt::Display for BuildError {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        match self {
            Self::Spawn(e) => write!(f, "failed to spawn cargo build: {e}"),
            Self::Wait(e) => write!(f, "failed to wait for cargo build: {e}"),
            Self::Failed { .. } => write!(f, "build failed"),
            Self::NoArtifact => write!(
                f,
                "cargo build produced no executable or library to bundle; the crate must be a `bin`, `cdylib`, or `dylib` target"
            ),
            Self::Multiple(paths) => {
                write!(
                    f,
                    "cargo produced multiple targets; pass --bin or --package to choose one, or set `[package] default-run` in Cargo.toml:"
                )?;
                for p in paths {
                    write!(f, "\n  {}", p.display())?;
                }
                Ok(())
            }
            Self::Read(e) => write!(f, "failed to read executable: {e}"),
        }
    }
}

impl fmt::Debug for BuildError {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        fmt::Display::fmt(self, f)
    }
}

impl std::error::Error for BuildError {}

/// File metadata used to detect whether a build changed the executable. Cargo leaves
/// the file untouched when it does not need to relink it.
#[derive(PartialEq)]
pub struct BuildStamp {
    path: PathBuf,
    modified: SystemTime,
    len: u64,
}

impl BuildStamp {
    /// Read the stamp of the executable at `path`, or `None` when it cannot
    /// be inspected.
    pub fn of(path: &Path) -> Option<Self> {
        let metadata = std::fs::metadata(path).ok()?;
        Some(Self {
            path: path.to_path_buf(),
            modified: metadata.modified().ok()?,
            len: metadata.len(),
        })
    }
}

#[cfg(test)]
mod tests {
    use clap::Parser;

    use super::*;

    #[derive(Parser)]
    struct Cli {
        #[command(flatten)]
        build: BuildFlags,
    }

    /// The arguments `cargo build` receives when the CLI is given `flags`.
    fn cargo_args(flags: &[&str]) -> Vec<String> {
        let args = std::iter::once("topcoat").chain(flags.iter().copied());
        let opts = BuildOpts::from(Cli::try_parse_from(args).unwrap().build);
        opts.command(None)
            .as_std()
            .get_args()
            .map(|arg| arg.to_string_lossy().into_owned())
            .collect()
    }

    fn has_option(args: &[String], name: &str, value: &str) -> bool {
        args.windows(2)
            .any(|pair| pair[0] == name && pair[1] == value)
    }

    #[test]
    fn forwards_feature_and_target_flags() {
        let args = cargo_args(&[
            "--features",
            "web ssr",
            "-F",
            "extra",
            "--all-features",
            "--no-default-features",
            "--target",
            "wasm32-unknown-unknown",
        ]);

        assert!(has_option(&args, "--features", "web ssr"), "{args:?}");
        assert!(has_option(&args, "--features", "extra"), "{args:?}");
        assert!(args.iter().any(|arg| arg == "--all-features"), "{args:?}");
        assert!(
            args.iter().any(|arg| arg == "--no-default-features"),
            "{args:?}"
        );
        assert!(
            has_option(&args, "--target", "wasm32-unknown-unknown"),
            "{args:?}"
        );
    }

    #[test]
    fn leaves_feature_and_target_selection_to_cargo_by_default() {
        let args = cargo_args(&[]);

        for flag in [
            "--features",
            "--all-features",
            "--no-default-features",
            "--target",
        ] {
            assert!(!args.iter().any(|arg| arg == flag), "{args:?}");
        }
    }
}
