use std::env;
use std::fs;
use std::path::{Path, PathBuf};

fn main() {
    // Cargo must re-run this script when the version (or icon) changes, otherwise
    // the embedded Windows resource would still carry the old version.
    println!("cargo:rerun-if-changed=Cargo.toml");
    println!("cargo:rerun-if-changed=build.rs");
    println!("cargo:rerun-if-changed=brand/workspace.ico");

    let manifest_dir = PathBuf::from(env::var("CARGO_MANIFEST_DIR").expect("CARGO_MANIFEST_DIR"));
    let out_dir = PathBuf::from(env::var("OUT_DIR").expect("OUT_DIR"));
    let version = env::var("CARGO_PKG_VERSION").expect("CARGO_PKG_VERSION");
    let quad = version_quad(&version);

    let icon = manifest_dir.join("brand").join("workspace.ico");
    let icon_line = if icon.is_file() {
        format!("1 ICON \"{}\"\n", rc_escape_path(&icon))
    } else {
        println!("cargo:warning=brand/workspace.ico is missing; building without a custom icon");
        String::new()
    };

    let rc = format!(
        r#"{icon_line}
1 VERSIONINFO
FILEVERSION {quad}
PRODUCTVERSION {quad}
FILEFLAGSMASK 0x3fL
FILEFLAGS 0x0L
FILEOS 0x40004L
FILETYPE 0x1L
FILESUBTYPE 0x0L
BEGIN
    BLOCK "StringFileInfo"
    BEGIN
        BLOCK "040904b0"
        BEGIN
            VALUE "CompanyName", "AbidArt80"
            VALUE "FileDescription", "Workspace - local-first Markdown studio"
            VALUE "FileVersion", "{version}"
            VALUE "InternalName", "workspace"
            VALUE "LegalCopyright", "Copyright (c) 2026 AbidArt80"
            VALUE "OriginalFilename", "Workspace.exe"
            VALUE "ProductName", "Workspace"
            VALUE "ProductVersion", "{version}"
        END
    END
    BLOCK "VarFileInfo"
    BEGIN
        VALUE "Translation", 0x409, 1200
    END
END
"#
    );

    let rc_path = out_dir.join("workspace.rc");
    fs::write(&rc_path, rc).expect("write Windows version resource");

    embed_resource::compile(&rc_path, embed_resource::NONE)
        .manifest_optional()
        .expect("embed Windows version resource");

    slint_build::compile("ui/main.slint").expect("compile Slint UI");
}

/// Turn `1.2.3-beta.4` into the four-part `1,2,3,0` form required by VERSIONINFO.
fn version_quad(version: &str) -> String {
    let mut parts = version
        .split(['-', '+'])
        .next()
        .unwrap_or(version)
        .split('.')
        .map(|part| part.parse::<u16>().unwrap_or(0));
    format!(
        "{},{},{},{}",
        parts.next().unwrap_or(0),
        parts.next().unwrap_or(0),
        parts.next().unwrap_or(0),
        parts.next().unwrap_or(0)
    )
}

fn rc_escape_path(path: &Path) -> String {
    path.to_string_lossy().replace('\\', "\\\\")
}
