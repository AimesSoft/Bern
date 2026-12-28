//! What the tests of UIKit-based Apple targets share.

use bern_backend_swiftui::MINIMUM_IOS;
use bern_target_api::GeneratedFile;
use std::path::{Path, PathBuf};
use std::process::Command;

pub mod cache;

/// Recursively collect every `.swift` file under `<sources>/Generated` in
/// deterministic path order.
#[allow(dead_code)]
pub fn generated_swift_files(sources: &Path) -> Vec<PathBuf> {
    let generated_dir = sources.join("Generated");
    assert!(
        generated_dir.is_dir(),
        "expected split generated Swift directory at {}",
        generated_dir.display()
    );
    let mut files = Vec::new();
    collect_swift_files(&generated_dir, &mut files);
    files.sort();
    assert!(
        !files.is_empty(),
        "expected generated .swift files under {}",
        generated_dir.display()
    );
    files
}

fn collect_swift_files(dir: &Path, out: &mut Vec<PathBuf>) {
    let mut entries: Vec<PathBuf> = std::fs::read_dir(dir)
        .unwrap()
        .map(|entry| entry.unwrap().path())
        .collect();
    entries.sort();
    for path in entries {
        if path.is_dir() {
            collect_swift_files(&path, out);
        } else if path.extension().and_then(|ext| ext.to_str()) == Some("swift") {
            out.push(path);
        }
    }
}

/// Read and concatenate all split `.swift` files under `<sources>/Generated`
/// sorted by path.
#[allow(dead_code)]
pub fn read_generated_swift(sources: &Path) -> String {
    generated_swift_files(sources)
        .into_iter()
        .map(|path| std::fs::read_to_string(path).unwrap())
        .collect::<Vec<_>>()
        .join("\n")
}

/// Concatenate all split `.swift` files under `<sources_dir>/Generated` from a
/// `generate(...)` file list, sorted by path.
#[allow(dead_code)]
pub fn collect_generated_swift(files: &[GeneratedFile], sources_dir: &str) -> String {
    let prefix = Path::new(sources_dir).join("Generated");
    let mut matched: Vec<&GeneratedFile> = files
        .iter()
        .filter(|file| {
            file.path.starts_with(&prefix)
                && file.path.extension().and_then(|ext| ext.to_str()) == Some("swift")
        })
        .collect();
    matched.sort_by(|a, b| a.path.cmp(&b.path));
    assert!(
        !matched.is_empty(),
        "expected generated .swift files under {}",
        prefix.display()
    );
    matched
        .into_iter()
        .map(|file| String::from_utf8_lossy(&file.contents))
        .collect::<Vec<_>>()
        .join("\n")
}

/// Compile the iOS Swift generated into `output`, when the simulator SDK is
/// installed. An app of both front ends has one in `Sources` for iOS 16 and
/// one in `Sources17` for iOS 17 and later, and each is compiled for its own
/// earliest system, which is what notices a call the older one lacks.
#[allow(dead_code)]
pub fn check_ios(root: &Path, output: &Path) {
    let sources = output.join("Sources");
    let header = sources.join("bern.h");
    if output.join("Sources17").is_dir() {
        check_front_end(
            root,
            &sources,
            &header,
            ("iphonesimulator", "ios", "16.0"),
            &["BernCompat16.swift", "BernLaunch16.swift"],
        );
        check_front_end(
            root,
            &output.join("Sources17"),
            &header,
            ("iphonesimulator", "ios", MINIMUM_IOS),
            &["BernEntry17.swift"],
        );
    } else {
        check_front_end(
            root,
            &sources,
            &header,
            ("iphonesimulator", "ios", MINIMUM_IOS),
            &[],
        );
    }
}

/// Compile a front end as far as the compiler's own checks go, which is
/// further than type-checking: it decides, for example, whether a stored
/// property is initialized.
#[allow(dead_code)]
pub fn check_front_end(
    root: &Path,
    sources: &Path,
    header: &Path,
    (sdk, platform, minimum): (&str, &str, &str),
    extra: &[&str],
) {
    if !Command::new("xcrun")
        .args(["--sdk", sdk, "--show-sdk-path"])
        .output()
        .is_ok_and(|o| o.status.success())
    {
        eprintln!("no {sdk} SDK; skipping the check");
        return;
    }
    let architecture = if std::env::consts::ARCH == "x86_64" {
        "x86_64"
    } else {
        "arm64"
    };
    let mut command = Command::new("xcrun");
    command
        .args([
            "--sdk",
            sdk,
            "swiftc",
            "-wmo",
            "-emit-sil",
            "-o",
            "/dev/null",
        ])
        .args(["-swift-version", "6", "-parse-as-library"])
        .arg("-target")
        .arg(format!(
            "{architecture}-apple-{platform}{minimum}-simulator"
        ))
        .arg("-module-cache-path")
        .arg(cache::module_cache(root))
        .arg("-import-objc-header")
        .arg(header);
    for file in [
        "BernRuntime.swift",
        "BernMedia.swift",
        "BernStyle.swift",
        "BernUIKit.swift",
    ]
    .iter()
    .chain(extra)
    {
        command.arg(sources.join(file));
    }
    for file in generated_swift_files(sources) {
        command.arg(file);
    }
    let result = command.output().unwrap();
    assert!(
        result.status.success(),
        "swiftc rejected the front end for {platform} {minimum}:\n{}",
        String::from_utf8_lossy(&result.stderr)
    );
}
