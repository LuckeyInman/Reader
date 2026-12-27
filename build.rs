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
        println!(
            "cargo:rustc-link-search=native={}/3rdparty/libxml2/lib{}",
            env!("CARGO_MANIFEST_DIR"),
            suffix
        );
        println!("cargo:rustc-link-lib=static=libxml2_a");
        println!("cargo:rustc-link-lib=ws2_32");
        if std::env::var("HOST").unwrap().contains("windows") {
            winresource::WindowsResource::new()
                .set_icon("Reader/res/book.ico")
                .set_manifest_file("reader.manifest")
                .set("ProductName", "Reader")
                .set("FileDescription", "Reader for Windows")
                .compile()
                .unwrap();
            cc::Build::new()
                .file("3rdparty/miniz/miniz.c")
                .file("src/xpath.c")
                .include("3rdparty/libxml2/inc")
                .warnings(false)
                .compile("miniz");
        }
    }
}
