//! HaxeFlixel IDE — núcleo. Toda a lógica vive aqui; a casca Tauri e o servidor de desenvolvimento
//! apenas chamam [`dispatch`].

pub mod ai;
pub mod jobs;
pub mod project;
pub mod server;
pub mod settings;
pub mod templates;
pub mod toolchain;
pub mod util;

use base64::Engine;
use serde_json::{json, Value};
use std::path::PathBuf;
use std::sync::{Arc, Mutex};
use util::*;

pub struct App {
    pub ws: PathBuf,
    pub data_dir: PathBuf,
    ai: Arc<ai::Ai>,
    port: Mutex<Option<u16>>,
}

impl App {
    pub fn new(ws: PathBuf, data_dir: PathBuf) -> App {
        let _ = std::fs::create_dir_all(project::projects_dir(&ws));
        App { ws, data_dir, ai: Arc::new(ai::Ai::default()), port: Mutex::new(None) }
    }

    fn preview_port(&self) -> Res<u16> {
        let mut g = self.port.lock().unwrap();
        if let Some(p) = *g {
            return Ok(p);
        }
        let p = server::start(self.ws.clone())?;
        *g = Some(p);
        Ok(p)
    }
}

/// Pasta de trabalho padrão: armazenamento compartilhado no Android (acessível ao Termux).
pub fn default_workspace() -> PathBuf {
    if let Ok(p) = std::env::var("HXIDE_HOME") {
        return PathBuf::from(p);
    }
    if cfg!(target_os = "android") {
        return PathBuf::from("/storage/emulated/0/HaxeFlixelIDE");
    }
    let home = std::env::var("HOME").unwrap_or_else(|_| ".".into());
    PathBuf::from(home).join("HaxeFlixelIDE")
}

fn s<'a>(a: &'a Value, k: &str) -> Res<&'a str> {
    a.get(k).and_then(|v| v.as_str()).ok_or_else(|| format!("parâmetro ausente: {k}"))
}

fn opt<'a>(a: &'a Value, k: &str) -> &'a str {
    a.get(k).and_then(|v| v.as_str()).unwrap_or("")
}

pub const BUILD_YML_EXAMPLE: &str = r#"# EXEMPLO — adapte ao seu projeto. O IDE usa o SEU build.yml; este é só um ponto de partida.
name: Build
on:
  push:
  workflow_dispatch:

jobs:
  windows:
    runs-on: windows-latest
    steps:
      - uses: actions/checkout@v4
      - uses: krdlab/setup-haxe@v1
        with:
          haxe-version: 4.3.7
      - name: Dependências
        run: |
          haxelib install lime
          haxelib install openfl
          haxelib install flixel
          haxelib run lime setup -alias -y
      - name: Build Windows
        run: lime build windows -release
      - uses: actions/upload-artifact@v4
        with:
          name: windows-build
          path: export/windows/bin

  android:
    runs-on: ubuntu-latest
    steps:
      - uses: actions/checkout@v4
      - uses: actions/setup-java@v4
        with:
          distribution: temurin
          java-version: 17
      - uses: krdlab/setup-haxe@v1
        with:
          haxe-version: 4.3.7
      - uses: android-actions/setup-android@v3
      - name: Dependências
        run: |
          haxelib install lime
          haxelib install openfl
          haxelib install flixel
          haxelib install hxcpp
          haxelib run lime setup -alias -y
          lime config ANDROID_SDK $ANDROID_HOME
          lime config ANDROID_NDK_ROOT $ANDROID_HOME/ndk/$(ls $ANDROID_HOME/ndk | head -1)
          lime config JAVA_HOME $JAVA_HOME
          lime config ANDROID_SETUP true
      - name: Build Android
        run: lime build android -release
      - uses: actions/upload-artifact@v4
        with:
          name: android-apk
          path: export/android/bin/app/build/outputs/apk
"#;

