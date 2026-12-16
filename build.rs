fn main() {
    println!("cargo:rerun-if-changed=assets/icon.ico");
    winresource::WindowsResource::new()
        .set_icon("assets/icon.ico")
        .set("ProductName", "IDPhoto")
        .set("LegalCopyright", "© 2026 Julio Pasquier")
        .set("FileDescription", "IDPhoto - Editor de retratos")
        .compile()
        .unwrap();
}
