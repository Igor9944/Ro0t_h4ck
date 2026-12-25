//! End-to-end API tests for the console modules (Lots 1–7).
//!
//! Every test runs against a temporary data directory, loopback-only local
//! listeners, and a mocked OpenAI-compatible provider. No external network
//! call is ever made and no real autostart entry is written.

use r4_web::{RunningServer, WebOptions, launch};
use serde_json::{Value, json};
use std::{
    net::Ipv4Addr,
    path::{Path, PathBuf},
    sync::{
        Arc, Mutex,
        atomic::{AtomicBool, Ordering},
    },
    time::Duration,
};
use tokio::{
    io::{AsyncReadExt, AsyncWriteExt},
    net::{TcpListener, TcpStream},
};
use uuid::Uuid;

struct TestEnv {
    dir: PathBuf,
    db_path: PathBuf,
    config_path: PathBuf,
    runtime_path: PathBuf,
    nse_dir: PathBuf,
}

impl TestEnv {
    fn new() -> Self {
        let dir = std::env::temp_dir().join(format!("ro0t-console-it-{}", Uuid::new_v4()));
        std::fs::create_dir_all(&dir).unwrap();
        Self {
            db_path: dir.join("roothacker.db"),
            config_path: dir.join("config.toml"),
            runtime_path: dir.join("console-runtime.json"),
            nse_dir: dir.join("nse"),
            dir,
        }
    }

    fn options(&self, port: u16) -> WebOptions {
        WebOptions {
            port,
            db_path: self.db_path.clone(),
            config_path: self.config_path.clone(),
            runtime_path: self.runtime_path.clone(),
            version: "test".to_owned(),
            nse_scripts_dir: Some(self.nse_dir.clone()),
        }
    }

    fn audit_file(&self) -> PathBuf {
        self.dir.join("audit.jsonl")
    }

    fn audit_events(&self) -> Vec<Value> {
        std::fs::read_to_string(self.audit_file())
            .unwrap_or_default()
            .lines()
            .filter(|line| !line.trim().is_empty())
            .map(|line| serde_json::from_str::<Value>(line).expect("audit line is JSON"))
            .collect()
    }

    fn audit_event_names(&self) -> Vec<String> {
        self.audit_events()
            .iter()
            .filter_map(|event| event["event"].as_str().map(str::to_owned))
            .collect()
    }

    fn assert_no_plaintext_secret(&self, secret: &str) {
        fn scan(dir: &Path, needle: &[u8], hits: &mut Vec<PathBuf>) {
            let Ok(entries) = std::fs::read_dir(dir) else {
                return;
            };
            for entry in entries.flatten() {
                let path = entry.path();
                if path.is_dir() {
                    scan(&path, needle, hits);
                } else if let Ok(bytes) = std::fs::read(&path)
                    && bytes.windows(needle.len()).any(|window| window == needle)
                {
                    hits.push(path);
                }
            }
        }
        let mut hits = Vec::new();
        scan(&self.dir, secret.as_bytes(), &mut hits);
        assert!(
            hits.is_empty(),
            "plaintext secret found on disk in {hits:?}"
        );
    }
}

impl Drop for TestEnv {
    fn drop(&mut self) {
        let _ = std::fs::remove_dir_all(&self.dir);
    }
}

struct TestResponse {
    status: u16,
    headers: String,
    body: String,
}

async fn start() -> (TestEnv, RunningServer) {
    let env = TestEnv::new();
    let server = launch(env.options(0)).await.unwrap();
    (env, server)
}

async fn stop(server: RunningServer) {
    let port = server.port();
    let token = server.token().to_owned();
    let response = http_call(
        port,
        "POST",
        "/api/v1/system/shutdown",
        Some(&token),
        None,
        None,
        Some("{}"),
    )
    .await;
    assert_eq!(response.status, 200, "{}", response.body);
    server.wait().await.unwrap();
}

async fn api(port: u16, token: &str, method: &str, path: &str, body: Option<&str>) -> TestResponse {
    http_call(port, method, path, Some(token), None, None, body).await
}

async fn http_call(
    port: u16,
    method: &str,
    path: &str,
    token: Option<&str>,
    host: Option<&str>,
    origin: Option<&str>,
    body: Option<&str>,
) -> TestResponse {
    let host_header = host
        .map(str::to_owned)
        .unwrap_or_else(|| format!("127.0.0.1:{port}"));
    let mut request =
        format!("{method} {path} HTTP/1.1\r\nHost: {host_header}\r\nConnection: close\r\n");
    if let Some(token) = token {
        request.push_str(&format!("X-Ro0t-Token: {token}\r\n"));
    }
    if let Some(origin) = origin {
        request.push_str(&format!("Origin: {origin}\r\n"));
    }
    if let Some(body) = body {
        request.push_str("Content-Type: application/json\r\n");
        request.push_str(&format!("Content-Length: {}\r\n\r\n", body.len()));
        request.push_str(body);
    } else {
        request.push_str("\r\n");
    }

    let mut stream = TcpStream::connect((Ipv4Addr::LOCALHOST, port))
        .await
        .unwrap();
    stream.write_all(request.as_bytes()).await.unwrap();
    let mut buffer = Vec::new();
    let mut chunk = [0_u8; 4096];
    loop {
        match tokio::time::timeout(Duration::from_millis(500), stream.read(&mut chunk)).await {
            Ok(Ok(0)) | Err(_) => break,
            Ok(Ok(read)) => buffer.extend_from_slice(&chunk[..read]),
            Ok(Err(error)) => panic!("read failed: {error}"),
        }
    }
    let text = String::from_utf8_lossy(&buffer).into_owned();
    let (head, body) = text.split_once("\r\n\r\n").unwrap_or((&text, ""));
    let status = head
        .lines()
        .next()
        .and_then(|line| line.split_whitespace().nth(1))
        .and_then(|value| value.parse::<u16>().ok())
        .expect("valid HTTP status line");
    TestResponse {
        status,
        headers: head.to_ascii_lowercase(),
        body: body.to_owned(),
    }
}

fn json_body(response: &TestResponse) -> Value {
    serde_json::from_str(&response.body)
        .unwrap_or_else(|error| panic!("invalid JSON ({error}): {}", response.body))
}

fn error_code(response: &TestResponse) -> String {
    json_body(response)["error"]["code"]
        .as_str()
        .unwrap_or("")
        .to_owned()
}

