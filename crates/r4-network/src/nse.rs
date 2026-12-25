//! Controlled NSE-style script engine.
//!
//! This is an explicit, documented subset of Nmap Scripting Engine concepts:
//! `portrule`/`action` scripts in Lua 5.4 running inside a restricted sandbox
//! with allowlisted `nmap`, `stdnse` and `http` helpers. It is not a full NSE
//! compatibility layer (no raw-socket libraries, no arbitrary modules, no
//! `hostrule`/`postrule`, no TLS).

use mlua::{HookTriggers, Lua, LuaOptions, StdLib, Table, Value, VmState};
use serde::{Deserialize, Serialize};
use std::{
    collections::BTreeSet,
    fs,
    io::{Read, Write},
    net::{IpAddr, SocketAddr, TcpStream},
    path::{Path, PathBuf},
    time::{Duration, Instant},
};

/// Maximum size accepted for one custom script source.
pub const MAX_NSE_SCRIPT_BYTES: usize = 128 * 1024;
/// Maximum script output returned to the console.
pub const MAX_NSE_OUTPUT_CHARS: usize = 8_000;
/// Allowed script categories.
pub const NSE_CATEGORIES: &[&str] = &[
    "auth",
    "broadcast",
    "default",
    "discovery",
    "info",
    "safe",
    "version",
    "vuln",
];

/// Metadata describing one available script.
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
pub struct NseScriptInfo {
    pub id: String,
    pub description: String,
    pub categories: Vec<String>,
    pub author: Option<String>,
    pub builtin: bool,
    pub filename: String,
    pub size_bytes: usize,
}

/// Inputs supplied to one script execution.
#[derive(Debug, Clone)]
pub struct NseRunInput {
    pub script_id: String,
    pub ip: IpAddr,
    pub hostname: Option<String>,
    pub port: u16,
    pub service: Option<String>,
    pub product: Option<String>,
    pub version: Option<String>,
    pub banner: Option<String>,
    pub script_args: String,
    pub timeout_ms: u64,
}

const BUILTIN_HTTP_TITLE: &str = r#"
description = [[
Extrait le titre HTML de la page d'accueil des ports web ouverts (HTTP en clair uniquement).
]]
author = "Ro0t"
categories = {"default", "safe", "discovery"}

portrule = function(host, port)
  if port.protocol ~= "tcp" or port.state ~= "open" then
    return false
  end
  local web_ports = {[80]=true, [3000]=true, [5000]=true, [8000]=true, [8008]=true, [8080]=true, [8081]=true, [8088]=true, [8888]=true, [9000]=true}
  return web_ports[port.number] == true
end

action = function(host, port)
  local path = stdnse.get_script_args(SCRIPT_NAME .. ".path") or "/"
  if type(path) ~= "string" or path:sub(1, 1) ~= "/" then
    return nil, "chemin invalide (doit commencer par /)"
  end
  local response, err = http.get(path)
  if not response then
    return nil, err
  end
  local body = response.body or ""
  local title = body:match("<[Tt][Ii][Tt][Ll][Ee][^>]*>(.-)</[Tt][Ii][Tt][Ll][Ee]>")
  if title then
    title = title:gsub("%s+", " "):gsub("^%s+", ""):gsub("%s+$", "")
    if #title > 0 then
      return string.format("HTTP %d - titre: %s", response.status, title)
    end
  end
  return string.format("HTTP %d - aucun titre HTML", response.status)
end
"#;

const BUILTIN_HTTP_HEADERS: &str = r#"
description = [[
Signale les en-têtes HTTP de sécurité et d'identification observés sur les ports web ouverts (HTTP en clair uniquement).
]]
author = "Ro0t"
categories = {"default", "safe", "discovery"}

portrule = function(host, port)
  if port.protocol ~= "tcp" or port.state ~= "open" then
    return false
  end
  local web_ports = {[80]=true, [3000]=true, [5000]=true, [8000]=true, [8008]=true, [8080]=true, [8081]=true, [8088]=true, [8888]=true, [9000]=true}
  return web_ports[port.number] == true
