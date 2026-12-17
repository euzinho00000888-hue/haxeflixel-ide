//! Assistente de IA via OpenRouter (API compatível com OpenAI, com *tool calling*).
//! A chave é do próprio usuário. O modelo lê/edita arquivos do projeto e pode pedir um build HTML5
//! para validar a própria correção.

use crate::jobs::{self, Job};
use crate::project::{self, Content};
use crate::settings::Settings;
use crate::util::*;
use serde::Serialize;
use serde_json::{json, Value};
use std::collections::HashMap;
use std::path::{Path, PathBuf};
use std::sync::{Arc, Mutex};
use std::time::Duration;

#[derive(Serialize, Clone, Debug)]
pub struct Event {
    pub kind: String, // user | assistant | tool | error | done
    pub text: String,
}

#[derive(Default)]
struct Session {
    messages: Vec<Value>,
    events: Vec<Event>,
    busy: bool,
}

#[derive(Default)]
pub struct Ai {
    sessions: Mutex<HashMap<String, Session>>,
}

const MAX_STEPS: usize = 14;
const MAX_HISTORY: usize = 60;
const MAX_TOOL_OUT: usize = 12_000;

const SYSTEM: &str = "Você é o assistente de programação do HaxeFlixel IDE (app Android). O usuário cria jogos 2D com HaxeFlixel (Haxe + Flixel + OpenFL + Lime). \
Você trabalha DENTRO do projeto aberto, usando as ferramentas: list_files, read_file, write_file (sempre o conteúdo COMPLETO do arquivo), delete_file e build_html5 (compila para HTML5 e devolve o log). \
Regras: leia os arquivos relevantes antes de alterar; faça mudanças focadas; mantenha o código compilável com Haxe 4.3 e Flixel 6; \
depois de alterar código, rode build_html5 e, se falhar, corrija os erros e rode de novo (no máximo algumas tentativas). \
Não crie arquivos binários. Não mexa em .git. Responda no idioma do usuário, de forma curta, dizendo o que mudou.";

pub fn tools() -> Value {
    json!([
        {"type":"function","function":{"name":"list_files","description":"Lista os arquivos do projeto.","parameters":{"type":"object","properties":{},"required":[]}}},
        {"type":"function","function":{"name":"read_file","description":"Lê um arquivo de texto do projeto.","parameters":{"type":"object","properties":{"path":{"type":"string","description":"caminho relativo, ex: source/PlayState.hx"}},"required":["path"]}}},
        {"type":"function","function":{"name":"write_file","description":"Cria ou sobrescreve um arquivo de texto com o conteúdo COMPLETO.","parameters":{"type":"object","properties":{"path":{"type":"string"},"content":{"type":"string"}},"required":["path","content"]}}},
        {"type":"function","function":{"name":"delete_file","description":"Apaga um arquivo ou pasta do projeto.","parameters":{"type":"object","properties":{"path":{"type":"string"}},"required":["path"]}}},
        {"type":"function","function":{"name":"build_html5","description":"Compila o projeto para HTML5 e devolve o resultado (sucesso/erros do compilador Haxe).","parameters":{"type":"object","properties":{},"required":[]}}}
    ])
}

fn cut(s: &str) -> String {
    if s.len() <= MAX_TOOL_OUT {
        s.to_string()
    } else {
        format!("[... cortado ...]\n{}", tail(s, MAX_TOOL_OUT))
    }
}

