use std::{env, path::PathBuf};

fn main() {
    println!("cargo:rerun-if-changed=src/evp.c");
    for var in ["OPENSSL_DIR", "OPENSSL_INCLUDE_DIR", "OPENSSL_LIB_DIR"] {
        println!("cargo:rerun-if-env-changed={var}");
    }
    let root = env::var_os("OPENSSL_DIR").map(PathBuf::from);
    let include = env::var_os("OPENSSL_INCLUDE_DIR")
        .map(PathBuf::from)
        .or_else(|| root.as_ref().map(|path| path.join("include")));
    let lib = env::var_os("OPENSSL_LIB_DIR")
        .map(PathBuf::from)
        .or_else(|| root.map(|path| path.join("lib")));
    let mut build = cc::Build::new();
    build
        .file("src/evp.c")
        .warnings(true)
        .flag_if_supported("-std=c11");
    match (include, lib) {
        (Some(include), Some(lib)) => {
            build.include(include).compile("optinel_evp");
            println!("cargo:rustc-link-search=native={}", lib.display());
            let name = if env::var("CARGO_CFG_TARGET_ENV").as_deref() == Ok("msvc") {
                "libcrypto"
            } else {
                "crypto"
            };
            println!("cargo:rustc-link-lib={name}");
        }
        (None, None) => {
            let crypto = pkg_config::Config::new()
                .atleast_version("3.0.0")
                .probe("libcrypto")
                .expect("install pkg-config and OpenSSL 3 development headers or set OPENSSL_DIR");
            build.includes(crypto.include_paths).compile("optinel_evp");
        }
        _ => panic!("Set both OPENSSL_INCLUDE_DIR and OPENSSL_LIB_DIR"),
    }
}
