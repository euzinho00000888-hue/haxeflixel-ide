//! Servidor de desenvolvimento: serve `../ui` e expõe os mesmos comandos do app em `POST /api/<cmd>`.
//! Permite testar a interface completa num navegador de computador (sem Android/Tauri).
//!   HXIDE_HOME=/tmp/ws cargo run -p hxide-core --bin hxide-dev -- 1420

use hxide_core::{default_workspace, dispatch, server::content_type, App};
use serde_json::{json, Value};
use std::path::PathBuf;
use tiny_http::{Header, Response, Server};

fn main() {
    let port: u16 = std::env::args().nth(1).and_then(|p| p.parse().ok()).unwrap_or(1420);
    let ui = PathBuf::from(std::env::var("HXIDE_UI").unwrap_or_else(|_| concat!(env!("CARGO_MANIFEST_DIR"), "/../ui").into()));
    let ws = default_workspace();
    let data = ws.join(".dev-data");
    let app = App::new(ws.clone(), data);
    let server = Server::http(format!("127.0.0.1:{port}")).expect("porta ocupada");
    println!("HaxeFlixel IDE (dev) em http://127.0.0.1:{port}  workspace={}", ws.display());
    for mut req in server.incoming_requests() {
        let url = req.url().split('?').next().unwrap_or("/").to_string();
        let json_hdr = Header::from_bytes("Content-Type", "application/json").unwrap();
        if let Some(cmd) = url.strip_prefix("/api/") {
            let mut body = String::new();
            let _ = req.as_reader().read_to_string(&mut body);
            let args: Value = serde_json::from_str(&body).unwrap_or(json!({}));
            let out = match dispatch(&app, cmd, args) {
                Ok(v) => json!({"ok": v}),
                Err(e) => json!({"error": e}),
            };
            let _ = req.respond(Response::from_string(out.to_string()).with_header(json_hdr));
            continue;
        }
        let rel = if url == "/" { "index.html".to_string() } else { url.trim_start_matches('/').to_string() };
        match hxide_core::util::safe_join(&ui, &rel).ok().and_then(|p| std::fs::read(&p).ok().map(|d| (p, d))) {
            Some((p, d)) => {
                let _ = req.respond(Response::from_data(d).with_header(Header::from_bytes("Content-Type", content_type(&p)).unwrap()).with_header(Header::from_bytes("Cache-Control", "no-store").unwrap()));
            }
            None => {
                let _ = req.respond(Response::from_string("404").with_status_code(404));
            }
        }
    }
}