end

action = function(host, port)
  local response, err = http.get("/")
  if not response then
    return nil, err
  end
  local interesting = {"server", "x-powered-by", "content-type", "location", "strict-transport-security", "x-frame-options", "content-security-policy", "x-content-type-options"}
  local lines = {}
  for _, name in ipairs(interesting) do
    local value = response.headers[name]
    if value then
      table.insert(lines, string.format("%s: %s", name, value))
    end
  end
  if #lines == 0 then
    return string.format("HTTP %d - aucun en-tête d'intérêt observé", response.status)
  end
  return string.format("HTTP %d - %s", response.status, table.concat(lines, " | "))
end
"#;

const BUILTIN_SERVICE_BANNER: &str = r#"
description = [[
Résume le service et la bannière déjà observés sur le port ouvert, sans nouvelle sonde réseau.
]]
author = "Ro0t"
categories = {"default", "safe", "version"}

portrule = function(host, port)
  return port.protocol == "tcp" and port.state == "open"
end

action = function(host, port)
  local parts = {}
  table.insert(parts, string.format("%s/%d", tostring(port.protocol), tonumber(port.number)))
  if port.service then
    table.insert(parts, "service=" .. tostring(port.service))
  end
  if port.product then
    table.insert(parts, "produit=" .. tostring(port.product))
  end
  if port.version then
    table.insert(parts, "version=" .. tostring(port.version))
  end
  if port.banner and #port.banner > 0 then
    table.insert(parts, "banniere=" .. tostring(port.banner))
  end
  return table.concat(parts, " | ")
end
"#;

fn builtin_definitions() -> [(&'static str, &'static str); 3] {
    [
        ("ro0t-http-title", BUILTIN_HTTP_TITLE),
        ("ro0t-http-headers", BUILTIN_HTTP_HEADERS),
        ("ro0t-service-banner", BUILTIN_SERVICE_BANNER),
    ]
}

fn is_builtin_id(id: &str) -> bool {
    builtin_definitions().iter().any(|(name, _)| *name == id)
}

/// Validate a script identifier: no path separators or traversal sequences.
pub fn validate_nse_script_id(id: &str) -> Result<(), String> {
    if id.is_empty() || id.len() > 64 {
        return Err("identifiant de script invalide (1 à 64 caractères)".to_owned());
    }
    if id.starts_with('.') || id.contains("..") {
        return Err("identifiant de script invalide (séquences de chemin interdites)".to_owned());
    }
    if !id
        .chars()
        .all(|character| character.is_ascii_alphanumeric() || matches!(character, '-' | '_' | '.'))
    {
        return Err(
            "identifiant de script invalide (lettres, chiffres, '-', '_' et '.' uniquement)"
                .to_owned(),
        );
    }
    Ok(())
}

fn extract_metadata(source: &str) -> (Option<String>, Vec<String>, Option<String>) {
    let description = extract_assigned_string(source, "description");
    let author = extract_assigned_string(source, "author");
    let categories = extract_categories(source);
    (description, categories, author)
}

fn extract_assigned_string(source: &str, key: &str) -> Option<String> {
    let bytes = source.as_bytes();
    let mut search_from = 0usize;
    while let Some(found) = source[search_from..].find(key) {
        let start = search_from + found;
        search_from = start + key.len();
        let preceded_ok =
            start == 0 || !bytes[start - 1].is_ascii_alphanumeric() && bytes[start - 1] != b'_';
        if !preceded_ok {
            continue;
        }
        let mut rest = source[search_from..].trim_start();
        rest = rest.strip_prefix('=')?.trim_start();
        if let Some(inner) = rest.strip_prefix("[[") {
            let end = inner.find("]]")?;
            return Some(inner[..end].trim().chars().take(4_000).collect());
        }
        if let Some(inner) = rest.strip_prefix('"') {
            let end = inner.find('"')?;
            return Some(inner[..end].trim().chars().take(4_000).collect());
        }
        if let Some(inner) = rest.strip_prefix('\'') {
            let end = inner.find('\'')?;
            return Some(inner[..end].trim().chars().take(4_000).collect());
        }
        return None;
    }
    None
}

