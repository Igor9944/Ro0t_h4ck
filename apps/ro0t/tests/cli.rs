#[test]
fn no_arguments_prints_public_help_and_succeeds() {
    let output = std::process::Command::new(env!("CARGO_BIN_EXE_ro0t"))
        .output()
        .expect("run ro0t without arguments");

    assert!(
        output.status.success(),
        "stderr: {}",
        String::from_utf8_lossy(&output.stderr)
    );
    let stdout = String::from_utf8_lossy(&output.stdout);
    assert!(stdout.contains("Usage: ro0t"), "help was:\n{stdout}");
}
