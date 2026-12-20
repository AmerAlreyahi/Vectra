//! Automated workspace architecture & safety source-scan ratchet (`ARC-14`).

use std::fs;
use std::path::{Path, PathBuf};

fn workspace_root() -> PathBuf {
    PathBuf::from(env!("CARGO_MANIFEST_DIR"))
        .join("..")
        .join("..")
}

fn collect_rs_files(dir: &Path, out: &mut Vec<PathBuf>) {
    let Ok(entries) = fs::read_dir(dir) else {
        return;
    };
    for entry in entries.flatten() {
        let p = entry.path();
        if p.is_dir() {
            collect_rs_files(&p, out);
        } else if p.extension().and_then(|e| e.to_str()) == Some("rs") {
            out.push(p);
        }
    }
}

#[test]
fn forbidden_crates_have_no_unsafe_code() {
    let root = workspace_root();
    let crates = [
        ("crates/aether-core/src/lib.rs", "crates/aether-core/src"),
        (
            "crates/aether-hal-trait/src/lib.rs",
            "crates/aether-hal-trait/src",
        ),
        (
            "crates/aether-engine/src/lib.rs",
            "crates/aether-engine/src",
        ),
        (
            "crates/aether-ui-kit/src/lib.rs",
            "crates/aether-ui-kit/src",
        ),
        ("apps/aether-cli/src/main.rs", "apps/aether-cli/src"),
        ("apps/aether-desktop/src/main.rs", "apps/aether-desktop/src"),
    ];
    for (entry, src_dir) in crates {
        let entry_txt = fs::read_to_string(root.join(entry)).unwrap();
        assert!(
            entry_txt.contains("#![forbid(unsafe_code)]"),
            "{entry} must declare #![forbid(unsafe_code)]"
        );
        let mut files = Vec::new();
        collect_rs_files(&root.join(src_dir), &mut files);
        for f in files {
            let txt = fs::read_to_string(&f).unwrap();
            for (idx, line) in txt.lines().enumerate() {
                assert!(
                    !line.contains("unsafe "),
                    "unexpected `unsafe` in forbidden crate {}:{}",
                    f.display(),
                    idx + 1
                );
            }
        }
    }
}

#[test]
fn strict_crate_dag_and_domain_agnostic_ui_kit() {
    let root = workspace_root();
    let ui_kit_toml = fs::read_to_string(root.join("crates/aether-ui-kit/Cargo.toml")).unwrap();
    for banned in [
        "aether-core",
        "aether-engine",
        "aether-hal",
        "windows-sys",
        "libloading",
    ] {
        assert!(
            !ui_kit_toml.contains(banned),
            "aether-ui-kit must remain domain-agnostic (found {banned})"
        );
    }
    let desktop_toml = fs::read_to_string(root.join("apps/aether-desktop/Cargo.toml")).unwrap();
    for banned in ["aether-hal-", "windows-sys", "libloading"] {
        assert!(
            !desktop_toml.contains(banned),
            "aether-desktop must not import hardware/FFI crates (found {banned})"
        );
    }
}

#[test]
fn hygiene_no_ponytail_comments_no_box_leak_and_safety_docs() {
    let root = workspace_root();
    let mut files = Vec::new();
    collect_rs_files(&root.join("crates"), &mut files);
    collect_rs_files(&root.join("apps"), &mut files);

    for f in files {
        let txt = fs::read_to_string(&f).unwrap();
        let rel = f.strip_prefix(&root).unwrap_or(&f);
        let is_this_test = rel == Path::new("crates/aether-core/tests/architecture_rules.rs");
        if is_this_test {
            continue;
        }
        assert!(
            !txt.to_ascii_lowercase().contains("ponytail:"),
            "forbidden ponytail comment in {}",
            rel.display()
        );
        assert!(
            !txt.contains("Box::leak"),
            "forbidden Box::leak in {}",
            rel.display()
        );
        let lines: Vec<&str> = txt.lines().collect();
        for (i, line) in lines.iter().enumerate() {
            let trimmed = line.trim_start();
            if trimmed.starts_with("unsafe {") && !trimmed.contains("no_mangle") {
                let start = i.saturating_sub(5);
                let has_safety = lines[start..i].iter().any(|l| l.contains("SAFETY:"));
                assert!(
                    has_safety,
                    "missing // SAFETY: comment before unsafe block at {}:{}",
                    rel.display(),
                    i + 1
                );
            }
        }
    }
}
