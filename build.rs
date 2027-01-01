fn main() {
    day_build::generate_resources().expect("day-build: resource codegen");
    if std::env::var_os("CARGO_FEATURE_GTK").is_some() {
        build_gtk_dev_resources();
    }
}

/// `cargo run --features gtk` bypasses `day launch`, which normally builds
/// the GResource containing app assets and piece web pages. Supply that small
/// resource in dev builds so the Lottie player can load its page and JSON.
fn build_gtk_dev_resources() {
    use std::{fs, path::PathBuf, process::Command};

    let out = PathBuf::from(std::env::var_os("OUT_DIR").expect("OUT_DIR"));
    let stage = out.join("gtk-dev-assets");
    let animations = stage.join("animations");
    let web = stage.join("day-piece-lottie");
    fs::create_dir_all(&animations).expect("create GTK animation assets");
    fs::create_dir_all(&web).expect("create GTK Lottie page assets");

    let manifest =
        PathBuf::from(std::env::var_os("CARGO_MANIFEST_DIR").expect("CARGO_MANIFEST_DIR"));
    let mut files = Vec::new();
    for name in ["duck_intro.json", "duck_login.json", "duck_password.json"] {
        let source = manifest.join("resource/assets/animations").join(name);
        println!("cargo:rerun-if-changed={}", source.display());
        fs::copy(&source, animations.join(name)).expect("copy GTK animation");
        files.push(format!("animations/{name}"));
    }

    let cargo_home = std::env::var_os("CARGO_HOME")
        .map(PathBuf::from)
        .or_else(|| std::env::var_os("HOME").map(|home| PathBuf::from(home).join(".cargo")))
        .expect("Cargo home for GTK Lottie assets");
    let registry = cargo_home.join("registry/src");
    let lottie_web = fs::read_dir(&registry)
        .expect("Cargo registry source directory")
        .filter_map(Result::ok)
        .map(|entry| entry.path().join("day-piece-lottie-0.5.2/web"))
        .find(|path| path.join("index.html").is_file())
        .expect("day-piece-lottie 0.5.2 web assets in Cargo registry");
    for name in ["index.html", "lottie.min.js"] {
        let source = lottie_web.join(name);
        println!("cargo:rerun-if-changed={}", source.display());
        fs::copy(&source, web.join(name)).expect("copy GTK Lottie web asset");
        files.push(format!("day-piece-lottie/{name}"));
    }

    let xml = out.join("gtk-dev-assets.xml");
    let contents = format!(
        "<gresources><gresource prefix=\"/day/assets\">{}</gresource></gresources>",
        files
            .iter()
            .map(|name| format!("<file>{name}</file>"))
            .collect::<String>()
    );
    fs::write(&xml, contents).expect("write GTK GResource manifest");
    let blob = out.join("openschool-dev.gresource");
    let status = Command::new("glib-compile-resources")
        .arg(&xml)
        .arg("--sourcedir")
        .arg(&stage)
        .arg("--target")
        .arg(&blob)
        .status()
        .expect("run glib-compile-resources");
    assert!(status.success(), "compile GTK dev GResource");
    println!(
        "cargo:rustc-env=OPENSCHOOL_DEV_GRESOURCE={}",
        blob.display()
    );
}
