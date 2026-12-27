fn main() {
    if std::env::var("CARGO_CFG_TARGET_OS").unwrap() == "windows" {
        let suffix = if std::env::var("CARGO_CFG_TARGET_ARCH").unwrap() == "x86_64" {
            "/x64"
        } else {
            ""
        };
        println!(
            "cargo:rustc-link-search=native={}/3rdparty/libmobi/lib{}",
            env!("CARGO_MANIFEST_DIR"),
            suffix
        );
        println!("cargo:rustc-link-lib=static=libmobi");
    }
}
