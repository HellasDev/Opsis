fn main() {
    println!("cargo:rerun-if-changed=build.rs");
    println!("cargo:rerun-if-changed=packaging/windows/opsis.ico");

    if std::env::var("CARGO_CFG_TARGET_OS").as_deref() == Ok("windows") {
        let version = env!("CARGO_PKG_VERSION");
        let mut resource = winresource::WindowsResource::new();
        resource.set_icon("packaging/windows/opsis.ico");
        resource.set("ProductName", "Opsis");
        resource.set(
            "FileDescription",
            "Cross-platform terminal host inspection TUI",
        );
        resource.set("ProductVersion", version);
        resource.set("FileVersion", version);
        resource.set("CompanyName", "George Bereveskos");
        resource.set("LegalCopyright", "Copyright (c) 2026 George Bereveskos");
        resource.set("OriginalFilename", "opsis.exe");
        resource.set("InternalName", "opsis");
        resource
            .compile()
            .expect("compile Windows version and product metadata");
    }
}
