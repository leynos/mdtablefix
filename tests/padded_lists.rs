//! CLI regression for ordered lists crossing the padding boundary.

use assert_cmd::Command;

#[test]
fn padded_markers_continue_at_ten() {
    Command::cargo_bin("mdtablefix")
        .expect("the mdtablefix executable must be built")
        .arg("--renumber")
        .write_stdin("08. eight\n\n09. nine\n\n10. ten\n\n11. eleven\n")
        .assert()
        .success()
        .stdout("1. eight\n\n2. nine\n\n3. ten\n\n4. eleven\n");
}
