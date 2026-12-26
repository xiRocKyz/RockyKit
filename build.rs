// Keep the separately locked playback build usable from an offline Cargo build.
#[cfg(all(windows, target_arch = "x86_64"))]
use libloading as _;
use std::{env, path::PathBuf, process::Command};

fn bundle_nuvio() {
    let target = env::var("TARGET").unwrap();
    if !target.starts_with("x86_64-pc-windows-") {
        return;
    }
    let root = "extras/hdr/nuvio-mpv";
    for input in ["src", "Cargo.toml", "Cargo.lock"] {
        println!("cargo:rerun-if-changed={root}/{input}");
    }
    // Use a separate target directory to avoid waiting on the parent Cargo lock.
    let output = PathBuf::from(env::var_os("OUT_DIR").unwrap()).join("nuvio");
    let mut cargo = Command::new(env::var_os("CARGO").unwrap());
    cargo
        .env_remove("CARGO_ENCODED_RUSTFLAGS")
        .env_remove("RUSTFLAGS");
    if target.ends_with("-msvc") {
        cargo.env("RUSTFLAGS", "-C link-arg=/Brepro");
    }
    let status = cargo
        .args([
            "build",
            "--release",
            "--locked",
            "--offline",
            "--manifest-path",
        ])
        .arg(format!("{root}/Cargo.toml"))
        .args(["--target", &target, "--target-dir"])
        .arg(&output)
        .status()
        .expect("build Nuvio playback support");
    assert!(status.success(), "failed to build Nuvio playback support");
    let dll = output.join(target).join("release/rockykit_nuvio.dll");
    println!("cargo:rustc-env=ROCKYKIT_NUVIO_DLL={}", dll.display());
}

// Windows can load small tray icons directly from DIBs. Keep the larger
// Explorer sizes compressed and preserve the source artwork.
fn windows_icon() -> std::io::Result<PathBuf> {
    use ico::{IconDir, IconDirEntry, ResourceType};
    use std::fs::File;
    let source = IconDir::read(File::open("assets/RockyKit.ico")?)?;
    let mut icon = IconDir::new(ResourceType::Icon);
    for entry in source.entries() {
        icon.add_entry(if entry.width() <= 64 {
            IconDirEntry::encode_as_bmp(&entry.decode()?)?
        } else {
            entry.clone()
        });
    }
    let path = PathBuf::from(env::var_os("OUT_DIR").unwrap()).join("RockyKit.ico");
    icon.write(File::create(&path)?)?;
    Ok(path)
}

fn main() {
    bundle_nuvio();
    println!("cargo:rerun-if-changed=assets/RockyKit.ico");
    slint_build::compile("ui/app.slint").expect("compile RockyKit interface");
    if std::env::var("CARGO_CFG_TARGET_OS").as_deref() == Ok("windows") {
        winresource::WindowsResource::new()
            .set_icon(
                windows_icon()
                    .expect("prepare Windows icon")
                    .to_str()
                    .expect("icon path"),
            )
            .set("ProductName", "RockyKit")
            .set("FileDescription", "RockyKit")
            .compile()
            .expect("embed Windows product resources");
    }
}
