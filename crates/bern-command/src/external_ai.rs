//! Handoff helpers for connecting an external AI assistant to the running
//! application through its build-generated `SKILL.md`.
//!
//! When a target enables `channels = ["ipc"]`, Bern generates a
//! `skills/<program>/SKILL.md` beside the application (or inside the desktop
//! bundle) documenting the companion CLI and every command, query, state field
//! and UI action of this build. Generated glue registers the application's
//! metadata here before constructing the engine, so application code can ask
//! whether a local skill file is available, locate its absolute path, and
//! produce a localized prompt to copy into any external AI assistant.

use crate::platform;
use bern_protocol::CommandError;
use std::path::{Component, Path, PathBuf};
use std::sync::RwLock;

/// Static metadata registered by generated glue before the engine starts.
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct AppInfo {
    /// Executable / skill folder stem (`app.app.id.replace('_', "-")`).
    pub program: &'static str,
    /// Fallback display name for the application.
    pub default_name: &'static str,
    /// Configured default BCP 47 language tag from `Bern.toml`.
    pub default_language: &'static str,
    /// Localized display names as `(bcp47_tag, name)` pairs.
    pub names: &'static [(&'static str, &'static str)],
    /// Whether this target enabled the `ipc` control channel.
    pub ipc_enabled: bool,
}

static APP_INFO: RwLock<Option<AppInfo>> = RwLock::new(None);

/// Register the running application's metadata. Generated glue calls this
/// before constructing the engine.
pub fn install(info: AppInfo) {
    *APP_INFO.write().unwrap_or_else(|e| e.into_inner()) = Some(info);
}

fn current_info() -> Option<AppInfo> {
    APP_INFO.read().unwrap_or_else(|e| e.into_inner()).clone()
}

/// Whether this running build exposes a local `SKILL.md` on disk that an
/// external AI assistant can read to control the application.
pub fn available() -> bool {
    skill_path().is_some()
}

/// Absolute path to this build's generated `SKILL.md`, if the target enabled
/// the `ipc` control channel and the skill file exists beside the running
/// application on disk.
///
/// Mobile sandboxes, static web bundles, and targets built without
/// `channels = ["ipc"]` return `None`.
pub fn skill_path() -> Option<PathBuf> {
    let info = current_info()?;
    if !info.ipc_enabled || info.program.is_empty() {
        return None;
    }
    #[cfg(target_arch = "wasm32")]
    {
        None
    }
    #[cfg(not(target_arch = "wasm32"))]
    {
        let exe = std::env::current_exe().ok()?;
        resolve_skill_path_from(&exe, info.program)
    }
}

/// Return a localized prompt telling an external AI assistant where to read
/// this application's `SKILL.md` to learn how to control it.
///
/// The prompt follows [`platform::ui_language`], falling back to the
/// application's configured default language and then English. Returns `None`
/// when [`skill_path`] is `None`.
pub fn prompt() -> Option<String> {
    let ui_lang = platform::ui_language();
    prompt_for(&ui_lang)
}

/// Like [`prompt`], formatted for an explicit BCP 47 language tag (such as
/// `"zh-Hans"`, `"zh-Hant"`, `"en"`, `"ja"`, `"ko"`, `"de"`, `"fr"`, `"es"`,
/// `"pt"`, or `"ru"`).
///
/// When `language` is empty, falls back to the application's configured
/// default language and then English.
pub fn prompt_for(language: &str) -> Option<String> {
    let info = current_info()?;
    let path = skill_path()?;
    let chosen = effective_language(language, info.default_language);
    let app_name = resolve_app_name(&info, chosen);
    let ipc_dir = custom_ipc_dir();
    Some(render_prompt(chosen, app_name, &path, ipc_dir.as_deref()))
}

/// Copy the localized external-AI handoff prompt for the current UI language
/// to the system clipboard, returning the copied prompt text.
///
/// Fails with `skill_unavailable` when no local `SKILL.md` is available for
/// this build, or propagates clipboard errors from [`platform::copy_text`].
pub fn copy_prompt() -> Result<String, CommandError> {
    let ui_lang = platform::ui_language();
    copy_prompt_for(&ui_lang)
}

/// Like [`copy_prompt`], using an explicit BCP 47 language tag.
pub fn copy_prompt_for(language: &str) -> Result<String, CommandError> {
    let text = prompt_for(language).ok_or_else(|| {
        CommandError::new(
            "skill_unavailable",
            "no local SKILL.md is available for this build",
        )
    })?;
    platform::copy_text(&text)?;
    Ok(text)
}

