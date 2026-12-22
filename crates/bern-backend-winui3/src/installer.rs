//! Windows installers `bern package` produces:
//!
//! - **MSI (default)**: a standard per-user Windows Installer package (`.msi`)
//!   built with Windows' built-in `makecab.exe` and `msi.lib` (`msi_pack.cpp`),
//!   requiring no administrator rights, no external WiX installation, and no
//!   custom self-extracting `.exe` stub.
//! - **Single-window EXE (opt-in via `installer = "exe"`)**: `setup.exe`, a
//!   Direct2D single-window installer with a separate lightweight `uninstall.exe`
//!   and LZMS-compressed resources.

use crate::glue::{architecture, visual_studio_setup};
use crate::product_name;
use bern_ir::Application;
use std::collections::BTreeMap;
use std::path::{Path, PathBuf};

pub const SETUP_CPP: &str = include_str!("../templates/installer/setup.cpp");
pub const PACK_CPP: &str = include_str!("../templates/installer/pack.cpp");
pub const MSI_PACK_CPP: &str = include_str!("../templates/installer/msi_pack.cpp");

/// Which installer format `[targets.<windows>].installer` selects.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum InstallerKind {
    /// Standard Windows Installer per-user `.msi` package (default).
    Msi,
    /// Single-window Direct2D `.exe` installer.
    Exe,
}

impl InstallerKind {
    pub fn from_config(value: Option<&str>) -> Self {
        match value {
            Some("exe") => Self::Exe,
            _ => Self::Msi,
        }
    }
}

/// The installer's texts: `{name}` is filled in when it runs. The first
/// language is the fallback.
const TEXTS: &[(&str, [&str; 14])] = &[
    (
        "en",
        [
            "{name} Setup",
            "Install",
            "Update",
            "Reinstall",
            "Installing…",
            "Installed",
            "Open",
            "Uninstall",
            "Uninstalling…",
            "Uninstalled",
            "Done",
            "Try Again",
            "Close {name} first",
            "Could not finish. Check that the disk has room.",
        ],
    ),
    (
        "zh-Hans",
        [
            "{name} 安装程序",
            "安装",
            "更新",
            "重新安装",
            "正在安装…",
            "已安装",
            "打开",
            "卸载",
            "正在卸载…",
            "已卸载",
            "完成",
            "重试",
            "请先关闭 {name}",
            "未能完成，请确认磁盘空间足够",
        ],
    ),
    (
        "zh-Hant",
        [
            "{name} 安裝程式",
            "安裝",
            "更新",
            "重新安裝",
            "正在安裝…",
            "已安裝",
            "開啟",
            "解除安裝",
            "正在解除安裝…",
            "已解除安裝",
            "完成",
            "重試",
            "請先關閉 {name}",
            "未能完成，請確認磁碟空間足夠",
        ],
    ),
    (
        "ja",
        [
            "{name} セットアップ",
            "インストール",
            "アップデート",
            "再インストール",
            "インストール中…",
            "インストールしました",
            "開く",
            "アンインストール",
            "アンインストール中…",
            "アンインストールしました",
            "完了",
            "再試行",
            "{name} を閉じてください",
            "完了できませんでした。ディスクの空き容量を確認してください",
        ],
    ),
];

/// A wide C++ string literal.
fn wide(text: &str) -> String {
    let mut out = String::from("L\"");
    for c in text.chars() {
        match c {
            '"' => out.push_str("\\\""),
            '\\' => out.push_str("\\\\"),
            '\n' => out.push_str("\\n"),
            c => out.push(c),
        }
    }
    out.push('"');
    out
}

/// The application's name in `language`, else in its default language.
fn name_in(app: &Application, language: &str) -> String {
    app.app
        .name
        .get(language)
        .or_else(|| app.app.name.get(&app.languages.default))
        .unwrap_or(&app.app.id)
        .to_string()
}

/// Who publishes the application, as installers and PE version metadata show it.
pub fn publisher(app: &Application) -> String {
    app.app
        .publisher
        .clone()
        .unwrap_or_else(|| name_in(app, &app.languages.default))
}

/// One file the installer carries: where it is staged and its path in the
/// installed folder.
pub struct Payload {
    pub source: PathBuf,
    pub path: PathBuf,
    pub size: u64,
}

/// The files in `stage`, with their sizes.
pub fn payload(files: &[(PathBuf, PathBuf)]) -> Vec<Payload> {
    files
        .iter()
        .map(|(source, path)| Payload {
            source: source.clone(),
            path: path.clone(),
            size: std::fs::metadata(source)
                .map(|metadata| metadata.len())
                .unwrap_or(0),
        })
        .collect()
}

fn windows(path: &Path) -> String {
    path.display().to_string().replace('/', "\\")
}

/// What the installer tells Windows about the files the application opens:
/// `.ext`, `folder` or `*`, each with the index of its context menu item,
/// -1 for none. Only an extension takes part in “Open with” and the default
/// apps, so the others stand here only with an item.
fn file_types(app: &Application) -> Vec<(String, i32)> {
    let mut types: Vec<(String, i32)> = Vec::new();
    let mut add = |kind: &str, menu: i32| {
        let names: Vec<String> = match kind {
            "any" => vec!["*".to_string()],
            "folder" => vec!["folder".to_string()],
            ext if ext.starts_with('.') => vec![ext.to_string()],
            kind => bern_ir::spec::file_kind_extensions(kind)
                .iter()
                .map(|ext| format!(".{ext}"))
                .collect(),
        };
        for name in names {
            let known = types
                .iter()
                .any(|(type_, item)| *type_ == name && (*item == menu || menu < 0));
            if !known && (menu >= 0 || name.starts_with('.')) {
                types.push((name, menu));
            }
        }
    };
    let mut items = 0;
    for opens in &app.app.opens {
        let menu = if opens.menu.is_empty() {
            -1
        } else {
            items += 1;
            items - 1
        };
        for kind in opens.kinds() {
            add(kind, menu);
        }
    }
    for kind in app.opened_kinds() {
        add(&kind, -1);
    }
    types
}

/// The texts of the context menu items in `language`, in the order
/// [`file_types`] counts them.
fn menu_texts<'a>(app: &'a Application, language: &str) -> Vec<&'a str> {
    app.app
        .opens
        .iter()
        .filter_map(|opens| opens.menu_text(language, &app.languages.default))
        .collect()
}

/// Safe file-name stem for shortcuts (strips characters Windows refuses).
fn shortcut_name(default_name: &str) -> String {
    default_name
        .chars()
        .filter(|c| !matches!(c, '<' | '>' | ':' | '"' | '/' | '\\' | '|' | '?' | '*'))
        .collect()
}

/// Deterministic RFC 4122 v5-shaped GUID formatted as `{XXXXXXXX-XXXX-5XXX-9XXX-XXXXXXXXXXXX}`.
fn deterministic_guid(seed: &str) -> String {
    let hi = bern_protocol::fingerprint_bytes(format!("bern-msi-hi:{seed}").as_bytes());
    let lo = bern_protocol::fingerprint_bytes(format!("bern-msi-lo:{seed}").as_bytes());
    let a = (hi >> 32) as u32;
    let b = ((hi >> 16) & 0xFFFF) as u16;
    let c = (((hi & 0x0FFF) as u16) | 0x5000) as u16;
    let d = ((((lo >> 48) & 0x3FFF) as u16) | 0x8000) as u16;
    let e = lo & 0x0000_FFFF_FFFF_FFFF;
    format!("{{{a:08X}-{b:04X}-{c:04X}-{d:04X}-{e:012X}}}")
}

