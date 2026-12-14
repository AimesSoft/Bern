fn main() {
    #[cfg(windows)]
    embed_windows_resources();
}

#[cfg(windows)]
fn embed_windows_resources() {
    use std::path::PathBuf;

    println!("cargo:rerun-if-changed=windows/bern.manifest");
    println!("cargo:rerun-if-env-changed=CARGO_PKG_VERSION");

    let version = std::env::var("CARGO_PKG_VERSION").unwrap_or_else(|_| "0.0.0".to_string());
    let mut parts = version
        .split(['.', '-', '+'])
        .map(|part| part.parse::<u16>().unwrap_or(0));
    let [major, minor, patch] = [(); 3].map(|_| parts.next().unwrap_or(0));

    let manifest = PathBuf::from(std::env::var("CARGO_MANIFEST_DIR").unwrap())
        .join("windows")
        .join("bern.manifest");
    let manifest_rc = manifest.display().to_string().replace('\\', "\\\\");

    let out_dir = PathBuf::from(std::env::var("OUT_DIR").unwrap());
    let rc_path = out_dir.join("bern.rc");
    let rc = format!(
        r#"#pragma code_page(65001)
#include <winver.h>

1 24 "{manifest_rc}"

1 VERSIONINFO
FILEVERSION {major},{minor},{patch},0
PRODUCTVERSION {major},{minor},{patch},0
FILEOS VOS_NT_WINDOWS32
FILETYPE VFT_APP
BEGIN
    BLOCK "StringFileInfo"
    BEGIN
        BLOCK "040904B0"
        BEGIN
            VALUE "CompanyName", "AimesSoft"
            VALUE "FileDescription", "Bern CLI"
            VALUE "FileVersion", "{version}"
            VALUE "InternalName", "bern"
            VALUE "OriginalFilename", "bern.exe"
            VALUE "ProductName", "Bern"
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
    std::fs::write(&rc_path, rc).expect("write bern.rc");
    embed_resource::compile(&rc_path, embed_resource::NONE)
        .manifest_optional()
        .expect("compile bern.rc");
}
