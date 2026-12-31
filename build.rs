fn main() {
    println!("cargo:rerun-if-changed=media/FileFlux.ico");
    winresource::WindowsResource::new()
        .set_icon("media/FileFlux.ico")
        .set("ProductName", "FileFlux Native")
        .set("FileDescription", "FileFlux Native • Local media tools")
        .compile()
        .unwrap();
}