/// MSI `ProductVersion` (`major.minor.patch` clamped to MSI numeric ranges).
fn msi_version(version: &str) -> String {
    let mut parts = version
        .split(['.', '-', '+'])
        .map(|part| part.parse::<u32>().unwrap_or(0));
    let major = parts.next().unwrap_or(0).min(255);
    let minor = parts.next().unwrap_or(0).min(255);
    let patch = parts.next().unwrap_or(0).min(65535);
    format!("{major}.{minor}.{patch}")
}

/// Whether the application declares any login item (`StatusItem(login_item: true)`
/// or `Switch(login_item: true)`), so uninstallers know to clear the per-user
/// `Run` / `StartupApproved\Run` entries without embedding autostart paths in
/// apps that never register one.
fn has_login_item(app: &Application) -> bool {
    if app
        .windows
        .status_item
        .as_ref()
        .is_some_and(|item| item.keyword("login_item") == Some("true"))
    {
        return true;
    }
    let mut found = false;
    app.walk(&mut |node, _| {
        if let bern_ir::Node::Element(element) = node
            && element.kind == "Switch"
            && element.keyword("login_item") == Some("true")
        {
            found = true;
        }
    });
    found
}

/// MSI `PID_TEMPLATE` platform/language string.
fn msi_template() -> &'static str {
    match architecture() {
        "arm64" => "Arm64;1033",
        "x86" => "Intel;1033",
        _ => "x64;1033",
    }
}

/// Valid MSI `short|long` filename entry.
fn msi_short_long_file(index: usize, filename: &str) -> String {
    let ext: String = Path::new(filename)
        .extension()
        .and_then(|e| e.to_str())
        .unwrap_or("")
        .chars()
        .filter(|c| c.is_ascii_alphanumeric())
        .take(3)
        .map(|c| c.to_ascii_uppercase())
        .collect();
    if ext.is_empty() {
        format!("F{index}|{filename}")
    } else {
        format!("F{index}.{ext}|{filename}")
    }
}

/// Valid MSI `short|long` directory entry.
fn msi_short_long_dir(index: usize, name: &str) -> String {
    format!("D{index}|{name}")
}

/// The base stem for Windows package artifacts of a target.
///
/// The default `windows` target keeps `{product}-{version}-windows-{arch}`;
/// custom Windows target names include the target name so multiple Windows
/// targets in one manifest do not overwrite each other in `dist/`.
pub fn artifact_stem(app: &Application, target_name: &str) -> String {
    let label = if target_name.is_empty() || target_name == "windows" {
        "windows"
    } else {
        target_name
    };
    format!(
        "{}-{}-{label}-{}",
        product_name(app),
        app.app.version,
        architecture()
    )
}

/// The MSI installer's file name for a Windows target.
pub fn msi_name(app: &Application, target_name: &str) -> String {
    format!("{}.msi", artifact_stem(app, target_name))
}

/// The single-window `.exe` installer's file name for a Windows target.
pub fn setup_name(app: &Application, target_name: &str) -> String {
    format!("{}-setup.exe", artifact_stem(app, target_name))
}

/// `payload.ddf`: MakeCAB directive file that builds `app.cab` with LZX
/// compression using Windows' built-in `makecab.exe`.
pub fn makecab_ddf(files: &[Payload]) -> String {
    let mut out = String::from(
        "; Generated by Bern. Do not edit.\r\n\
         .OPTION EXPLICIT\r\n\
         .Set CabinetNameTemplate=app.cab\r\n\
         .Set DiskDirectory1=.\r\n\
         .Set CompressionType=LZX\r\n\
         .Set CompressionMemory=21\r\n\
         .Set Cabinet=on\r\n\
         .Set Compress=on\r\n\
         .Set MaxDiskSize=0\r\n\
         .Set InfFileName=NUL\r\n\
         .Set RptFileName=NUL\r\n",
    );
    for (idx, file) in files.iter().enumerate() {
        let key = format!("F{}", idx + 1);
        out.push_str(&format!("\"{}\" {key}\r\n", windows(&file.source)));
    }
    out
}

