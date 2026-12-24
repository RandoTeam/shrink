//! Линковка статических image-библиотек (шаг 12.1 плана).
//!
//! Артефакты собираются `native/scripts/build-image-libs.sh` в
//! `native/prebuilt/android/<abi>/image-libs` и `native/host/image-libs`.
//! Если каталог/библиотеки отсутствуют, сборка продолжается без линковки
//! (`cfg(has_image_libs)` выключен) — безопасные обёртки честно вернут `None`.
//! Android ABI определяются по `CARGO_CFG_TARGET_ARCH`; aom берётся из
//! `native/build/android/<abi>/prefix` (его собирает `build-android.sh`).

use std::env;
use std::path::PathBuf;

fn main() {
    println!("cargo:rerun-if-changed=build.rs");
    println!("cargo:rustc-check-cfg=cfg(has_image_libs)");

    let manifest = PathBuf::from(env::var("CARGO_MANIFEST_DIR").expect("CARGO_MANIFEST_DIR"));
    let root = manifest.join("../../..");
    let target_os = env::var("CARGO_CFG_TARGET_OS").unwrap_or_default();
    let target_arch = env::var("CARGO_CFG_TARGET_ARCH").unwrap_or_default();
    let is_android = target_os == "android";

    let (lib_dir, aom_dir) = if is_android {
        let abi = match target_arch.as_str() {
            "aarch64" => "arm64-v8a",
            "x86_64" => "x86_64",
            other => {
                println!(
                    "cargo:warning=shrink-native: ABI {other} не поддерживается (image-libs: arm64-v8a/x86_64)"
                );
                return;
            }
        };
        (
            root.join("native/prebuilt/android")
                .join(abi)
                .join("image-libs/lib"),
            root.join("native/build/android")
                .join(abi)
                .join("prefix/lib"),
        )
    } else {
        let dir = root.join("native/host/image-libs/lib");
        (dir.clone(), dir)
    };

    let required = [
        "libheif.a",
        "libde265.a",
        "libavif.a",
        "libuhdr.a",
        "libraw.a",
        "libjpeg.a",
        "libaom.a",
    ];
    let missing: Vec<&str> = required
        .iter()
        .copied()
        .filter(|name| {
            if *name == "libaom.a" {
                !aom_dir.join(name).exists() && !lib_dir.join(name).exists()
            } else {
                !lib_dir.join(name).exists()
            }
        })
        .collect();
    if !missing.is_empty() {
        println!(
            "cargo:warning=shrink-native: image-libs не найдены (lib={}, aom={}; нет {:?}) — сборка без нативной линковки",
            lib_dir.display(),
            aom_dir.display(),
            missing
        );
        return;
    }

    println!("cargo:rerun-if-changed={}", lib_dir.display());
    println!("cargo:rustc-link-search=native={}", lib_dir.display());
    if aom_dir != lib_dir {
        println!("cargo:rustc-link-search=native={}", aom_dir.display());
    }
    // Порядок важен для статической линковки: сначала библиотеки, ссылающиеся на другие.
    for lib in ["heif", "avif", "uhdr", "raw", "de265", "jpeg", "aom"] {
        println!("cargo:rustc-link-lib=static={lib}");
    }
    println!("cargo:rustc-link-lib=dylib=m");
    if is_android {
        println!("cargo:rustc-link-lib=dylib=c++_shared");
    } else {
        println!("cargo:rustc-link-lib=dylib=stdc++");
    }
    println!("cargo:rustc-cfg=has_image_libs");
}
