//! Builds the Samsung Scalable Codec (SSC) encoder (BSD-3-Clause, with parts
//! adapted from libopus 1.1's CELT layer) as its CMakeLists.txt does: its 9
//! C99 sources as one static library, warnings off.
//!
//! The sources come from the git submodule extern/ssc-enc of the repository
//! (override with SSC_ENC_DIR). Feature `decoder` adds the decoder copy the
//! encoder's own tests use (tests/decoder), for round-trip tests.

use std::env;
use std::path::{Path, PathBuf};

const SOURCES: &[&str] = &[
    "ssc_encoder.c",
    "ssc_enc_analysis.c",
    "ssc_enc_alloc.c",
    "ssc_enc_bands.c",
    "ssc_enc_ec.c",
    "ssc_enc_energy.c",
    "ssc_enc_mdct.c",
    "ssc_enc_pitch.c",
    "ssc_enc_tables.c",
];

const DECODER_SOURCES: &[&str] = &[
    "ssc_alloc.c",
    "ssc_bands.c",
    "ssc_cwrs.c",
    "ssc_decoder.c",
    "ssc_ec.c",
    "ssc_energy.c",
    "ssc_synth.c",
    "ssc_tables.c",
    "ssc_twiddle.c",
];

fn main() {
    let manifest = PathBuf::from(env::var("CARGO_MANIFEST_DIR").unwrap());
    let dir =
        env::var_os("SSC_ENC_DIR").map(PathBuf::from).unwrap_or_else(|| manifest.join("../../../../extern/ssc-enc"));
    // std::path::absolute, not canonicalize: MSVC does not take \\?\ paths
    let dir = std::path::absolute(&dir).unwrap();
    assert!(
        dir.join("src/ssc_encoder.c").exists(),
        "SSC encoder not found at {} (git submodule update --init extern/ssc-enc)",
        dir.display()
    );
    extern_version::check(&manifest, "ssc-enc", &dir);

    let mut build = library();
    build.files(SOURCES.iter().map(|f| dir.join("src").join(f))).include(dir.join("include")).include(dir.join("src"));
    build.compile("ssc_encoder");

    if env::var_os("CARGO_FEATURE_DECODER").is_some() {
        let decoder = dir.join("tests/decoder");
        let mut build = library();
        build.files(DECODER_SOURCES.iter().map(|f| decoder.join(f))).include(&decoder);
        build.compile("ssc_decoder");
        rerun(&decoder);
    }

    println!("cargo:rerun-if-env-changed=SSC_ENC_DIR");
    rerun(&dir.join("src"));
    rerun(&dir.join("include"));
    // For dependents that need the header
    println!("cargo:include={}", dir.join("include").display());
}

/// Third-party code: keep its warnings out of the build log. The encoder
/// runs in real time on the encode thread: optimized in debug builds of
/// BlueCaster too.
fn library() -> cc::Build {
    let mut build = cc::Build::new();
    build.warnings(false).cargo_warnings(false).opt_level(2);
    if build.get_compiler().is_like_msvc() {
        build.flag("/W1").flag("/utf-8").define("_CRT_SECURE_NO_WARNINGS", None);
    } else {
        build.flag("-w").flag("-std=c99");
    }
    build
}

fn rerun(dir: &Path) {
    println!("cargo:rerun-if-changed={}", dir.display());
}