#[cfg(not(target_arch = "wasm32"))]
fn custom_ipc_dir() -> Option<String> {
    std::env::var("BERN_IPC_DIR")
        .ok()
        .map(|v| v.trim().to_owned())
        .filter(|v| !v.is_empty())
}

#[cfg(target_arch = "wasm32")]
fn custom_ipc_dir() -> Option<String> {
    None
}

#[cfg(not(target_arch = "wasm32"))]
fn resolve_skill_path_from(exe: &Path, program: &str) -> Option<PathBuf> {
    let exe_dir = exe.parent()?;
    let rel_skill = Path::new("skills").join(program).join("SKILL.md");

    // 1. Desktop app bundle resources (e.g. macOS `.app/Contents/Resources/skills/<program>/SKILL.md`),
    //    self-contained alongside `Contents/Helpers/<program>`.
    // 2. Installed / portable root beside the binary (Windows `.msi`/`.zip`, Linux `.deb`/`.tar.gz`).
    // 3. Development build output or `web_ui` host (`<output>/<Product>/<exe>` or `<output>/bin/<host>`).
    // 4. Ejected Cargo desktop build (`target/{debug,release}/<exe>` beside root `skills/`).
    let candidates = [
        exe_dir.join("..").join("Resources").join(&rel_skill),
        exe_dir.join(&rel_skill),
        exe_dir.join("..").join(&rel_skill),
        exe_dir.join("..").join("..").join(&rel_skill),
    ];

    for candidate in candidates {
        if candidate.is_file() {
            return Some(clean_absolute_path(&candidate));
        }
    }
    None
}

#[cfg(not(target_arch = "wasm32"))]
fn clean_absolute_path(path: &Path) -> PathBuf {
    let resolved = std::fs::canonicalize(path).unwrap_or_else(|_| normalize_lexical(path));
    strip_windows_verbatim_prefix(resolved)
}

#[cfg(not(target_arch = "wasm32"))]
fn normalize_lexical(path: &Path) -> PathBuf {
    let mut out = PathBuf::new();
    for component in path.components() {
        match component {
            Component::CurDir => {}
            Component::ParentDir => match out.components().next_back() {
                Some(Component::Normal(_)) => {
                    out.pop();
                }
                Some(Component::RootDir | Component::Prefix(_)) => {}
                Some(Component::ParentDir | Component::CurDir) | None => {
                    out.push(component.as_os_str());
                }
            },
            other => out.push(other.as_os_str()),
        }
    }
    out
}

#[cfg(not(target_arch = "wasm32"))]
fn strip_windows_verbatim_prefix(path: PathBuf) -> PathBuf {
    #[cfg(windows)]
    {
        let raw = path.to_string_lossy();
        if let Some(unc) = raw.strip_prefix(r"\\?\UNC\") {
            return PathBuf::from(format!(r"\\{unc}"));
        }
        if let Some(stripped) = raw.strip_prefix(r"\\?\") {
            return PathBuf::from(stripped);
        }
    }
    path
}

fn effective_language<'a>(requested: &'a str, default_language: &'a str) -> &'a str {
    let requested = requested.trim();
    if !requested.is_empty() {
        return requested;
    }
    let default_language = default_language.trim();
    if !default_language.is_empty() {
        return default_language;
    }
    "en"
}

fn normalized_tag(tag: &str) -> String {
    tag.trim().replace('_', "-").to_ascii_lowercase()
}

fn resolve_app_name<'a>(info: &'a AppInfo, language: &str) -> &'a str {
    let requested = normalized_tag(language);
    if !requested.is_empty()
        && let Some((_, name)) = info
            .names
            .iter()
            .find(|(tag, name)| !name.trim().is_empty() && normalized_tag(tag) == requested)
    {
        return name.trim();
    }
    let primary = primary_subtag(language);
    if primary == "zh" {
        let wanted_script = classify_locale(language);
        if let Some((_, name)) = info.names.iter().find(|(tag, name)| {
            !name.trim().is_empty()
                && primary_subtag(tag) == "zh"
                && classify_locale(tag) == wanted_script
        }) {
            return name.trim();
        }
    }
    if !primary.is_empty()
        && let Some((_, name)) = info.names.iter().find(|(tag, name)| {
            !name.trim().is_empty() && primary_subtag(tag).eq_ignore_ascii_case(&primary)
        })
    {
        return name.trim();
    }
    if !info.default_name.trim().is_empty() {
        info.default_name.trim()
    } else {
        info.program
    }
}

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
enum PromptLocale {
    ZhHans,
    ZhHant,
    En,
    Ja,
    Ko,
    De,
    Fr,
    Es,
    Pt,
    Ru,
}

