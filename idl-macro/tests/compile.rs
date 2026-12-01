//! IDL macro compile-time UI tests.

#[test]
fn ui() {
    mirror_idl_fixtures();

    let tests = trybuild::TestCases::new();
    tests.pass("tests/ui/pass/*.rs");
    tests.compile_fail("tests/ui/fail/*.rs");
}

fn mirror_idl_fixtures() {
    let source_root = std::path::Path::new(env!("CARGO_MANIFEST_DIR")).join("tests/ui");
    let target_root = trybuild_manifest_dir().join("tests/ui");
    // trybuild reuses its generated crate, so rebuild the mirror to avoid stale removed JSON fixtures.
    if target_root.exists() {
        std::fs::remove_dir_all(&target_root).expect("remove stale trybuild fixture mirror");
    }
    copy_idl_jsons(&source_root, &target_root);
}

fn trybuild_manifest_dir() -> std::path::PathBuf {
    target_dir()
        .join("tests")
        .join("trybuild")
        .join(env!("CARGO_PKG_NAME"))
}

fn target_dir() -> std::path::PathBuf {
    if let Some(target_dir) = std::env::var_os("CARGO_TARGET_DIR") {
        return target_dir.into();
    }

    let mut path = std::env::current_exe().expect("current test executable path");
    path.pop();
    if path.ends_with("deps") {
        path.pop();
    }
    path.pop();
    path
}

fn copy_idl_jsons(source_dir: &std::path::Path, target_dir: &std::path::Path) {
    for entry in std::fs::read_dir(source_dir).expect("read trybuild fixture directory") {
        let entry = entry.expect("read trybuild fixture entry");
        let source_path = entry.path();
        let target_path = target_dir.join(entry.file_name());

        if source_path.is_dir() {
            copy_idl_jsons(&source_path, &target_path);
            continue;
        }
        if source_path
            .extension()
            .and_then(|extension| extension.to_str())
            != Some("json")
        {
            continue;
        }

        std::fs::create_dir_all(target_dir).expect("create trybuild fixture target directory");
        std::fs::copy(&source_path, target_path).expect("copy IDL fixture into trybuild crate");
    }
}