fn extract_categories(source: &str) -> Vec<String> {
    let Some(found) = source.find("categories") else {
        return vec!["default".to_owned()];
    };
    let rest = &source[found + "categories".len()..];
    let Some(open) = rest.find('{') else {
        return vec!["default".to_owned()];
    };
    let Some(close) = rest[open + 1..].find('}') else {
        return vec!["default".to_owned()];
    };
    let block = &rest[open + 1..open + 1 + close];
    let mut categories = BTreeSet::new();
    for token in block.split(',') {
        let cleaned = token
            .trim()
            .trim_matches('"')
            .trim_matches('\'')
            .trim()
            .to_ascii_lowercase();
        if NSE_CATEGORIES.contains(&cleaned.as_str()) {
            categories.insert(cleaned);
        }
    }
    if categories.is_empty() {
        vec!["default".to_owned()]
    } else {
        categories.into_iter().collect()
    }
}

fn info_from_source(id: &str, source: &str, builtin: bool, filename: String) -> NseScriptInfo {
    let (description, categories, author) = extract_metadata(source);
    NseScriptInfo {
        id: id.to_owned(),
        description: description
            .unwrap_or_else(|| "Script personnalisé sans description.".to_owned()),
        categories,
        author,
        builtin,
        filename,
        size_bytes: source.len(),
    }
}

/// Built-in script metadata, exposed read-only to the console.
pub fn builtin_nse_scripts() -> Vec<NseScriptInfo> {
    builtin_definitions()
        .into_iter()
        .map(|(id, source)| info_from_source(id, source, true, format!("builtin://{id}")))
        .collect()
}

fn custom_scripts_dir(dir: Option<&Path>) -> Option<PathBuf> {
    dir.map(Path::to_path_buf)
}

/// List built-in scripts followed by valid custom `.lua` scripts found in `dir`.
pub fn list_nse_scripts(dir: Option<&Path>) -> Vec<NseScriptInfo> {
    let mut scripts = builtin_nse_scripts();
    let Some(directory) = custom_scripts_dir(dir) else {
        return scripts;
    };
    let Ok(entries) = fs::read_dir(directory) else {
        return scripts;
    };
    let mut custom = Vec::new();
    for entry in entries.flatten() {
        let path = entry.path();
        if path.extension().and_then(|value| value.to_str()) != Some("lua") {
            continue;
        }
        let Some(stem) = path.file_stem().and_then(|value| value.to_str()) else {
            continue;
        };
        if validate_nse_script_id(stem).is_err() || is_builtin_id(stem) {
            continue;
        }
        let Ok(source) = fs::read_to_string(&path) else {
            continue;
        };
        if source.len() > MAX_NSE_SCRIPT_BYTES {
            continue;
        }
        custom.push(info_from_source(
            stem,
            &source,
            false,
            format!("{stem}.lua"),
        ));
    }
    custom.sort_by(|left, right| left.id.cmp(&right.id));
    scripts.extend(custom);
    scripts
}

/// Load the source of a built-in or custom script.
pub fn nse_script_source(id: &str, dir: Option<&Path>) -> Result<String, String> {
    if let Some((_, source)) = builtin_definitions()
        .into_iter()
        .find(|(name, _)| *name == id)
    {
        return Ok(source.to_owned());
    }
    validate_nse_script_id(id)?;
    let directory =
        dir.ok_or_else(|| "répertoire de scripts personnalisés indisponible".to_owned())?;
    let path = directory.join(format!("{id}.lua"));
    fs::read_to_string(&path).map_err(|error| format!("script introuvable: {error}"))
}

