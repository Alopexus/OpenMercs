use std::{env, fs, path::Path, path::PathBuf};

fn main() {
    let root = PathBuf::from(env::var_os("CARGO_MANIFEST_DIR").unwrap());
    let out = PathBuf::from(env::var_os("OUT_DIR").unwrap());
    build_smacker(&root, &out);
    build_opus(&root);
    main_stack();
}

/// **The main thread's stack, 16 MiB reserved on Windows** (ADR 0141):
/// the window's event loop and every flight run on the main thread, and a
/// net game joined from the title's MULTIPLAYER page builds its match
/// under the shell's own frames, which overflowed the default 1 MiB in a
/// release build (the debug build overflowed it before, worked round with
/// `editbin /STACK` on private copies). A reserve, not a commit: the pages
/// are committed only as the stack reaches them.
fn main_stack() {
    let msvc = env::var("CARGO_CFG_TARGET_ENV").is_ok_and(|e| e == "msvc");
    if msvc {
        println!("cargo:rustc-link-arg-bin=mercs-client=/STACK:16777216");
    }
}

/// ADR 0026's native media helper: a separate executable, because libsmacker
/// is LGPL and the replacement facility is easiest to honour when the library
/// is not linked into this program at all.
fn build_smacker(root: &Path, out: &Path) {
    let vendor = root.join("../../third_party/libsmacker");
    let windows = env::var("CARGO_CFG_TARGET_OS").unwrap() == "windows";
    let exe = out.join(if windows {
        "mercs-smacker.exe"
    } else {
        "mercs-smacker"
    });
    println!("cargo:rerun-if-env-changed=OPENMERCS_PACKAGED");
    let packaged = env::var_os("OPENMERCS_PACKAGED").is_some();
    let compiler = cc::Build::new().get_compiler();
    let mut cmd = compiler.to_command();
    cmd.current_dir(out);
    if compiler.is_like_msvc() {
        cmd.args(["/O2", "/D_CRT_SECURE_NO_WARNINGS"]);
        cmd.arg(format!("/Fe:{}", exe.display()));
    } else {
        cmd.args(["-O2", "-o"]).arg(&exe);
    }
    // Through `../mercs-client`, so the Android library's crate beside this
    // one (`crates/mercs-client-android`, which runs this script) finds it.
    let helper = root.join("../mercs-client/native/smacker_helper.c");
    let sources = ["smacker.c", "smk_hufftree.c", "smk_bitstream.c"];
    if packaged {
        // Use file names in native __FILE__ diagnostics. Never put build
        // products into the tracked source directory.
        fs::copy(&helper, out.join("smacker_helper.c")).expect("stage helper");
        cmd.arg("smacker_helper.c");
        for source in sources {
            fs::copy(vendor.join(source), out.join(source)).expect("stage library");
            cmd.arg(source);
        }
        for header in [
            "smacker.h",
            "smk_hufftree.h",
            "smk_bitstream.h",
            "smk_malloc.h",
        ] {
            fs::copy(vendor.join(header), out.join(header)).expect("stage headers");
        }
        cmd.arg(if compiler.is_like_msvc() {
            "/I."
        } else {
            "-I."
        });
    } else {
        cmd.arg(&helper);
        for name in sources {
            cmd.arg(vendor.join(name));
        }
        cmd.arg(if compiler.is_like_msvc() { "/I" } else { "-I" })
            .arg(&vendor);
    }
    assert!(
        cmd.status().expect("native C compiler").success(),
        "Smacker helper build failed"
    );
    if packaged {
        println!("cargo:rustc-env=MERCS_BUILT_SMACKER=unavailable");
    } else {
        println!("cargo:rustc-env=MERCS_BUILT_SMACKER={}", exe.display());
    }
    println!("cargo:rerun-if-changed={}", helper.display());
    println!("cargo:rerun-if-changed={}", vendor.display());
}

