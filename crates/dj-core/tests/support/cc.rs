// Builds the C libraries the tests load: the test cores (tests/testcore) and the toy decoder
// plugin (tests/testdecoder). Not a test itself: each test file that needs one includes this
// file with `#[path]`, from whichever crate it is in.

use std::hash::{Hash, Hasher};
use std::path::{Path, PathBuf};
use std::process::Command;

/// Builds `source` (a path under crates/dj-core/tests/) as a shared library at `lib`, with
/// the compiler flags `defs`. None where there is no C compiler, or it fails: the caller
/// skips its test.
///
/// Each source and set of flags is compiled once and kept beside the test programs; after
/// that `lib` is a copy. The kept library is named for the contents of the source and of
/// dj's headers, so a change to either builds it again.
pub fn shared_library(source: &str, defs: &[&str], lib: &Path) -> Option<PathBuf> {
    let repo = Path::new(env!("CARGO_MANIFEST_DIR")).join("../..");
    let src = repo.join("crates/dj-core/tests").join(source);
    let mut key = std::collections::hash_map::DefaultHasher::new();
    std::fs::read(&src).ok()?.hash(&mut key);
    defs.hash(&mut key);
    let mut headers: Vec<PathBuf> = std::fs::read_dir(repo.join("include")).into_iter().flatten().flatten().map(|e| e.path()).collect();
    headers.sort();
    for h in headers {
        std::fs::read(&h).unwrap_or_default().hash(&mut key);
    }
    let kept = std::env::current_exe().ok()?.parent()?.join("dj-test-cc");
    std::fs::create_dir_all(&kept).ok()?;
    let built = kept.join(format!("{:016x}.{}", key.finish(), std::env::consts::DLL_EXTENSION));
    if !built.exists() {
        // Built under another name and moved into place, so a test running at the same
        // time never copies half a file.
        let part = kept.join(format!("{:016x}-{}.part", key.finish(), std::process::id()));
        if compile(source, defs, &part).is_none() {
            let _ = std::fs::remove_file(&part);
            return None;
        }
        if std::fs::rename(&part, &built).is_err() {
            let _ = std::fs::remove_file(&part);
        }
    }
    std::fs::copy(&built, lib).ok()?;
    Some(lib.to_path_buf())
}

/// As `shared_library`, compiled straight to `lib` every time. For a test that depends on
/// what the linker records about where the library was built: on macOS that is its install
/// name, which a kept copy doesn't have.
#[allow(dead_code)] // not every test file that includes this needs it
pub fn compile(source: &str, defs: &[&str], lib: &Path) -> Option<PathBuf> {
    let src = Path::new(env!("CARGO_MANIFEST_DIR")).join("../../crates/dj-core/tests").join(source);
    let ok = Command::new("cc").args(["-shared", "-fPIC", "-O1"]).args(defs).arg("-o").arg(lib).arg(&src).status().ok()?.success();
    ok.then(|| lib.to_path_buf())
}