/// Persist a custom script after validation. Built-in identifiers are reserved.
pub fn save_custom_nse_script(dir: &Path, id: &str, source: &str) -> Result<NseScriptInfo, String> {
    validate_nse_script_id(id)?;
    if is_builtin_id(id) {
        return Err("cet identifiant est réservé à un script intégré".to_owned());
    }
    let trimmed = source.trim();
    if trimmed.is_empty() {
        return Err("le script est vide".to_owned());
    }
    if source.len() > MAX_NSE_SCRIPT_BYTES {
        return Err(format!(
            "le script dépasse la limite de {} octets",
            MAX_NSE_SCRIPT_BYTES
        ));
    }
    if !trimmed.contains("action") || !trimmed.contains("portrule") {
        return Err(
            "un script doit définir une fonction `portrule` et une fonction `action`".to_owned(),
        );
    }
    fs::create_dir_all(dir).map_err(|error| format!("création du dossier impossible: {error}"))?;
    let path = dir.join(format!("{id}.lua"));
    fs::write(&path, source).map_err(|error| format!("écriture du script impossible: {error}"))?;
    Ok(info_from_source(id, source, false, format!("{id}.lua")))
}

/// Delete one custom script. Built-in identifiers are refused.
pub fn delete_custom_nse_script(dir: &Path, id: &str) -> Result<(), String> {
    validate_nse_script_id(id)?;
    if is_builtin_id(id) {
        return Err("un script intégré ne peut pas être supprimé".to_owned());
    }
    let path = dir.join(format!("{id}.lua"));
    if !path.exists() {
        return Err("script personnalisé introuvable".to_owned());
    }
    fs::remove_file(&path).map_err(|error| format!("suppression du script impossible: {error}"))
}

fn parse_script_args(raw: &str) -> Vec<(String, String)> {
    raw.split(',')
        .filter_map(|pair| pair.split_once('='))
        .map(|(key, value)| (key.trim().to_owned(), value.trim().to_owned()))
        .filter(|(key, _)| !key.is_empty())
        .collect()
}

struct HttpResponse {
    status: u16,
    headers: Vec<(String, String)>,
    body: String,
}

fn http_get_plain(input: &NseRunInput, path: &str) -> Result<HttpResponse, String> {
    if !path.starts_with('/') {
        return Err("chemin HTTP invalide (doit commencer par /)".to_owned());
    }
    if path.len() > 512 || path.contains(['\r', '\n', ' ']) {
        return Err("chemin HTTP invalide".to_owned());
    }
    let timeout = Duration::from_millis(input.timeout_ms.clamp(50, 2_000));
    let address = SocketAddr::new(input.ip, input.port);
    let mut stream = TcpStream::connect_timeout(&address, timeout)
        .map_err(|error| format!("connexion HTTP impossible: {error}"))?;
    let _ = stream.set_read_timeout(Some(timeout));
    let _ = stream.set_write_timeout(Some(timeout));
    let host_header = match input.ip {
        IpAddr::V4(ip) => format!("{ip}:{}", input.port),
        IpAddr::V6(ip) => format!("[{ip}]:{}", input.port),
    };
    let request = format!(
        "GET {path} HTTP/1.0\r\nHost: {host_header}\r\nUser-Agent: ro0t-nse/0.1\r\nConnection: close\r\n\r\n"
    );
    stream
        .write_all(request.as_bytes())
        .map_err(|error| format!("envoi HTTP impossible: {error}"))?;
    let mut raw = Vec::new();
    let mut buffer = [0u8; 4096];
    loop {
        match stream.read(&mut buffer) {
            Ok(0) => break,
            Ok(size) => {
                raw.extend_from_slice(&buffer[..size]);
                if raw.len() >= 64 * 1024 {
                    raw.truncate(64 * 1024);
                    break;
                }
            }
            Err(error)
                if error.kind() == std::io::ErrorKind::WouldBlock
                    || error.kind() == std::io::ErrorKind::TimedOut =>
            {
                break;
            }
            Err(error) => return Err(format!("lecture HTTP impossible: {error}")),
        }
    }
    if raw.is_empty() {
        return Err("aucune réponse HTTP reçue".to_owned());
    }
    let text = String::from_utf8_lossy(&raw).into_owned();
    let (head, body) = text
        .split_once("\r\n\r\n")
        .map(|(head, body)| (head, body.to_owned()))
        .unwrap_or((text.as_str(), String::new()));
    let mut lines = head.lines();
    let status_line = lines.next().unwrap_or_default();
    let status = status_line
        .split_whitespace()
        .nth(1)
        .and_then(|value| value.parse::<u16>().ok())
        .unwrap_or(0);
    if status == 0 {
        return Err("réponse HTTP illisible".to_owned());
    }
    let mut headers = Vec::new();
    for line in lines {
        if let Some((name, value)) = line.split_once(':') {
            headers.push((
                name.trim().to_ascii_lowercase(),
                value.trim().chars().take(300).collect::<String>(),
            ));
        }
    }
    Ok(HttpResponse {
        status,
        headers,
        body: body.chars().take(64 * 1024).collect(),
    })
}

