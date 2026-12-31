#![cfg(windows)]
use std::process::Command;

#[test]
fn passes_output_and_exit_status() {
    let output = Command::new(env!("CARGO_BIN_EXE_wirusto-cmd"))
        .args(["/c", "echo", "WiRusto"])
        .output()
        .unwrap();
    assert!(output.status.success());
    assert_eq!(
        String::from_utf8(output.stdout).unwrap().trim_end(),
        "WiRusto"
    );
    let status = Command::new(env!("CARGO_BIN_EXE_wirusto-cmd"))
        .args(["/c", "exit", "/b", "37"])
        .status()
        .unwrap();
    assert_eq!(status.code(), Some(37));
}
