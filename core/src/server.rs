//! Servidor HTTP local (127.0.0.1) que serve o build HTML5 para o preview dentro do app.

use crate::util::*;
use std::path::{Path, PathBuf};
use tiny_http::{Header, Response, Server};

pub fn content_type(p: &Path) -> &'static str {
    match p.extension().and_then(|e| e.to_str()).unwrap_or("").to_ascii_lowercase().as_str() {
        "html" | "htm" => "text/html; charset=utf-8",
        "js" | "mjs" => "text/javascript; charset=utf-8",
        "css" => "text/css; charset=utf-8",
        "json" | "map" => "application/json",
        "png" => "image/png",
        "jpg" | "jpeg" => "image/jpeg",
        "gif" => "image/gif",
        "svg" => "image/svg+xml",
        "ico" => "image/x-icon",
        "wasm" => "application/wasm",
        "ogg" => "audio/ogg",
        "mp3" => "audio/mpeg",
        "wav" => "audio/wav",
        "ttf" => "font/ttf",
        "otf" => "font/otf",
        "woff" => "font/woff",
        "woff2" => "font/woff2",
        "txt" => "text/plain; charset=utf-8",
        _ => "application/octet-stream",
    }
}

/// Mapeia `/play/<projeto>/<caminho>` para o arquivo em `export/html5/bin`.
pub fn resolve(ws: &Path, url_path: &str) -> Option<PathBuf> {
    let path = url_path.split(['?', '#']).next()?;
    let rest = path.strip_prefix("/play/")?;
    let (name, file) = rest.split_once('/').unwrap_or((rest, ""));
    if !valid_name(name) {
        return None;
    }
    let file = if file.is_empty() { "index.html" } else { file };
    let file = percent_decode(file)?;
    let base = ws.join("projects").join(name).join("export/html5/bin");
    let p = safe_join(&base, &file).ok()?;
    if p.is_dir() {
        return Some(p.join("index.html"));
    }
    Some(p)
}

fn percent_decode(s: &str) -> Option<String> {
    let b = s.as_bytes();
    let mut out = Vec::with_capacity(b.len());
    let mut i = 0;
    while i < b.len() {
        if b[i] == b'%' {
            let h = std::str::from_utf8(b.get(i + 1..i + 3)?).ok()?;
            out.push(u8::from_str_radix(h, 16).ok()?);
            i += 3;
        } else {
            out.push(b[i]);
            i += 1;
        }
    }
    String::from_utf8(out).ok()
}

/// Inicia o servidor em porta livre numa thread; devolve a porta.
pub fn start(ws: PathBuf) -> Res<u16> {
    let server = Server::http("127.0.0.1:0").map_err(|e| e.to_string())?;
    let port = server.server_addr().to_ip().map(|a| a.port()).ok_or("porta indisponível")?;
    std::thread::spawn(move || {
        for req in server.incoming_requests() {
            let url = req.url().to_string();
            let resp = match resolve(&ws, &url).and_then(|p| std::fs::read(&p).ok().map(|d| (p, d))) {
                Some((p, data)) => Response::from_data(data).with_header(Header::from_bytes("Content-Type", content_type(&p)).unwrap()),
                None => {
                    let msg = "Build HTML5 não encontrado. Compile o projeto primeiro.";
                    Response::from_data(msg.as_bytes().to_vec()).with_status_code(404).with_header(Header::from_bytes("Content-Type", "text/plain; charset=utf-8").unwrap())
                }
            };
            let resp = resp.with_header(Header::from_bytes("Cache-Control", "no-store").unwrap());
            let _ = req.respond(resp);
        }
    });
    Ok(port)
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn resolves_and_blocks_traversal() {
        let ws = Path::new("/ws");
        assert_eq!(resolve(ws, "/play/jogo/").unwrap(), Path::new("/ws/projects/jogo/export/html5/bin/index.html"));
        assert_eq!(resolve(ws, "/play/jogo/lib/a.js?x=1").unwrap(), Path::new("/ws/projects/jogo/export/html5/bin/lib/a.js"));
        assert!(resolve(ws, "/play/jogo/../../x").is_none());
        assert!(resolve(ws, "/play/jogo/%2e%2e/x").is_none());
        assert!(resolve(ws, "/play/../x").is_none());
        assert!(resolve(ws, "/outra").is_none());
    }

    #[test]
    fn serves_files() {
        let ws = std::env::temp_dir().join(format!("hxide-srv-{}", gen_id()));
        let bin = ws.join("projects/jogo/export/html5/bin");
        std::fs::create_dir_all(&bin).unwrap();
        std::fs::write(bin.join("index.html"), "<h1>oi</h1>").unwrap();
        let port = start(ws.clone()).unwrap();
        let r = ureq::get(&format!("http://127.0.0.1:{port}/play/jogo/index.html")).call().unwrap();
        assert_eq!(r.header("content-type").unwrap(), "text/html; charset=utf-8");
        assert_eq!(r.into_string().unwrap(), "<h1>oi</h1>");
        let r = ureq::get(&format!("http://127.0.0.1:{port}/play/jogo/nada.js")).call();
        assert!(matches!(r, Err(ureq::Error::Status(404, _))));
        std::fs::remove_dir_all(ws).unwrap();
    }
}
