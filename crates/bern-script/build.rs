use std::env;
use std::path::Path;

fn main() {
    println!("cargo:rerun-if-env-changed=CARGO_FEATURE_QUICKJS");
    println!("cargo:rerun-if-changed=src/qjs_bridge.c");
    println!("cargo:rerun-if-changed=vendor/quickjs-ng");

    if env::var_os("CARGO_FEATURE_QUICKJS").is_none() {
        return;
    }

    let vendor_dir = Path::new("vendor/quickjs-ng");
    let target_os = env::var("CARGO_CFG_TARGET_OS").unwrap_or_default();

    let mut build = cc::Build::new();
    build
        .include(vendor_dir)
        .file(vendor_dir.join("quickjs.c"))
        .file(vendor_dir.join("libregexp.c"))
        .file(vendor_dir.join("libunicode.c"))
        .file(vendor_dir.join("dtoa.c"))
        .file("src/qjs_bridge.c")
        .define("_GNU_SOURCE", None)
        .warnings(false);

    if env::var("PROFILE").as_deref() == Ok("release") {
        build.define("NDEBUG", None);
    }

    if target_os == "windows" {
        build.define("WIN32_LEAN_AND_MEAN", None);
        if build.get_compiler().is_like_msvc() {
            build.flag("/std:c11").flag("/experimental:c11atomics");
        } else {
            build.flag("-std=c11");
        }
    } else {
        build.flag("-std=c11");
    }

    if env::var_os("CARGO_FEATURE_SANDBOX").is_some() {
        build.define("BERN_AGENT_SANDBOX", None);
    }
    build.compile("bern_quickjs_ng");
}