/// `msi_spec.h`: compile-time data consumed by `msi_pack.cpp` on the build host
/// to construct the standard per-user `.msi` database.
pub fn msi_spec(app: &Application, executable: &str, files: &[Payload]) -> String {
    let default_name = name_in(app, &app.languages.default);
    let pub_name = publisher(app);
    let folder = product_name(app);
    let shortcut = shortcut_name(&default_name);
    let exe_name = format!("{executable}.exe");
    let msi_ver = msi_version(&app.app.version);
    let arch = architecture();
    let upgrade_code = deterministic_guid(&format!("upgrade:{}", app.app.bundle_id));
    let mut manifest_seed = format!("product:{}:{}:{arch}", app.app.bundle_id, app.app.version);
    for file in files {
        manifest_seed.push('|');
        manifest_seed.push_str(&windows(&file.path));
        manifest_seed.push(':');
        manifest_seed.push_str(&file.size.to_string());
    }
    let product_code = deterministic_guid(&manifest_seed);
    let package_code = deterministic_guid(&format!("package:{product_code}"));

    // Collect every unique relative subdirectory in top-down order.
    let mut dir_ids: BTreeMap<PathBuf, String> = BTreeMap::new();
    let mut dirs: Vec<(String, String, String)> = Vec::new();
    for file in files {
        if let Some(parent) = file.path.parent() {
            let mut acc = PathBuf::new();
            for comp in parent.components() {
                let name = comp.as_os_str().to_string_lossy().to_string();
                let prev = acc.clone();
                acc.push(&name);
                if !dir_ids.contains_key(&acc) {
                    let idx = dirs.len() + 1;
                    let id = format!("Dir_{idx}");
                    let parent_id = if prev.as_os_str().is_empty() {
                        "INSTALLDIR".to_string()
                    } else {
                        dir_ids[&prev].clone()
                    };
                    dir_ids.insert(acc.clone(), id.clone());
                    dirs.push((id, parent_id, msi_short_long_dir(idx, &name)));
                }
            }
        }
    }

    // Components: one per directory holding files, plus Shortcut and FileAssoc.
    struct CompRow {
        id: String,
        guid: String,
        dir: String,
        key_reg: String,
        reg_key: String,
        reg_name: String,
        reg_value: String,
        remove_dir_key: Option<String>,
    }
    let install_reg_key = format!("Software\\{}\\Install", app.app.bundle_id);
    let mut comps = vec![
        CompRow {
            id: "Comp_Root".into(),
            guid: deterministic_guid(&format!("comp:{}:root:{arch}", app.app.bundle_id)),
            dir: "INSTALLDIR".into(),
            key_reg: "RegKey_Root".into(),
            reg_key: install_reg_key.clone(),
            reg_name: "Installed".into(),
            reg_value: "#1".into(),
            remove_dir_key: Some("RmDir_Root".into()),
        },
        CompRow {
            id: "Comp_Shortcut".into(),
            guid: deterministic_guid(&format!("comp:{}:shortcut:{arch}", app.app.bundle_id)),
            dir: "ProgramMenuFolder".into(),
            key_reg: "RegKey_Shortcut".into(),
            reg_key: install_reg_key.clone(),
            reg_name: "Shortcut".into(),
            reg_value: "#1".into(),
            remove_dir_key: None,
        },
    ];
    for (dir_path, dir_id) in &dir_ids {
        let comp_id = format!("Comp_{dir_id}");
        comps.push(CompRow {
            id: comp_id.clone(),
            guid: deterministic_guid(&format!(
                "comp:{}:{}:{arch}",
                app.app.bundle_id,
                windows(dir_path)
            )),
            dir: dir_id.clone(),
            key_reg: format!("RegKey_{dir_id}"),
            reg_key: install_reg_key.clone(),
            reg_name: dir_id.clone(),
            reg_value: "#1".into(),
            remove_dir_key: Some(format!("RmDir_{dir_id}")),
        });
    }

    // Additional registry rows: InstallLocation + file associations/context menus.
    struct RegRow {
        id: String,
        key: String,
        name: Option<String>,
        value: Option<String>,
        component: String,
    }
    let mut regs = vec![RegRow {
        id: "Reg_InstallLocation".into(),
        key: install_reg_key.clone(),
        name: Some("InstallLocation".into()),
        value: Some("[INSTALLDIR]".into()),
        component: "Comp_Root".into(),
    }];

    let ftypes = file_types(app);
    let menus = menu_texts(app, &app.languages.default);
    if !ftypes.is_empty() {
        let comp_assoc = "Comp_Assoc".to_string();
        comps.push(CompRow {
            id: comp_assoc.clone(),
            guid: deterministic_guid(&format!("comp:{}:assoc:{arch}", app.app.bundle_id)),
            dir: "INSTALLDIR".into(),
            key_reg: "RegKey_Assoc".into(),
            reg_key: install_reg_key.clone(),
            reg_name: "Associations".into(),
            reg_value: "#1".into(),
            remove_dir_key: None,
        });
        let prog_id = format!("{}.file", app.app.bundle_id);
        let classes = |k: &str| format!("Software\\Classes\\{k}");
        let capabilities = format!("Software\\{}\\Capabilities", app.app.bundle_id);
        let program_ref = format!("[INSTALLDIR]{exe_name}");
        let command_ref = format!("\"{program_ref}\" \"%1\"");
        let mut r_idx = 1usize;
        let mut push_reg = |key: String, name: Option<String>, value: Option<String>| {
            regs.push(RegRow {
                id: format!("RegAssoc_{r_idx}"),
                key,
                name,
                value,
                component: comp_assoc.clone(),
            });
            r_idx += 1;
        };
        push_reg(classes(&prog_id), None, Some(default_name.clone()));
        push_reg(
            classes(&format!("{prog_id}\\DefaultIcon")),
            None,
            Some(format!("{program_ref},0")),
        );
        push_reg(
            classes(&format!("{prog_id}\\shell\\open")),
            Some("FriendlyAppName".into()),
            Some(default_name.clone()),
        );
        push_reg(
            classes(&format!("{prog_id}\\shell\\open\\command")),
            None,
            Some(command_ref.clone()),
        );
        let app_cls = classes(&format!("Applications\\{exe_name}"));
        push_reg(
            app_cls.clone(),
            Some("FriendlyAppName".into()),
            Some(default_name.clone()),
        );
        push_reg(
            format!("{app_cls}\\shell\\open\\command"),
            None,
            Some(command_ref.clone()),
        );
        push_reg(
            capabilities.clone(),
            Some("ApplicationName".into()),
            Some(default_name.clone()),
        );
        push_reg(
            capabilities.clone(),
            Some("ApplicationDescription".into()),
            Some(default_name.clone()),
        );
        push_reg(
            "Software\\RegisteredApplications".into(),
            Some(app.app.bundle_id.clone()),
            Some(capabilities.clone()),
        );
        for (ftype, menu_idx) in ftypes {
            let is_ext = ftype.starts_with('.');
            if is_ext {
                push_reg(
                    classes(&format!("{ftype}\\OpenWithProgids")),
                    Some(prog_id.clone()),
                    Some(String::new()),
                );
                push_reg(
                    format!("{app_cls}\\SupportedTypes"),
                    Some(ftype.clone()),
                    Some(String::new()),
                );
                push_reg(
                    format!("{capabilities}\\FileAssociations"),
                    Some(ftype.clone()),
                    Some(prog_id.clone()),
                );
            }
            if menu_idx >= 0
                && let Some(menu_label) = menus.get(menu_idx as usize)
            {
                let shell = if is_ext {
                    format!("SystemFileAssociations\\{ftype}\\shell")
                } else if ftype == "folder" {
                    "Directory\\shell".to_string()
                } else {
                    "*\\shell".to_string()
                };
                let item = classes(&format!("{shell}\\{}.{menu_idx}", app.app.bundle_id));
                push_reg(
                    item.clone(),
                    Some("MUIVerb".into()),
                    Some((*menu_label).to_string()),
                );
                push_reg(item.clone(), Some("Icon".into()), Some(program_ref.clone()));
                push_reg(
                    item.clone(),
                    Some("MultiSelectModel".into()),
                    Some("Player".into()),
                );
                push_reg(format!("{item}\\command"), None, Some(command_ref.clone()));
            }
        }
    }

    let mut out = String::from(
        "// Generated by Bern. Do not edit.\n#pragma once\n\n#include <cstddef>\n#include <cstdint>\n\n\
         struct MsiDir {\n    wchar_t const* id;\n    wchar_t const* parent;\n    wchar_t const* default_dir;\n};\n\n\
         struct MsiComp {\n    wchar_t const* id;\n    wchar_t const* guid;\n    wchar_t const* dir;\n    \
         wchar_t const* key_reg;\n    wchar_t const* reg_key;\n    wchar_t const* reg_name;\n    \
         wchar_t const* reg_value;\n    wchar_t const* remove_dir_key;\n};\n\n\
         struct MsiFile {\n    wchar_t const* id;\n    wchar_t const* component;\n    \
         wchar_t const* dir;\n    wchar_t const* msi_name;\n    wchar_t const* rel_path;\n    \
         uint64_t size;\n};\n\n\
         struct MsiReg {\n    wchar_t const* id;\n    wchar_t const* key;\n    \
         wchar_t const* name;\n    wchar_t const* value;\n    wchar_t const* component;\n};\n\n\
         struct MsiUi {\n    wchar_t const* setup_title;\n    wchar_t const* install_heading;\n    \
         wchar_t const* folder_label;\n    wchar_t const* browse_btn;\n    \
         wchar_t const* install_btn;\n    wchar_t const* cancel_btn;\n    \
         wchar_t const* browse_title;\n    wchar_t const* look_in;\n    \
         wchar_t const* folder_name;\n    wchar_t const* up_btn;\n    \
         wchar_t const* new_folder_btn;\n    wchar_t const* new_folder_default;\n    \
         wchar_t const* ok_btn;\n    wchar_t const* yes_btn;\n    \
         wchar_t const* no_btn;\n    wchar_t const* retry_btn;\n    \
         wchar_t const* ignore_btn;\n    wchar_t const* abort_btn;\n    \
         wchar_t const* finish_btn;\n    wchar_t const* close_btn;\n    \
         wchar_t const* remove_btn;\n    wchar_t const* progress_install;\n    \
         wchar_t const* progress_remove;\n    wchar_t const* done_install;\n    \
         wchar_t const* done_remove;\n    wchar_t const* cancel_confirm;\n    \
         wchar_t const* interrupted_heading;\n    wchar_t const* failed_heading;\n    \
         wchar_t const* already_installed;\n    wchar_t const* act_copy;\n    \
         wchar_t const* act_remove_old;\n    wchar_t const* act_shortcuts;\n    \
         wchar_t const* act_registry;\n    wchar_t const* act_remove_files;\n};\n\n",
    );

    let legacy_uninstall_key = format!(
        "Software\\Microsoft\\Windows\\CurrentVersion\\Uninstall\\{}",
        app.app.bundle_id
    );
    for (name, val) in [
        ("kDisplayName", default_name.as_str()),
        ("kPublisher", pub_name.as_str()),
        ("kMsiVersion", msi_ver.as_str()),
        ("kExecutable", exe_name.as_str()),
        ("kMsiTemplate", msi_template()),
        ("kUpgradeCode", upgrade_code.as_str()),
        ("kProductCode", product_code.as_str()),
        ("kPackageCode", package_code.as_str()),
        ("kInstallDirDefault", &msi_short_long_dir(0, &folder)),
        ("kShortcutMsiName", &format!("APP|{shortcut}")),
        ("kInstallRegKey", install_reg_key.as_str()),
        ("kLegacyUninstallKey", legacy_uninstall_key.as_str()),
    ] {
        out.push_str(&format!(
            "inline constexpr wchar_t {name}[] = {};\n",
            wide(val)
        ));
    }
    out.push_str(&format!(
        "inline constexpr bool kIs64Bit = {};\n",
        architecture() != "x86"
    ));

    let ui_texts = msi_ui_texts(&app.languages.default);
    out.push_str("\ninline constexpr MsiUi kMsiUi = {\n");
    for text in ui_texts {
        out.push_str(&format!("    {},\n", wide(text)));
    }
    out.push_str("};\n");

    out.push_str(&format!(
        "\ninline constexpr size_t kMsiDirCount = {};\ninline constexpr MsiDir kMsiDirs[] = {{\n",
        dirs.len()
    ));
    if dirs.is_empty() {
        out.push_str("    {nullptr, nullptr, nullptr},\n");
    } else {
        for (id, parent, def) in &dirs {
            out.push_str(&format!(
                "    {{{}, {}, {}}},\n",
                wide(id),
                wide(parent),
                wide(def)
            ));
        }
    }
    out.push_str("};\n\n");

    out.push_str(&format!(
        "inline constexpr size_t kMsiCompCount = {};\ninline constexpr MsiComp kMsiComps[] = {{\n",
        comps.len()
    ));
    for c in &comps {
        let rm = c
            .remove_dir_key
            .as_deref()
            .map(wide)
            .unwrap_or_else(|| "nullptr".into());
        out.push_str(&format!(
            "    {{{}, {}, {}, {}, {}, {}, {}, {rm}}},\n",
            wide(&c.id),
            wide(&c.guid),
            wide(&c.dir),
            wide(&c.key_reg),
            wide(&c.reg_key),
            wide(&c.reg_name),
            wide(&c.reg_value),
        ));
    }
    out.push_str("};\n\n");

    out.push_str(&format!(
        "inline constexpr size_t kMsiFileCount = {};\ninline constexpr MsiFile kMsiFiles[] = {{\n",
        files.len()
    ));
    if files.is_empty() {
        out.push_str("    {nullptr, nullptr, nullptr, nullptr, nullptr, 0},\n");
    } else {
        for (idx, file) in files.iter().enumerate() {
            let file_id = format!("F{}", idx + 1);
            let (comp_id, dir_id) = match file.path.parent() {
                Some(p) if !p.as_os_str().is_empty() => {
                    let dir = dir_ids[p].clone();
                    (format!("Comp_{dir}"), dir)
                }
                _ => ("Comp_Root".to_string(), "INSTALLDIR".to_string()),
            };
            let fname = file
                .path
                .file_name()
                .map(|n| n.to_string_lossy().to_string())
                .unwrap_or_else(|| file_id.clone());
            out.push_str(&format!(
                "    {{{}, {}, {}, {}, {}, {}}},\n",
                wide(&file_id),
                wide(&comp_id),
                wide(&dir_id),
                wide(&msi_short_long_file(idx + 1, &fname)),
                wide(&windows(&file.path)),
                file.size,
            ));
        }
    }
    out.push_str("};\n\n");

    out.push_str(&format!(
        "inline constexpr size_t kMsiRegCount = {};\ninline constexpr MsiReg kMsiRegs[] = {{\n",
        regs.len()
    ));
    for r in &regs {
        let name = r
            .name
            .as_deref()
            .map(wide)
            .unwrap_or_else(|| "nullptr".into());
        let value = r
            .value
            .as_deref()
            .map(wide)
            .unwrap_or_else(|| "nullptr".into());
        out.push_str(&format!(
            "    {{{}, {}, {name}, {value}, {}}},\n",
            wide(&r.id),
            wide(&r.key),
            wide(&r.component),
        ));
    }
    out.push_str("};\n");
    out
}

