use crate::templates;
use crate::util::*;
use serde::Serialize;
use std::fs;
use std::path::{Path, PathBuf};

#[derive(Serialize, Debug, Clone)]
pub struct ProjectInfo {
    pub name: String,
    pub modified_ms: u64,
    pub has_build: bool,
}

#[derive(Serialize, Debug, Clone)]
pub struct Entry {
    pub path: String,
    pub is_dir: bool,
    pub size: u64,
}

/// Pastas que não aparecem na sidebar nem para a IA.
const HIDDEN: &[&str] = &[".git", "export", "builds", ".hxide"];
const MAX_ENTRIES: usize = 3000;
const MAX_TEXT: u64 = 2 * 1024 * 1024;
const MAX_BIN: u64 = 8 * 1024 * 1024;

pub fn projects_dir(ws: &Path) -> PathBuf {
    ws.join("projects")
}

pub fn project_dir(ws: &Path, name: &str) -> Res<PathBuf> {
    if !valid_name(name) {
        return Err(format!("nome de projeto inválido: {name:?}"));
    }
    Ok(projects_dir(ws).join(name))
}

fn existing(ws: &Path, name: &str) -> Res<PathBuf> {
    let d = project_dir(ws, name)?;
    if !d.is_dir() {
        return Err(format!("projeto não encontrado: {name}"));
    }
    Ok(d)
}

fn mtime(p: &Path) -> u64 {
    fs::metadata(p).and_then(|m| m.modified()).ok().and_then(|t| t.duration_since(std::time::UNIX_EPOCH).ok()).map(|d| d.as_millis() as u64).unwrap_or(0)
}

pub fn list(ws: &Path) -> Res<Vec<ProjectInfo>> {
    let dir = projects_dir(ws);
    let mut out = vec![];
    if let Ok(rd) = fs::read_dir(&dir) {
        for e in rd.flatten() {
            let p = e.path();
            let name = e.file_name().to_string_lossy().to_string();
            if p.is_dir() && valid_name(&name) {
                out.push(ProjectInfo { has_build: p.join("export/html5/bin/index.html").is_file(), modified_ms: mtime(&p), name });
            }
        }
    }
    out.sort_by(|a, b| b.modified_ms.cmp(&a.modified_ms).then(a.name.cmp(&b.name)));
    Ok(out)
}

pub fn create(ws: &Path, name: &str, template: &str) -> Res<()> {
    let dir = project_dir(ws, name)?;
    if dir.exists() {
        return Err(format!("já existe um projeto chamado {name}"));
    }
    if !templates::is_template(template) {
        return Err(format!("modelo desconhecido: {template}"));
    }
    for (rel, content) in templates::files(template, name) {
        let p = safe_join(&dir, &rel)?;
        fs::create_dir_all(p.parent().unwrap()).map_err(|e| e.to_string())?;
        fs::write(p, content).map_err(|e| e.to_string())?;
    }
    Ok(())
}

pub fn delete(ws: &Path, name: &str) -> Res<()> {
    let d = existing(ws, name)?;
    fs::remove_dir_all(d).map_err(|e| e.to_string())
}

pub fn tree(ws: &Path, name: &str) -> Res<Vec<Entry>> {
    let root = existing(ws, name)?;
    let mut out = vec![];
    walk(&root, &root, &mut out)?;
    Ok(out)
}

fn walk(root: &Path, dir: &Path, out: &mut Vec<Entry>) -> Res<()> {
    let mut items: Vec<_> = fs::read_dir(dir).map_err(|e| e.to_string())?.flatten().collect();
    items.sort_by_key(|e| e.file_name());
    for e in items {
        if out.len() >= MAX_ENTRIES {
            break;
        }
        let name = e.file_name().to_string_lossy().to_string();
        let p = e.path();
        let rel = p.strip_prefix(root).unwrap().to_string_lossy().replace('\\', "/");
        let top = rel.split('/').next().unwrap_or("");
        if HIDDEN.contains(&top) {
            continue;
        }
        let md = match e.metadata() {
            Ok(m) => m,
            Err(_) => continue,
        };
        out.push(Entry { path: rel, is_dir: md.is_dir(), size: if md.is_dir() { 0 } else { md.len() } });
        if md.is_dir() {
            walk(root, &p, out)?;
        }
        let _ = name;
    }
    Ok(())
}

pub enum Content {
    Text(String),
    Binary(Vec<u8>),
}

fn is_binary(bytes: &[u8]) -> bool {
    bytes.iter().take(4096).any(|b| *b == 0) || std::str::from_utf8(bytes).is_err()
}

pub fn read(ws: &Path, name: &str, rel: &str) -> Res<Content> {
    let root = existing(ws, name)?;
    let p = safe_join(&root, rel)?;
    let md = fs::metadata(&p).map_err(|_| format!("arquivo não encontrado: {rel}"))?;
    if !md.is_file() {
        return Err(format!("não é um arquivo: {rel}"));
    }
    if md.len() > MAX_BIN {
        return Err(format!("arquivo grande demais ({} bytes)", md.len()));
    }
    let bytes = fs::read(&p).map_err(|e| e.to_string())?;
    if is_binary(&bytes) {
        return Ok(Content::Binary(bytes));
    }
    if md.len() > MAX_TEXT {
        return Err("arquivo de texto grande demais para editar".into());
    }
    Ok(Content::Text(String::from_utf8(bytes).unwrap()))
}