fn sandbox_libraries() -> StdLib {
    StdLib::TABLE | StdLib::STRING | StdLib::MATH | StdLib::UTF8
}

/// Execute one NSE-style script against a single open port inside a sandbox.
///
/// Returns the script output, or an error string describing why the script
/// could not run. Network access is limited to the current host/port via
/// `http.get`; no filesystem, process or raw-socket API is exposed.
pub fn run_nse_script(input: &NseRunInput, source: &str) -> Result<String, String> {
    let timeout_ms = input.timeout_ms.clamp(50, 10_000);
    let deadline = Instant::now() + Duration::from_millis(timeout_ms);
    let lua = Lua::new_with(sandbox_libraries(), LuaOptions::default())
        .map_err(|error| format!("initialisation Lua impossible: {error}"))?;

    let globals = lua.globals();
    for blocked in [
        "io",
        "os",
        "package",
        "debug",
        "dofile",
        "loadfile",
        "loadstring",
        "collectgarbage",
    ] {
        let _ = globals.set(blocked, Value::Nil);
    }
    let _ = globals.set("SCRIPT_NAME", input.script_id.clone());

    let nmap_table = lua.create_table().map_err(lua_error)?;
    nmap_table
        .set(
            "get_port_banner",
            lua.create_function({
                let banner = input.banner.clone();
                move |_lua, ()| Ok(banner.clone())
            })
            .map_err(lua_error)?,
        )
        .map_err(lua_error)?;
    nmap_table
        .set(
            "get_service",
            lua.create_function({
                let service = input.service.clone();
                let product = input.product.clone();
                let version = input.version.clone();
                move |lua, ()| {
                    let table = lua.create_table()?;
                    table.set("name", service.clone())?;
                    table.set("product", product.clone())?;
                    table.set("version", version.clone())?;
                    Ok(table)
                }
            })
            .map_err(lua_error)?,
        )
        .map_err(lua_error)?;
    nmap_table
        .set(
            "get_host",
            lua.create_function({
                let ip = input.ip.to_string();
                let hostname = input.hostname.clone();
                move |lua, ()| {
                    let table = lua.create_table()?;
                    table.set("ip", ip.clone())?;
                    table.set("name", hostname.clone().unwrap_or_else(|| ip.clone()))?;
                    Ok(table)
                }
            })
            .map_err(lua_error)?,
        )
        .map_err(lua_error)?;

    let stdnse_table = lua.create_table().map_err(lua_error)?;
    let parsed_args = parse_script_args(&input.script_args);
    let script_id = input.script_id.clone();
    stdnse_table
        .set(
            "get_script_args",
            lua.create_function(move |_lua, key: String| {
                let prefix = format!("{script_id}.");
                let wanted = key.strip_prefix(&prefix).unwrap_or(&key).to_owned();
                let found = parsed_args.iter().find(|(candidate, _)| {
                    let trimmed = candidate.strip_prefix(&prefix).unwrap_or(candidate);
                    *candidate == key || trimmed == wanted
                });
                Ok(found.map(|(_, value)| value.clone()))
            })
            .map_err(lua_error)?,
        )
        .map_err(lua_error)?;

    let http_table = lua.create_table().map_err(lua_error)?;
    let http_input = input.clone();
    http_table
        .set(
            "get",
            lua.create_function(move |lua, (path, _options): (String, Option<Table>)| {
                match http_get_plain(&http_input, &path) {
                    Ok(response) => {
                        let headers = lua.create_table()?;
                        for (name, value) in &response.headers {
                            if headers.get::<Option<String>>(name.as_str())?.is_none() {
                                headers.set(name.as_str(), value.as_str())?;
                            }
                        }
                        let table = lua.create_table()?;
                        table.set("status", response.status)?;
                        table.set("headers", headers)?;
                        table.set("body_len", response.body.len())?;
                        table.set("body", response.body)?;
                        Ok((Value::Table(table), None))
                    }
                    Err(error) => Ok((Value::Nil, Some(error))),
                }
            })
            .map_err(lua_error)?,
        )
        .map_err(lua_error)?;

    let nmap_for_require = nmap_table.clone();
    let stdnse_for_require = stdnse_table.clone();
    let http_for_require = http_table.clone();
    let require_fn = lua
        .create_function(move |_lua, name: String| -> mlua::Result<Value> {
            match name.as_str() {
                "nmap" => Ok(Value::Table(nmap_for_require.clone())),
                "stdnse" => Ok(Value::Table(stdnse_for_require.clone())),
                "http" => Ok(Value::Table(http_for_require.clone())),
                other => Err(mlua::Error::RuntimeError(format!(
                    "module '{other}' non supporté par le moteur NSE Ro0t"
                ))),
            }
        })
        .map_err(lua_error)?;

    globals.set("nmap", nmap_table).map_err(lua_error)?;
    globals.set("stdnse", stdnse_table).map_err(lua_error)?;
    globals.set("http", http_table).map_err(lua_error)?;
    globals.set("require", require_fn).map_err(lua_error)?;

    let _ = lua.set_hook(
        HookTriggers::new().every_nth_instruction(20_000),
        move |_lua, _debug| {
            if Instant::now() >= deadline {
                Err(mlua::Error::RuntimeError(
                    "script interrompu: délai d'exécution dépassé".to_owned(),
                ))
            } else {
                Ok(VmState::Continue)
            }
        },
    );

    lua.load(source)
        .set_name(input.script_id.as_str())
        .exec()
        .map_err(lua_error)?;

    let host_table = lua.create_table().map_err(lua_error)?;
    host_table
        .set("ip", input.ip.to_string())
        .map_err(lua_error)?;
    host_table
        .set(
            "name",
            input
                .hostname
                .clone()
                .unwrap_or_else(|| input.ip.to_string()),
        )
        .map_err(lua_error)?;
    host_table
        .set("target", input.ip.to_string())
        .map_err(lua_error)?;

    let port_table = lua.create_table().map_err(lua_error)?;
    port_table.set("number", input.port).map_err(lua_error)?;
    port_table.set("protocol", "tcp").map_err(lua_error)?;
    port_table.set("state", "open").map_err(lua_error)?;
    port_table
        .set("service", input.service.clone())
        .map_err(lua_error)?;
    port_table
        .set("product", input.product.clone())
        .map_err(lua_error)?;
    port_table
        .set("version", input.version.clone())
        .map_err(lua_error)?;
    port_table
        .set("banner", input.banner.clone())
        .map_err(lua_error)?;

    let portrule: Option<mlua::Function> = globals.get("portrule").map_err(lua_error)?;
    let action: Option<mlua::Function> = globals.get("action").map_err(lua_error)?;
    let Some(action) = action else {
        return Err("le script ne définit pas de fonction `action`".to_owned());
    };
    if let Some(portrule) = portrule {
        let applies = portrule
            .call::<Value>((host_table.clone(), port_table.clone()))
            .map_err(lua_error)?;
        if !lua_truthy(&applies) {
            return Ok(String::new());
        }
    }
    if Instant::now() >= deadline {
        return Err("script interrompu: délai d'exécution dépassé".to_owned());
    }

    let results = action
        .call::<mlua::MultiValue>((host_table, port_table))
        .map_err(lua_error)?;
    let mut output = None;
    let mut script_error = None;
    for (index, value) in results.iter().enumerate() {
        match (index, value) {
            (0, Value::String(text)) => {
                output = Some(
                    text.to_string_lossy()
                        .chars()
                        .take(MAX_NSE_OUTPUT_CHARS)
                        .collect::<String>(),
                );
            }
            (1, Value::String(text)) => {
                script_error = Some(
                    text.to_string_lossy()
                        .chars()
                        .take(1_000)
                        .collect::<String>(),
                );
            }
            (0, Value::Number(number)) => output = Some(number.to_string()),
            _ => {}
        }
    }
    if let Some(error) = script_error {
        return Err(error);
    }
    Ok(output.unwrap_or_default())
}

