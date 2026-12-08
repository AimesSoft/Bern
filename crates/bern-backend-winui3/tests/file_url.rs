//! Windows `file:` URLs decode percent-encoded UTF-8 bytes rather than passing
//! through `PathCreateFromUrlW`, which maps each `%XX` byte to a wide code unit
//! and corrupts non-ASCII user or directory names.

#[test]
fn winui_runtime_decodes_utf8_file_urls_without_path_create_from_url() {
    let base = include_str!("../templates/cpp/bern_base.cpp");
    assert!(
        !base.contains("PathCreateFromUrlW"),
        "bern_base.cpp must not call PathCreateFromUrlW, which breaks percent-encoded UTF-8 paths"
    );
    assert!(
        base.contains("PercentDecodeBytes"),
        "Host::FilePath must percent-decode raw UTF-8 bytes before converting to UTF-16"
    );
    assert!(
        base.contains("MultiByteToWideChar(CP_UTF8, MB_ERR_INVALID_CHARS"),
        "Host::FilePath must convert decoded UTF-8 bytes strictly to UTF-16"
    );
    assert!(
        base.contains("if (auto path = Host::FilePath(url))"),
        "Media::Stream::Load must reuse Host::FilePath for local file URLs"
    );
}