pub fn write(ws: &Path, name: &str, rel: &str, data: &[u8]) -> Res<()> {
    if rel.is_empty() || is_protected(rel) {
        return Err(format!("caminho protegido: {rel}"));
    }
    let root = existing(ws, name)?;
    let p = safe_join(&root, rel)?;
    if p.is_dir() {
        return Err(format!("{rel} é uma pasta"));
    }
    fs::create_dir_all(p.parent().unwrap()).map_err(|e| e.to_string())?;
    fs::write(p, data).map_err(|e| e.to_string())
}

pub fn make_dir(ws: &Path, name: &str, rel: &str) -> Res<()> {
    if rel.is_empty() || is_protected(rel) {
        return Err(format!("caminho protegido: {rel}"));
    }
    let root = existing(ws, name)?;
    fs::create_dir_all(safe_join(&root, rel)?).map_err(|e| e.to_string())
}

pub fn remove(ws: &Path, name: &str, rel: &str) -> Res<()> {
    if rel.is_empty() || is_protected(rel) {
        return Err(format!("caminho protegido: {rel}"));
    }
    let root = existing(ws, name)?;
    let p = safe_join(&root, rel)?;
    if p == root {
        return Err("não é possível remover a raiz".into());
    }
    if p.is_dir() {
        fs::remove_dir_all(p).map_err(|e| e.to_string())
    } else {
        fs::remove_file(p).map_err(|_| format!("arquivo não encontrado: {rel}"))
    }
}

pub fn rename(ws: &Path, name: &str, from: &str, to: &str) -> Res<()> {
    if from.is_empty() || to.is_empty() || is_protected(from) || is_protected(to) {
        return Err("caminho protegido".into());
    }
    let root = existing(ws, name)?;
    let (a, b) = (safe_join(&root, from)?, safe_join(&root, to)?);
    if !a.exists() {
        return Err(format!("não encontrado: {from}"));
    }
    if b.exists() {
        return Err(format!("já existe: {to}"));
    }
    fs::create_dir_all(b.parent().unwrap()).map_err(|e| e.to_string())?;
    fs::rename(a, b).map_err(|e| e.to_string())
}

pub fn build_yml_path(ws: &Path, name: &str) -> Res<PathBuf> {
    Ok(existing(ws, name)?.join(".github/workflows/build.yml"))
}

#[cfg(test)]
mod tests {
    use super::*;

    fn tmp(tag: &str) -> PathBuf {
        let d = std::env::temp_dir().join(format!("hxide-test-{tag}-{}", gen_id()));
        fs::create_dir_all(&d).unwrap();
        d
    }

    #[test]
    fn lifecycle() {
        let ws = tmp("proj");
        create(&ws, "jogo", "starter").unwrap();
        assert!(create(&ws, "jogo", "starter").is_err());
        assert!(create(&ws, "../x", "starter").is_err());
        assert!(create(&ws, "outro", "nao-existe").is_err());
        assert_eq!(list(&ws).unwrap().len(), 1);

        let t = tree(&ws, "jogo").unwrap();
        assert!(t.iter().any(|e| e.path == "source/PlayState.hx" && !e.is_dir));
        assert!(t.iter().any(|e| e.path == "source" && e.is_dir));

        match read(&ws, "jogo", "source/Main.hx").unwrap() {
            Content::Text(s) => assert!(s.contains("FlxGame")),
            _ => panic!("esperava texto"),
        }
        write(&ws, "jogo", "source/util/Helper.hx", b"class Helper {}").unwrap();
        rename(&ws, "jogo", "source/util/Helper.hx", "source/Helper.hx").unwrap();
        assert!(rename(&ws, "jogo", "source/Helper.hx", "source/Main.hx").is_err());
        remove(&ws, "jogo", "source/Helper.hx").unwrap();
        assert!(read(&ws, "jogo", "source/Helper.hx").is_err());

        // binário
        write(&ws, "jogo", "assets/a.bin", &[0, 1, 2, 255]).unwrap();
        assert!(matches!(read(&ws, "jogo", "assets/a.bin").unwrap(), Content::Binary(_)));

        // segurança
        assert!(read(&ws, "jogo", "../../etc/passwd").is_err());
        assert!(write(&ws, "jogo", ".git/config", b"x").is_err());
        assert!(remove(&ws, "jogo", "").is_err());

        delete(&ws, "jogo").unwrap();
        assert!(list(&ws).unwrap().is_empty());
        fs::remove_dir_all(ws).unwrap();
    }

    #[test]
    fn hidden_dirs_not_listed() {
        let ws = tmp("hid");
        create(&ws, "j", "blank").unwrap();
        fs::create_dir_all(ws.join("projects/j/export/html5/bin")).unwrap();
        fs::write(ws.join("projects/j/export/html5/bin/index.html"), "x").unwrap();
        assert!(tree(&ws, "j").unwrap().iter().all(|e| !e.path.starts_with("export")));
        assert!(list(&ws).unwrap()[0].has_build);
        fs::remove_dir_all(ws).unwrap();
    }
}
