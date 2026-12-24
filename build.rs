//! Embeds `assets/icons/komma.ico` into the Windows executable resource table
//! (File Explorer, Taskbar, Alt-Tab, and window icon) with zero external crate deps.

fn main() {
    println!("cargo:rerun-if-changed=assets/icons/komma.ico");

    if std::env::var("CARGO_CFG_TARGET_OS").as_deref() != Ok("windows") {
        return;
    }

    // Give the Windows main thread an 8 MB stack (matching macOS/Linux defaults) so deep
    // GPUI element trees in debug builds never overflow the tiny 1 MB Windows default stack.
    println!("cargo:rustc-link-arg=/STACK:8388608");

    // Ensure `vulkan-1.lib` is always on the linker search path (even in shells where
    // `VULKAN_SDK` wasn't added to `LIB`, like VS 2022 Developer Command Prompt).
    if let Some(vk_lib) = find_vulkan_lib_dir() {
        println!("cargo:rustc-link-search=native={}", vk_lib.display());
    }

    let manifest_dir = std::path::PathBuf::from(std::env::var("CARGO_MANIFEST_DIR").unwrap());
    let ico_path = manifest_dir.join("assets").join("icons").join("komma.ico");
    if !ico_path.exists() {
        return;
    }

    let out_dir = std::path::PathBuf::from(std::env::var("OUT_DIR").unwrap());
    let rc_path = out_dir.join("komma.rc");
    let res_path = out_dir.join("komma.res");

    let ico_escaped = ico_path.to_string_lossy().replace('\\', "\\\\");
    let rc_contents = format!(
        r#"1 ICON "{ico_escaped}"

1 VERSIONINFO
FILEVERSION 0,1,0,0
PRODUCTVERSION 0,1,0,0
FILEFLAGSMASK 0x3fL
FILEFLAGS 0x0L
FILEOS 0x40004L
FILETYPE 0x1L
FILESUBTYPE 0x0L
BEGIN
    BLOCK "StringFileInfo"
    BEGIN
        BLOCK "040904B0"
        BEGIN
            VALUE "FileDescription", "Komma\0"
            VALUE "ProductName", "Komma\0"
            VALUE "InternalName", "Komma\0"
            VALUE "OriginalFilename", "komma.exe\0"
            VALUE "FileVersion", "0.1.0\0"
            VALUE "ProductVersion", "0.1.0\0"
        END
    END
    BLOCK "VarFileInfo"
    BEGIN
        VALUE "Translation", 0x0409, 1200
    END
END
"#
    );
    if std::fs::write(&rc_path, rc_contents).is_err() {
        return;
    }

    let Some(rc_exe) = find_rc_exe() else {
        println!("cargo:warning=Windows SDK rc.exe not found; skipping komma.ico embedding");
        return;
    };

    let status = std::process::Command::new(rc_exe)
        .arg("/nologo")
        .arg("/fo")
        .arg(&res_path)
        .arg(&rc_path)
        .status();

    if let Ok(s) = status {
        if s.success() && res_path.exists() {
            println!("cargo:rustc-link-arg-bin=komma={}", res_path.display());
        }
    }
}

fn find_rc_exe() -> Option<std::path::PathBuf> {
    // 1. Check PATH first
    if std::process::Command::new("rc.exe")
        .arg("/?")
        .stdout(std::process::Stdio::null())
        .stderr(std::process::Stdio::null())
        .status()
        .is_ok()
    {
        return Some(std::path::PathBuf::from("rc.exe"));
    }

    // 2. Check standard Windows 10/11 SDK locations
    let arch = if std::env::var("CARGO_CFG_TARGET_ARCH").as_deref() == Ok("aarch64") {
        "arm64"
    } else {
        "x64"
    };
    let pf86 = std::env::var("ProgramFiles(x86)")
        .unwrap_or_else(|_| r"C:\Program Files (x86)".to_string());
    let kits_bin = std::path::PathBuf::from(pf86)
        .join("Windows Kits")
        .join("10")
        .join("bin");
    let mut versions: Vec<std::path::PathBuf> = std::fs::read_dir(&kits_bin)
        .ok()?
        .flatten()
        .map(|e| e.path())
        .filter(|p| p.is_dir())
        .collect();
    versions.sort();
    for ver in versions.into_iter().rev() {
        let candidate = ver.join(arch).join("rc.exe");
        if candidate.exists() {
            return Some(candidate);
        }
    }
    None
}

fn find_vulkan_lib_dir() -> Option<std::path::PathBuf> {
    if let Ok(sdk) = std::env::var("VULKAN_SDK") {
        let lib = std::path::PathBuf::from(sdk).join("Lib");
        if lib.join("vulkan-1.lib").exists() {
            return Some(lib);
        }
    }
    let root = std::path::PathBuf::from(r"C:\VulkanSDK");
    let mut versions: Vec<std::path::PathBuf> = std::fs::read_dir(&root)
        .ok()?
        .flatten()
        .map(|e| e.path())
        .filter(|p| p.is_dir())
        .collect();
    versions.sort();
    for ver in versions.into_iter().rev() {
        let lib = ver.join("Lib");
        if lib.join("vulkan-1.lib").exists() {
            return Some(lib);
        }
    }
    None
}