/// Executa uma ferramenta. Nunca falha: erros viram texto para o modelo corrigir.
pub fn run_tool(ws: &Path, project: &str, name: &str, args: &Value) -> String {
    let path = args.get("path").and_then(|v| v.as_str()).unwrap_or("");
    let out: Result<String, String> = (|| match name {
        "list_files" => {
            let t = project::tree(ws, project)?;
            Ok(t.iter().map(|e| if e.is_dir { format!("{}/", e.path) } else { format!("{} ({} bytes)", e.path, e.size) }).collect::<Vec<_>>().join("\n"))
        }
        "read_file" => match project::read(ws, project, path)? {
            Content::Text(s) => Ok(s),
            Content::Binary(b) => Ok(format!("[arquivo binário, {} bytes]", b.len())),
        },
        "write_file" => {
            let content = args.get("content").and_then(|v| v.as_str()).ok_or("falta 'content'")?;
            project::write(ws, project, path, content.as_bytes())?;
            Ok(format!("ok: {path} gravado ({} bytes)", content.len()))
        }
        "delete_file" => {
            project::remove(ws, project, path)?;
            Ok(format!("ok: {path} removido"))
        }
        "build_html5" => {
            match jobs::agent_age_s(ws) {
                Some(a) if a <= 15 => {}
                _ => return Err("o Termux não está conectado (agente parado); não é possível compilar agora".into()),
            }
            let id = jobs::start(ws, &Job::BuildHtml5 { project: project.to_string() })?;
            let s = jobs::wait(ws, &id, 600)?;
            let ok = s.exit == Some(0);
            Ok(format!("{}\n{}", if ok { "BUILD OK" } else { "BUILD FALHOU" }, tail(&s.log, 8000)))
        }
        other => Err(format!("ferramenta desconhecida: {other}")),
    })();
    cut(&out.unwrap_or_else(|e| format!("ERRO: {e}")))
}

fn push_event(ai: &Ai, project: &str, kind: &str, text: impl Into<String>) {
    let mut g = ai.sessions.lock().unwrap();
    g.entry(project.to_string()).or_default().events.push(Event { kind: kind.into(), text: text.into() });
}

fn http_chat(s: &Settings, messages: &[Value]) -> Res<Value> {
    if s.openrouter_key.trim().is_empty() {
        return Err("Configure sua chave do OpenRouter em Configurações.".into());
    }
    let agent = ureq::AgentBuilder::new().timeout_connect(Duration::from_secs(20)).timeout_read(Duration::from_secs(240)).build();
    let body = json!({"model": s.model, "messages": messages, "tools": tools(), "tool_choice": "auto"});
    let url = format!("{}/chat/completions", s.base_url.trim_end_matches('/'));
    let resp = agent
        .post(&url)
        .set("Authorization", &format!("Bearer {}", s.openrouter_key.trim()))
        .set("HTTP-Referer", "https://github.com/haxeflixel-ide")
        .set("X-Title", "HaxeFlixel IDE")
        .send_json(body);
    match resp {
        Ok(r) => r.into_json::<Value>().map_err(|e| format!("resposta inválida: {e}")),
        Err(ureq::Error::Status(code, r)) => {
            let t = r.into_string().unwrap_or_default();
            Err(format!("OpenRouter respondeu {code}: {}", tail(&t, 600)))
        }
        Err(e) => Err(format!("falha de rede: {e}")),
    }
}

/// Um turno completo (loop de ferramentas). Bloqueante.
pub fn run_turn(ai: &Ai, ws: &Path, s: &Settings, project: &str, user_msg: &str) {
    {
        let mut g = ai.sessions.lock().unwrap();
        let sess = g.entry(project.to_string()).or_default();
        sess.messages.push(json!({"role":"user","content":user_msg}));
        sess.events.push(Event { kind: "user".into(), text: user_msg.into() });
        sess.busy = true;
    }
    let result = turn_loop(ai, ws, s, project);
    if let Err(e) = result {
        push_event(ai, project, "error", e);
    }
    let mut g = ai.sessions.lock().unwrap();
    let sess = g.entry(project.to_string()).or_default();
    sess.events.push(Event { kind: "done".into(), text: String::new() });
    sess.busy = false;
}