fn msi_ui_texts(lang: &str) -> [&'static str; 34] {
    if lang.starts_with("zh-Hant") || lang.starts_with("zh-TW") || lang.starts_with("zh-HK") {
        [
            "[ProductName] 安裝程式",
            "安裝 [ProductName]",
            "安裝目錄：",
            "瀏覽(&B)...",
            "安裝(&I)",
            "取消",
            "選擇安裝目錄",
            "尋找範圍：",
            "目錄路徑：",
            "上一層",
            "新增資料夾",
            "新增資料夾",
            "確定",
            "是(&Y)",
            "否(&N)",
            "重試(&R)",
            "忽略(&I)",
            "中止(&A)",
            "完成(&F)",
            "關閉",
            "解除安裝(&U)",
            "正在安裝 [ProductName]",
            "正在解除安裝 [ProductName]",
            "[ProductName] 安裝完成",
            "[ProductName] 已解除安裝",
            "確定要取消安裝 [ProductName] 嗎？",
            "安裝已取消",
            "安裝失敗",
            "[ProductName] 已安裝。",
            "正在複製檔案…",
            "正在移除舊版本…",
            "正在建立捷徑…",
            "正在更新登錄檔…",
            "正在移除檔案…",
        ]
    } else if lang.starts_with("zh") {
        [
            "[ProductName] 安装程序",
            "安装 [ProductName]",
            "安装目录：",
            "浏览(&B)...",
            "安装(&I)",
            "取消",
            "选择安装目录",
            "查找范围：",
            "目录路径：",
            "上一级",
            "新建文件夹",
            "新建文件夹",
            "确定",
            "是(&Y)",
            "否(&N)",
            "重试(&R)",
            "忽略(&I)",
            "中止(&A)",
            "完成(&F)",
            "关闭",
            "卸载(&U)",
            "正在安装 [ProductName]",
            "正在卸载 [ProductName]",
            "[ProductName] 安装完成",
            "[ProductName] 已卸载",
            "确定要取消安装 [ProductName] 吗？",
            "安装已取消",
            "安装失败",
            "[ProductName] 已安装。",
            "正在复制文件…",
            "正在移除旧版本…",
            "正在创建快捷方式…",
            "正在更新注册表…",
            "正在移除文件…",
        ]
    } else if lang.starts_with("ja") {
        [
            "[ProductName] セットアップ",
            "[ProductName] をインストール",
            "インストール先：",
            "参照(&B)...",
            "インストール(&I)",
            "キャンセル",
            "インストール先を選択",
            "場所：",
            "フォルダー：",
            "上へ",
            "新しいフォルダー",
            "新しいフォルダー",
            "OK",
            "はい(&Y)",
            "いいえ(&N)",
            "再試行(&R)",
            "無視(&I)",
            "中止(&A)",
            "完了(&F)",
            "閉じる",
            "アンインストール(&U)",
            "[ProductName] をインストール中",
            "[ProductName] をアンインストール中",
            "[ProductName] のインストール完了",
            "[ProductName] をアンインストールしました",
            "[ProductName] のインストールをキャンセルしますか？",
            "インストールはキャンセルされました",
            "インストールに失敗しました",
            "[ProductName] はすでにインストールされています。",
            "ファイルをコピーしています…",
            "以前のバージョンを削除しています…",
            "ショートカットを作成しています…",
            "レジストリを更新しています…",
            "ファイルを削除しています…",
        ]
    } else {
        [
            "[ProductName] Setup",
            "Install [ProductName]",
            "Install location:",
            "&Browse...",
            "&Install",
            "Cancel",
            "Choose Install Folder",
            "Look in:",
            "Folder:",
            "Up",
            "New Folder",
            "New Folder",
            "OK",
            "&Yes",
            "&No",
            "&Retry",
            "&Ignore",
            "&Abort",
            "&Finish",
            "Close",
            "&Uninstall",
            "Installing [ProductName]",
            "Uninstalling [ProductName]",
            "[ProductName] Installed",
            "[ProductName] Uninstalled",
            "Cancel [ProductName] installation?",
            "Installation Cancelled",
            "Installation Failed",
            "[ProductName] is already installed.",
            "Copying files...",
            "Removing previous version...",
            "Creating shortcuts...",
            "Updating registry...",
            "Removing files...",
        ]
    }
}

