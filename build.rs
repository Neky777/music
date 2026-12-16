use std::{env, process::Command};
fn main() {
    let out = env::var("OUT_DIR").unwrap();
    let obj = format!("{out}/bridge.o");
    println!("cargo:rerun-if-changed=native/bridge.m");
    println!("cargo:rerun-if-changed=tests/window/contrast.m");
    let mut clang = Command::new("clang");
    if env::var_os("CARGO_FEATURE_WINDOW_TEST").is_some() {
        clang
            .arg("-DBETWEEN_WINDOW_TEST")
            .arg("-include")
            .arg("QuartzCore/QuartzCore.h");
    }
    assert!(
        clang
            .args([
                "-fobjc-arc",
                "-fblocks",
                "-mmacosx-version-min=14.0",
                "-O2",
                "-c",
                "native/bridge.m",
                "-o",
                &obj
            ])
            .status()
            .unwrap()
            .success()
    );
    assert!(
        Command::new("ar")
            .args(["rcs", &format!("{out}/libbetween.a"), &obj])
            .status()
            .unwrap()
            .success()
    );
    println!("cargo:rustc-link-search=native={out}");
    println!("cargo:rustc-link-lib=static=between");
    for name in [
        "AppKit",
        "Foundation",
        "AVFoundation",
        "Security",
        "MediaPlayer",
        "CoreMedia",
        "CoreAudio",
        "UniformTypeIdentifiers",
    ] {
        println!("cargo:rustc-link-lib=framework={name}");
    }
}
