/// 按本地构建日期生成应用版本并嵌入 Windows 资源。
fn main() {
    let date = jiff::ZonedDateTime::now();
    let year =
        u16::try_from(i32::from(date.year()) - 2025).expect("Build year must be 2025 or later");
    let version = format!("{year}.{}.{}", date.month(), date.day());
    println!("cargo:rustc-env=SKILLSCEO_VERSION={version}");
    // 不创建此路径，使 Cargo 每次构建都重新读取日期。
    let output = std::path::PathBuf::from(std::env::var_os("OUT_DIR").expect("Missing OUT_DIR"));
    println!(
        "cargo:rerun-if-changed={}",
        output.join("refresh-build-date").display()
    );
    println!("cargo:rerun-if-changed=assets/brand/logo.ico");
    #[cfg(windows)]
    if std::env::var("CARGO_CFG_TARGET_OS").as_deref() == Ok("windows") {
        let resource_version =
            (u64::from(year) << 48) | ((date.month() as u64) << 32) | ((date.day() as u64) << 16);
        winresource::WindowsResource::new()
            .set_icon("assets/brand/logo.ico")
            .set("FileVersion", &version)
            .set("ProductVersion", &version)
            .set_version_info(winresource::VersionInfo::FILEVERSION, resource_version)
            .set_version_info(winresource::VersionInfo::PRODUCTVERSION, resource_version)
            .compile()
            .expect("Failed to embed Windows icon resource");
    }
}