/// `package.bat` for the default MSI installer: signs the staged programs when
/// `BERN_WINDOWS_CERTIFICATE` is set, packs them into `app.cab` with Windows'
/// built-in `makecab.exe`, builds the `.msi` with `msi_pack.cpp` (`msi.lib`),
/// and signs the `.msi`.
pub fn msi_package_script(programs: &[PathBuf], staged: &Path, msi: &Path, icon: &Path) -> String {
    let programs = programs
        .iter()
        .map(|program| format!("\"{}\"", windows(program)))
        .collect::<Vec<_>>()
        .join(" ");
    format!(
        r#"@echo off
rem Generated by Bern. Do not edit.
rem Makes the Windows Installer package (.msi): signs staged programs when a
rem certificate is set, packs them into app.cab with makecab.exe, creates the
rem per-user .msi database via msi.lib, and signs it.
setlocal EnableExtensions
set "HERE=%~dp0"
set "HERE=%HERE:~0,-1%"
set "STAGED={staged}"
set "MSI={msi}"

{visual_studio}
if defined BERN_WINDOWS_CERTIFICATE (
    call :sign {programs} || goto failed
)
pushd "%HERE%"
"%SystemRoot%\System32\makecab.exe" /V1 /F "%HERE%\payload.ddf" >nul || (popd & goto failed)
popd
cl /nologo /O2 /MD /EHsc /std:c++20 /utf-8 /W3 /DUNICODE /D_UNICODE /DNOMINMAX /DWIN32_LEAN_AND_MEAN /I"%HERE%" /Fo"%HERE%\msi_pack.obj" /Fe"%HERE%\msi_pack.exe" "%HERE%\msi_pack.cpp" msi.lib version.lib || goto failed
"%HERE%\msi_pack.exe" "%MSI%" "%HERE%\app.cab" "{icon}" "%STAGED%" || goto failed
if defined BERN_WINDOWS_CERTIFICATE (
    call :sign "%MSI%" || goto failed
)
exit /b 0

rem A .pfx file with its password, or the thumbprint of a certificate in
rem the user's store; RFC 3161 timestamps keep signatures valid after the
rem certificate expires.
:sign
if exist "%BERN_WINDOWS_CERTIFICATE%" (
    signtool sign /q /fd SHA256 /tr http://timestamp.digicert.com /td SHA256 /f "%BERN_WINDOWS_CERTIFICATE%" /p "%BERN_WINDOWS_CERTIFICATE_PASSWORD%" %* || exit /b 1
) else (
    signtool sign /q /fd SHA256 /tr http://timestamp.digicert.com /td SHA256 /sha1 %BERN_WINDOWS_CERTIFICATE% %* || exit /b 1
)
exit /b 0

:no_vs
echo bern: packaging for Windows needs the Visual Studio C++ build tools ^("Desktop development with C++"^).
exit /b 1
:failed
exit /b 1
"#,
        staged = windows(staged),
        msi = windows(msi),
        icon = windows(icon),
        visual_studio = visual_studio_setup(),
    )
    .replace('\n', "\r\n")
}

/// `setup_info.h`: what the opt-in `.exe` installer installs and how it talks.
pub fn setup_info(app: &Application, executable: &str, files: &[Payload]) -> String {
    let default_name = name_in(app, &app.languages.default);
    let shortcut = shortcut_name(&default_name);
    let size: u64 = files.iter().map(|file| file.size).sum();
    let has_status_item = u8::from(has_login_item(app));
    let mut out = format!(
        "// Generated by Bern. Do not edit.\n#pragma once\n\n#include <windows.h>\n\n\
         #define BERN_HAS_STATUS_ITEM {has_status_item}\n\n\
         struct Texts {{\n    wchar_t const* language;\n    wchar_t const* name;\n    wchar_t const* title;\n    \
         wchar_t const* install;\n    wchar_t const* update;\n    wchar_t const* reinstall;\n    \
         wchar_t const* installing;\n    wchar_t const* installed;\n    wchar_t const* open;\n    \
         wchar_t const* uninstall;\n    wchar_t const* uninstalling;\n    wchar_t const* uninstalled;\n    \
         wchar_t const* done;\n    wchar_t const* retry;\n    wchar_t const* close_first;\n    \
         wchar_t const* failed;\n    wchar_t const* menus[kMenus];\n}};\n\n\
         struct FileType {{\n    wchar_t const* type;\n    int menu;\n}};\n\n"
    );
    // An array needs a length: without items it holds one empty text.
    let items = menu_texts(app, &app.languages.default).len();
    out = out.replace(
        "struct Texts {",
        &format!(
            "inline constexpr int kMenus = {};\n\nstruct Texts {{",
            items.max(1)
        ),
    );
    for (name, value) in [
        ("kKey", app.app.bundle_id.clone()),
        ("kFolder", product_name(app)),
        ("kShortcut", shortcut),
        ("kDisplayName", default_name),
        ("kExecutable", format!("{executable}.exe")),
        ("kVersion", app.app.version.clone()),
        ("kPublisher", publisher(app)),
    ] {
        out.push_str(&format!(
            "inline constexpr wchar_t {name}[] = {};\n",
            wide(&value)
        ));
    }
    out.push_str(&format!(
        "inline constexpr DWORD kSizeKB = {};\n\ninline constexpr Texts kTexts[] = {{\n",
        size.div_ceil(1024)
    ));
    for (language, texts) in TEXTS {
        let mut fields = vec![wide(language), wide(&name_in(app, language))];
        fields.extend(texts.iter().map(|text| wide(text)));
        let menus: Vec<String> = menu_texts(app, language).into_iter().map(wide).collect();
        fields.push(format!("{{{}}}", menus.join(", ")));
        out.push_str(&format!("    {{{}}},\n", fields.join(", ")));
    }
    out.push_str(
        "};\n\n// The last entry ends the list.\ninline constexpr FileType kFileTypes[] = {\n",
    );
    for (name, menu) in file_types(app) {
        out.push_str(&format!("    {{{}, {menu}}},\n", wide(&name)));
    }
    out.push_str("    {nullptr, -1},\n};\n\ninline constexpr wchar_t const* kFiles[] = {\n");
    for file in files {
        out.push_str(&format!("    {},\n", wide(&windows(&file.path))));
    }
    out.push_str("    L\"uninstall.exe\",\n};\n");
    out
}

