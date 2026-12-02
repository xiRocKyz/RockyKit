fn main() {
    slint_build::compile("ui/app.slint").expect("compile RockyKit interface");
    if std::env::var("CARGO_CFG_TARGET_OS").as_deref() == Ok("windows") {
        winresource::WindowsResource::new()
            .set_icon("assets/RockyKit.ico")
            .set("ProductName", "RockyKit")
            .set("FileDescription", "RockyKit")
            .compile()
            .expect("embed Windows product resources");
    }
}
