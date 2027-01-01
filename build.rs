//! Gives the programs their icon, and the version Windows shows for them.

fn main() {
    println!("cargo::rerun-if-changed=build.rs");
    println!("cargo::rerun-if-changed=assets/island.ico");
    println!("cargo::rerun-if-env-changed=ISLAND_VERSION");
    if std::env::var("CARGO_CFG_WINDOWS").is_err() {
        return;
    }
    let (version, dev) = match std::env::var("ISLAND_VERSION") {
        Ok(version) => (version, ""),
        Err(_) => (std::env::var("CARGO_PKG_VERSION").unwrap_or_default(), " dev"),
    };
    let parts: Vec<u64> = version.split('.').filter_map(|p| p.parse().ok()).collect();
    let packed = parts.iter().chain([&0; 4]).take(4).fold(0, |all, p| all << 16 | p);
    let mut r = winresource::WindowsResource::new();
    r.set_icon("assets/island.ico")
        .set("ProductName", "Island")
        .set("FileDescription", "Island")
        .set("ProductVersion", &format!("{version}{dev}"))
        .set("FileVersion", &format!("{version}{dev}"))
        .set_version_info(winresource::VersionInfo::PRODUCTVERSION, packed)
        .set_version_info(winresource::VersionInfo::FILEVERSION, packed);
    // without the tools for it the island still works, it only looks plainer
    if let Err(e) = r.compile() {
        println!("cargo::warning=no icon: {e}");
    }
}