fn turn_loop(ai: &Ai, ws: &Path, s: &Settings, project: &str) -> Res<()> {
    for _ in 0..MAX_STEPS {
        let messages: Vec<Value> = {
            let mut g = ai.sessions.lock().unwrap();
            let sess = g.entry(project.to_string()).or_default();
            if sess.messages.len() > MAX_HISTORY {
                let drop = sess.messages.len() - MAX_HISTORY;
                sess.messages.drain(0..drop);
                // não começar o histórico no meio de uma chamada de ferramenta
                while sess.messages.first().map_or(false, |m| m["role"] != "user") {
                    sess.messages.remove(0);
                }
            }
            let files = project::tree(ws, project).map(|t| t.iter().filter(|e| !e.is_dir).map(|e| e.path.clone()).collect::<Vec<_>>().join("\n")).unwrap_or_default();
            let mut v = vec![json!({"role":"system","content":format!("{SYSTEM}\n\nProjeto aberto: {project}\nArquivos:\n{files}")})];
            v.extend(sess.messages.iter().cloned());
            v
        };
        let resp = http_chat(s, &messages)?;
        let msg = resp["choices"][0]["message"].clone();
        if msg.is_null() {
            let err = resp["error"]["message"].as_str().unwrap_or("resposta sem mensagem");
            return Err(format!("OpenRouter: {err}"));
        }
        let text = msg["content"].as_str().unwrap_or("").to_string();
        let calls = msg["tool_calls"].as_array().cloned().unwrap_or_default();
        {
            let mut g = ai.sessions.lock().unwrap();
            g.entry(project.to_string()).or_default().messages.push(msg.clone());
        }
        if !text.trim().is_empty() {
            push_event(ai, project, "assistant", text);
        }
        if calls.is_empty() {
            return Ok(());
        }
        for c in calls {
            let id = c["id"].as_str().unwrap_or("").to_string();
            let name = c["function"]["name"].as_str().unwrap_or("").to_string();
            let args: Value = serde_json::from_str(c["function"]["arguments"].as_str().unwrap_or("{}")).unwrap_or(json!({}));
            let label = match args.get("path").and_then(|p| p.as_str()) {
                Some(p) => format!("{name} {p}"),
                None => name.clone(),
            };
            push_event(ai, project, "tool", label);
            let out = run_tool(ws, project, &name, &args);
            let mut g = ai.sessions.lock().unwrap();
            g.entry(project.to_string()).or_default().messages.push(json!({"role":"tool","tool_call_id":id,"content":out}));
        }
    }
    Err("Limite de passos atingido; peça para continuar.".into())
}

pub fn send(ai: &Arc<Ai>, ws: PathBuf, s: Settings, project: String, msg: String) -> Res<()> {
    if !valid_name(&project) {
        return Err("projeto inválido".into());
    }
    if s.openrouter_key.trim().is_empty() {
        return Err("Configure sua chave do OpenRouter em Configurações.".into());
    }
    {
        let g = ai.sessions.lock().unwrap();
        if g.get(&project).map_or(false, |x| x.busy) {
            return Err("a IA ainda está trabalhando neste projeto".into());
        }
    }
    let ai2 = ai.clone();
    std::thread::spawn(move || run_turn(&ai2, &ws, &s, &project, &msg));
    Ok(())
}

pub fn poll(ai: &Ai, project: &str, since: usize) -> Value {
    let g = ai.sessions.lock().unwrap();
    match g.get(project) {
        Some(s) => json!({"events": s.events.iter().skip(since).collect::<Vec<_>>(), "total": s.events.len(), "busy": s.busy}),
        None => json!({"events": [], "total": 0, "busy": false}),
    }
}

pub fn clear(ai: &Ai, project: &str) {
    ai.sessions.lock().unwrap().remove(project);
}

#[cfg(test)]
mod tests {
    use super::*;
    use std::sync::atomic::{AtomicUsize, Ordering};
    use tiny_http::{Response, Server};

    fn mock_server(replies: Vec<Value>) -> (String, Arc<Mutex<Vec<Value>>>) {
        let server = Server::http("127.0.0.1:0").unwrap();
        let port = server.server_addr().to_ip().unwrap().port();
        let seen = Arc::new(Mutex::new(vec![]));
        let seen2 = seen.clone();
        let n = Arc::new(AtomicUsize::new(0));
        std::thread::spawn(move || {
            for mut req in server.incoming_requests() {
                assert_eq!(req.url(), "/api/v1/chat/completions");
                let auth = req.headers().iter().find(|h| h.field.equiv("Authorization")).map(|h| h.value.to_string());
                assert_eq!(auth.as_deref(), Some("Bearer sk-teste"));
                let mut body = String::new();
                req.as_reader().read_to_string(&mut body).unwrap();
                seen2.lock().unwrap().push(serde_json::from_str(&body).unwrap());
                let i = n.fetch_add(1, Ordering::SeqCst).min(replies.len() - 1);
                let _ = req.respond(Response::from_string(replies[i].to_string()).with_header(tiny_http::Header::from_bytes("Content-Type", "application/json").unwrap()));
            }
        });
        (format!("http://127.0.0.1:{port}/api/v1"), seen)
    }