/// ADR 0030's shell-music decoder: libopus, linked. Unlike the Smacker
/// helper this is a static library in this program, which its BSD-3 licence
/// permits with a notice and no relinking facility, and which the music
/// player needs because it decodes continuously under a live output stream
/// rather than converting a file once.
fn build_opus(root: &Path) {
    let vendor = root.join("../../third_party/libopus");
    let mut build = cc::Build::new();
    for directory in ["", "include", "celt", "silk", "silk/float", "src"] {
        build.include(vendor.join(directory));
    }
    // The float build, which is what a desktop decode wants; `FIXED_POINT`
    // is deliberately not defined. `OPUS_BUILD` is upstream's own marker for
    // compiling the library rather than consuming its headers.
    build.define("OPUS_BUILD", "1");
    // `opus_get_version_string` reads this and reports "unknown" without it.
    // `the_linked_library_is_the_vendored_release` asserts what it returns,
    // so this is the version claim the tree makes about itself.
    build.define("PACKAGE_VERSION", "\"1.5.2\"");
    // celt/stack_alloc.h requires exactly one temporary allocation mode, and
    // refuses to compile without one. MSVC has no C99 variable-length array.
    if build.get_compiler().is_like_msvc() {
        build.define("USE_ALLOCA", "1");
        build.define("_CRT_SECURE_NO_WARNINGS", None);
    } else {
        build.define("VAR_ARRAYS", "1");
    }
    // Upstream's own warnings are not this project's to fix, and the tree is
    // vendored unmodified.
    build.warnings(false);
    for source in opus_sources(&vendor) {
        build.file(source);
    }
    build.compile("opus");
    println!("cargo:rerun-if-changed={}", vendor.display());
}

/// The source list, read from the release's own `*_sources.mk` manifests
/// rather than copied into this file, so that the vendored tree stays the
/// authority on what a build of it contains.
///
/// The sets taken are the portable ones for a float build. `SILK_SOURCES_FIXED`
/// is the alternative arithmetic, not an addition to it, and every `*_ARM_*`,
/// `*_SSE` and MIPS set is a runtime-dispatch variant that needs its
/// `OPUS_X86_*`/`OPUS_ARM_*` defines to be reachable at all. None of them is
/// selected here: this is a scalar build.
fn opus_sources(vendor: &Path) -> Vec<PathBuf> {
    let wanted = [
        ("celt_sources.mk", "CELT_SOURCES"),
        ("silk_sources.mk", "SILK_SOURCES"),
        ("silk_sources.mk", "SILK_SOURCES_FLOAT"),
        ("opus_sources.mk", "OPUS_SOURCES"),
        ("opus_sources.mk", "OPUS_SOURCES_FLOAT"),
    ];
    let mut sources = Vec::new();
    for (manifest, variable) in wanted {
        let text = fs::read_to_string(vendor.join(manifest))
            .unwrap_or_else(|error| panic!("vendored {manifest} is unreadable: {error}"));
        let listed = make_list(&text, variable)
            .unwrap_or_else(|| panic!("{manifest} no longer defines {variable}"));
        assert!(
            !listed.is_empty(),
            "{manifest}'s {variable} named no source files"
        );
        for name in listed {
            let path = vendor.join(&name);
            assert!(
                path.is_file(),
                "{variable} names {name}, which is not in the vendored tree"
            );
            sources.push(path);
        }
    }
    sources
}

/// One `NAME = a.c \` … continuation list out of a makefile. Only `.c` entries
/// are returned; the manifests carry headers in their own files.
fn make_list(text: &str, variable: &str) -> Option<Vec<String>> {
    let mut lines = text.lines();
    let opening = lines.by_ref().find(|line| {
        line.split('=')
            .next()
            .is_some_and(|name| name.trim() == variable)
    })?;
    let mut names = Vec::new();
    let mut rest = opening.split_once('=').map_or("", |(_, rest)| rest);
    loop {
        let more = rest.trim_end().ends_with('\\');
        for token in rest.trim_end().trim_end_matches('\\').split_whitespace() {
            if token.ends_with(".c") {
                names.push(token.to_string());
            }
        }
        if !more {
            break;
        }
        match lines.next() {
            Some(line) => rest = line,
            None => break,
        }
    }
    Some(names)
}