/// A string in a resource script.
fn rc_string(text: &str) -> String {
    format!("\"{}\"", text.replace('\\', "\\\\").replace('"', "\"\""))
}

fn version_rc(
    app: &Application,
    icon: &Path,
    description: &str,
    internal_name: &str,
    original_filename: &str,
    with_payload: bool,
) -> String {
    let name = name_in(app, &app.languages.default);
    let mut parts = app
        .app
        .version
        .split(['.', '-', '+'])
        .map(|part| part.parse::<u16>().unwrap_or(0));
    let [major, minor, patch] = [(); 3].map(|_| parts.next().unwrap_or(0));
    let payload_line = if with_payload {
        "\n1001 RCDATA \"payload.bin\"\n"
    } else {
        ""
    };
    format!(
        r#"// Generated by Bern. Do not edit.
#pragma code_page(65001)
#include <winver.h>

1 ICON {icon}
// The manifest asks for no elevation: without it Windows takes a program
// called setup for an installer that needs administrator rights.
1 24 "setup.manifest"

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
            VALUE "CompanyName", {publisher}
            VALUE "FileDescription", {description}
            VALUE "FileVersion", {version}
            VALUE "InternalName", {internal_name}
            VALUE "OriginalFilename", {original_filename}
            VALUE "ProductName", {product}
            VALUE "ProductVersion", {version}
        END
    END
    BLOCK "VarFileInfo"
    BEGIN
        VALUE "Translation", 0x409, 1200
    END
END
{payload_line}"#,
        icon = rc_string(&windows(icon)),
        publisher = rc_string(&publisher(app)),
        description = rc_string(description),
        version = rc_string(&app.app.version),
        internal_name = rc_string(internal_name),
        original_filename = rc_string(original_filename),
        product = rc_string(&name),
    )
}

/// `setup.rc`: the icon, the manifest, the full version info and the packed files.
pub fn setup_rc(app: &Application, target_name: &str, icon: &Path) -> String {
    let name = name_in(app, &app.languages.default);
    version_rc(
        app,
        icon,
        &format!("{name} Setup"),
        &format!("{}-setup", app.app.id.replace('_', "-")),
        &setup_name(app, target_name),
        true,
    )
}

/// `uninstall.rc`: the icon, the manifest, and full version info (no payload).
pub fn uninstall_rc(app: &Application, icon: &Path) -> String {
    let name = name_in(app, &app.languages.default);
    version_rc(
        app,
        icon,
        &format!("{name} Uninstaller"),
        "uninstall",
        "uninstall.exe",
        false,
    )
}

pub const SETUP_MANIFEST: &str = r#"<?xml version="1.0" encoding="UTF-8" standalone="yes"?>
<assembly manifestVersion="1.0" xmlns="urn:schemas-microsoft-com:asm.v1">
  <trustInfo xmlns="urn:schemas-microsoft-com:asm.v3">
    <security>
      <requestedPrivileges>
        <requestedExecutionLevel level="asInvoker" uiAccess="false"/>
      </requestedPrivileges>
    </security>
  </trustInfo>
  <compatibility xmlns="urn:schemas-microsoft-com:compatibility.v1">
    <application>
      <supportedOS Id="{8e0f7a12-bfb3-4fe8-b9a5-48fd50a15a9a}"/>
    </application>
  </compatibility>
  <application xmlns="urn:schemas-microsoft-com:asm.v3">
    <windowsSettings>
      <dpiAware xmlns="http://schemas.microsoft.com/SMI/2005/WindowsSettings">true/pm</dpiAware>
      <dpiAwareness xmlns="http://schemas.microsoft.com/SMI/2016/WindowsSettings">PerMonitorV2</dpiAwareness>
    </windowsSettings>
  </application>
  <dependency>
    <dependentAssembly>
      <assemblyIdentity type="win32" name="Microsoft.Windows.Common-Controls" version="6.0.0.0" processorArchitecture="*" publicKeyToken="6595b64144ccf1df" language="*"/>
    </dependentAssembly>
  </dependency>
</assembly>
"#;

/// `package.bat` for the opt-in `.exe` installer: builds a lightweight
/// `uninstall.exe` (no payload) into `staged`, signs all staged programs when
/// `BERN_WINDOWS_CERTIFICATE` is set, compresses `staged`, removes the
/// temporary `uninstall.exe` from `staged` (so the portable `.zip` stays clean),
/// compiles `setup.exe` with standard debug directory metadata, and signs it.
pub fn package_script(programs: &[PathBuf], staged: &Path, setup: &Path) -> String {
    let mut all_programs = programs.to_vec();
    all_programs.push(staged.join("uninstall.exe"));
    let programs = all_programs
        .iter()
        .map(|program| format!("\"{}\"", windows(program)))
        .collect::<Vec<_>>()
        .join(" ");
    format!(
        r#"@echo off
rem Generated by Bern. Do not edit.
rem Makes the opt-in single-window installer: compiles a lightweight uninstaller,
rem signs the staged programs when a certificate is set, compresses them,
rem compiles setup.exe with them inside, and signs it.
setlocal EnableExtensions
set "HERE=%~dp0"
set "HERE=%HERE:~0,-1%"
set "STAGED={staged}"
set "SETUP={setup}"

{visual_studio}
set "BASEOPT=/nologo /O2 /Zi /EHsc /std:c++20 /utf-8 /W3 /DUNICODE /D_UNICODE /DNOMINMAX /DWIN32_LEAN_AND_MEAN"
rc /nologo /fo "%HERE%\uninstall.res" "%HERE%\uninstall.rc" || goto failed
rem Statically link the uninstaller CRT (/MT) so it does not map the app-local
rem vcruntime/msvcp DLLs in the installation directory while removing them.
cl %BASEOPT% /MT /DBERN_UNINSTALLER_ONLY /c /I"%HERE%" /Fo"%HERE%\uninstall.obj" /Fd"%HERE%\uninstall.pdb" "%HERE%\setup.cpp" || goto failed
link /nologo /DEBUG /PDB:"%HERE%\uninstall.pdb" /OUT:"%STAGED%\uninstall.exe" /SUBSYSTEM:WINDOWS /OPT:REF /OPT:ICF "%HERE%\uninstall.obj" "%HERE%\uninstall.res" user32.lib shell32.lib ole32.lib advapi32.lib uuid.lib comctl32.lib d2d1.lib dwrite.lib dwmapi.lib windowscodecs.lib || goto failed
if defined BERN_WINDOWS_CERTIFICATE (
    call :sign {programs} || goto failed
)
cl /nologo /O2 /MD /EHsc /std:c++20 /utf-8 /W3 /DUNICODE /D_UNICODE /DNOMINMAX /DWIN32_LEAN_AND_MEAN /I"%HERE%" /Fo"%HERE%\pack.obj" /Fe"%HERE%\pack.exe" "%HERE%\pack.cpp" cabinet.lib || goto failed
"%HERE%\pack.exe" "%STAGED%" "%HERE%\payload.bin" || goto failed
del /q "%STAGED%\uninstall.exe" 2>nul
rc /nologo /fo "%HERE%\setup.res" "%HERE%\setup.rc" || goto failed
cl %BASEOPT% /MT /c /I"%HERE%" /Fo"%HERE%\setup.obj" /Fd"%HERE%\setup.pdb" "%HERE%\setup.cpp" || goto failed
link /nologo /DEBUG /PDB:"%HERE%\setup.pdb" /OUT:"%SETUP%" /SUBSYSTEM:WINDOWS /OPT:REF /OPT:ICF "%HERE%\setup.obj" "%HERE%\setup.res" user32.lib shell32.lib ole32.lib advapi32.lib uuid.lib comctl32.lib d2d1.lib dwrite.lib dwmapi.lib windowscodecs.lib cabinet.lib || goto failed
if defined BERN_WINDOWS_CERTIFICATE (
    call :sign "%SETUP%" || goto failed
)
exit /b 0

rem A .pfx file with its password, or the thumbprint of a certificate in
rem the user's store; RFC 3161 timestamps keep signatures valid after the
rem certificate expires.
:sign
if exist "%BERN_WINDOWS_CERTIFICATE%" (
    signtool sign /q /fd SHA256 /tr http://timestamp.digicert.com /td SHA256 /f "%BERN_WINDOWS_CERTIFICATE%" /p "%BERN_WINDOWS_CERTIFICATE_PASSWORD%" %* || exit /b 1
) else (
    signtool sign /q /fd SHA256 /tr http://timestamp.digicert.com /td SHA256 /sha1 %BERN_WINDOWS_CERTIFICATE% %* || exit /b 1
)
exit /b 0

:no_vs
echo bern: packaging for Windows needs the Visual Studio C++ build tools ^("Desktop development with C++"^).
exit /b 1
:failed
exit /b 1
"#,
        setup = windows(setup),
        staged = windows(staged),
        visual_studio = visual_studio_setup(),
    )
    .replace('\n', "\r\n")
}