pub fn dispatch(app: &App, cmd: &str, a: Value) -> Res<Value> {
    let ws = &app.ws;
    match cmd {
        "info" => {
            let st = settings::load(&app.data_dir);
            let age = jobs::agent_age_s(ws);
            Ok(json!({
                "workspace": ws.to_string_lossy(),
                "version": env!("CARGO_PKG_VERSION"),
                "agent_connected": age.map_or(false, |x| x <= 8),
                "toolchain_extracted": toolchain::is_installed(ws),
                "env_ready": ws.join(".env-ready").is_file(),
                "key_set": !st.openrouter_key.is_empty(),
                "model": st.model,
                "last_project": st.last_project,
                "templates": templates::TEMPLATES.iter().map(|t| json!({"id": t.id, "title": t.title, "description": t.description})).collect::<Vec<_>>(),
            }))
        }
        "settings_get" => {
            let st = settings::load(&app.data_dir);
            Ok(json!({"key_set": !st.openrouter_key.is_empty(), "model": st.model, "base_url": st.base_url}))
        }
        "settings_set" => {
            let mut st = settings::load(&app.data_dir);
            if let Some(k) = a.get("openrouter_key").and_then(|v| v.as_str()) {
                st.openrouter_key = k.trim().to_string();
            }
            if let Some(m) = a.get("model").and_then(|v| v.as_str()) {
                if !m.trim().is_empty() {
                    st.model = m.trim().to_string();
                }
            }
            if let Some(u) = a.get("base_url").and_then(|v| v.as_str()) {
                if !u.trim().is_empty() {
                    st.base_url = u.trim().to_string();
                }
            }
            if let Some(p) = a.get("last_project").and_then(|v| v.as_str()) {
                st.last_project = p.to_string();
            }
            settings::save(&app.data_dir, &st)?;
            Ok(json!({"ok": true}))
        }
        "projects_list" => Ok(json!(project::list(ws)?)),
        "project_create" => {
            let t = opt(&a, "template");
            project::create(ws, s(&a, "name")?, if t.is_empty() { "starter" } else { t })?;
            Ok(json!({"ok": true}))
        }
        "project_delete" => {
            project::delete(ws, s(&a, "name")?)?;
            Ok(json!({"ok": true}))
        }
        "tree" => Ok(json!(project::tree(ws, s(&a, "project")?)?)),
        "file_read" => match project::read(ws, s(&a, "project")?, s(&a, "path")?)? {
            project::Content::Text(t) => Ok(json!({"kind": "text", "text": t})),
            project::Content::Binary(b) => {
                let b64 = if b.len() <= 3 * 1024 * 1024 { base64::engine::general_purpose::STANDARD.encode(&b) } else { String::new() };
                Ok(json!({"kind": "binary", "size": b.len(), "b64": b64}))
            }
        },
        "file_write" => {
            project::write(ws, s(&a, "project")?, s(&a, "path")?, s(&a, "text")?.as_bytes())?;
            Ok(json!({"ok": true}))
        }
        "file_write_b64" => {
            let data = base64::engine::general_purpose::STANDARD.decode(s(&a, "b64")?).map_err(|e| e.to_string())?;
            project::write(ws, s(&a, "project")?, s(&a, "path")?, &data)?;
            Ok(json!({"ok": true}))
        }
        "file_create" => {
            let (p, path) = (s(&a, "project")?, s(&a, "path")?);
            if a.get("is_dir").and_then(|v| v.as_bool()).unwrap_or(false) {
                project::make_dir(ws, p, path)?;
            } else {
                if project::read(ws, p, path).is_ok() {
                    return Err(format!("já existe: {path}"));
                }
                project::write(ws, p, path, b"")?;
            }
            Ok(json!({"ok": true}))
        }
        "file_delete" => {
            project::remove(ws, s(&a, "project")?, s(&a, "path")?)?;
            Ok(json!({"ok": true}))
        }
        "file_rename" => {
            project::rename(ws, s(&a, "project")?, s(&a, "from")?, s(&a, "to")?)?;
            Ok(json!({"ok": true}))
        }
        "build_yml_get" => {
            let p = project::build_yml_path(ws, s(&a, "project")?)?;
            Ok(json!({"text": std::fs::read_to_string(p).unwrap_or_default(), "example": BUILD_YML_EXAMPLE}))
        }
        "build_yml_set" => {
            let p = project::build_yml_path(ws, s(&a, "project")?)?;
            std::fs::create_dir_all(p.parent().unwrap()).map_err(|e| e.to_string())?;
            std::fs::write(p, s(&a, "text")?).map_err(|e| e.to_string())?;
            Ok(json!({"ok": true}))
        }
        "agent_install" => jobs::install_agent(ws),
        "toolchain_extract" => toolchain::install(ws),
        "job_start" => {
            let job: jobs::Job = serde_json::from_value(a.clone()).map_err(|e| format!("job inválido: {e}"))?;
            if matches!(job, jobs::Job::Setup) {
                toolchain::install(ws)?;
                jobs::install_agent(ws)?;
            }
            Ok(json!({"id": jobs::start(ws, &job)?}))
        }
        "job_status" => Ok(serde_json::to_value(jobs::status(ws, s(&a, "id")?)?).unwrap()),
        "preview_url" => {
            let name = s(&a, "project")?;
            if !util::valid_name(name) {
                return Err("projeto inválido".into());
            }
            let port = app.preview_port()?;
            let has = ws.join("projects").join(name).join("export/html5/bin/index.html").is_file();
            Ok(json!({"url": format!("http://127.0.0.1:{port}/play/{name}/index.html"), "has_build": has}))
        }
        "ai_send" => {
            let st = settings::load(&app.data_dir);
            ai::send(&app.ai, ws.clone(), st, s(&a, "project")?.to_string(), s(&a, "message")?.to_string())?;
            Ok(json!({"ok": true}))
        }
        "ai_poll" => Ok(ai::poll(&app.ai, s(&a, "project")?, a.get("since").and_then(|v| v.as_u64()).unwrap_or(0) as usize)),
        "ai_clear" => {
            ai::clear(&app.ai, s(&a, "project")?);
            Ok(json!({"ok": true}))
        }
        other => Err(format!("comando desconhecido: {other}")),
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn dispatch_roundtrip() {
        let base = std::env::temp_dir().join(format!("hxide-app-{}", gen_id()));
        let app = App::new(base.join("ws"), base.join("data"));
        let info = dispatch(&app, "info", json!({})).unwrap();
        assert_eq!(info["agent_connected"], false);
        assert_eq!(info["key_set"], false);

        dispatch(&app, "project_create", json!({"name": "teste", "template": "starter"})).unwrap();
        dispatch(&app, "project_create", json!({"name": "vazio"})).unwrap(); // modelo padrão
        let list = dispatch(&app, "projects_list", json!({})).unwrap();
        assert_eq!(list.as_array().unwrap().len(), 2);

        dispatch(&app, "file_write", json!({"project":"teste","path":"source/Novo.hx","text":"class Novo {}"})).unwrap();
        let r = dispatch(&app, "file_read", json!({"project":"teste","path":"source/Novo.hx"})).unwrap();
        assert_eq!(r["text"], "class Novo {}");
        assert!(dispatch(&app, "file_create", json!({"project":"teste","path":"source/Novo.hx"})).is_err());
        dispatch(&app, "file_write_b64", json!({"project":"teste","path":"assets/x.png","b64":"iVBORw0KGgo="})).unwrap();
        let r = dispatch(&app, "file_read", json!({"project":"teste","path":"assets/x.png"})).unwrap();
        assert_eq!(r["kind"], "binary");
        assert_eq!(r["b64"], "iVBORw0KGgo=");

        dispatch(&app, "build_yml_set", json!({"project":"teste","text":"name: x"})).unwrap();
        assert_eq!(dispatch(&app, "build_yml_get", json!({"project":"teste"})).unwrap()["text"], "name: x");

        dispatch(&app, "settings_set", json!({"openrouter_key":"  sk-x ","model":"a/b"})).unwrap();
        let st = dispatch(&app, "settings_get", json!({})).unwrap();
        assert_eq!(st["key_set"], true);
        assert!(st.get("openrouter_key").is_none(), "a chave nunca volta para a interface");
        assert_eq!(st["model"], "a/b");

        let pv = dispatch(&app, "preview_url", json!({"project":"teste"})).unwrap();
        assert_eq!(pv["has_build"], false);
        assert!(pv["url"].as_str().unwrap().starts_with("http://127.0.0.1:"));

        assert!(dispatch(&app, "nao_existe", json!({})).is_err());
        assert!(dispatch(&app, "job_start", json!({"kind":"build_html5","project":"x y"})).is_err());
        let j = dispatch(&app, "job_start", json!({"kind":"build_html5","project":"teste"})).unwrap();
        assert_eq!(dispatch(&app, "job_status", json!({"id": j["id"]})).unwrap()["state"], "queued");
        std::fs::remove_dir_all(base).unwrap();
    }
}
