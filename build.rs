fn main() {
    println!("cargo:rerun-if-changed=assets/sharplay.ico");
    if std::env::var("CARGO_CFG_TARGET_OS").as_deref() == Ok("windows") {
        let mut resource = winresource::WindowsResource::new();
        resource.set_icon("assets/sharplay.ico");
        if let Err(error) = resource.compile() {
            println!("cargo:warning=exe simgesi eklenemedi: {error}");
        }
    }
}
