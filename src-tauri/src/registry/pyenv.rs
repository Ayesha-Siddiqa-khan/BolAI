//! Finding a Python environment that already has a package installed, by
//! looking at directories only. Nothing is executed or imported.

use std::path::{Path, PathBuf};

const MAX_DEPTH: usize = 3;

/// The interpreter inside a virtual environment folder, if there is one.
pub fn python_in_venv(venv: &Path) -> Option<PathBuf> {
    [
        venv.join("Scripts").join("python.exe"),
        venv.join("bin").join("python"),
    ]
    .into_iter()
    .find(|p| p.is_file())
}

/// Whether the environment's site-packages holds a top-level package folder.
pub fn venv_has_package(venv: &Path, package: &str) -> bool {
    if venv
        .join("Lib")
        .join("site-packages")
        .join(package)
        .is_dir()
    {
        return true;
    }
    // POSIX layout: lib/pythonX.Y/site-packages
    std::fs::read_dir(venv.join("lib"))
        .into_iter()
        .flatten()
        .flatten()
        .any(|e| e.path().join("site-packages").join(package).is_dir())
}

/// Interpreters under `root` (to a small depth) whose environment has `package`.
pub fn find_pythons_with(root: &Path, package: &str) -> Vec<PathBuf> {
    let mut out = vec![];
    walk(root, 0, package, &mut out);
    out
}

fn walk(dir: &Path, depth: usize, package: &str, out: &mut Vec<PathBuf>) {
    if depth > MAX_DEPTH {
        return;
    }
    if dir.join("pyvenv.cfg").is_file() {
        if venv_has_package(dir, package) {
            if let Some(py) = python_in_venv(dir) {
                out.push(py);
            }
        }
        return; // do not descend into an environment
    }
    let Ok(rd) = std::fs::read_dir(dir) else {
        return;
    };
    for e in rd.flatten() {
        let Ok(ft) = e.file_type() else { continue };
        if ft.is_dir() && !ft.is_symlink() {
            walk(&e.path(), depth + 1, package, out);
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use std::fs;

    fn make_venv(root: &Path, name: &str, pkg: Option<&str>) -> PathBuf {
        let v = root.join(name);
        fs::create_dir_all(v.join("Scripts")).unwrap();
        fs::write(v.join("pyvenv.cfg"), "home = x").unwrap();
        fs::write(v.join("Scripts").join("python.exe"), b"").unwrap();
        if let Some(p) = pkg {
            fs::create_dir_all(v.join("Lib").join("site-packages").join(p)).unwrap();
        }
        v
    }

    #[test]
    fn finds_only_environments_with_the_package() {
        let t = tempfile::tempdir().unwrap();
        make_venv(t.path(), "a/venv", Some("faster_whisper"));
        make_venv(t.path(), "b/venv", Some("numpy"));
        make_venv(t.path(), ".venv", None);
        let found = find_pythons_with(t.path(), "faster_whisper");
        assert_eq!(found.len(), 1);
        assert!(found[0].starts_with(t.path().join("a")));
    }

    #[test]
    fn no_environment_means_no_candidates() {
        let t = tempfile::tempdir().unwrap();
        fs::create_dir_all(t.path().join("model")).unwrap();
        assert!(find_pythons_with(t.path(), "faster_whisper").is_empty());
    }
}
