use std::{
    env, fs,
    path::{Path, PathBuf},
};

const FALLBACK_HTML: &str = r#"<!doctype html>
<html lang="fr">
<head>
<meta charset="utf-8">
<meta name="viewport" content="width=device-width, initial-scale=1">
<title>Ro0t Security Console</title>
<style>
body{margin:0;min-height:100vh;display:grid;place-items:center;background:#07110e;color:#e6f4ef;font-family:ui-monospace,SFMono-Regular,Menlo,Consolas,monospace}
main{max-width:640px;padding:2rem;border:1px solid #1f4a3d;border-radius:14px;background:#0b1a16}
h1{font-size:1.2rem;color:#52f2b0;margin-top:0}
code{background:#102822;padding:.15rem .35rem;border-radius:5px}
p{line-height:1.6}
</style>
</head>
<body>
<main>
<h1>Ro0t Security Console — interface non compilée</h1>
<p>Le serveur local fonctionne, mais les assets de l'interface n'ont pas été intégrés à ce binaire.</p>
<p>Dans <code>web/console</code>, exécutez <code>npm install</code> puis <code>npm run build</code>, ensuite recompilez le binaire Rust.</p>
</main>
</body>
</html>
"#;

fn main() {
    println!("cargo:rerun-if-env-changed=RO0T_REQUIRE_CONSOLE");
    let manifest_dir = PathBuf::from(env::var("CARGO_MANIFEST_DIR").expect("manifest dir"));
    let dist = manifest_dir.join("../../web/console/dist");
    println!("cargo:rerun-if-changed={}", dist.display());
    let out_dir = PathBuf::from(env::var("OUT_DIR").expect("OUT_DIR"));
    let mut assets = Vec::new();
    if dist.is_dir() {
        collect(&dist, &dist, &mut assets);
        assets.sort_by(|left, right| left.0.cmp(&right.0));
    }

    let require = env::var("RO0T_REQUIRE_CONSOLE").ok().as_deref() == Some("1");
    if assets.is_empty() {
        if require {
            panic!(
                "web/console/dist is missing; run `npm install && npm run build` in web/console before building with RO0T_REQUIRE_CONSOLE=1"
            );
        }
        let fallback = out_dir.join("console_fallback.html");
        fs::write(&fallback, FALLBACK_HTML).expect("write fallback console page");
        let fallback_literal = fallback.display().to_string();
        let code = format!(
            "pub const CONSOLE_EMBEDDED: bool = false;\n\
             pub struct EmbeddedAsset {{ pub path: &'static str, pub content_type: &'static str, pub bytes: &'static [u8] }}\n\
             pub const ASSETS: &[EmbeddedAsset] = &[EmbeddedAsset {{ path: \"index.html\", content_type: \"text/html; charset=utf-8\", bytes: include_bytes!({fallback_literal:?}) }}];\n"
        );
        fs::write(out_dir.join("console_assets.rs"), code).expect("write asset table");
        return;
    }

    let mut code = String::new();
    code.push_str("pub const CONSOLE_EMBEDDED: bool = true;\n");
    code.push_str(
        "pub struct EmbeddedAsset { pub path: &'static str, pub content_type: &'static str, pub bytes: &'static [u8] }\n",
    );
    code.push_str("pub const ASSETS: &[EmbeddedAsset] = &[\n");
    for (relative, full) in &assets {
        let content_type = content_type_for(relative);
        let absolute = full.display().to_string();
        code.push_str(&format!(
            "    EmbeddedAsset {{ path: {relative:?}, content_type: {content_type:?}, bytes: include_bytes!({absolute:?}) }},\n"
        ));
    }
    code.push_str("];\n");
    fs::write(out_dir.join("console_assets.rs"), code).expect("write asset table");
}

fn collect(root: &Path, directory: &Path, out: &mut Vec<(String, PathBuf)>) {
    println!("cargo:rerun-if-changed={}", directory.display());
    let Ok(entries) = fs::read_dir(directory) else {
        return;
    };
    for entry in entries.flatten() {
        let path = entry.path();
        if path.is_dir() {
            collect(root, &path, out);
        } else if path.is_file() {
            let Ok(relative) = path.strip_prefix(root) else {
                continue;
            };
            let relative = relative
                .components()
                .map(|component| component.as_os_str().to_string_lossy().into_owned())
                .collect::<Vec<_>>()
                .join("/");
            if relative.is_empty() || relative.ends_with(".map") {
                continue;
            }
            out.push((relative, path));
        }
    }
}

fn content_type_for(path: &str) -> &'static str {
    let extension = Path::new(path)
        .extension()
        .and_then(|value| value.to_str())
        .unwrap_or_default()
        .to_ascii_lowercase();
    match extension.as_str() {
        "html" => "text/html; charset=utf-8",
        "js" | "mjs" => "text/javascript; charset=utf-8",
        "css" => "text/css; charset=utf-8",
        "json" => "application/json; charset=utf-8",
        "svg" => "image/svg+xml",
        "png" => "image/png",
        "ico" => "image/x-icon",
        "webp" => "image/webp",
        "woff2" => "font/woff2",
        "wasm" => "application/wasm",
        "txt" => "text/plain; charset=utf-8",
        _ => "application/octet-stream",
    }
}