#[cfg(test)]
mod tests {
    use super::*;

    fn hello() -> Application {
        let manifest = Path::new(env!("CARGO_MANIFEST_DIR")).join("../../examples/hello/Bern.toml");
        let config = bern_compiler::config::load(&manifest).unwrap();
        bern_compiler::compile(&config).unwrap().app
    }

    #[test]
    fn default_installer_is_msi_and_opt_in_is_exe() {
        assert_eq!(InstallerKind::from_config(None), InstallerKind::Msi);
        assert_eq!(InstallerKind::from_config(Some("msi")), InstallerKind::Msi);
        assert_eq!(InstallerKind::from_config(Some("exe")), InstallerKind::Exe);
    }

    #[test]
    fn msi_spec_and_ddf_cover_nested_dirs_guids_and_signing() {
        let app = hello();
        let files = vec![
            Payload {
                source: PathBuf::from(r"C:\stage\Hello\hello.exe"),
                path: PathBuf::from("hello.exe"),
                size: 3000,
            },
            Payload {
                source: PathBuf::from(r"C:\stage\Hello\bin\hello.exe"),
                path: PathBuf::from("bin/hello.exe"),
                size: 2000,
            },
        ];
        let spec = msi_spec(&app, "hello", &files);
        for expected in [
            r#"kExecutable[] = L"hello.exe";"#,
            r#"kInstallDirDefault[] = L"D0|Hello";"#,
            r#"kInstallRegKey[] = L"Software\\dev.bern.hello\\Install";"#,
            r#"kLegacyUninstallKey[] = L"Software\\Microsoft\\Windows\\CurrentVersion\\Uninstall\\dev.bern.hello";"#,
            r#"kMsiUi = {"#,
            r#"L"Dir_1", L"INSTALLDIR", L"D1|bin""#,
            r#"L"F1", L"Comp_Root", L"INSTALLDIR", L"F1.EXE|hello.exe", L"hello.exe", 3000"#,
            r#"L"F2", L"Comp_Dir_1", L"Dir_1", L"F2.EXE|hello.exe", L"bin\\hello.exe", 2000"#,
            "kUpgradeCode",
            "kProductCode",
            "kPackageCode",
        ] {
            assert!(spec.contains(expected), "missing `{expected}` in\n{spec}");
        }
        // UpgradeCode is stable across builds; ProductCode changes with files.
        let spec2 = msi_spec(&app, "hello", &files[..1]);
        let line_of = |text: &str, key: &str| {
            text.lines()
                .find(|l| l.contains(key))
                .expect(key)
                .to_string()
        };
        assert_eq!(
            line_of(&spec, "kUpgradeCode"),
            line_of(&spec2, "kUpgradeCode")
        );
        assert_ne!(
            line_of(&spec, "kProductCode"),
            line_of(&spec2, "kProductCode")
        );

        let ddf = makecab_ddf(&files);
        assert!(ddf.contains(".Set CompressionType=LZX"));
        assert!(ddf.contains(r#""C:\stage\Hello\hello.exe" F1"#));
        assert!(ddf.contains(r#""C:\stage\Hello\bin\hello.exe" F2"#));

        let script = msi_package_script(
            &[PathBuf::from(r"C:\stage\Hello\hello.exe")],
            Path::new(r"C:\stage\Hello"),
            Path::new(r"C:\dist\Hello.msi"),
            Path::new(r"C:\out\app\app.ico"),
        );
        let signed = script.find("call :sign \"C:\\stage").unwrap();
        let cab = script.find(r#"System32\makecab.exe""#).unwrap();
        let msi = script.find(r#"msi_pack.exe" "%MSI%""#).unwrap();
        let msi_signed = script.find("call :sign \"%MSI%\"").unwrap();
        assert!(signed < cab && cab < msi && msi < msi_signed, "{script}");
        assert!(script.contains("msi.lib version.lib"), "{script}");
        assert!(script.contains(r#""%STAGED%""#), "{script}");
        assert!(msi_name(&app, "windows").ends_with(".msi"));
        assert!(
            msi_name(&app, "windows").contains("-windows-"),
            "default target keeps existing MSI naming"
        );
        assert!(
            msi_name(&app, "windows-win11").contains("-windows-win11-"),
            "custom Windows target name disambiguates MSI artifacts"
        );
        assert!(
            setup_name(&app, "windows-win10").contains("-windows-win10-"),
            "custom Windows target name disambiguates setup.exe artifacts"
        );
    }

    #[test]
    fn the_installer_carries_every_file_and_speaks_four_languages() {
        let app = hello();
        let files = vec![
            Payload {
                source: PathBuf::from(r"C:\stage\Hello\hello.exe"),
                path: PathBuf::from("hello.exe"),
                size: 3000,
            },
            Payload {
                source: PathBuf::from(r"C:\stage\Hello\bin\hello.exe"),
                path: PathBuf::from("bin/hello.exe"),
                size: 2000,
            },
        ];
        let info = setup_info(&app, "hello", &files);
        for expected in [
            "BERN_HAS_STATUS_ITEM 0",
            r#"kKey[] = L"dev.bern.hello";"#,
            r#"kFolder[] = L"Hello";"#,
            r#"kExecutable[] = L"hello.exe";"#,
            "kSizeKB = 5;",
            r#"L"hello.exe","#,
            r#"L"bin\\hello.exe","#,
            r#"L"uninstall.exe","#,
            r#"L"zh-Hans", L"你好""#,
            r#"L"ja", L"Hello""#,
        ] {
            assert!(info.contains(expected), "missing `{expected}` in\n{info}");
        }
        // English comes first: the fallback for other languages.
        let first = info.find("L\"en\"").unwrap();
        assert!(info.find("L\"zh-Hans\"").unwrap() > first);

        let script = setup_rc(&app, "windows", Path::new(r"C:\out\app\app.ico"));
        let custom_script = setup_rc(&app, "windows-win11", Path::new(r"C:\out\app\app.ico"));
        assert!(custom_script.contains("-windows-win11-"));
        assert!(
            script.contains(r#"1 ICON "C:\\out\\app\\app.ico""#),
            "{script}"
        );
        assert!(script.contains(r#"1001 RCDATA "payload.bin""#));
        assert!(script.contains(r#"1 24 "setup.manifest""#));
        assert!(script.contains(r#"VALUE "InternalName""#));
        assert!(script.contains(r#"VALUE "OriginalFilename""#));
        assert!(SETUP_MANIFEST.contains(r#"level="asInvoker""#));

        let uninst = uninstall_rc(&app, Path::new(r"C:\out\app\app.ico"));
        assert!(!uninst.contains("payload.bin"));
        assert!(uninst.contains(r#"VALUE "OriginalFilename", "uninstall.exe""#));
    }

    #[test]
    fn every_language_has_every_text() {
        let fields = TEXTS[0].1.len();
        assert!(TEXTS.iter().all(|(_, texts)| texts.len() == fields));
        let header = setup_info(&hello(), "hello", &[]);
        // Each text in `Texts`, with the language and the name before them.
        assert_eq!(
            header.matches("wchar_t const* ").count(),
            fields + 2 + 3,
            "and the menus, a file type and kFiles"
        );
    }

    #[test]
    fn the_installer_knows_what_the_application_opens() {
        let opens = |files: &str, menu: &str| bern_ir::OpensDef {
            files: files.to_string(),
            menu: [("en".to_string(), menu.to_string())]
                .into_iter()
                .filter(|_| !menu.is_empty())
                .collect(),
        };
        let mut app = hello();
        app.languages.default = "en".to_string();
        let plain = setup_info(&app, "hello", &[]);
        assert!(plain.contains("kMenus = 1;"), "{plain}");
        assert!(
            plain.contains("kFileTypes[] = {\n    {nullptr, -1},"),
            "{plain}"
        );
        app.app.opens = vec![
            opens("audio folder", "Play"),
            opens(".lrc", ""),
            opens("any", "Inspect"),
        ];
        let info = setup_info(&app, "hello", &[]);
        for expected in [
            "kMenus = 2;",
            r#"{L".mp3", 0},"#,
            r#"{L"folder", 0},"#,
            r#"{L".lrc", -1},"#,
            r#"{L"*", 1},"#,
            r#"{L"Play", L"Inspect"}},"#,
        ] {
            assert!(info.contains(expected), "{expected} in {info}");
        }
    }

    #[test]
    fn the_files_are_compressed_after_they_are_signed() {
        let script = package_script(
            &[PathBuf::from(r"C:\stage\Hello\hello.exe")],
            Path::new(r"C:\stage\Hello"),
            Path::new(r"C:\dist\Hello-setup.exe"),
        );
        let signed = script.find("call :sign \"C:\\stage").unwrap();
        let packed = script.find(r#"pack.exe" "%STAGED%""#).unwrap();
        let compiled = script.find(r#"rc /nologo /fo "%HERE%\setup.res""#).unwrap();
        assert!(signed < packed && packed < compiled, "{script}");
    }

    #[test]
    fn signing_stays_in_the_environment() {
        let script = package_script(
            &[PathBuf::from(r"C:\stage\Hello\hello.exe")],
            Path::new(r"C:\stage\Hello"),
            Path::new(r"C:\dist\Hello-setup.exe"),
        );
        assert!(script.contains("if defined BERN_WINDOWS_CERTIFICATE"));
        assert!(script.contains(r#"call :sign "C:\stage\Hello\hello.exe""#));
        assert!(script.contains("%BERN_WINDOWS_CERTIFICATE_PASSWORD%"));
        assert!(script.contains("\r\n"), "CRLF lines");
    }

    #[test]
    fn setup_cpp_avoids_process_snapshot_and_temp_handover() {
        assert!(!SETUP_CPP.contains("CreateToolhelp32Snapshot"));
        assert!(!SETUP_CPP.contains("OpenProcess"));
        assert!(!SETUP_CPP.contains("ShellExecuteExW"));
        assert!(!SETUP_CPP.contains("GetTempPathW"));
        // Uninstaller must link /MT so it never locks the app-local CRT DLLs
        // inside the installation directory while deleting them.
        let script = package_script(
            &[PathBuf::from(r"C:\stage\Hello\hello.exe")],
            Path::new(r"C:\stage\Hello"),
            Path::new(r"C:\dist\Hello-setup.exe"),
        );
        assert!(
            script.contains("cl %BASEOPT% /MT /DBERN_UNINSTALLER_ONLY"),
            "{script}"
        );
        assert!(MSI_PACK_CPP.contains("UnpublishProduct"));
        assert!(MSI_PACK_CPP.contains("CREATE TABLE `Error`"));
        assert!(MSI_PACK_CPP.contains("CREATE TABLE `MsiFileHash`"));
        assert!(MSI_PACK_CPP.contains("CREATE TABLE `RemoveRegistry`"));
        assert!(MSI_PACK_CPP.contains("CREATE TABLE `AppSearch`"));
        assert!(MSI_PACK_CPP.contains("CREATE TABLE `RegLocator`"));
        assert!(MSI_PACK_CPP.contains("CREATE TABLE `Dialog`"));
        assert!(MSI_PACK_CPP.contains("CREATE TABLE `Control`"));
        assert!(MSI_PACK_CPP.contains("CREATE TABLE `ControlEvent`"));
        assert!(MSI_PACK_CPP.contains("CREATE TABLE `ControlCondition`"));
        assert!(MSI_PACK_CPP.contains("CREATE TABLE `EventMapping`"));
        assert!(MSI_PACK_CPP.contains("CREATE TABLE `TextStyle`"));
        assert!(MSI_PACK_CPP.contains("CREATE TABLE `UIText`"));
        assert!(MSI_PACK_CPP.contains("CREATE TABLE `ActionText`"));
        assert!(MSI_PACK_CPP.contains("CREATE TABLE `Binary`"));
        assert!(MSI_PACK_CPP.contains("kInstallRegKey"));
        assert!(MSI_PACK_CPP.contains("kLegacyUninstallKey"));
        assert!(MSI_PACK_CPP.contains("RmLegacyUninstaller"));
        assert!(MSI_PACK_CPP.contains("InstallDirDlg"));
        assert!(MSI_PACK_CPP.contains("BrowseDlg"));
        assert!(MSI_PACK_CPP.contains("ErrorDlg"));
        assert!(MSI_PACK_CPP.contains("SetTargetPath"));
        assert!(MSI_PACK_CPP.contains("OLDPRODUCTS;INSTALLDIR"));
        assert!(!MSI_PACK_CPP.contains(r#"L"LIMITUI""#));
        assert!(MSI_PACK_CPP.contains("MSIFASTINSTALL"));
        assert!(MSI_PACK_CPP.contains("GetFileVersionInfoW"));
        assert!(MSI_PACK_CPP.contains("MsiGetFileHashW"));
        // RemoveRegistry must only remove the legacy exe-installer Uninstall
        // key, never user-enabled login/autostart keys.
        assert!(!MSI_PACK_CPP.contains("StartupApproved"));
        assert!(!MSI_PACK_CPP.contains(r"CurrentVersion\\Run"));
        assert!(MSI_PACK_CPP.contains("kIs64Bit ? 256 : 0"));
    }
}
