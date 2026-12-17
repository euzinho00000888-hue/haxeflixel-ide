//! Toolchain Haxe (Lime/OpenFL/Flixel patchados) embutido no binário e extraído para `<ws>/.toolchain`,
//! de onde o job de setup copia para dentro do Debian (proot) no Termux.

use crate::util::*;
use flate2::read::GzDecoder;
use serde_json::{json, Value};
use std::fs;
use std::path::{Path, PathBuf};

static TOOLCHAIN: &[u8] = include_bytes!(concat!(env!("OUT_DIR"), "/toolchain.tar.gz"));

pub fn dir(ws: &Path) -> PathBuf {
    ws.join(".toolchain")
}

fn stamp() -> String {
    format!("hxide-toolchain-{}", TOOLCHAIN.len())
}

pub fn is_installed(ws: &Path) -> bool {
    fs::read_to_string(dir(ws).join(".stamp")).map(|s| s == stamp()).unwrap_or(false)
}

pub fn embedded_size() -> usize {
    TOOLCHAIN.len()
}

/// Extrai o toolchain se ainda não estiver (ou se a versão mudou).
pub fn install(ws: &Path) -> Res<Value> {
    if is_installed(ws) {
        return Ok(json!({"installed": true, "extracted": false}));
    }
    let d = dir(ws);
    if d.exists() {
        fs::remove_dir_all(&d).map_err(|e| e.to_string())?;
    }
    fs::create_dir_all(&d).map_err(|e| e.to_string())?;
    let mut ar = tar::Archive::new(GzDecoder::new(TOOLCHAIN));
    ar.set_preserve_permissions(false);
    ar.set_preserve_mtime(false);
    ar.set_unpack_xattrs(false);
    ar.unpack(&d).map_err(|e| format!("falha ao extrair toolchain: {e}"))?;
    fs::write(d.join(".stamp"), stamp()).map_err(|e| e.to_string())?;
    Ok(json!({"installed": true, "extracted": true}))
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn extracts_toolchain() {
        let ws = std::env::temp_dir().join(format!("hxide-tc-{}", gen_id()));
        assert!(!is_installed(&ws));
        let r = install(&ws).unwrap();
        assert_eq!(r["extracted"], true);
        assert!(dir(&ws).join("lime/haxelib.json").is_file());
        assert!(dir(&ws).join("lime/tools/TtfMetrics.hx").is_file());
        assert!(dir(&ws).join("lime/dependencies/howler.min.js").is_file());
        assert!(dir(&ws).join("flixel/flixel/FlxGame.hx").is_file());
        assert!(is_installed(&ws));
        assert_eq!(install(&ws).unwrap()["extracted"], false);
        fs::remove_dir_all(ws).unwrap();
    }
}