async fn run_scan(port: u16, token: &str, plan_body: &str) -> (String, String) {
    let plan = api(port, token, "POST", "/api/v1/scan-plans", Some(plan_body)).await;
    assert_eq!(plan.status, 200, "plan rejected: {}", plan.body);
    let confirmation = json_body(&plan)["confirmation_token"]
        .as_str()
        .unwrap()
        .to_owned();
    let create_body = format!(r#"{{"confirmation_token":"{confirmation}"}}"#);
    let created = api(port, token, "POST", "/api/v1/jobs", Some(&create_body)).await;
    assert_eq!(created.status, 202, "job rejected: {}", created.body);
    let job_id = json_body(&created)["id"].as_str().unwrap().to_owned();

    for _ in 0..400 {
        let response = api(port, token, "GET", &format!("/api/v1/jobs/{job_id}"), None).await;
        assert_eq!(response.status, 200, "job read: {}", response.body);
        let value = json_body(&response);
        let status = value["status"].as_str().unwrap_or("");
        if matches!(status, "completed" | "failed" | "cancelled" | "interrupted") {
            assert_eq!(status, "completed", "scan job did not complete: {value}");
            let scan_id = value["scan_id"]
                .as_str()
                .expect("completed job exposes scan_id")
                .to_owned();
            return (job_id, scan_id);
        }
        tokio::time::sleep(Duration::from_millis(25)).await;
    }
    panic!("scan job {job_id} did not finish in time");
}

/// Loopback OpenAI-compatible mock provider with captured requests.
struct MockProvider {
    endpoint: String,
    requests: Arc<Mutex<Vec<String>>>,
    fail_models: Arc<AtomicBool>,
    fail_chat: Arc<AtomicBool>,
}

impl MockProvider {
    async fn start() -> Self {
        let listener = TcpListener::bind("127.0.0.1:0").await.unwrap();
        let port = listener.local_addr().unwrap().port();
        let requests = Arc::new(Mutex::new(Vec::new()));
        let fail_models = Arc::new(AtomicBool::new(false));
        let fail_chat = Arc::new(AtomicBool::new(false));
        let requests_task = Arc::clone(&requests);
        let fail_models_task = Arc::clone(&fail_models);
        let fail_chat_task = Arc::clone(&fail_chat);

        tokio::spawn(async move {
            while let Ok((mut stream, _)) = listener.accept().await {
                let requests = Arc::clone(&requests_task);
                let fail_models = Arc::clone(&fail_models_task);
                let fail_chat = Arc::clone(&fail_chat_task);
                tokio::spawn(async move {
                    let mut buffer = Vec::new();
                    let mut chunk = [0_u8; 4096];
                    let header_end = loop {
                        let Ok(read) = stream.read(&mut chunk).await else {
                            return;
                        };
                        if read == 0 {
                            return;
                        }
                        buffer.extend_from_slice(&chunk[..read]);
                        if let Some(position) =
                            buffer.windows(4).position(|window| window == b"\r\n\r\n")
                        {
                            break position + 4;
                        }
                        if buffer.len() > 256 * 1024 {
                            return;
                        }
                    };
                    let head = String::from_utf8_lossy(&buffer[..header_end]).into_owned();
                    let content_length = head
                        .lines()
                        .find_map(|line| {
                            let (name, value) = line.split_once(':')?;
                            if name.trim().eq_ignore_ascii_case("content-length") {
                                value.trim().parse::<usize>().ok()
                            } else {
                                None
                            }
                        })
                        .unwrap_or(0);
                    while buffer.len() < header_end + content_length {
                        let Ok(read) = stream.read(&mut chunk).await else {
                            return;
                        };
                        if read == 0 {
                            break;
                        }
                        buffer.extend_from_slice(&chunk[..read]);
                    }
                    let request_text = String::from_utf8_lossy(&buffer).into_owned();
                    let first_line = head.lines().next().unwrap_or("").to_owned();
                    let path = first_line
                        .split_whitespace()
                        .nth(1)
                        .unwrap_or("")
                        .to_owned();
                    let bearer = head
                        .lines()
                        .find_map(|line| {
                            let (name, value) = line.split_once(':')?;
                            if name.trim().eq_ignore_ascii_case("authorization") {
                                value.trim().strip_prefix("Bearer ").map(str::to_owned)
                            } else {
                                None
                            }
                        })
                        .unwrap_or_default();
                    requests.lock().unwrap().push(request_text);

                    let (status_line, body) = if path.ends_with("/models") {
                        if fail_models.load(Ordering::SeqCst) {
                            (
                                "401 Unauthorized",
                                format!(r#"{{"error":{{"message":"Invalid API key {bearer}"}}}}"#),
                            )
                        } else {
                            (
                                "200 OK",
                                r#"{"data":[{"id":"nvidia/nv-embed-v1"},{"id":"nvidia/nemotron-3.5-bolt-instruct"},{"id":"meta/llama-3.1-8b-instruct"}]}"#
                                    .to_owned(),
                            )
                        }
                    } else if path.ends_with("/chat/completions") {
                        if fail_chat.load(Ordering::SeqCst) {
                            (
                                "500 Internal Server Error",
                                format!(
                                    r#"{{"error":{{"message":"Provider exploded for key {bearer}"}}}}"#
                                ),
                            )
                        } else {
                            (
                                "200 OK",
                                r#"{"model":"nvidia/nemotron-3.5-bolt-instruct","choices":[{"message":{"role":"assistant","content":"Réponse mock au scan."}}],"usage":{"prompt_tokens":12,"completion_tokens":5}}"#
                                    .to_owned(),
                            )
                        }
                    } else {
                        (
                            "404 Not Found",
                            r#"{"error":{"message":"not found"}}"#.to_owned(),
                        )
                    };
                    let response = format!(
                        "HTTP/1.1 {status_line}\r\nContent-Type: application/json\r\nContent-Length: {}\r\nConnection: close\r\n\r\n{body}",
                        body.len()
                    );
                    let _ = stream.write_all(response.as_bytes()).await;
                    let _ = stream.shutdown().await;
                });
            }
        });

        Self {
            endpoint: format!("http://127.0.0.1:{port}/v1/chat/completions"),
            requests,
            fail_models,
            fail_chat,
        }
    }

    fn captured(&self) -> Vec<String> {
        self.requests.lock().unwrap().clone()
    }

    fn chat_requests(&self) -> Vec<String> {
        self.captured()
            .into_iter()
            .filter(|request| request.starts_with("POST /v1/chat/completions"))
            .collect()
    }

    fn set_fail_models(&self, value: bool) {
        self.fail_models.store(value, Ordering::SeqCst);
    }

    fn set_fail_chat(&self, value: bool) {
        self.fail_chat.store(value, Ordering::SeqCst);
    }
}

#[tokio::test]
async fn capabilities_interfaces_audit_and_autostart_are_exposed() {
    let (env, server) = start().await;
    let port = server.port();
    let token = server.token().to_owned();

    let caps = api(port, &token, "GET", "/api/v1/capabilities", None).await;
    assert_eq!(caps.status, 200, "{}", caps.body);
    let caps = json_body(&caps);
    let expected_platform = if cfg!(target_os = "windows") {
        "windows"
    } else if cfg!(target_os = "macos") {
        "macos"
    } else {
        "linux"
    };
    assert_eq!(caps["platform"], expected_platform);
    assert_eq!(caps["version"], "test");
    assert_eq!(caps["tray_supported"], cfg!(target_os = "windows"));
    let allowed_statuses = [
        "implémenté",
        "partiellement implémenté",
        "non implémenté",
        "indisponible sur la plateforme",
        "non applicable",
    ];
    let parity = caps["nmap_parity"].as_array().unwrap();
    assert_eq!(parity.len(), 9);
    for row in parity {
        let status = row["status"].as_str().unwrap();
        assert!(
            allowed_statuses.contains(&status),
            "unexpected capability status: {status}"
        );
        assert!(!row["detail"].as_str().unwrap().is_empty());
        assert!(!row["label"].as_str().unwrap().is_empty());
    }
    let modules = caps["modules"].as_array().unwrap();
    assert_eq!(modules.len(), 14);
    for module in modules {
        assert_eq!(module["status"], "implémenté");
        assert!(!module["detail"].as_str().unwrap().is_empty());
    }
    let raw_methods = caps["raw_methods"].as_array().unwrap();
    let connect = raw_methods
        .iter()
        .find(|row| row["id"] == "connect")
        .unwrap();
    assert_eq!(connect["status"], "implémenté");
    let syn = raw_methods.iter().find(|row| row["id"] == "syn").unwrap();
    assert_eq!(syn["status"], "non implémenté");
    assert!(raw_methods.iter().any(|row| {
        row["id"] == "evasion"
            && row["status"] == "non implémenté"
            && row["detail"].as_str().unwrap().contains("Absente")
    }));
    let security = caps["security"].as_array().unwrap();
    assert!(
        security
            .iter()
            .any(|row| row["id"] == "vault" && row["status"] == "implémenté")
    );
    assert!(caps["notes"].as_array().unwrap().iter().any(|note| {
        note.as_str()
            .unwrap()
            .contains("Parité Nmap complète non atteinte")
    }));

    let interfaces = api(port, &token, "GET", "/api/v1/network/interfaces", None).await;
    assert_eq!(interfaces.status, 200, "{}", interfaces.body);
    let interfaces = json_body(&interfaces);
    assert_eq!(interfaces["platform"], expected_platform);
    assert!(interfaces["interfaces"].is_array());
    assert!(!interfaces["note"].as_str().unwrap().is_empty());

    let audit = api(port, &token, "GET", "/api/v1/audit", None).await;
    assert_eq!(audit.status, 200, "{}", audit.body);
    let audit = json_body(&audit);
    assert_eq!(audit["present"], false);
    assert!(audit["events"].as_array().unwrap().is_empty());
    assert!(audit["path"].as_str().unwrap().ends_with("audit.jsonl"));
    assert!(
        audit["path"]
            .as_str()
            .unwrap()
            .starts_with(&env.dir.display().to_string())
    );

    let autostart = api(port, &token, "GET", "/api/v1/service/autostart", None).await;
    assert_eq!(autostart.status, 200, "{}", autostart.body);
    let autostart = json_body(&autostart);
    assert!(autostart["supported"].is_boolean());
    assert!(autostart["enabled"].is_boolean());
    assert!(!autostart["mechanism"].as_str().unwrap().is_empty());
    assert!(!autostart["note"].as_str().unwrap().is_empty());
    // Unknown fields are rejected before touching any host setting.
    let invalid = api(
        port,
        &token,
        "PUT",
        "/api/v1/service/autostart",
        Some(r#"{"enabled":true,"unexpected":1}"#),
    )
    .await;
    assert!(
        invalid.status == 400 || invalid.status == 422,
        "unexpected status {} body {}",
        invalid.status,
        invalid.body
    );

    stop(server).await;
    drop(env);
}

#[tokio::test]
async fn profiles_and_target_groups_crud_protect_builtins() {
    let (_env, server) = start().await;
    let port = server.port();
    let token = server.token().to_owned();

    let profiles = api(port, &token, "GET", "/api/v1/profiles", None).await;
    assert_eq!(profiles.status, 200, "{}", profiles.body);
    let profiles = json_body(&profiles);
    let list = profiles["profiles"].as_array().unwrap();
    let builtin_ids: Vec<&str> = list
        .iter()
        .filter(|profile| profile["builtin"] == true)
        .filter_map(|profile| profile["id"].as_str())
        .collect();
    for expected in [
        "quick",
        "standard",
        "top100",
        "full",
        "service",
        "discovery",
    ] {
        assert!(
            builtin_ids.contains(&expected),
            "missing builtin profile {expected}: {builtin_ids:?}"
        );
    }
    assert!(!profiles["note"].as_str().unwrap().is_empty());

    let builtin = api(port, &token, "GET", "/api/v1/profiles/quick", None).await;
    assert_eq!(builtin.status, 200);
    assert_eq!(json_body(&builtin)["builtin"], true);
    let missing = api(port, &token, "GET", "/api/v1/profiles/does-not-exist", None).await;
    assert_eq!(missing.status, 404);

    let created = api(
        port,
        &token,
        "POST",
        "/api/v1/profiles",
        Some(r#"{"name":"Labo","description":"Ports de test","ports":"80,443,8080","protocol":"tcp"}"#),
    )
    .await;
    assert_eq!(created.status, 201, "{}", created.body);
    let created = json_body(&created);
    let id = created["id"].as_str().unwrap().to_owned();
    assert_eq!(created["builtin"], false);
    assert_eq!(created["name"], "Labo");

    let invalid_protocol = api(
        port,
        &token,
        "POST",
        "/api/v1/profiles",
        Some(r#"{"name":"Invalide","ports":"80","protocol":"icmp"}"#),
    )
    .await;
    assert_eq!(invalid_protocol.status, 400);
    assert_eq!(error_code(&invalid_protocol), "invalid_record");
    let invalid_ports = api(
        port,
        &token,
        "POST",
        "/api/v1/profiles",
        Some(r#"{"name":"Invalide","ports":"","protocol":"tcp"}"#),
    )
    .await;
    assert_eq!(invalid_ports.status, 400);

    let updated = api(
        port,
        &token,
        "PUT",
        &format!("/api/v1/profiles/{id}"),
        Some(r#"{"name":"Labo 2","description":"Mis à jour","ports":"22,80","protocol":"both"}"#),
    )
    .await;
    assert_eq!(updated.status, 200, "{}", updated.body);
    let updated = json_body(&updated);
    assert_eq!(updated["name"], "Labo 2");
    assert_eq!(updated["ports"], "22,80");
    assert_eq!(updated["protocol"], "both");

    let protected_update = api(
        port,
        &token,
        "PUT",
        "/api/v1/profiles/quick",
        Some(r#"{"name":"Hack","ports":"80","protocol":"tcp"}"#),
    )
    .await;
    assert_eq!(protected_update.status, 400);
    assert_eq!(error_code(&protected_update), "invalid_record");
    let protected_delete = api(port, &token, "DELETE", "/api/v1/profiles/quick", None).await;
    assert_eq!(protected_delete.status, 400);
    assert_eq!(error_code(&protected_delete), "invalid_record");
    let still_there = api(
        port,
        &token,
        "PUT",
        "/api/v1/profiles/missing",
        Some(r#"{"name":"X","ports":"80","protocol":"tcp"}"#),
    )
    .await;
    assert_eq!(still_there.status, 404);
    let delete_missing = api(port, &token, "DELETE", "/api/v1/profiles/missing", None).await;
    assert_eq!(delete_missing.status, 404);

    let deleted = api(
        port,
        &token,
        "DELETE",
        &format!("/api/v1/profiles/{id}"),
        None,
    )
    .await;
    assert_eq!(deleted.status, 200, "{}", deleted.body);
    assert_eq!(json_body(&deleted)["deleted"], true);
    let gone = api(port, &token, "GET", &format!("/api/v1/profiles/{id}"), None).await;
    assert_eq!(gone.status, 404);

    let groups = api(port, &token, "GET", "/api/v1/target-groups", None).await;
    assert_eq!(groups.status, 200);
    assert!(json_body(&groups)["groups"].as_array().unwrap().is_empty());

    let group = api(
        port,
        &token,
        "POST",
        "/api/v1/target-groups",
        Some(r#"{"name":"Labo","targets":"127.0.0.1,127.0.0.2","exclude_targets":"127.0.0.2"}"#),
    )
    .await;
    assert_eq!(group.status, 201, "{}", group.body);
    let group = json_body(&group);
    let group_id = group["id"].as_str().unwrap().to_owned();
    assert_eq!(group["targets"], "127.0.0.1,127.0.0.2");
    assert_eq!(group["exclude_targets"], "127.0.0.2");

    let invalid_group = api(
        port,
        &token,
        "POST",
        "/api/v1/target-groups",
        Some(r#"{"name":"","targets":"127.0.0.1"}"#),
    )
    .await;
    assert_eq!(invalid_group.status, 400);

    let group_update = api(
        port,
        &token,
        "PUT",
        &format!("/api/v1/target-groups/{group_id}"),
        Some(r#"{"name":"Labo étendu","targets":"127.0.0.1"}"#),
    )
    .await;
    assert_eq!(group_update.status, 200, "{}", group_update.body);
    let group_update = json_body(&group_update);
    assert_eq!(group_update["name"], "Labo étendu");
    assert_eq!(group_update["exclude_targets"], "");

    let listed = api(port, &token, "GET", "/api/v1/target-groups", None).await;
    let listed = json_body(&listed);
    assert_eq!(listed["groups"].as_array().unwrap().len(), 1);
    assert_eq!(listed["groups"][0]["id"], group_id);

    let missing_update = api(
        port,
        &token,
        "PUT",
        &format!("/api/v1/target-groups/{}", Uuid::new_v4()),
        Some(r#"{"name":"Absent","targets":"127.0.0.1"}"#),
    )
    .await;
    assert_eq!(missing_update.status, 404);

    let group_delete = api(
        port,
        &token,
        "DELETE",
        &format!("/api/v1/target-groups/{group_id}"),
        None,
    )
    .await;
    assert_eq!(group_delete.status, 200);
    let group_delete_again = api(
        port,
        &token,
        "DELETE",
        &format!("/api/v1/target-groups/{group_id}"),
        None,
    )
    .await;
    assert_eq!(group_delete_again.status, 404);

    stop(server).await;
}

#[tokio::test]
async fn scan_history_filters_reports_and_comparison_work() {
    let listener = TcpListener::bind("127.0.0.1:0").await.unwrap();
    let open_port = listener.local_addr().unwrap().port();
    let (_env, server) = start().await;
    let port = server.port();
    let token = server.token().to_owned();

    let plan_a = format!(
        r#"{{"kind":"tcp_scan","target":"127.0.0.1","profile":"quick","ports":"{open_port}","timeout_ms":300,"max_concurrency":2}}"#
    );
    let (_job_a, scan_a) = run_scan(port, &token, &plan_a).await;
    drop(listener);
    let (_job_b, scan_b) = run_scan(port, &token, &plan_a).await;
    assert_ne!(scan_a, scan_b);

    let detail_a = api(
        port,
        &token,
        "GET",
        &format!("/api/v1/scans/{scan_a}"),
        None,
    )
    .await;
    assert_eq!(detail_a.status, 200, "{}", detail_a.body);
    let detail_a = json_body(&detail_a);
    assert_eq!(detail_a["scan_id"], scan_a);
    assert_eq!(detail_a["kind"], "tcp_scan");
    assert_eq!(detail_a["policy"], "loopback_only");
    assert_eq!(detail_a["legacy"], false);
    assert!(
        detail_a["selected_ports"]
            .as_array()
            .unwrap()
            .contains(&json!(open_port))
    );
    assert_eq!(detail_a["config"]["profile"], "quick");
    assert_eq!(detail_a["ports"][0]["port"], open_port);
    assert_eq!(detail_a["ports"][0]["status"], "Open");
    assert!(!detail_a["hosts"].as_array().unwrap().is_empty());
    let missing_detail = api(
        port,
        &token,
        "GET",
        &format!("/api/v1/scans/{}", Uuid::new_v4()),
        None,
    )
    .await;
    assert_eq!(missing_detail.status, 404);

    // Explorer views reflect persisted observations.
    let hosts = api(port, &token, "GET", "/api/v1/hosts?limit=50", None).await;
    assert_eq!(hosts.status, 200, "{}", hosts.body);
    let hosts = json_body(&hosts);
    assert!(hosts["scans_examined"].as_u64().unwrap() >= 2);
    let host_row = hosts["hosts"]
        .as_array()
        .unwrap()
        .iter()
        .find(|row| row["scan_id"] == scan_a)
        .expect("host row for scan A");
    assert_eq!(host_row["ip"], "127.0.0.1");
    assert!(
        host_row["open_ports"]
            .as_array()
            .unwrap()
            .contains(&json!(open_port))
    );
    assert!(!host_row["ports"].as_array().unwrap().is_empty());
    let filtered_hosts = api(port, &token, "GET", "/api/v1/hosts?query=203.0.113.9", None).await;
    assert_eq!(filtered_hosts.status, 200);
    assert!(
        json_body(&filtered_hosts)["hosts"]
            .as_array()
            .unwrap()
            .is_empty()
    );

    let services = api(port, &token, "GET", "/api/v1/services", None).await;
    assert_eq!(services.status, 200, "{}", services.body);
    let services = json_body(&services);
    assert!(services["services"].is_array());
    assert!(services["scans_examined"].as_u64().unwrap() >= 2);
    assert!(!services["note"].as_str().unwrap().is_empty());

    // History filters: kind, state (case-insensitive), query, archived, date.
    let by_kind = api(port, &token, "GET", "/api/v1/scans?kind=tcp_scan", None).await;
    assert_eq!(by_kind.status, 200);
    let ids = |value: &Value| -> Vec<String> {
        value["scans"]
            .as_array()
            .unwrap()
            .iter()
            .map(|row| row["id"].as_str().unwrap().to_owned())
            .collect()
    };
    let kind_ids = ids(&json_body(&by_kind));
    assert!(kind_ids.contains(&scan_a) && kind_ids.contains(&scan_b));
    let wrong_kind = api(
        port,
        &token,
        "GET",
        "/api/v1/scans?kind=host_discovery",
        None,
    )
    .await;
    assert!(ids(&json_body(&wrong_kind)).is_empty());

    let by_state = api(port, &token, "GET", "/api/v1/scans?state=completed", None).await;
    assert_eq!(by_state.status, 200);
    assert!(ids(&json_body(&by_state)).contains(&scan_a));
    let failed_state = api(port, &token, "GET", "/api/v1/scans?state=Failed", None).await;
    assert!(!ids(&json_body(&failed_state)).contains(&scan_a));

    let by_query = api(port, &token, "GET", "/api/v1/scans?query=127.0.0.1", None).await;
    assert_eq!(by_query.status, 200);
    assert!(ids(&json_body(&by_query)).contains(&scan_a));
    let no_query = api(
        port,
        &token,
        "GET",
        "/api/v1/scans?query=aucune-correspondance",
        None,
    )
    .await;
    assert!(ids(&json_body(&no_query)).is_empty());

    let future_from = api(
        port,
        &token,
        "GET",
        "/api/v1/scans?from_unix_ms=4102444800000",
        None,
    )
    .await;
    assert!(ids(&json_body(&future_from)).is_empty());
    let past_to = api(port, &token, "GET", "/api/v1/scans?to_unix_ms=1", None).await;
    assert!(ids(&json_body(&past_to)).is_empty());

    let bad_limit = api(port, &token, "GET", "/api/v1/scans?limit=0", None).await;
    assert_eq!(bad_limit.status, 400);
    assert_eq!(error_code(&bad_limit), "invalid_limit");
    let huge_limit = api(port, &token, "GET", "/api/v1/scans?limit=1001", None).await;
    assert_eq!(huge_limit.status, 400);
    let limited = api(port, &token, "GET", "/api/v1/scans?limit=1", None).await;
    assert_eq!(limited.status, 200);
    let limited = json_body(&limited);
    assert_eq!(limited["count"], 1);
    assert_eq!(limited["limit"], 1);

    // Patch: archive and label.
    let empty_patch = api(
        port,
        &token,
        "PATCH",
        &format!("/api/v1/scans/{scan_a}"),
        Some("{}"),
    )
    .await;
    assert_eq!(empty_patch.status, 400);
    assert_eq!(error_code(&empty_patch), "empty_patch");
    let missing_patch = api(
        port,
        &token,
        "PATCH",
        &format!("/api/v1/scans/{}", Uuid::new_v4()),
        Some(r#"{"archived":true}"#),
    )
    .await;
    assert_eq!(missing_patch.status, 404);

    let patched = api(
        port,
        &token,
        "PATCH",
        &format!("/api/v1/scans/{scan_a}"),
        Some(r#"{"archived":true,"label":"Labo archive"}"#),
    )
    .await;
    assert_eq!(patched.status, 200, "{}", patched.body);
    let patched = json_body(&patched);
    assert_eq!(patched["archived"], true);
    assert_eq!(patched["label"], "Labo archive");
    let detail_after = json_body(
        &api(
            port,
            &token,
            "GET",
            &format!("/api/v1/scans/{scan_a}"),
            None,
        )
        .await,
    );
    assert_eq!(detail_after["archived"], true);
    assert_eq!(detail_after["label"], "Labo archive");

    let archived_only = api(port, &token, "GET", "/api/v1/scans?archived=true", None).await;
    let archived_ids = ids(&json_body(&archived_only));
    assert_eq!(archived_ids, vec![scan_a.clone()]);
    let active_only = api(port, &token, "GET", "/api/v1/scans?archived=false", None).await;
    let active_ids = ids(&json_body(&active_only));
    assert!(active_ids.contains(&scan_b));
    assert!(!active_ids.contains(&scan_a));

    // Comparison between an open port and the same port once closed.
    let compare = api(
        port,
        &token,
        "GET",
        &format!("/api/v1/scans/compare?left={scan_a}&right={scan_b}"),
        None,
    )
    .await;
    assert_eq!(compare.status, 200, "{}", compare.body);
    let compare = json_body(&compare);
    assert_eq!(compare["left_id"], scan_a);
    assert_eq!(compare["right_id"], scan_b);
    assert!(compare["summary"]["ports_changed"].as_u64().unwrap() >= 1);
    let host_diff = compare["hosts"]
        .as_array()
        .unwrap()
        .iter()
        .find(|row| row["host"] == "127.0.0.1")
        .expect("host diff present");
    assert!(
        host_diff["ports_changed"]
            .as_array()
            .unwrap()
            .iter()
            .any(|change| {
                change["port"] == open_port
                    && change["from_state"] == "open"
                    && matches!(change["to_state"].as_str(), Some("closed" | "filtered"))
            }),
        "unexpected port diff: {host_diff}"
    );
    let compare_ids = api(
        port,
        &token,
        "GET",
        &format!("/api/v1/scans/compare?ids={scan_a},{scan_b}"),
        None,
    )
    .await;
    assert_eq!(compare_ids.status, 200, "{}", compare_ids.body);
    assert_eq!(json_body(&compare_ids)["summary"], compare["summary"]);
    let compare_missing_param = api(port, &token, "GET", "/api/v1/scans/compare", None).await;
    assert_eq!(compare_missing_param.status, 400);
    assert_eq!(error_code(&compare_missing_param), "invalid_compare");
    let compare_bad = api(
        port,
        &token,
        "GET",
        "/api/v1/scans/compare?ids=not-a-uuid,still-bad",
        None,
    )
    .await;
    assert_eq!(compare_bad.status, 400);
    let compare_unknown = api(
        port,
        &token,
        "GET",
        &format!(
            "/api/v1/scans/compare?left={scan_a}&right={}",
            Uuid::new_v4()
        ),
        None,
    )
    .await;
    assert_eq!(compare_unknown.status, 404);

    // Reports: all seven formats, inline and attachment, host filter.
    let formats = [
        ("text", "text/plain; charset=utf-8", "txt"),
        ("json", "application/json; charset=utf-8", "json"),
        ("html", "text/html; charset=utf-8", "html"),
        ("xml", "application/xml; charset=utf-8", "xml"),
        ("normal", "text/plain; charset=utf-8", "nmap.txt"),
        ("grepable", "text/plain; charset=utf-8", "gnmap.txt"),
        ("csv", "text/csv; charset=utf-8", "csv"),
    ];
    for (format, content_type, extension) in formats {
        let report = api(
            port,
            &token,
            "GET",
            &format!("/api/v1/reports/{scan_a}?format={format}"),
            None,
        )
        .await;
        assert_eq!(report.status, 200, "format {format}: {}", report.body);
        assert!(
            report
                .headers
                .contains(&format!("content-type: {content_type}")),
            "format {format} headers: {}",
            report.headers
        );
        assert!(
            report.headers.contains(&format!(
                "content-disposition: inline; filename=\"ro0t-scan-{scan_a}.{extension}\""
            )),
            "format {format} disposition missing: {}",
            report.headers
        );
        assert!(report.headers.contains("x-content-type-options: nosniff"));
        assert!(!report.body.trim().is_empty(), "format {format} empty");
    }
    let report_json = api(
        port,
        &token,
        "GET",
        &format!("/api/v1/reports/{scan_a}?format=json"),
        None,
    )
    .await;
    let parsed: Value = serde_json::from_str(&report_json.body).unwrap();
    assert_eq!(parsed["scan_id"], scan_a);
    assert!(!parsed["hosts"].as_array().unwrap().is_empty());

    let filtered = api(
        port,
        &token,
        "GET",
        &format!("/api/v1/reports/{scan_a}?format=json&host=127.0.0.1"),
        None,
    )
    .await;
    assert_eq!(filtered.status, 200);
    assert_eq!(
        serde_json::from_str::<Value>(&filtered.body).unwrap()["hosts"]
            .as_array()
            .unwrap()
            .len(),
        1
    );
    let no_host = api(
        port,
        &token,
        "GET",
        &format!("/api/v1/reports/{scan_a}?format=csv&host=203.0.113.9"),
        None,
    )
    .await;
    assert_eq!(no_host.status, 200);
    assert_eq!(no_host.body.lines().count(), 1, "{}", no_host.body);

    let download = api(
        port,
        &token,
        "GET",
        &format!("/api/v1/reports/{scan_a}?format=grepable&download=true"),
        None,
    )
    .await;
    assert_eq!(download.status, 200);
    assert!(
        download
            .headers
            .contains("content-disposition: attachment; filename=")
    );
    let bad_format = api(
        port,
        &token,
        "GET",
        &format!("/api/v1/reports/{scan_a}?format=pdf"),
        None,
    )
    .await;
    assert_eq!(bad_format.status, 400);
    assert_eq!(error_code(&bad_format), "invalid_format");
    let missing_report = api(
        port,
        &token,
        "GET",
        &format!("/api/v1/reports/{}?format=text", Uuid::new_v4()),
        None,
    )
    .await;
    assert_eq!(missing_report.status, 404);

    // Delete scan B and confirm it disappears everywhere.
    let removed = api(
        port,
        &token,
        "DELETE",
        &format!("/api/v1/scans/{scan_b}"),
        None,
    )
    .await;
    assert_eq!(removed.status, 200, "{}", removed.body);
    let removed = json_body(&removed);
    assert_eq!(removed["deleted"], true);
    assert_eq!(removed["id"], scan_b);
    let gone = api(
        port,
        &token,
        "GET",
        &format!("/api/v1/scans/{scan_b}"),
        None,
    )
    .await;
    assert_eq!(gone.status, 404);
    let removed_again = api(
        port,
        &token,
        "DELETE",
        &format!("/api/v1/scans/{scan_b}"),
        None,
    )
    .await;
    assert_eq!(removed_again.status, 404);
    let after_delete = api(port, &token, "GET", "/api/v1/scans?kind=tcp_scan", None).await;
    assert!(!ids(&json_body(&after_delete)).contains(&scan_b));

    stop(server).await;
}

#[tokio::test]
async fn nse_catalogue_editing_execution_and_guardrails_work() {
    let (env, server) = start().await;
    let port = server.port();
    let token = server.token().to_owned();

    let custom_v1 = r#"
description = [[
Script de test d'intégration.
]]
author = "Test"
categories = {"safe", "discovery"}
portrule = function(host, port) return port.number == 8080 end
action = function(host, port)
  return "custom-v1 port=" .. tostring(port.number) .. " host=" .. host.ip
end
"#;
    let custom_v2 = custom_v1.replace("custom-v1", "custom-v2");

    let listed = api(port, &token, "GET", "/api/v1/nse/scripts", None).await;
    assert_eq!(listed.status, 200, "{}", listed.body);
    let listed = json_body(&listed);
    let scripts = listed["scripts"].as_array().unwrap();
    for builtin in [
        "ro0t-http-title",
        "ro0t-http-headers",
        "ro0t-service-banner",
    ] {
        let row = scripts
            .iter()
            .find(|script| script["id"] == builtin)
            .unwrap_or_else(|| panic!("missing builtin {builtin}"));
        assert_eq!(row["builtin"], true);
    }
    assert!(listed["categories"].as_array().unwrap().len() >= 3);
    assert!(listed["limits"]["max_script_bytes"].as_u64().unwrap() > 0);
    assert!(listed["limits"]["max_output_chars"].as_u64().unwrap() > 0);
    assert_eq!(
        listed["scripts_dir"].as_str().unwrap(),
        env.nse_dir.display().to_string()
    );
    assert!(!listed["notice"].as_str().unwrap().is_empty());

    let builtin = api(
        port,
        &token,
        "GET",
        "/api/v1/nse/scripts/ro0t-service-banner",
        None,
    )
    .await;
    assert_eq!(builtin.status, 200);
    let builtin = json_body(&builtin);
    assert_eq!(builtin["editable"], false);
    assert!(builtin["source"].as_str().unwrap().contains("portrule"));
    let missing_script = api(port, &token, "GET", "/api/v1/nse/scripts/nope", None).await;
    assert_eq!(missing_script.status, 404);

    let delete_builtin = api(
        port,
        &token,
        "DELETE",
        "/api/v1/nse/scripts/ro0t-service-banner",
        None,
    )
    .await;
    assert_eq!(delete_builtin.status, 403);
    assert_eq!(error_code(&delete_builtin), "builtin_script");
    let overwrite_builtin = api(
        port,
        &token,
        "PUT",
        "/api/v1/nse/scripts/ro0t-service-banner",
        Some(&serde_json::to_string(&json!({ "source": custom_v1 })).unwrap()),
    )
    .await;
    assert_eq!(overwrite_builtin.status, 400);
    assert_eq!(error_code(&overwrite_builtin), "invalid_nse_script");

    let save_body =
        serde_json::to_string(&json!({ "id": "it-custom", "source": custom_v1 })).unwrap();
    let saved = api(
        port,
        &token,
        "POST",
        "/api/v1/nse/scripts",
        Some(&save_body),
    )
    .await;
    assert_eq!(saved.status, 201, "{}", saved.body);
    let saved = json_body(&saved);
    assert_eq!(saved["id"], "it-custom");
    assert_eq!(saved["builtin"], false);
    assert!(env.nse_dir.join("it-custom.lua").exists());

    let bad_id_body =
        serde_json::to_string(&json!({ "id": "../escape", "source": custom_v1 })).unwrap();
    let bad_id = api(
        port,
        &token,
        "POST",
        "/api/v1/nse/scripts",
        Some(&bad_id_body),
    )
    .await;
    assert_eq!(bad_id.status, 400);
    let empty_source = serde_json::to_string(&json!({ "id": "it-empty", "source": "  " })).unwrap();
    let empty_source = api(
        port,
        &token,
        "POST",
        "/api/v1/nse/scripts",
        Some(&empty_source),
    )
    .await;
    assert_eq!(empty_source.status, 400);
    let reserved =
        serde_json::to_string(&json!({ "id": "ro0t-http-title", "source": custom_v1 })).unwrap();
    let reserved = api(port, &token, "POST", "/api/v1/nse/scripts", Some(&reserved)).await;
    assert_eq!(reserved.status, 400);

    let detail = api(port, &token, "GET", "/api/v1/nse/scripts/it-custom", None).await;
    assert_eq!(detail.status, 200);
    let detail = json_body(&detail);
    assert_eq!(detail["editable"], true);
    assert!(detail["source"].as_str().unwrap().contains("custom-v1"));

    let update_body = serde_json::to_string(&json!({ "source": custom_v2 })).unwrap();
    let updated = api(
        port,
        &token,
        "PUT",
        "/api/v1/nse/scripts/it-custom",
        Some(&update_body),
    )
    .await;
    assert_eq!(updated.status, 200, "{}", updated.body);
    let updated_source =
        json_body(&api(port, &token, "GET", "/api/v1/nse/scripts/it-custom", None).await)["source"]
            .as_str()
            .unwrap()
            .to_owned();
    assert!(updated_source.contains("custom-v2"));

    let run_custom = api(
        port,
        &token,
        "POST",
        "/api/v1/nse/run",
        Some(r#"{"script_id":"it-custom","target":"localhost","port":8080,"timeout_ms":1}"#),
    )
    .await;
    assert_eq!(run_custom.status, 200, "{}", run_custom.body);
    let run_custom = json_body(&run_custom);
    assert_eq!(run_custom["script_id"], "it-custom");
    assert_eq!(run_custom["ip"], "127.0.0.1");
    assert_eq!(run_custom["port"], 8080);
    assert_eq!(run_custom["bounded"], true);
    assert!(
        run_custom["output"]
            .as_str()
            .unwrap()
            .contains("custom-v2 port=8080 host=127.0.0.1")
    );
    assert!(!run_custom["notice"].as_str().unwrap().is_empty());

    let run_builtin = api(
        port,
        &token,
        "POST",
        "/api/v1/nse/run",
        Some(
            r#"{"script_id":"ro0t-service-banner","target":"127.0.0.1","port":8080,"service":"http","product":"TestServer","version":"1.0","banner":"hello banner"}"#,
        ),
    )
    .await;
    assert_eq!(run_builtin.status, 200, "{}", run_builtin.body);
    let output = json_body(&run_builtin)["output"]
        .as_str()
        .unwrap()
        .to_owned();
    assert!(output.contains("service=http"), "{output}");
    assert!(output.contains("produit=TestServer"), "{output}");
    assert!(output.contains("banniere=hello banner"), "{output}");

    let non_loopback = api(
        port,
        &token,
        "POST",
        "/api/v1/nse/run",
        Some(r#"{"script_id":"ro0t-service-banner","target":"192.168.1.10","port":80}"#),
    )
    .await;
    assert_eq!(non_loopback.status, 422);
    assert_eq!(error_code(&non_loopback), "target_not_allowed");
    let invalid_target = api(
        port,
        &token,
        "POST",
        "/api/v1/nse/run",
        Some(r#"{"script_id":"ro0t-service-banner","target":"pas-une-ip","port":80}"#),
    )
    .await;
    assert_eq!(invalid_target.status, 400);
    assert_eq!(error_code(&invalid_target), "invalid_target");
    let invalid_port = api(
        port,
        &token,
        "POST",
        "/api/v1/nse/run",
        Some(r#"{"script_id":"ro0t-service-banner","port":0}"#),
    )
    .await;
    assert_eq!(invalid_port.status, 400);
    assert_eq!(error_code(&invalid_port), "invalid_port");
    let unknown_script = api(
        port,
        &token,
        "POST",
        "/api/v1/nse/run",
        Some(r#"{"script_id":"inconnu","port":80}"#),
    )
    .await;
    assert_eq!(unknown_script.status, 400);
    assert_eq!(error_code(&unknown_script), "nse_script_not_found");

    let events = env.audit_event_names();
    assert!(
        events
            .iter()
            .filter(|event| *event == "nse_script_executed")
            .count()
            >= 2,
        "missing audit events: {events:?}"
    );
    let audit = api(port, &token, "GET", "/api/v1/audit?limit=20", None).await;
    assert_eq!(audit.status, 200);
    let audit = json_body(&audit);
    assert_eq!(audit["present"], true);
    assert!(
        audit["events"]
            .as_array()
            .unwrap()
            .iter()
            .any(|event| event["event"] == "nse_script_executed")
    );

    let deleted = api(
        port,
        &token,
        "DELETE",
        "/api/v1/nse/scripts/it-custom",
        None,
    )
    .await;
    assert_eq!(deleted.status, 200, "{}", deleted.body);
    assert!(!env.nse_dir.join("it-custom.lua").exists());
    let gone = api(port, &token, "GET", "/api/v1/nse/scripts/it-custom", None).await;
    assert_eq!(gone.status, 404);
    let delete_again = api(
        port,
        &token,
        "DELETE",
        "/api/v1/nse/scripts/it-custom",
        None,
    )
    .await;
    assert_eq!(delete_again.status, 400);

    stop(server).await;
}

#[tokio::test]
async fn ai_provider_key_vault_catalog_and_redaction_work() {
    let mock = MockProvider::start().await;
    let (env, server) = start().await;
    let port = server.port();
    let token = server.token().to_owned();
    let secret = "nvapi-mock-secret-1234567890";

    let status = json_body(&api(port, &token, "GET", "/api/v1/ai/status", None).await);
    assert_eq!(status["provider"]["id"], "nvidia");
    assert_eq!(status["provider"]["key_configured"], false);
    assert_eq!(status["ai_enabled"], false);
    assert_eq!(status["offline_available"], true);
    assert_eq!(status["chat_ready"], false);
    assert!(!status["context_policy"].as_str().unwrap().is_empty());
    assert!(!status["cloud_disclosure"].as_str().unwrap().is_empty());
    assert!(status["key_storage"].as_str().unwrap().contains("backend"));

    let invalid_endpoint = api(
        port,
        &token,
        "PUT",
        "/api/v1/ai/provider",
        Some(r#"{"endpoint":"http://example.com/v1/chat/completions"}"#),
    )
    .await;
    assert_eq!(invalid_endpoint.status, 400);
    assert_eq!(error_code(&invalid_endpoint), "invalid_endpoint");
    let invalid_mode = api(
        port,
        &token,
        "PUT",
        "/api/v1/ai/provider",
        Some(r#"{"model_mode":"magic"}"#),
    )
    .await;
    assert_eq!(invalid_mode.status, 400);
    assert_eq!(error_code(&invalid_mode), "invalid_model_mode");

    let endpoint_body = serde_json::to_string(&json!({ "endpoint": mock.endpoint })).unwrap();
    let configured = api(
        port,
        &token,
        "PUT",
        "/api/v1/ai/provider",
        Some(&endpoint_body),
    )
    .await;
    assert_eq!(configured.status, 200, "{}", configured.body);
    let configured = json_body(&configured);
    assert_eq!(configured["provider"]["endpoint"], mock.endpoint);

    let models = json_body(&api(port, &token, "GET", "/api/v1/ai/models", None).await);
    assert_eq!(models["needs_test"], true);
    assert!(models["models"].as_array().unwrap().is_empty());
    assert!(models["model_resolved"].is_null());

    let no_key = api(port, &token, "POST", "/api/v1/ai/test", Some("{}")).await;
    assert_eq!(no_key.status, 503);
    assert_eq!(error_code(&no_key), "ai_key_missing");
    assert!(mock.captured().is_empty(), "no provider call without a key");

    let too_short = api(
        port,
        &token,
        "POST",
        "/api/v1/ai/key",
        Some(r#"{"api_key":"short"}"#),
    )
    .await;
    assert_eq!(too_short.status, 400);
    assert_eq!(error_code(&too_short), "invalid_api_key");
    let with_space = api(
        port,
        &token,
        "POST",
        "/api/v1/ai/key",
        Some(r#"{"api_key":"nvapi secret with spaces"}"#),
    )
    .await;
    assert_eq!(with_space.status, 400);

    let key_body = serde_json::to_string(&json!({ "api_key": secret })).unwrap();
    let saved = api(port, &token, "POST", "/api/v1/ai/key", Some(&key_body)).await;
    assert_eq!(saved.status, 200, "{}", saved.body);
    assert!(
        !saved.body.contains(secret),
        "secret echoed by save: {}",
        saved.body
    );
    let saved = json_body(&saved);
    assert_eq!(saved["key_configured"], true);
    assert_eq!(saved["key_hint"], "nvap…7890");
    let after_save = json_body(&api(port, &token, "GET", "/api/v1/ai/status", None).await);
    assert_eq!(after_save["provider"]["key_configured"], true);
    assert_eq!(after_save["provider"]["last_test_status"], "untested");

    let tested = api(port, &token, "POST", "/api/v1/ai/test", Some("{}")).await;
    assert_eq!(tested.status, 200, "{}", tested.body);
    assert!(!tested.body.contains(secret));
    let tested = json_body(&tested);
    assert_eq!(tested["provider"]["key_configured"], true);
    assert_eq!(tested["provider"]["last_test_status"], "ok");
    assert_eq!(
        tested["provider"]["models"],
        json!([
            "meta/llama-3.1-8b-instruct",
            "nvidia/nemotron-3.5-bolt-instruct",
            "nvidia/nv-embed-v1"
        ])
    );
    assert_eq!(
        tested["provider"]["model_resolved"],
        "nvidia/nemotron-3.5-bolt-instruct"
    );
    assert_eq!(tested["chat_ready"], false);
    let model_requests: Vec<String> = mock
        .captured()
        .into_iter()
        .filter(|request| request.starts_with("GET /v1/models"))
        .collect();
    assert_eq!(model_requests.len(), 1);
    assert!(model_requests[0].contains(&format!("Bearer {secret}")));

    let manual = api(
        port,
        &token,
        "PUT",
        "/api/v1/ai/provider",
        Some(r#"{"model_mode":"manual","model_selected":"meta/llama-3.1-8b-instruct"}"#),
    )
    .await;
    assert_eq!(manual.status, 200, "{}", manual.body);
    let manual = json_body(&manual);
    assert_eq!(manual["provider"]["model_mode"], "manual");
    assert_eq!(
        manual["provider"]["model_resolved"],
        "meta/llama-3.1-8b-instruct"
    );
    assert!(
        manual["provider"]["model_reason"]
            .as_str()
            .unwrap()
            .contains("manuellement")
    );
    let unknown_model = api(
        port,
        &token,
        "PUT",
        "/api/v1/ai/provider",
        Some(r#"{"model_selected":"made/up-model"}"#),
    )
    .await;
    assert_eq!(unknown_model.status, 422);
    assert_eq!(error_code(&unknown_model), "model_unavailable");
    let back_to_auto = api(
        port,
        &token,
        "PUT",
        "/api/v1/ai/provider",
        Some(r#"{"model_mode":"auto"}"#),
    )
    .await;
    assert_eq!(back_to_auto.status, 200);
    let back_to_auto = json_body(&back_to_auto);
    assert_eq!(
        back_to_auto["provider"]["model_resolved"],
        "nvidia/nemotron-3.5-bolt-instruct"
    );
    assert_eq!(
        back_to_auto["auto_candidate"],
        "nvidia/nemotron-3.5-bolt-instruct"
    );

    let enabled = api(
        port,
        &token,
        "PUT",
        "/api/v1/ai/provider",
        Some(r#"{"ai_enabled":true}"#),
    )
    .await;
    assert_eq!(enabled.status, 200, "{}", enabled.body);
    let enabled = json_body(&enabled);
    assert_eq!(enabled["ai_enabled"], true);
    assert_eq!(enabled["chat_ready"], true);

    let models = json_body(&api(port, &token, "GET", "/api/v1/ai/models", None).await);
    assert_eq!(models["needs_test"], false);
    assert_eq!(
        models["auto_candidate"],
        "nvidia/nemotron-3.5-bolt-instruct"
    );
    assert_eq!(models["models"].as_array().unwrap().len(), 3);

    let second_secret = "nvapi-second-secret-abcdef5678";
    let second_body = serde_json::to_string(&json!({ "api_key": second_secret })).unwrap();
    let replaced = api(port, &token, "POST", "/api/v1/ai/key", Some(&second_body)).await;
    assert_eq!(replaced.status, 200);
    assert!(!replaced.body.contains(second_secret));
    let deleted = api(port, &token, "DELETE", "/api/v1/ai/key", None).await;
    assert_eq!(deleted.status, 200, "{}", deleted.body);
    let deleted = json_body(&deleted);
    assert_eq!(deleted["key_configured"], false);
    assert!(deleted["key_hint"].is_null());
    let after_delete = json_body(&api(port, &token, "GET", "/api/v1/ai/status", None).await);
    assert_eq!(after_delete["provider"]["key_configured"], false);
    assert!(
        after_delete["provider"]["models"]
            .as_array()
            .unwrap()
            .is_empty()
    );
    assert!(after_delete["provider"]["model_resolved"].is_null());
    assert_eq!(after_delete["chat_ready"], false);
    let models_after_delete = json_body(&api(port, &token, "GET", "/api/v1/ai/models", None).await);
    assert_eq!(models_after_delete["needs_test"], true);

    let failed_secret = "nvapi-failing-secret-99990000";
    mock.set_fail_models(true);
    let failed_body = serde_json::to_string(&json!({ "api_key": failed_secret })).unwrap();
    let failed = api(port, &token, "POST", "/api/v1/ai/test", Some(&failed_body)).await;
    assert_eq!(failed.status, 502, "{}", failed.body);
    assert_eq!(error_code(&failed), "provider_test_failed");
    assert!(
        !failed.body.contains(failed_secret),
        "secret leaked in failure: {}",
        failed.body
    );
    assert!(
        failed.body.contains("[clé masquée]"),
        "failure was not redacted: {}",
        failed.body
    );
    let status_after_failure =
        json_body(&api(port, &token, "GET", "/api/v1/ai/status", None).await);
    assert_eq!(
        status_after_failure["provider"]["last_test_status"],
        "error"
    );
    assert_eq!(
        status_after_failure["provider"]["key_configured"], false,
        "a failed test must not persist the supplied key"
    );
    mock.set_fail_models(false);

    env.assert_no_plaintext_secret(secret);
    env.assert_no_plaintext_secret(second_secret);
    env.assert_no_plaintext_secret(failed_secret);
    let config_text = std::fs::read_to_string(&env.config_path).unwrap_or_default();
    for secret_value in [secret, second_secret, failed_secret] {
        assert!(!config_text.contains(secret_value));
    }
    let audit_text = std::fs::read_to_string(env.audit_file()).unwrap_or_default();
    for secret_value in [secret, second_secret, failed_secret] {
        assert!(!audit_text.contains(secret_value));
    }
    let events = env.audit_event_names();
    for expected in [
        "ai_provider_updated",
        "ai_key_saved",
        "ai_connection_tested",
        "ai_key_deleted",
    ] {
        assert!(
            events.iter().any(|event| event == expected),
            "missing audit event {expected}: {events:?}"
        );
    }

    stop(server).await;
}

#[tokio::test]
async fn ai_chat_requires_explicit_context_activation_and_isolates_secrets() {
    let mock = MockProvider::start().await;
    let (env, server) = start().await;
    let port = server.port();
    let token = server.token().to_owned();
    let secret = "nvapi-chat-secret-abcdef123456";

    let endpoint_body = serde_json::to_string(&json!({ "endpoint": mock.endpoint })).unwrap();
    assert_eq!(
        api(
            port,
            &token,
            "PUT",
            "/api/v1/ai/provider",
            Some(&endpoint_body)
        )
        .await
        .status,
        200
    );
    let test_body = serde_json::to_string(&json!({ "api_key": secret })).unwrap();
    let tested = api(port, &token, "POST", "/api/v1/ai/test", Some(&test_body)).await;
    assert_eq!(tested.status, 200, "{}", tested.body);
    let enabled = api(
        port,
        &token,
        "PUT",
        "/api/v1/ai/provider",
        Some(r#"{"ai_enabled":true}"#),
    )
    .await;
    assert_eq!(enabled.status, 200, "{}", enabled.body);
    assert_eq!(json_body(&enabled)["chat_ready"], true);

    // Produce one real loopback scan for explicit context sharing.
    let listener = TcpListener::bind("127.0.0.1:0").await.unwrap();
    let open_port = listener.local_addr().unwrap().port();
    let plan = format!(
        r#"{{"kind":"tcp_scan","target":"127.0.0.1","profile":"quick","ports":"{open_port}","timeout_ms":300,"max_concurrency":2}}"#
    );
    let (_job, scan_id) = run_scan(port, &token, &plan).await;
    drop(listener);

    let conversations =
        json_body(&api(port, &token, "GET", "/api/v1/ai/conversations", None).await);
    assert!(
        conversations["conversations"]
            .as_array()
            .unwrap()
            .is_empty()
    );

    let created = api(
        port,
        &token,
        "POST",
        "/api/v1/ai/conversations",
        Some(r#"{"title":"Analyse labo"}"#),
    )
    .await;
    assert_eq!(created.status, 201, "{}", created.body);
    let conversation_id = json_body(&created)["id"].as_str().unwrap().to_owned();
    let messages_path = format!("/api/v1/ai/conversations/{conversation_id}/messages");

    let detail = json_body(
        &api(
            port,
            &token,
            "GET",
            &format!("/api/v1/ai/conversations/{conversation_id}"),
            None,
        )
        .await,
    );
    assert_eq!(detail["conversation"]["title"], "Analyse labo");
    assert!(detail["messages"].as_array().unwrap().is_empty());

    let renamed = api(
        port,
        &token,
        "PATCH",
        &format!("/api/v1/ai/conversations/{conversation_id}"),
        Some(r#"{"title":"Audit labo"}"#),
    )
    .await;
    assert_eq!(renamed.status, 200, "{}", renamed.body);
    assert_eq!(json_body(&renamed)["title"], "Audit labo");
    let empty_messages = json_body(&api(port, &token, "GET", &messages_path, None).await);
    assert!(empty_messages["messages"].as_array().unwrap().is_empty());

    // Conversation without scan context: no scan data reaches the provider.
    let plain = api(
        port,
        &token,
        "POST",
        &messages_path,
        Some(r#"{"content":"Bonjour, fais un point.","include_scan_context":false}"#),
    )
    .await;
    assert_eq!(plain.status, 200, "{}", plain.body);
    assert!(!plain.body.contains(secret));
    let plain = json_body(&plain);
    assert_eq!(plain["user_message"]["content"], "Bonjour, fais un point.");
    assert_eq!(plain["user_message"]["role"], "user");
    assert_eq!(plain["context_shared"]["activated"], false);
    assert!(
        plain["context_shared"]["scan_ids"]
            .as_array()
            .unwrap()
            .is_empty()
    );
    assert_eq!(plain["context_shared"]["characters"], 0);
    assert!(plain["context_shared"]["preview"].is_null());
    assert_eq!(
        plain["assistant_message"]["content"],
        "Réponse mock au scan."
    );
    assert_eq!(plain["assistant_message"]["role"], "assistant");
    assert_eq!(
        plain["assistant_message"]["model"],
        "nvidia/nemotron-3.5-bolt-instruct"
    );
    assert_eq!(plain["model"], "nvidia/nemotron-3.5-bolt-instruct");
    assert_eq!(plain["provider"], "nvidia");
    assert_eq!(plain["usage"]["prompt_tokens"], 12);
    let first_chat = mock.chat_requests().pop().expect("chat request captured");
    assert!(first_chat.contains("Bonjour, fais un point."));
    assert!(!first_chat.contains("Contexte de scans"), "{first_chat}");
    assert!(!first_chat.contains(&scan_id), "{first_chat}");
    assert!(
        !env.audit_event_names()
            .iter()
            .any(|event| event == "ai_scan_context_shared")
    );

    // Guardrails: scan ids cannot be sent without explicit activation.
    let no_activation = api(
        port,
        &token,
        "POST",
        &messages_path,
        Some(
            &serde_json::to_string(&json!({
                "content": "Test guardrail",
                "include_scan_context": false,
                "scan_ids": [scan_id]
            }))
            .unwrap(),
        ),
    )
    .await;
    assert_eq!(no_activation.status, 400);
    assert_eq!(error_code(&no_activation), "context_activation_required");

    let no_selection = api(
        port,
        &token,
        "POST",
        &messages_path,
        Some(r#"{"content":"Test guardrail","include_scan_context":true}"#),
    )
    .await;
    assert_eq!(no_selection.status, 400);
    assert_eq!(error_code(&no_selection), "scan_selection_required");

    let too_many = api(
        port,
        &token,
        "POST",
        &messages_path,
        Some(
            &serde_json::to_string(&json!({
                "content": "Test guardrail",
                "include_scan_context": true,
                "scan_ids": [scan_id, scan_id, scan_id, scan_id, scan_id, scan_id]
            }))
            .unwrap(),
        ),
    )
    .await;
    assert_eq!(too_many.status, 400);
    assert_eq!(error_code(&too_many), "too_many_scans");

    let invalid_scan = api(
        port,
        &token,
        "POST",
        &messages_path,
        Some(r#"{"content":"Test guardrail","include_scan_context":true,"scan_ids":["pas-un-uuid"]}"#),
    )
    .await;
    assert_eq!(invalid_scan.status, 400);
    assert_eq!(error_code(&invalid_scan), "invalid_scan_id");

    let missing_scan = api(
        port,
        &token,
        "POST",
        &messages_path,
        Some(
            &serde_json::to_string(&json!({
                "content": "Test guardrail",
                "include_scan_context": true,
                "scan_ids": [Uuid::new_v4().to_string()]
            }))
            .unwrap(),
        ),
    )
    .await;
    assert_eq!(missing_scan.status, 404);

    let after_guardrails = json_body(&api(port, &token, "GET", &messages_path, None).await);
    assert_eq!(
        after_guardrails["messages"].as_array().unwrap().len(),
        2,
        "rejected requests must not persist messages"
    );

    // Explicit activation: the selected scan context is sent and audited.
    let shared = api(
        port,
        &token,
        "POST",
        &messages_path,
        Some(
            &serde_json::to_string(&json!({
                "content": "Analyse ce scan.",
                "include_scan_context": true,
                "scan_ids": [scan_id]
            }))
            .unwrap(),
        ),
    )
    .await;
    assert_eq!(shared.status, 200, "{}", shared.body);
    assert!(!shared.body.contains(secret));
    let shared = json_body(&shared);
    assert_eq!(shared["context_shared"]["activated"], true);
    assert_eq!(shared["context_shared"]["scan_ids"], json!([scan_id]));
    assert!(shared["context_shared"]["characters"].as_u64().unwrap() > 0);
    assert!(shared["context_shared"]["preview"].is_string());
    assert_eq!(
        shared["assistant_message"]["content"],
        "Réponse mock au scan."
    );
    let second_chat = mock.chat_requests().pop().expect("chat request captured");
    assert!(second_chat.contains("Contexte de scans"), "{second_chat}");
    assert!(second_chat.contains(&scan_id), "{second_chat}");
    assert!(second_chat.contains("127.0.0.1"), "{second_chat}");
    assert!(
        second_chat.contains("Bonjour, fais un point."),
        "history must be sent: {second_chat}"
    );

    let stored = json_body(&api(port, &token, "GET", &messages_path, None).await);
    let stored = stored["messages"].as_array().unwrap();
    assert_eq!(stored.len(), 4);
    assert_eq!(stored[0]["role"], "user");
    assert_eq!(stored[0]["context"]["activated"], false);
    assert_eq!(stored[1]["role"], "assistant");
    assert_eq!(stored[2]["role"], "user");
    assert_eq!(stored[2]["context"]["activated"], true);
    assert_eq!(stored[2]["context"]["scan_ids"], json!([scan_id]));
    assert_eq!(stored[3]["role"], "assistant");
    let events = env.audit_events();
    let shared_event = events
        .iter()
        .find(|event| event["event"] == "ai_scan_context_shared")
        .expect("context sharing audit event");
    assert_eq!(shared_event["details"]["scan_ids"], json!([scan_id]));
    assert_eq!(shared_event["details"]["conversation_id"], conversation_id);

    // Provider errors are stored as error messages with the secret redacted.
    mock.set_fail_chat(true);
    let failed = api(
        port,
        &token,
        "POST",
        &messages_path,
        Some(r#"{"content":"Provoque une erreur fournisseur."}"#),
    )
    .await;
    assert_eq!(failed.status, 502, "{}", failed.body);
    assert_eq!(error_code(&failed), "ai_provider_error");
    assert!(
        !failed.body.contains(secret),
        "secret leaked: {}",
        failed.body
    );
    assert!(
        failed.body.contains("[clé masquée]"),
        "provider error not redacted: {}",
        failed.body
    );
    let stored = json_body(&api(port, &token, "GET", &messages_path, None).await);
    let error_message = stored["messages"]
        .as_array()
        .unwrap()
        .iter()
        .find(|message| message["role"] == "error")
        .expect("persisted error message");
    assert!(
        !error_message["content"].as_str().unwrap().contains(secret),
        "secret leaked in stored error: {error_message}"
    );
    assert!(
        error_message["content"]
            .as_str()
            .unwrap()
            .contains("[clé masquée]")
    );
    mock.set_fail_chat(false);

    // Disabling AI blocks sending without persisting anything.
    let disabled = api(
        port,
        &token,
        "PUT",
        "/api/v1/ai/provider",
        Some(r#"{"ai_enabled":false}"#),
    )
    .await;
    assert_eq!(disabled.status, 200);
    let count_before = json_body(&api(port, &token, "GET", &messages_path, None).await)["messages"]
        .as_array()
        .unwrap()
        .len();
    let blocked = api(
        port,
        &token,
        "POST",
        &messages_path,
        Some(r#"{"content":"Mode IA désactivé"}"#),
    )
    .await;
    assert_eq!(blocked.status, 409);
    assert_eq!(error_code(&blocked), "ai_disabled");
    assert_eq!(
        json_body(&api(port, &token, "GET", &messages_path, None).await)["messages"]
            .as_array()
            .unwrap()
            .len(),
        count_before
    );
    assert_eq!(
        api(
            port,
            &token,
            "PUT",
            "/api/v1/ai/provider",
            Some(r#"{"ai_enabled":true}"#)
        )
        .await
        .status,
        200
    );

    // Missing key, then key without a resolved model.
    let deleted_key = api(port, &token, "DELETE", "/api/v1/ai/key", None).await;
    assert_eq!(deleted_key.status, 200);
    let no_key = api(
        port,
        &token,
        "POST",
        &messages_path,
        Some(r#"{"content":"Sans clé"}"#),
    )
    .await;
    assert_eq!(no_key.status, 503);
    assert_eq!(error_code(&no_key), "ai_key_missing");
    let resaved = api(
        port,
        &token,
        "POST",
        "/api/v1/ai/key",
        Some(&serde_json::to_string(&json!({ "api_key": secret })).unwrap()),
    )
    .await;
    assert_eq!(resaved.status, 200, "{}", resaved.body);
    let no_model = api(
        port,
        &token,
        "POST",
        &messages_path,
        Some(r#"{"content":"Sans modèle résolu"}"#),
    )
    .await;
    assert_eq!(no_model.status, 503);
    assert_eq!(error_code(&no_model), "ai_model_not_ready");

    // Second conversation: deletion cascades to its messages.
    let second = api(
        port,
        &token,
        "POST",
        "/api/v1/ai/conversations",
        Some(r#"{"title":"Éphémère"}"#),
    )
    .await;
    assert_eq!(second.status, 201);
    let second_id = json_body(&second)["id"].as_str().unwrap().to_owned();
    let second_messages = format!("/api/v1/ai/conversations/{second_id}/messages");
    // Re-test the connection so a model is resolved again for this conversation.
    assert_eq!(
        api(port, &token, "POST", "/api/v1/ai/test", Some("{}"))
            .await
            .status,
        200
    );
    let second_send = api(
        port,
        &token,
        "POST",
        &second_messages,
        Some(r#"{"content":"Message à supprimer."}"#),
    )
    .await;
    assert_eq!(second_send.status, 200, "{}", second_send.body);
    assert_eq!(
        json_body(&api(port, &token, "GET", &second_messages, None).await)["messages"]
            .as_array()
            .unwrap()
            .len(),
        2
    );
    let deleted_conversation = api(
        port,
        &token,
        "DELETE",
        &format!("/api/v1/ai/conversations/{second_id}"),
        None,
    )
    .await;
    assert_eq!(
        deleted_conversation.status, 200,
        "{}",
        deleted_conversation.body
    );
    assert_eq!(
        api(
            port,
            &token,
            "GET",
            &format!("/api/v1/ai/conversations/{second_id}"),
            None
        )
        .await
        .status,
        404
    );
    assert_eq!(
        api(port, &token, "GET", &second_messages, None)
            .await
            .status,
        404
    );
    assert_eq!(
        api(
            port,
            &token,
            "DELETE",
            &format!("/api/v1/ai/conversations/{second_id}"),
            None
        )
        .await
        .status,
        404
    );

    let status_before_wipe = json_body(&api(port, &token, "GET", "/api/v1/ai/status", None).await);
    assert_eq!(status_before_wipe["active_conversations"], 1);
    assert!(status_before_wipe["stored_messages"].as_u64().unwrap() >= 5);

    // Wipe all conversations and messages while preserving the backend key.
    let wiped = api(port, &token, "DELETE", "/api/v1/ai/data", None).await;
    assert_eq!(wiped.status, 200, "{}", wiped.body);
    let wiped = json_body(&wiped);
    assert_eq!(wiped["deleted_conversations"], 1);
    assert!(wiped["deleted_messages"].as_u64().unwrap() >= 5);
    assert_eq!(wiped["key_preserved"], true);
    let status_after_wipe = json_body(&api(port, &token, "GET", "/api/v1/ai/status", None).await);
    assert_eq!(status_after_wipe["active_conversations"], 0);
    assert_eq!(status_after_wipe["stored_messages"], 0);
    assert_eq!(status_after_wipe["provider"]["key_configured"], true);
    assert!(
        json_body(&api(port, &token, "GET", "/api/v1/ai/conversations", None).await)
            ["conversations"]
            .as_array()
            .unwrap()
            .is_empty()
    );
    assert_eq!(
        api(
            port,
            &token,
            "GET",
            &format!("/api/v1/ai/conversations/{conversation_id}"),
            None
        )
        .await
        .status,
        404
    );

    let events = env.audit_event_names();
    for expected in [
        "ai_provider_updated",
        "ai_key_saved",
        "ai_connection_tested",
        "ai_scan_context_shared",
        "ai_conversation_deleted",
        "ai_data_deleted",
    ] {
        assert!(
            events.iter().any(|event| event == expected),
            "missing audit event {expected}: {events:?}"
        );
    }
    env.assert_no_plaintext_secret(secret);
    let audit_text = std::fs::read_to_string(env.audit_file()).unwrap_or_default();
    assert!(!audit_text.contains(secret));
    let config_text = std::fs::read_to_string(&env.config_path).unwrap_or_default();
    assert!(!config_text.contains(secret));

    stop(server).await;
}
