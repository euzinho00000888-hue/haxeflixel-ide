use std::path::{Component, Path, PathBuf};
use std::sync::atomic::{AtomicU64, Ordering};
use std::time::{SystemTime, UNIX_EPOCH};

pub type Res<T> = Result<T, String>;

/// Nome de projeto / repositório: letras, dígitos, `_` e `-`; começa com letra/dígito; até 40 chars.
pub fn valid_name(s: &str) -> bool {
    let b = s.as_bytes();
    !b.is_empty()
        && b.len() <= 40
        && b[0].is_ascii_alphanumeric()
        && b.iter().all(|c| c.is_ascii_alphanumeric() || *c == b'_' || *c == b'-')
}

/// Junta `rel` a `base` garantindo que o resultado fica dentro de `base`.
pub fn safe_join(base: &Path, rel: &str) -> Res<PathBuf> {
    if rel.contains('\\') || rel.contains('\0') {
        return Err(format!("caminho inválido: {rel}"));
    }
    let p = Path::new(rel);
    let mut out = base.to_path_buf();
    for c in p.components() {
        match c {
            Component::Normal(x) => out.push(x),
            Component::CurDir => {}
            _ => return Err(format!("caminho inválido: {rel}")),
        }
    }
    Ok(out)
}

/// Caminhos que o IDE/IA nunca deve alterar.
pub fn is_protected(rel: &str) -> bool {
    let first = rel.split('/').next().unwrap_or("");
    first == ".git"
}

pub fn now_ms() -> u64 {
    SystemTime::now().duration_since(UNIX_EPOCH).map(|d| d.as_millis() as u64).unwrap_or(0)
}

pub fn now_s() -> u64 {
    now_ms() / 1000
}

static COUNTER: AtomicU64 = AtomicU64::new(0);

pub fn gen_id() -> String {
    format!("{}-{}", now_ms(), COUNTER.fetch_add(1, Ordering::Relaxed))
}

/// Últimos `max` bytes de um texto (cortando em fronteira de char).
pub fn tail(s: &str, max: usize) -> &str {
    if s.len() <= max {
        return s;
    }
    let mut i = s.len() - max;
    while !s.is_char_boundary(i) {
        i += 1;
    }
    &s[i..]
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn names() {
        assert!(valid_name("meu-jogo_2"));
        assert!(!valid_name(""));
        assert!(!valid_name("-x"));
        assert!(!valid_name("a b"));
        assert!(!valid_name("../x"));
        assert!(!valid_name(&"a".repeat(41)));
    }

    #[test]
    fn join_is_safe() {
        let b = Path::new("/ws/p");
        assert_eq!(safe_join(b, "source/Main.hx").unwrap(), Path::new("/ws/p/source/Main.hx"));
        assert!(safe_join(b, "../x").is_err());
        assert!(safe_join(b, "/etc/passwd").is_err());
        assert!(safe_join(b, "a/../../x").is_err());
        assert!(safe_join(b, "a\\b").is_err());
    }

    #[test]
    fn tail_utf8() {
        assert_eq!(tail("abcdef", 3), "def");
        assert_eq!(tail("ééé", 3), "é");
    }
}
