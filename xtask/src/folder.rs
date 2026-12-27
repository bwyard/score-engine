//! Which working copy a build folder belongs to. Cargo takes two copies of this repository for the same one, so in a
//! build folder that they share it runs the tests of the other copy.

use std::env;
use std::fs;
use std::io::ErrorKind;
use std::path::{Path, PathBuf};

use anyhow::{Context, bail};

/// Written beside this program, so `cargo clean` takes it away with everything it is about.
const OWNER: &str = "xtask-working-copy.txt";

/// The working copy that this was started from. `cargo run` says it. Without that, it is the one this was built from.
pub fn workspace_root() -> PathBuf {
    let package = env::var_os("CARGO_MANIFEST_DIR")
        .map_or_else(|| PathBuf::from(env!("CARGO_MANIFEST_DIR")), PathBuf::from);
    package
        .parent()
        .map_or_else(|| PathBuf::from("."), Path::to_path_buf)
}

/// Fails when the build folder has been used by another working copy.
pub fn claim(build: &Path, root: &Path) -> anyhow::Result<()> {
    let root = fs::canonicalize(root)
        .with_context(|| format!("looking for {}", root.display()))?
        .display()
        .to_string()
        // Windows puts this before every full path.
        .replace(r"\\?\", "");
    let file = build.join(OWNER);
    match fs::read_to_string(&file) {
        Ok(owner) if owner == root => Ok(()),
        Ok(owner) => bail!(
            "the build folder {} belongs to another working copy, and its tests would run instead of these\n  \
             it belongs to: {owner}\n  this one is:   {root}\n\
             give this one a folder of its own with CARGO_TARGET_DIR, or run `cargo clean` first",
            build.display()
        ),
        Err(error) if error.kind() == ErrorKind::NotFound => {
            fs::write(&file, root).with_context(|| format!("writing {}", file.display()))
        }
        Err(error) => Err(error).with_context(|| format!("reading {}", file.display())),
    }
}

/// Where this program was built.
pub fn build_folder() -> anyhow::Result<PathBuf> {
    let program = env::current_exe().context("looking for this program")?;
    program
        .parent()
        .map(Path::to_path_buf)
        .context("this program is in no folder")
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn a_build_folder_belongs_to_the_first_copy_that_uses_it() -> anyhow::Result<()> {
        let all = env::temp_dir().join(format!("xtask-folder-{}", std::process::id()));
        let [build, first, second] = ["build", "first", "second"].map(|name| all.join(name));
        for folder in [&build, &first, &second] {
            fs::create_dir_all(folder)?;
        }
        let results = [&first, &first, &second].map(|root| claim(&build, root));
        fs::remove_file(build.join(OWNER))?;
        let cleaned = claim(&build, &second);
        // Not a text, so nobody can say whose it is.
        fs::write(build.join(OWNER), [0xff])?;
        let unreadable = claim(&build, &second);
        fs::remove_dir_all(&all)?;

        let [new, again, other] = results.map(|result| result.err().map(|err| err.to_string()));
        assert_eq!([new, again], [None, None]);
        assert!(other.is_some_and(|text| text.contains("first")
            && text.contains("CARGO_TARGET_DIR")
            && !text.contains(r"\?\")
            && !text.contains(r" \")));
        assert!(cleaned.is_ok(), "{cleaned:?}");
        assert!(unreadable.is_err());
        Ok(())
    }
}