    fn tool_call(id: &str, name: &str, args: Value) -> Value {
        json!({"choices":[{"message":{"role":"assistant","content":null,"tool_calls":[{"id":id,"type":"function","function":{"name":name,"arguments":args.to_string()}}]}}]})
    }

    #[test]
    fn tool_loop_edits_files() {
        let ws = std::env::temp_dir().join(format!("hxide-ai-{}", gen_id()));
        project::create(&ws, "jogo", "blank").unwrap();
        let (base, seen) = mock_server(vec![
            tool_call("c1", "read_file", json!({"path":"source/PlayState.hx"})),
            tool_call("c2", "write_file", json!({"path":"source/PlayState.hx","content":"class PlayState {}"})),
            tool_call("c3", "write_file", json!({"path":"../fora.txt","content":"x"})),
            json!({"choices":[{"message":{"role":"assistant","content":"Pronto, alterei o PlayState."}}]}),
        ]);
        let s = Settings { openrouter_key: "sk-teste".into(), base_url: base, model: "teste/modelo".into(), ..Default::default() };
        let ai = Ai::default();
        run_turn(&ai, &ws, &s, "jogo", "troque o PlayState");

        let content = std::fs::read_to_string(ws.join("projects/jogo/source/PlayState.hx")).unwrap();
        assert_eq!(content, "class PlayState {}");
        assert!(!ws.join("projects/fora.txt").exists());

        let p = poll(&ai, "jogo", 0);
        let kinds: Vec<String> = p["events"].as_array().unwrap().iter().map(|e| e["kind"].as_str().unwrap().to_string()).collect();
        assert_eq!(kinds, ["user", "tool", "tool", "tool", "assistant", "done"]);
        assert_eq!(p["busy"], false);

        // o modelo recebeu o resultado do caminho malicioso como ERRO, e as tools foram enviadas
        let reqs = seen.lock().unwrap();
        assert_eq!(reqs.len(), 4);
        assert!(reqs[0]["tools"].as_array().unwrap().len() == 5);
        let last = reqs[3]["messages"].as_array().unwrap();
        let tool_msgs: Vec<&str> = last.iter().filter(|m| m["role"] == "tool").map(|m| m["content"].as_str().unwrap()).collect();
        assert!(tool_msgs[0].contains("FlxText"));
        assert!(tool_msgs[1].starts_with("ok:"));
        assert!(tool_msgs[2].starts_with("ERRO:"));
        std::fs::remove_dir_all(ws).unwrap();
    }

    #[test]
    fn missing_key_and_http_errors() {
        let ws = std::env::temp_dir().join(format!("hxide-ai-{}", gen_id()));
        project::create(&ws, "j", "blank").unwrap();
        let ai = Arc::new(Ai::default());
        assert!(send(&ai, ws.clone(), Settings::default(), "j".into(), "oi".into()).is_err());
        let s = Settings { openrouter_key: "k".into(), base_url: "http://127.0.0.1:1".into(), ..Default::default() };
        let ai2 = Ai::default();
        run_turn(&ai2, &ws, &s, "j", "oi");
        let p = poll(&ai2, "j", 0);
        assert!(p["events"].as_array().unwrap().iter().any(|e| e["kind"] == "error"));
        std::fs::remove_dir_all(ws).unwrap();
    }

    #[test]
    fn build_tool_without_agent_is_error_text() {
        let ws = std::env::temp_dir().join(format!("hxide-ai-{}", gen_id()));
        project::create(&ws, "j", "blank").unwrap();
        let out = run_tool(&ws, "j", "build_html5", &json!({}));
        assert!(out.starts_with("ERRO:") && out.contains("Termux"));
        std::fs::remove_dir_all(ws).unwrap();
    }
}
