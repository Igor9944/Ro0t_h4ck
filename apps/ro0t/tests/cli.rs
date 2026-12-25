fn run_ro0t(args: &[&str]) -> std::process::Output {
    std::process::Command::new(env!("CARGO_BIN_EXE_ro0t"))
        .args(args)
        .output()
        .expect("run ro0t")
}

struct ChildGuard(std::process::Child);

impl Drop for ChildGuard {
    fn drop(&mut self) {
        let _ = self.0.kill();
        let _ = self.0.wait();
    }
}

fn read_stream(
    stream: impl std::io::Read + Send + 'static,
) -> (
    std::sync::Arc<std::sync::Mutex<String>>,
    std::thread::JoinHandle<()>,
) {
    let buffer = std::sync::Arc::new(std::sync::Mutex::new(String::new()));
    let sink = std::sync::Arc::clone(&buffer);
    let handle = std::thread::spawn(move || {
        use std::io::BufRead;
        let reader = std::io::BufReader::new(stream);
        for line in reader.lines() {
            let Ok(line) = line else {
                break;
            };
            let mut text = sink.lock().unwrap_or_else(|error| error.into_inner());
            text.push_str(&line);
            text.push('\n');
        }
    });
    (buffer, handle)
}

#[test]
fn dashboard_runs_on_loopback_and_stop_command_shuts_it_down() {
    use std::{
        process::{Command, Stdio},
        time::{Duration, Instant},
    };

    let unique = std::time::SystemTime::now()
        .duration_since(std::time::UNIX_EPOCH)
        .unwrap()
        .as_nanos();
    let dir = std::env::temp_dir().join(format!(
        "ro0t-cli-dashboard-{}-{unique}",
        std::process::id()
    ));
    std::fs::create_dir_all(&dir).unwrap();
    let runtime_path = dir.join("console-runtime.json");
    let envs = [
        ("RO0T_CLI_DB_PATH", dir.join("console.sqlite3")),
        ("RO0T_CLI_CONFIG_PATH", dir.join("config.toml")),
        ("RO0T_CONSOLE_RUNTIME_PATH", runtime_path.clone()),
    ];

    let mut command = Command::new(env!("CARGO_BIN_EXE_ro0t"));
    command
        .args(["dashboard", "--port", "0", "--no-open"])
        .stdin(Stdio::null())
        .stdout(Stdio::piped())
        .stderr(Stdio::piped());
    for (key, value) in &envs {
        command.env(key, value);
    }
    let child = command.spawn().expect("spawn ro0t dashboard");
    let mut guard = ChildGuard(child);
    let (stdout, stdout_reader) = read_stream(guard.0.stdout.take().unwrap());
    let (stderr, stderr_reader) = read_stream(guard.0.stderr.take().unwrap());

    let deadline = Instant::now() + Duration::from_secs(20);
    let url = loop {
        let ready_url = {
            let text = stdout.lock().unwrap_or_else(|error| error.into_inner());
            if text.contains("Console prête") {
                text.split_whitespace()
                    .find(|token| token.starts_with("http://127.0.0.1:"))
                    .map(str::to_owned)
            } else {
                None
            }
        };
        if let Some(url) = ready_url {
            break url;
        }
        if Instant::now() >= deadline {
            panic!(
                "dashboard did not become ready; stdout={:?} stderr={:?}",
                *stdout.lock().unwrap_or_else(|error| error.into_inner()),
                *stderr.lock().unwrap_or_else(|error| error.into_inner())
            );
        }
        std::thread::sleep(Duration::from_millis(50));
    };

    let (port, token) = url
        .strip_prefix("http://127.0.0.1:")
        .and_then(|rest| rest.split_once("/#ro0t_token="))
        .expect("dashboard URL with token fragment");
    let port: u16 = port.parse().expect("numeric dashboard port");
    assert_eq!(token.len(), 64, "token length: {token:?}");
    assert!(token.chars().all(|c| c.is_ascii_hexdigit()));

    let runtime_raw = std::fs::read_to_string(&runtime_path).expect("runtime file written");
    let runtime: serde_json::Value = serde_json::from_str(&runtime_raw).expect("runtime json");
    assert_eq!(runtime["port"], u64::from(port));
    assert_eq!(runtime["token"], token);

    let mut stop_command = Command::new(env!("CARGO_BIN_EXE_ro0t"));
    stop_command.arg("stop");
    for (key, value) in &envs {
        stop_command.env(key, value);
    }
    let stop = stop_command.output().expect("run ro0t stop");
    assert!(
        stop.status.success(),
        "stop failed: {}",
        String::from_utf8_lossy(&stop.stderr)
    );
    let stop_stdout = String::from_utf8_lossy(&stop.stdout);
    assert!(
        stop_stdout.contains(&format!("Console Ro0t arrêtée (port {port})")),
        "stop stdout: {stop_stdout}"
    );

    let status = loop {
        if let Some(status) = guard.0.try_wait().expect("wait dashboard") {
            break status;
        }
        if Instant::now() >= deadline {
            panic!(
                "dashboard did not exit after stop; stdout={:?} stderr={:?}",
                *stdout.lock().unwrap_or_else(|error| error.into_inner()),
                *stderr.lock().unwrap_or_else(|error| error.into_inner())
            );
        }
        std::thread::sleep(Duration::from_millis(50));
    };
    assert!(status.success(), "dashboard exited with {status:?}");
    stdout_reader.join().unwrap();
    stderr_reader.join().unwrap();
    let stdout_text = stdout
        .lock()
        .unwrap_or_else(|error| error.into_inner())
        .clone();
    assert!(
        stdout_text.contains("Console prête"),
        "stdout: {stdout_text}"
    );
    assert!(
        stdout_text.contains("Console arrêtée."),
        "stdout: {stdout_text}"
    );
    assert!(!runtime_path.exists(), "runtime file must be removed");

    let second_stop = stop_command.output().expect("run second ro0t stop");
    assert!(second_stop.status.success());
    let second_stdout = String::from_utf8_lossy(&second_stop.stdout);
    assert!(
        second_stdout.contains("Aucune console Ro0t à arrêter"),
        "second stop stdout: {second_stdout}"
    );

    let _ = std::fs::remove_dir_all(&dir);
}

#[test]
fn no_arguments_prints_welcome_screen_and_succeeds() {
    let output = run_ro0t(&[]);

    assert!(
        output.status.success(),
        "stderr: {}",
        String::from_utf8_lossy(&output.stderr)
    );
    let stdout = String::from_utf8_lossy(&output.stdout);
    assert!(stdout.contains("Ro0t_h4ck"), "welcome was:\n{stdout}");
    assert!(stdout.contains("> CLI"), "welcome was:\n{stdout}");
    assert!(stdout.contains(">_"), "welcome was:\n{stdout}");
    assert!(
        stdout.contains("> Menu interactif (tui)"),
        "welcome was:\n{stdout}"
    );
    assert!(stdout.contains("ro0t tui"), "welcome was:\n{stdout}");
    assert!(stdout.contains("ro0t --help"), "welcome was:\n{stdout}");
    assert!(
        !stdout.contains('\x1b'),
        "piped welcome output must stay plain:\n{stdout}"
    );
}

#[test]
fn help_flag_still_prints_public_help() {
    let output = run_ro0t(&["--help"]);

    assert!(
        output.status.success(),
        "stderr: {}",
        String::from_utf8_lossy(&output.stderr)
    );
    let stdout = String::from_utf8_lossy(&output.stdout);
    assert!(stdout.contains("Usage: ro0t"), "help was:\n{stdout}");
    assert!(stdout.contains("Commands:"), "help was:\n{stdout}");
}
