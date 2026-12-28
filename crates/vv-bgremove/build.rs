fn main() {
    #[cfg(target_os = "macos")]
    {
        // Prebuilt ONNX Runtime CoreML objects use `@available` checks which
        // reference `___isPlatformVersionAtLeast` from Apple's clang runtime.
        if let Ok(out) = std::process::Command::new("clang")
            .arg("--print-resource-dir")
            .output()
            && out.status.success()
        {
            let dir = String::from_utf8_lossy(&out.stdout).trim().to_owned();
            let darwin_lib = std::path::Path::new(&dir).join("lib").join("darwin");
            if darwin_lib.join("libclang_rt.osx.a").is_file() {
                println!("cargo:rustc-link-search=native={}", darwin_lib.display());
                println!("cargo:rustc-link-lib=static=clang_rt.osx");
            }
        }
    }
}