fn lua_truthy(value: &Value) -> bool {
    match value {
        Value::Nil => false,
        Value::Boolean(flag) => *flag,
        Value::Integer(number) => *number != 0,
        Value::Number(number) => *number != 0.0 && !number.is_nan(),
        Value::String(text) => !text.as_bytes().is_empty(),
        _ => true,
    }
}

fn lua_error(error: mlua::Error) -> String {
    let message = error.to_string();
    message.chars().take(600).collect()
}

#[cfg(test)]
mod tests {
    use super::*;

    fn input(port: u16) -> NseRunInput {
        NseRunInput {
            script_id: "test-script".to_owned(),
            ip: "127.0.0.1".parse().unwrap(),
            hostname: Some("localhost".to_owned()),
            port,
            service: Some("http".to_owned()),
            product: Some("TestServer".to_owned()),
            version: Some("1.0".to_owned()),
            banner: Some("banner observed".to_owned()),
            script_args: String::new(),
            timeout_ms: 1_000,
        }
    }

    #[test]
    fn lists_builtin_scripts_with_metadata() {
        let scripts = builtin_nse_scripts();
        assert_eq!(scripts.len(), 3);
        assert!(scripts.iter().all(|script| script.builtin));
        assert!(scripts.iter().any(|script| script.id == "ro0t-http-title"
            && script.categories.contains(&"safe".to_owned())));
    }

