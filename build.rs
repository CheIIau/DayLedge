use std::path::PathBuf;

fn main() {
    println!("cargo:rerun-if-changed=icons/icon.ico");

    #[cfg(target_os = "windows")]
    {
        let manifest_dir = PathBuf::from(std::env::var("CARGO_MANIFEST_DIR").unwrap());
        let out_dir = PathBuf::from(std::env::var("OUT_DIR").unwrap());
        let version = std::env::var("CARGO_PKG_VERSION").unwrap();
        let mut parts = version
            .split('.')
            .map(|part| part.parse::<u16>().unwrap_or(0));
        let major = parts.next().unwrap_or(0);
        let minor = parts.next().unwrap_or(0);
        let patch = parts.next().unwrap_or(0);
        let build = parts.next().unwrap_or(0);
        let icon = manifest_dir
            .join("icons")
            .join("icon.ico")
            .to_string_lossy()
            .replace('\\', "/");

        let rc = format!(
            r#"
1 ICON "{icon}"
1 VERSIONINFO
 FILEVERSION {major},{minor},{patch},{build}
 PRODUCTVERSION {major},{minor},{patch},{build}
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
            VALUE "CompanyName", "DayLedge"
            VALUE "FileDescription", "DayLedge"
            VALUE "FileVersion", "{version}"
            VALUE "InternalName", "DayLedge"
            VALUE "LegalCopyright", "GPL-3.0-only"
            VALUE "OriginalFilename", "DayLedge.exe"
            VALUE "ProductName", "DayLedge"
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
        let rc_path = out_dir.join("dayledge.rc");
        std::fs::write(&rc_path, rc).expect("write Windows resource file");
        embed_resource::compile(&rc_path, embed_resource::NONE)
            .manifest_optional()
            .expect("compile Windows resources");
    }
}
