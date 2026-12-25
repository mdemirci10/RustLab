fn main() {
    println!("cargo:rerun-if-changed=assets/icon.ico");
    #[cfg(windows)]
    winresource::WindowsResource::new()
        .set_icon("assets/icon.ico")
        .set("ProductName", "RustLab")
        .set("FileDescription", "RustLab")
        .compile()
        .expect("cannot add the icon");
}
