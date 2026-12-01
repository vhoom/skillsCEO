/// 为 Windows 目标的可执行文件嵌入程序图标。
fn main() {
    println!("cargo:rerun-if-changed=assets/brand/logo.ico");
    #[cfg(windows)]
    if std::env::var("CARGO_CFG_TARGET_OS").as_deref() == Ok("windows") {
        winresource::WindowsResource::new()
            .set_icon("assets/brand/logo.ico")
            .compile()
            .expect("Failed to embed Windows icon resource");
    }
}