fn primary_subtag(tag: &str) -> String {
    tag.trim()
        .split(['-', '_'])
        .next()
        .unwrap_or("")
        .to_ascii_lowercase()
}

fn classify_locale(tag: &str) -> PromptLocale {
    let parts: Vec<String> = tag
        .trim()
        .split(['-', '_'])
        .filter(|part| !part.is_empty())
        .map(|part| part.to_ascii_lowercase())
        .collect();
    let Some(first) = parts.first().map(String::as_str) else {
        return PromptLocale::En;
    };
    match first {
        "zh" => {
            if parts
                .iter()
                .skip(1)
                .any(|sub| matches!(sub.as_str(), "hant" | "tw" | "hk" | "mo"))
            {
                PromptLocale::ZhHant
            } else {
                PromptLocale::ZhHans
            }
        }
        "ja" => PromptLocale::Ja,
        "ko" => PromptLocale::Ko,
        "de" => PromptLocale::De,
        "fr" => PromptLocale::Fr,
        "es" => PromptLocale::Es,
        "pt" => PromptLocale::Pt,
        "ru" => PromptLocale::Ru,
        _ => PromptLocale::En,
    }
}

fn render_prompt(
    language: &str,
    app_name: &str,
    skill_path: &Path,
    ipc_dir: Option<&str>,
) -> String {
    let path = skill_path.display();
    let mut text = match classify_locale(language) {
        PromptLocale::ZhHans => format!(
            "请先阅读以下路径的技能说明文件，了解如何通过配套命令行控制当前正在运行的「{app_name}」：\n`{path}`\n\n该文件包含此版本对应的 CLI 路径以及全部可用的命令、查询、状态字段与界面操作说明。阅读完成后，即可按其中的说明协助我查看状态或操作该软件。"
        ),
        PromptLocale::ZhHant => format!(
            "請先閱讀以下路徑的技能說明檔案，了解如何透過配套命令列控制目前正在執行的「{app_name}」：\n`{path}`\n\n該檔案包含此版本對應的 CLI 路徑以及全部可用的命令、查詢、狀態欄位與介面操作說明。閱讀完成後，即可依其中的說明協助我查看狀態或操作該軟體。"
        ),
        PromptLocale::En => format!(
            "Please read the skill file at the following path first to learn how to control the running \"{app_name}\" application via its companion CLI:\n`{path}`\n\nThis file documents the CLI path for this build along with every available command, query, state field, and UI action. Once you have read it, follow its instructions to inspect or operate the app for me."
        ),
        PromptLocale::Ja => format!(
            "現在実行中の「{app_name}」を付属 CLI から操作する方法を確認するため、まず以下のパスのスキルファイルを読んでください：\n`{path}`\n\nこのファイルには、このビルドに対応する CLI のパスと、利用可能なすべてのコマンド・クエリ・状態フィールド・UI 操作が記載されています。内容を確認したら、記載された手順に従ってアプリの状態確認や操作を行ってください。"
        ),
        PromptLocale::Ko => format!(
            "현재 실행 중인 \"{app_name}\"을(를) 동봉된 CLI로 제어하는 방법을 확인하려면 먼저 다음 경로의 스킬 파일을 읽어 주세요:\n`{path}`\n\n이 파일에는 이 빌드에 해당하는 CLI 경로와 사용 가능한 모든 명령, 쿼리, 상태 필드 및 UI 동작이 정리되어 있습니다. 내용을 읽은 뒤 안내에 따라 앱 상태를 확인하거나 제어해 주세요."
        ),
        PromptLocale::De => format!(
            "Bitte lies zuerst die Skill-Datei unter dem folgenden Pfad, um zu erfahren, wie sich die laufende Anwendung „{app_name}“ über ihre zugehörige CLI steuern lässt:\n`{path}`\n\nDiese Datei enthält den CLI-Pfad für diesen Build sowie alle verfügbaren Befehle, Abfragen, Zustandsfelder und UI-Aktionen. Sobald du sie gelesen hast, folge den Anweisungen dort, um die Anwendung für mich zu prüfen oder zu steuern."
        ),
        PromptLocale::Fr => format!(
            "Veuillez d'abord lire le fichier de compétence à l'emplacement suivant afin de savoir comment contrôler l'application « {app_name} » en cours d'exécution via son outil CLI associé :\n`{path}`\n\nCe fichier indique le chemin de la CLI pour cette version ainsi que l'ensemble des commandes, requêtes, champs d'état et actions d'interface disponibles. Une fois lu, suivez ses instructions pour inspecter ou piloter l'application."
        ),
        PromptLocale::Es => format!(
            "Lee primero el archivo de habilidades en la siguiente ruta para saber cómo controlar la aplicación \"{app_name}\" en ejecución mediante su CLI complementaria:\n`{path}`\n\nEste archivo documenta la ruta de la CLI para esta compilación junto con todos los comandos, consultas, campos de estado y acciones de interfaz disponibles. Cuando termines de leerlo, sigue sus instrucciones para inspeccionar u operar la aplicación por mí."
        ),
        PromptLocale::Pt => format!(
            "Leia primeiro o arquivo de habilidades no caminho abaixo para saber como controlar o aplicativo \"{app_name}\" em execução por meio da sua CLI complementar:\n`{path}`\n\nEste arquivo documenta o caminho da CLI desta compilação, além de todos os comandos, consultas, campos de estado e ações de interface disponíveis. Depois de lê-lo, siga as instruções dele para inspecionar ou operar o aplicativo para mim."
        ),
        PromptLocale::Ru => format!(
            "Пожалуйста, сначала прочитайте файл навыка по следующему пути, чтобы узнать, как управлять запущенным приложением «{app_name}» через его сопутствующую CLI:\n`{path}`\n\nВ этом файле указан путь к CLI для этой сборки, а также все доступные команды, запросы, поля состояния и действия интерфейса. После прочтения следуйте приведённым там инструкциям для проверки состояния или управления приложением."
        ),
    };

    if let Some(dir) = ipc_dir {
        let extra = match classify_locale(language) {
            PromptLocale::ZhHans => {
                format!(
                    "\n\n当前实例使用了自定义 IPC 目录，调用 CLI 时请设置环境变量：`BERN_IPC_DIR={dir}`"
                )
            }
            PromptLocale::ZhHant => {
                format!(
                    "\n\n目前執行個體使用了自訂 IPC 目錄，呼叫 CLI 時請設定環境變數：`BERN_IPC_DIR={dir}`"
                )
            }
            PromptLocale::En => {
                format!(
                    "\n\nThis instance uses a custom IPC directory; set `BERN_IPC_DIR={dir}` when invoking the CLI."
                )
            }
            PromptLocale::Ja => {
                format!(
                    "\n\nこのインスタンスはカスタム IPC ディレクトリを使用しているため、CLI 実行時は `BERN_IPC_DIR={dir}` を設定してください。"
                )
            }
            PromptLocale::Ko => {
                format!(
                    "\n\n이 인스턴스는 사용자 지정 IPC 디렉터리를 사용하므로 CLI 호출 시 `BERN_IPC_DIR={dir}` 환경 변수를 설정해 주세요."
                )
            }
            PromptLocale::De => {
                format!(
                    "\n\nDiese Instanz verwendet ein benutzerdefiniertes IPC-Verzeichnis; setze beim Aufruf der CLI `BERN_IPC_DIR={dir}`."
                )
            }
            PromptLocale::Fr => {
                format!(
                    "\n\nCette instance utilise un répertoire IPC personnalisé ; définissez `BERN_IPC_DIR={dir}` lors de l'appel à la CLI."
                )
            }
            PromptLocale::Es => {
                format!(
                    "\n\nEsta instancia utiliza un directorio IPC personalizado; define `BERN_IPC_DIR={dir}` al invocar la CLI."
                )
            }
            PromptLocale::Pt => {
                format!(
                    "\n\nEsta instância usa um diretório IPC personalizado; defina `BERN_IPC_DIR={dir}` ao executar a CLI."
                )
            }
            PromptLocale::Ru => {
                format!(
                    "\n\nЭтот экземпляр использует пользовательский каталог IPC; при запуске CLI задайте `BERN_IPC_DIR={dir}`."
                )
            }
        };
        text.push_str(&extra);
    }

    text
}

