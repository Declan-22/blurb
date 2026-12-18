fn main() {
    #[cfg(target_os = "windows")]
    {
        // Give the Windows main thread an 8 MB stack (default is 1 MB, which debug GPUI layouts can overflow).
        println!("cargo:rustc-link-arg=/STACK:8388608");
        println!("cargo:rerun-if-env-changed=VULKAN_SDK");
        if let Ok(sdk) = std::env::var("VULKAN_SDK") {
            let lib = std::path::PathBuf::from(sdk).join("Lib");
            if lib.exists() {
                println!("cargo:rustc-link-search=native={}", lib.display());
            }
        }
    }
}
