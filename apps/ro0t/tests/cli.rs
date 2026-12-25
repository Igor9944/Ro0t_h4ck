fn run_ro0t(args: &[&str]) -> std::process::Output {
    std::process::Command::new(env!("CARGO_BIN_EXE_ro0t"))
        .args(args)
        .output()
        .expect("run ro0t")
}

struct ServiceGuard {
    envs: Vec<(&'static str, std::path::PathBuf)>,
    armed: bool,
}

impl ServiceGuard {
    fn new(dir: &std::path::Path) -> Self {
        Self {
            envs: vec![
                ("RO0T_CLI_DB_PATH", dir.join("console.sqlite3")),
                ("RO0T_CLI_CONFIG_PATH", dir.join("config.toml")),
                (
                    "RO0T_CONSOLE_RUNTIME_PATH",
                    dir.join("console-runtime.json"),
                ),
            ],
            armed: true,
        }
    }

    fn run(&self, args: &[&str]) -> std::process::Output {
        use std::process::Command;
        let mut command = Command::new(env!("CARGO_BIN_EXE_ro0t"));
        command.args(args);
        for (key, value) in &self.envs {
            command.env(key, value);
        }
        command.output().expect("run ro0t command")
    }

    fn disarm(&mut self) {
        self.armed = false;
    }
}

impl Drop for ServiceGuard {
    fn drop(&mut self) {
        if self.armed {
            let _ = self.run(&["stop", "--force"]);
        }
    }
}

#[test]
fn dashboard_starts_a_persistent_service_and_stop_shuts_it_down() {
    let unique = std::time::SystemTime::now()
        .duration_since(std::time::UNIX_EPOCH)
        .unwrap()
        .as_nanos();
    let dir = std::env::temp_dir().join(format!(
        "ro0t-cli-dashboard-{}-{unique}",
        std::process::id()
    ));
    std::fs::create_dir_all(&dir).unwrap();
    let mut guard = ServiceGuard::new(&dir);
    let runtime_path = dir.join("console-runtime.json");

    let dashboard = guard.run(&["dashboard", "--port", "0", "--no-open"]);
    assert!(
        dashboard.status.success(),
        "dashboard failed: {}",
        String::from_utf8_lossy(&dashboard.stderr)
    );
    let stdout_text = String::from_utf8_lossy(&dashboard.stdout);
    assert!(
        stdout_text.contains("démarré en arrière-plan (persistant)"),
        "stdout: {stdout_text}"
    );
    assert!(
        stdout_text.contains("fermer le navigateur n'arrête ni le service ni les scans actifs"),
        "stdout: {stdout_text}"
    );
    assert!(
        stdout_text.contains("ce terminal peut être fermé"),
        "stdout: {stdout_text}"
    );
    let url = stdout_text
        .lines()
        .find_map(|line| line.trim().strip_prefix("URL      : "))
        .expect("dashboard URL line")
        .trim()
        .to_owned();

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

    let reused = guard.run(&["dashboard", "--port", "0", "--no-open"]);
    assert!(reused.status.success());
    let reused_stdout = String::from_utf8_lossy(&reused.stdout);
    assert!(
        reused_stdout.contains("déjà actif, instance existante réutilisée"),
        "reused stdout: {reused_stdout}"
    );
    assert!(
        reused_stdout.contains(&format!("http://127.0.0.1:{port}/#ro0t_token={token}")),
        "reused stdout: {reused_stdout}"
    );

    let stop = guard.run(&["stop"]);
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
    assert!(!runtime_path.exists(), "runtime file must be removed");

    let second_stop = guard.run(&["stop"]);
    assert!(second_stop.status.success());
    let second_stdout = String::from_utf8_lossy(&second_stop.stdout);
    assert!(
        second_stdout.contains("Aucune console Ro0t à arrêter"),
        "second stop stdout: {second_stdout}"
    );
    guard.disarm();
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
