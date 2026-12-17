// Empacota ../toolchain em OUT_DIR/toolchain.tar.gz (embutido no binário via include_bytes!).
use std::{env, fs::File, path::PathBuf};

fn main() {
    let out = PathBuf::from(env::var("OUT_DIR").unwrap()).join("toolchain.tar.gz");
    let src = PathBuf::from(env::var("CARGO_MANIFEST_DIR").unwrap()).join("../toolchain");
    println!("cargo:rerun-if-changed=../toolchain");
    let gz = flate2::write::GzEncoder::new(File::create(&out).unwrap(), flate2::Compression::new(6));
    let mut tar = tar::Builder::new(gz);
    if src.is_dir() {
        tar.append_dir_all(".", &src).unwrap();
    }
    tar.into_inner().unwrap().finish().unwrap();
}
