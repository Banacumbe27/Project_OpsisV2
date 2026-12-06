fn main() {
    if std::env::var("CARGO_CFG_TARGET_OS").as_deref() == Ok("macos") {
        let output = std::process::Command::new("xcrun")
            .args(["clang", "--print-runtime-dir"])
            .output()
            .expect("Could not locate the Apple Clang runtime");
        assert!(output.status.success(), "Could not locate the Apple Clang runtime");
        let runtime = String::from_utf8(output.stdout).expect("Invalid Clang runtime path");
        println!("cargo:rustc-link-search=native={}", runtime.trim());
        println!("cargo:rustc-link-lib=static=clang_rt.osx");
    }
    tauri_build::build()
}
