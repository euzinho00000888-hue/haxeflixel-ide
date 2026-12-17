//! Fila de jobs executados no Termux.
//!
//! O app escreve `<ws>/.jobs/<id>.job` (um script bash); o *agente* (`hxide-agent.sh`, rodando no Termux)
//! executa, grava `<id>.log` e, ao final, `<id>.done` com o código de saída. Também grava um heartbeat
//! que o app usa para saber se o Termux está conectado. Sem intents Android, sem permissões especiais:
//! só uma pasta em armazenamento compartilhado.

use crate::util::*;
use serde::{Deserialize, Serialize};
use serde_json::{json, Value};
use std::fs;
use std::path::{Path, PathBuf};

pub fn jobs_dir(ws: &Path) -> PathBuf {
    ws.join(".jobs")
}

const AGENT: &str = r##"#!/data/data/com.termux/files/usr/bin/bash
# HaxeFlixel IDE - agente do Termux. Mantenha esta janela aberta (ou use: nohup bash hxide-agent.sh &).
WS='{{WS}}'
JOBS="$WS/.jobs"
mkdir -p "$JOBS"
command -v termux-wake-lock >/dev/null 2>&1 && termux-wake-lock
echo "HaxeFlixel IDE: agente ativo. Pasta de jobs: $JOBS"

run_job() {
  id="$1"
  mv "$JOBS/$id.job" "$JOBS/$id.run" 2>/dev/null || return
  ( cd "$WS" && bash "$JOBS/$id.run" > "$JOBS/$id.log" 2>&1; echo $? > "$JOBS/$id.done" )
}