#[cfg(all(test, not(target_arch = "wasm32")))]
mod tests {
    use super::*;
    use std::fs;
    use std::sync::atomic::{AtomicU64, Ordering};

    static COUNTER: AtomicU64 = AtomicU64::new(1);

    fn temp_dir(name: &str) -> PathBuf {
        let dir = std::env::temp_dir().join(format!(
            "bern-external-ai-{name}-{}-{}",
            std::process::id(),
            COUNTER.fetch_add(1, Ordering::Relaxed)
        ));
        let _ = fs::remove_dir_all(&dir);
        fs::create_dir_all(&dir).expect("create temp dir");
        dir
    }

    #[test]
    fn resolves_macos_bundle_skill_path() {
        let root = temp_dir("macos-bundle");
        let exe = root.join("Sample.app/Contents/MacOS/Sample");
        let skill = root.join("Sample.app/Contents/Resources/skills/sample-app/SKILL.md");
        fs::create_dir_all(exe.parent().unwrap()).unwrap();
        fs::create_dir_all(skill.parent().unwrap()).unwrap();
        fs::write(&exe, b"").unwrap();
        fs::write(&skill, "# Sample\n").unwrap();

        let found = resolve_skill_path_from(&exe, "sample-app").expect("bundle skill found");
        assert_eq!(found, clean_absolute_path(&skill));

        let _ = fs::remove_dir_all(&root);
    }