    #[test]
    fn runs_builtin_banner_script_without_network() {
        let source = nse_script_source("ro0t-service-banner", None).unwrap();
        let mut request = input(8080);
        request.script_id = "ro0t-service-banner".to_owned();
        let output = run_nse_script(&request, &source).unwrap();
        assert!(output.contains("service=http"));
        assert!(output.contains("produit=TestServer"));
        assert!(output.contains("banniere=banner observed"));
    }

    #[test]
    fn sandbox_blocks_os_and_unknown_modules() {
        let blocked_os = r#"
            description = "test"
            categories = {"safe"}
            portrule = function(host, port) return true end
            action = function(host, port) return tostring(os.time()) end
        "#;
        let result = run_nse_script(&input(80), blocked_os);
        assert!(result.is_err(), "os library must not be reachable");

        let blocked_require = r#"
            description = "test"
            categories = {"safe"}
            portrule = function(host, port) return true end
            action = function(host, port)
                local fs = require("io")
                return tostring(fs)
            end
        "#;
        let result = run_nse_script(&input(80), blocked_require);
        assert!(result.is_err(), "unknown modules must be rejected");
    }

    #[test]
    fn infinite_loop_is_interrupted_by_hook() {
        let infinite = r#"
            description = "boucle"
            categories = {"safe"}
            portrule = function(host, port) return true end
            action = function(host, port)
                while true do end
            end
        "#;
        let mut request = input(80);
        request.timeout_ms = 100;
        let started = Instant::now();
        let result = run_nse_script(&request, infinite);
        assert!(result.is_err());
        assert!(started.elapsed() < Duration::from_secs(3));
    }

