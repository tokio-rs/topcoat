//! The shared Topcoat cache for files downloaded at build time.
//!
//! The cache lives at `topcoat/cache/<scope>` inside the Cargo target
//! directory, so it is shared by every package of a workspace and survives
//! changes to a package's build fingerprint, though not `cargo clean`.

use std::{
    env,
    path::{Path, PathBuf},
};

/// The Topcoat cache directory for `scope` inside `target_dir`:
/// `<target_dir>/topcoat/cache/<scope>`.
#[must_use]
pub fn cache_dir_in(target_dir: impl AsRef<Path>, scope: &str) -> PathBuf {
    target_dir
        .as_ref()
        .join("topcoat")
        .join("cache")
        .join(scope)
}

/// The Topcoat cache directory for `scope` of the build the calling build
/// script runs in, located by resolving the Cargo target directory (or its
/// target-triple subdirectory, for cross builds) from `OUT_DIR`.
///
/// Returns `None` when `OUT_DIR` is unset or does not follow Cargo's
/// `build/<package>-<hash>/out` or `build/<package>/<hash>/out` layout.
#[must_use]
pub fn cache_dir(scope: &str) -> Option<PathBuf> {
    let out_dir = PathBuf::from(env::var_os("OUT_DIR")?);
    Some(cache_dir_in(target_dir(&out_dir)?, scope))
}

/// The Cargo target directory (or its target-triple subdirectory) containing
/// `out_dir`, which Cargo lays out as
/// `<target>[/<triple>]/<profile>/build/<package>-<hash>/out` or
/// `<target>[/<triple>]/<profile>/build/<package>/<hash>/out`.
fn target_dir(out_dir: &Path) -> Option<&Path> {
    if out_dir.file_name()? != "out" {
        return None;
    }
    let unit = out_dir.parent()?;
    let unit_name = unit.file_name()?.to_str()?;
    let parent = unit.parent()?;
    // The hash position distinguishes the layouts even if the package or profile is named `build`.
    let (build, hash) = match unit_name.rsplit_once('-') {
        Some((package, hash)) if !package.is_empty() => (parent, hash),
        Some(_) => return None,
        None => (parent.parent()?, unit_name),
    };
    if build.file_name()? != "build"
        || hash.is_empty()
        || !hash.bytes().all(|b| b.is_ascii_hexdigit())
    {
        return None;
    }
    build.parent()?.parent()
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn target_dirs_resolve_from_out_dirs() {
        let dir = target_dir(Path::new("/repo/target/debug/build/app-0123abc/out"));
        assert_eq!(dir, Some(Path::new("/repo/target")));
    }

    #[test]
    fn cross_builds_resolve_to_the_triple_subdirectory() {
        let out_dir = "/repo/target/aarch64-unknown-linux-gnu/release/build/app-0123abc/out";
        let dir = target_dir(Path::new(out_dir));
        assert_eq!(
            dir,
            Some(Path::new("/repo/target/aarch64-unknown-linux-gnu"))
        );
    }

    #[test]
    fn cargo_build_dir_layout_resolves_shared_cache() {
        let dir = target_dir(Path::new(
            "/repo/target/debug/build/my-app/54274c4896edc9ee/out",
        ));
        assert_eq!(dir, Some(Path::new("/repo/target")));
    }

    #[test]
    fn cargo_build_dir_layout_resolves_cross_builds() {
        let out_dir = "/repo/target/aarch64-unknown-linux-gnu/release/build/app/0123abc/out";
        assert_eq!(
            target_dir(Path::new(out_dir)),
            Some(Path::new("/repo/target/aarch64-unknown-linux-gnu"))
        );
    }

    #[test]
    fn package_named_build_resolves_to_target_dir() {
        let dir = target_dir(Path::new("/repo/target/debug/build/build/0123abc/out"));
        assert_eq!(dir, Some(Path::new("/repo/target")));
    }

    #[test]
    fn custom_profile_named_build_resolves_in_both_layouts() {
        for out_dir in [
            "/repo/target/build/build/my-app-0123abc/out",
            "/repo/target/build/build/my-app/0123abc/out",
        ] {
            assert_eq!(
                target_dir(Path::new(out_dir)),
                Some(Path::new("/repo/target"))
            );
        }
    }

    #[test]
    fn foreign_layouts_do_not_resolve() {
        assert_eq!(target_dir(Path::new("/sandbox/outputs/out")), None);
        assert_eq!(target_dir(Path::new("/")), None);
        assert_eq!(
            target_dir(Path::new("/repo/target/debug/build/app/not-a-hash/out")),
            None
        );
        assert_eq!(
            target_dir(Path::new("/repo/target/debug/build/app-0123abc/other")),
            None
        );
    }

    #[test]
    fn cache_dirs_follow_the_shared_convention() {
        assert_eq!(
            cache_dir_in("/repo/target", "assets"),
            PathBuf::from("/repo/target/topcoat/cache/assets")
        );
    }
}
