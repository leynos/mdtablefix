//! Tests the mode assigned when a replacement temporary file is first opened.

use std::{fs, os::unix::fs::PermissionsExt};

use camino::Utf8Path;
use cap_std::{ambient_authority, fs_utf8::Dir};
use tempfile::tempdir;

use super::create_temporary_file;

#[test]
fn create_temporary_file_starts_with_owner_only_permissions() {
    let dir = tempdir().expect("create temporary directory");
    let test_binary = std::env::current_exe().expect("locate the current test binary");
    let output = std::process::Command::new("sh")
        .args(["-c", "umask 000; exec \"$@\"", "sh"])
        .arg(test_binary)
        .args([
            "io::tests::initial_mode_tests::temporary_file_has_private_initial_mode",
            "--exact",
            "--ignored",
            "--nocapture",
        ])
        .current_dir(dir.path())
        .output()
        .expect("run the initial-mode test with a permissive umask");
    let stdout = String::from_utf8_lossy(&output.stdout);
    let stderr = String::from_utf8_lossy(&output.stderr);

    assert!(
        output.status.success(),
        "the initial-mode child must pass; stdout: {stdout}; stderr: {stderr}"
    );
    let sentinel = dir.path().join("initial-mode-child-ran");
    let sentinel_metadata =
        fs::metadata(sentinel).expect("the exactly selected initial-mode child must run");
    assert!(
        sentinel_metadata.is_file(),
        "the child must create its sentinel"
    );
}

#[test]
#[ignore = "the parent test runs this under a permissive umask"]
fn temporary_file_has_private_initial_mode() {
    let dir = tempdir().expect("create temporary directory");
    let control = dir.path().join("ordinary-file");
    fs::write(&control, "control").expect("create an ordinary file under the child umask");
    let control_mode = fs::metadata(&control)
        .expect("inspect the ordinary control file")
        .permissions()
        .mode()
        & 0o777;
    assert_eq!(
        control_mode, 0o666,
        "the child process must have a permissive umask"
    );

    let root = Utf8Path::from_path(dir.path()).expect("convert the temporary directory to UTF-8");
    let directory =
        Dir::open_ambient_dir(root, ambient_authority()).expect("open the directory capability");
    let (temp, file) = create_temporary_file(&directory, Utf8Path::new("sample.md"))
        .expect("create an initially private temporary file");
    let metadata = directory
        .metadata(&temp)
        .expect("inspect the temporary file before writing");
    let mode = cap_std::fs_utf8::PermissionsExt::mode(&metadata.permissions()) & 0o777;

    assert_eq!(metadata.len(), 0, "the temporary file is still empty");
    assert_eq!(
        mode & !0o600,
        0,
        "the initial temporary mode must allow access only to the owner"
    );

    drop(file);
    directory
        .remove_file(&temp)
        .expect("remove the inspected temporary file");
    fs::File::create_new("initial-mode-child-ran")
        .expect("record that the child test ran without replacing a file");
}