    #[test]
    fn custom_scripts_round_trip_and_reject_reserved_ids() {
        let directory =
            std::env::temp_dir().join(format!("ro0t-nse-test-{}", uuid::Uuid::new_v4()));
        let source = r#"
            description = [[
                Script de test personnalisé.
            ]]
            author = "Test"
            categories = {"safe", "discovery"}
            portrule = function(host, port) return port.number == 80 end
            action = function(host, port)
                return "port=" .. tostring(port.number) .. " host=" .. host.ip
            end
        "#;
        let info = save_custom_nse_script(&directory, "custom-demo", source).unwrap();
        assert!(!info.builtin);
        assert_eq!(
            info.categories,
            vec!["discovery".to_owned(), "safe".to_owned()]
        );
        let listed = list_nse_scripts(Some(&directory));
        assert!(listed.iter().any(|script| script.id == "custom-demo"));
        let loaded = nse_script_source("custom-demo", Some(&directory)).unwrap();
        assert!(loaded.contains("Script de test"));
        let mut request = input(80);
        request.script_id = "custom-demo".to_owned();
        let output = run_nse_script(&request, &loaded).unwrap();
        assert_eq!(output, "port=80 host=127.0.0.1");

        assert!(save_custom_nse_script(&directory, "ro0t-http-title", source).is_err());
        assert!(delete_custom_nse_script(&directory, "ro0t-http-title").is_err());
        assert!(save_custom_nse_script(&directory, "../escape", source).is_err());
        delete_custom_nse_script(&directory, "custom-demo").unwrap();
        let _ = fs::remove_dir_all(&directory);
    }

    #[tokio::test]
    async fn builtin_http_title_script_parses_loopback_page() {
        let listener = tokio::net::TcpListener::bind("127.0.0.1:0").await.unwrap();
        let address = listener.local_addr().unwrap();
        let server = tokio::spawn(async move {
            if let Ok((mut stream, _)) = listener.accept().await {
                let mut buffer = [0u8; 1024];
                use tokio::io::{AsyncReadExt, AsyncWriteExt};
                let _ = stream.read(&mut buffer).await;
                let _ = stream
                    .write_all(
                        b"HTTP/1.0 200 OK\r\nContent-Type: text/html\r\n\r\n<html><head><title>Ro0t Test Page</title></head></html>",
                    )
                    .await;
            }
        });
        let source = r#"
            description = "test http"
            categories = {"safe"}
            portrule = function(host, port) return port.protocol == "tcp" and port.state == "open" end
            action = function(host, port)
              local response, err = http.get("/")
              if not response then return nil, err end
              local body = response.body or ""
              local title = body:match("<[Tt][Ii][Tt][Ll][Ee][^>]*>(.-)</[Tt][Ii][Tt][Ll][Ee]>")
              return string.format("HTTP %d - titre: %s", response.status, title or "aucun")
            end
        "#;
        let port = address.port();
        let request = NseRunInput {
            script_id: "ro0t-http-title".to_owned(),
            ip: address.ip(),
            hostname: None,
            port,
            service: None,
            product: None,
            version: None,
            banner: None,
            script_args: String::new(),
            timeout_ms: 1_000,
        };
        let output = tokio::task::spawn_blocking(move || run_nse_script(&request, source))
            .await
            .unwrap()
            .unwrap();
        assert!(output.contains("Ro0t Test Page"), "output was: {output}");
        let _ = server.await;
    }
}