while true; do
  date +%s > "$JOBS/heartbeat"
  for f in "$JOBS"/*.job; do
    [ -e "$f" ] || continue
    run_job "$(basename "$f" .job)" &
  done
  if [ "$1" = "--once" ]; then wait; break; fi
  sleep 1
done
"##;

pub fn agent_script(ws: &Path) -> Res<String> {
    Ok(AGENT.replace("{{WS}}", &ws_str(ws)?))
}

fn ws_str(ws: &Path) -> Res<String> {
    let s = ws.to_string_lossy().to_string();
    if s.contains('\'') || s.contains('\n') || s.contains('\0') {
        return Err("caminho do workspace contém caracteres não suportados".into());
    }
    Ok(s)
}

/// Grava o agente em `<ws>/hxide-agent.sh` e devolve o comando para colar no Termux.
pub fn install_agent(ws: &Path) -> Res<Value> {
    fs::create_dir_all(jobs_dir(ws)).map_err(|e| e.to_string())?;
    let p = ws.join("hxide-agent.sh");
    fs::write(&p, agent_script(ws)?).map_err(|e| e.to_string())?;
    let ws_s = ws_str(ws)?;
    Ok(json!({
        "path": p.to_string_lossy(),
        "command": format!("termux-setup-storage; bash '{ws_s}/hxide-agent.sh'"),
        "background_command": format!("nohup bash '{ws_s}/hxide-agent.sh' >/dev/null 2>&1 &"),
    }))
}

pub fn agent_age_s(ws: &Path) -> Option<u64> {
    let t: u64 = fs::read_to_string(jobs_dir(ws).join("heartbeat")).ok()?.trim().parse().ok()?;
    Some(now_s().saturating_sub(t))
}

#[derive(Deserialize, Debug, Clone)]
#[serde(tag = "kind", rename_all = "snake_case")]
pub enum Job {
    Setup,
    BuildHtml5 { project: String },
    GitPush { project: String, repo: String, visibility: String, #[serde(default)] message: String },
    GhRuns { project: String },
    GhDownload { project: String },
}

const NOISE: &str = "Submodules of|Skipping rebuild|If you are using a release|^Called from|batik|Security Manager|Picked up|lime\\.ndll|load\\.c|Could not generate \\*\\.woff|webify|^\\s+at java|Exception in thread";

const PRELUDE: &str = r##"#!/usr/bin/env bash
set -u
WS='{{WS}}'
run_hx() {
  if [ -n "${HXIDE_LOCAL:-}" ]; then bash -c "$1"
  else proot-distro login debian --shared-tmp --bind "$WS:$WS" -- bash -c "$1"; fi
}
"##;

fn setup_script(ws_s: &str) -> String {
    format!(
        r##"set -e
echo "== Instalando pacotes do Termux =="
if [ -z "${{HXIDE_LOCAL:-}}" ]; then
  pkg update -y
  pkg install -y proot-distro git gh
  proot-distro list 2>/dev/null | grep -A3 -i debian | grep -qi installed || proot-distro install debian
fi
echo "== Instalando Haxe + Neko + toolchain no Debian (proot) =="
run_hx "$(cat <<'HXEOF'
set -e
export DEBIAN_FRONTEND=noninteractive
WS='{ws_s}'
if ! command -v haxe >/dev/null 2>&1; then
  apt-get update -y
  apt-get install -y ca-certificates git curl neko || true
  apt-get install -y haxe || echo "Pacote haxe indisponível via apt."
fi
need_src=0
if command -v haxe >/dev/null 2>&1; then
  HV="$(haxe --version 2>/dev/null | head -1)"; echo "Haxe encontrado: $HV"
  case "$HV" in 4.3.*|4.4.*|5.*) ;; *) need_src=1 ;; esac
else need_src=1; fi
if [ "$need_src" = 1 ]; then
  echo "== Compilando Haxe 4.3.7 a partir do código-fonte (demora; melhor esforço) =="
  apt-get install -y opam ocaml build-essential pkg-config cmake libpcre2-dev zlib1g-dev libmbedtls-dev libssl-dev
  opam init -y --disable-sandboxing --bare || true
  [ -d "$HOME/haxe-src" ] || git clone --depth 1 --branch 4.3.7 --recurse-submodules https://github.com/HaxeFoundation/haxe "$HOME/haxe-src"
  cd "$HOME/haxe-src"
  opam switch create haxe-build ocaml-base-compiler.4.14.2 -y || true
  eval "$(opam env --switch=haxe-build)"
  opam install . --deps-only -y
  make -s -j2 haxe haxelib
  mkdir -p /usr/local/bin
  cp haxe haxelib /usr/local/bin/
  mkdir -p /usr/local/share/haxe && rm -rf /usr/local/share/haxe/std && cp -r std /usr/local/share/haxe/std
  grep -q HAXE_STD_PATH "$HOME/.bashrc" 2>/dev/null || echo 'export HAXE_STD_PATH=/usr/local/share/haxe/std' >> "$HOME/.bashrc"
  export HAXE_STD_PATH=/usr/local/share/haxe/std
fi
haxe --version
command -v neko >/dev/null || {{ echo "ERRO: neko não instalado"; exit 1; }}
echo "== Instalando Lime/OpenFL/Flixel embutidos =="
rm -rf "$HOME/hx"; mkdir -p "$HOME/hx"
cp -r "$WS/.toolchain/." "$HOME/hx/"
mkdir -p "$HOME/haxelib"
haxelib setup "$HOME/haxelib"
for l in lime openfl flixel hxp format; do haxelib dev "$l" "$HOME/hx/$l"; done
echo "== Preparando ferramentas do Lime (primeira execução) =="
haxelib run lime help >/dev/null 2>&1 || true
echo "SETUP-OK"
HXEOF
)"
touch "{ws_s}/.env-ready"
echo "== Verificando gh =="
if [ -z "${{HXIDE_LOCAL:-}}" ]; then
  gh auth status 2>&1 || echo "AVISO: gh não está logado. Rode no Termux: gh auth login"
fi
echo "SETUP-CONCLUIDO"
"##
    )
}

fn build_script(ws_s: &str, name: &str) -> String {
    format!(
        r##"set -e
NAME='{name}'
echo "== Compilando $NAME para HTML5 =="
run_hx "$(cat <<'HXEOF'
WS='{ws_s}'
NAME='{name}'
B="$HOME/hxbuild/$NAME"
rm -rf "$B"; mkdir -p "$B"
cp -r "$WS/projects/$NAME/." "$B/"
rm -rf "$B/export" "$B/.git"
cd "$B"
haxelib run lime build html5 -nocolor > "$B/build.log" 2>&1
CODE=$?
grep -Ev '{NOISE}' "$B/build.log" || true
if [ $CODE -ne 0 ] || [ ! -f "$B/export/html5/bin/index.html" ] || ! ls "$B"/export/html5/bin/*.js >/dev/null 2>&1; then
  echo "BUILD-FALHOU (código $CODE)"; exit 1
fi
rm -rf "$WS/projects/$NAME/export"; mkdir -p "$WS/projects/$NAME/export"
cp -r "$B/export/html5" "$WS/projects/$NAME/export/"
echo "BUILD-OK"
HXEOF
)"
"##
    )
}

fn git_push_script(ws_s: &str, name: &str, repo: &str, visibility: &str, msg_file: &str) -> String {
    format!(
        r##"set -e
cd '{ws_s}/projects/{name}'
git config --global --add safe.directory "$PWD" || true
if ! gh auth status >/dev/null 2>&1; then echo "ERRO: gh não está logado. No Termux rode: gh auth login"; exit 1; fi
[ -d .git ] || git init -q -b main
git config core.fileMode false
LOGIN="$(gh api user -q .login)"
[ -n "$(git config user.name || true)" ] || git config user.name "$LOGIN"
[ -n "$(git config user.email || true)" ] || git config user.email "$LOGIN@users.noreply.github.com"
git add -A
git commit -q -F '{msg_file}' || echo "(nada novo para commitar)"
if git remote get-url origin >/dev/null 2>&1; then
  git push -u origin HEAD
else
  gh repo create '{repo}' --{visibility} --source=. --remote=origin --push
fi
echo "REPO-URL: $(gh repo view --json url -q .url)"
echo "PUSH-OK"
"##
    )
}

pub fn script_for(ws: &Path, job: &Job, id: &str) -> Res<(String, Option<(String, String)>)> {
    let ws_s = ws_str(ws)?;
    let check = |n: &str| if valid_name(n) { Ok(()) } else { Err(format!("nome inválido: {n:?}")) };
    let mut extra_file = None;
    let body = match job {
        Job::Setup => setup_script(&ws_s),
        Job::BuildHtml5 { project } => {
            check(project)?;
            build_script(&ws_s, project)
        }
        Job::GitPush { project, repo, visibility, message } => {
            check(project)?;
            check(repo)?;
            if visibility != "public" && visibility != "private" {
                return Err("visibilidade deve ser public ou private".into());
            }
            let msg_name = format!("{id}.msg");
            let msg = if message.trim().is_empty() { "Atualização pelo HaxeFlixel IDE".to_string() } else { message.clone() };
            extra_file = Some((msg_name.clone(), msg));
            git_push_script(&ws_s, project, repo, visibility, &format!("{ws_s}/.jobs/{msg_name}"))
        }
        Job::GhRuns { project } => {
            check(project)?;
            format!("cd '{ws_s}/projects/{project}'\ngh run list -L 8\n")
        }
        Job::GhDownload { project } => {
            check(project)?;
            format!(
                "set -e\ncd '{ws_s}/projects/{project}'\nRID=\"$(gh run list -L 1 --status success --json databaseId -q '.[0].databaseId')\"\n[ -n \"$RID\" ] || {{ echo 'Nenhum build concluído com sucesso ainda.'; exit 1; }}\nrm -rf builds; mkdir -p builds\ngh run download \"$RID\" -D builds\nfind builds -type f | head -50\necho \"DOWNLOAD-OK (pasta: {ws_s}/projects/{project}/builds)\"\n"
            )
        }
    };
    Ok((format!("{}{}", PRELUDE.replace("{{WS}}", &ws_s), body), extra_file))
}

pub fn start(ws: &Path, job: &Job) -> Res<String> {
    let id = gen_id();
    let (script, extra) = script_for(ws, job, &id)?;
    let dir = jobs_dir(ws);
    fs::create_dir_all(&dir).map_err(|e| e.to_string())?;
    if let Some((name, content)) = extra {
        fs::write(dir.join(name), content).map_err(|e| e.to_string())?;
    }
    // grava como .tmp e renomeia: o agente nunca vê script pela metade
    let tmp = dir.join(format!("{id}.tmp"));
    fs::write(&tmp, script).map_err(|e| e.to_string())?;
    fs::rename(&tmp, dir.join(format!("{id}.job"))).map_err(|e| e.to_string())?;
    Ok(id)
}

#[derive(Serialize, Debug)]
pub struct JobStatus {
    pub id: String,
    pub state: String,
    pub exit: Option<i32>,
    pub log: String,
}

pub fn status(ws: &Path, id: &str) -> Res<JobStatus> {
    if id.is_empty() || !id.bytes().all(|b| b.is_ascii_digit() || b == b'-') {
        return Err("id de job inválido".into());
    }
    let d = jobs_dir(ws);
    let log = fs::read_to_string(d.join(format!("{id}.log"))).unwrap_or_default();
    let log = tail(&log, 60_000).to_string();
    let done = d.join(format!("{id}.done"));
    let (state, exit) = if done.is_file() {
        ("done", fs::read_to_string(&done).ok().and_then(|s| s.trim().parse().ok()))
    } else if d.join(format!("{id}.run")).is_file() {
        ("running", None)
    } else if d.join(format!("{id}.job")).is_file() {
        ("queued", None)
    } else {
        ("unknown", None)
    };
    Ok(JobStatus { id: id.into(), state: state.into(), exit, log })
}

/// Espera o job terminar (usado pela IA). `Err` em timeout.
pub fn wait(ws: &Path, id: &str, timeout_s: u64) -> Res<JobStatus> {
    let t0 = now_s();
    loop {
        let s = status(ws, id)?;
        if s.state == "done" {
            return Ok(s);
        }
        if now_s().saturating_sub(t0) > timeout_s {
            return Err(format!("tempo esgotado esperando o job (estado: {}). O Termux está conectado?", s.state));
        }
        std::thread::sleep(std::time::Duration::from_millis(500));
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use std::process::Command;

    fn tmp() -> PathBuf {
        let d = std::env::temp_dir().join(format!("hxide-jobs-{}", gen_id()));
        fs::create_dir_all(&d).unwrap();
        d
    }

    #[test]
    fn rejects_bad_names() {
        let ws = tmp();
        assert!(start(&ws, &Job::BuildHtml5 { project: "a;rm -rf /".into() }).is_err());
        assert!(start(&ws, &Job::GitPush { project: "ok".into(), repo: "ok".into(), visibility: "x".into(), message: "".into() }).is_err());
        assert!(agent_script(Path::new("/a'b")).is_err());
    }

    #[test]
    fn scripts_are_valid_bash() {
        let ws = tmp();
        let jobs = [
            Job::Setup,
            Job::BuildHtml5 { project: "jogo".into() },
            Job::GitPush { project: "jogo".into(), repo: "meu-repo".into(), visibility: "private".into(), message: "x".into() },
            Job::GhRuns { project: "jogo".into() },
            Job::GhDownload { project: "jogo".into() },
        ];
        for j in &jobs {
            let (s, _) = script_for(&ws, j, "1-1").unwrap();
            let f = ws.join("t.sh");
            fs::write(&f, s).unwrap();
            let out = Command::new("bash").arg("-n").arg(&f).output().unwrap();
            assert!(out.status.success(), "{j:?}: {}", String::from_utf8_lossy(&out.stderr));
        }
        let a = ws.join("agent.sh");
        fs::write(&a, agent_script(&ws).unwrap()).unwrap();
        assert!(Command::new("bash").arg("-n").arg(&a).status().unwrap().success());
    }

    #[test]
    fn agent_runs_job_end_to_end() {
        let ws = tmp();
        install_agent(&ws).unwrap();
        // um job simples, escrito como o app escreveria
        let id = gen_id();
        fs::write(jobs_dir(&ws).join(format!("{id}.job")), "echo olá-do-job\nexit 3\n").unwrap();
        assert_eq!(status(&ws, &id).unwrap().state, "queued");
        let st = Command::new("bash").arg(ws.join("hxide-agent.sh")).arg("--once").status().unwrap();
        assert!(st.success());
        let s = wait(&ws, &id, 10).unwrap();
        assert_eq!(s.exit, Some(3));
        assert!(s.log.contains("olá-do-job"));
        assert!(agent_age_s(&ws).unwrap() < 5);
    }
}
