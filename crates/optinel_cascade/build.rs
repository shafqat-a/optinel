fn main() {
    println!("cargo:rerun-if-changed=src/evp.c");
    let crypto = pkg_config::Config::new()
        .atleast_version("3.0.0")
        .probe("libcrypto")
        .expect("install pkg-config and the OpenSSL 3 development headers");
    cc::Build::new()
        .file("src/evp.c")
        .includes(crypto.include_paths)
        .warnings(true)
        .flag_if_supported("-std=c11")
        .compile("optinel_evp");
}