    #[test]
    fn resolves_installed_and_dev_skill_paths() {
        let installed_root = temp_dir("installed");
        let installed_exe = installed_root.join("sample-app");
        let installed_skill = installed_root.join("skills/sample-app/SKILL.md");
        fs::create_dir_all(installed_skill.parent().unwrap()).unwrap();
        fs::write(&installed_exe, b"").unwrap();
        fs::write(&installed_skill, "# Sample\n").unwrap();
        assert_eq!(
            resolve_skill_path_from(&installed_exe, "sample-app"),
            Some(clean_absolute_path(&installed_skill))
        );
        let _ = fs::remove_dir_all(&installed_root);

        let dev_root = temp_dir("dev");
        let dev_exe = dev_root.join("Sample/sample-app");
        let dev_skill = dev_root.join("skills/sample-app/SKILL.md");
        fs::create_dir_all(dev_exe.parent().unwrap()).unwrap();
        fs::create_dir_all(dev_skill.parent().unwrap()).unwrap();
        fs::write(&dev_exe, b"").unwrap();
        fs::write(&dev_skill, "# Sample\n").unwrap();
        assert_eq!(
            resolve_skill_path_from(&dev_exe, "sample-app"),
            Some(clean_absolute_path(&dev_skill))
        );
        let _ = fs::remove_dir_all(&dev_root);
    }

    #[test]
    fn renders_multilingual_prompts_and_falls_back_cleanly() {
        let path = Path::new("/opt/example/skills/demo/SKILL.md");

        let zh_hans = render_prompt("zh-Hans", "示例应用", path, None);
        assert!(zh_hans.contains("「示例应用」"));
        assert!(zh_hans.contains("`/opt/example/skills/demo/SKILL.md`"));

        let zh_hant = render_prompt("zh-TW", "範例應用", path, None);
        assert!(zh_hant.contains("請先閱讀"));
        assert!(zh_hant.contains("範例應用"));

        let en = render_prompt("en-US", "Demo App", path, None);
        assert!(en.contains("\"Demo App\""));
        assert!(en.contains("`/opt/example/skills/demo/SKILL.md`"));

        let ja = render_prompt("ja", "デモアプリ", path, None);
        assert!(ja.contains("スキルファイル"));

        let ko = render_prompt("ko-KR", "데모 앱", path, None);
        assert!(ko.contains("스킬 파일"));

        let fallback = render_prompt("sv-SE", "Demo App", path, Some("/tmp/custom-ipc"));
        assert!(fallback.contains("Please read the skill file"));
        assert!(fallback.contains("BERN_IPC_DIR=/tmp/custom-ipc"));
    }

    #[test]
    fn resolves_localized_app_name_with_fallback() {
        let info = AppInfo {
            program: "demo-app",
            default_name: "Demo App",
            default_language: "en",
            names: &[
                ("en", "Demo App"),
                ("zh-Hans", "示例应用"),
                ("zh-Hant", "範例應用"),
            ],
            ipc_enabled: true,
        };
        assert_eq!(resolve_app_name(&info, "zh-Hans"), "示例应用");
        assert_eq!(resolve_app_name(&info, "zh_CN"), "示例应用");
        assert_eq!(resolve_app_name(&info, "zh-TW"), "範例應用");
        assert_eq!(resolve_app_name(&info, "zh_HK"), "範例應用");
        assert_eq!(resolve_app_name(&info, "en-GB"), "Demo App");
        assert_eq!(resolve_app_name(&info, "ja"), "Demo App");
    }
}
