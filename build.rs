fn main() {
    #[cfg(target_os = "windows")]
    {
        println!("cargo:rerun-if-env-changed=VULKAN_SDK");
        if let Ok(sdk) = std::env::var("VULKAN_SDK") {
            let lib = std::path::PathBuf::from(sdk).join("Lib");
            if lib.exists() {
                println!("cargo:rustc-link-search=native={}", lib.display());
            }
        }
    }
}
