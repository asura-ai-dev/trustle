use std::{path::Path, process::Command};
fn watch_sources(path: &Path) {
    if path.is_dir() {
        for entry in path.read_dir().unwrap() {
            watch_sources(&entry.unwrap().path());
        }
    } else {
        println!("cargo:rerun-if-changed={}", path.display());
    }
}
fn main() {
    let web = Path::new("../../web");
    // The directory also lets Cargo notice new source files.
    println!("cargo:rerun-if-changed=../../web/src");
    watch_sources(&web.join("src"));
    for file in [
        "tsconfig.json",
        "index.html",
        "locale.js",
        "../examples/login-lock-buggy.en.trustle",
        "package.json",
        "package-lock.json",
        "vite.config.ts",
        "vite.living.ts",
        "living.html",
        "../examples/login-lock-buggy.trustle",
    ] {
        println!("cargo:rerun-if-changed=../../web/{file}");
    }
    let npm = |args: &[&str]| {
        let bin = if cfg!(windows) { "npm.cmd" } else { "npm" };
        assert!(
            Command::new(bin)
                .args(args)
                .current_dir(web)
                .status()
                .expect("Web UI のビルドに npm が必要です")
                .success(),
            "Web UI のビルドに失敗しました"
        )
    };
    if !web.join("node_modules/.bin/vite").exists() {
        npm(&["ci", "--no-audit", "--no-fund"])
    }
    npm(&["run", "build"]);
}
