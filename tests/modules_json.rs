//! `.terraform/modules/modules.json` is repo content, so an untrusted input:
//! a `Dir` that leaves the analysed tree must never be read.

use flowghetti::render::{Format, ThemeChoice};
use std::fs;
use std::path::{Path, PathBuf};

const MAIN_TF: &str = r#"
module "glow" {
  source     = "x"
  ressources = { app = { name = "app", type = "ec2" } }
  flows = {
    f = { from_cidr = module.m.leak, to = "app", port = 443 }
  }
}
"#;

const OUTPUTS_TF: &str = r#"output "leak" { value = ["198.51.100.7/32"] }"#;

/// Build `<target tmp>/<name>/{outside,root}`; returns `(outside, root)`.
fn setup(name: &str, dir_field: impl FnOnce(&Path) -> String) -> (PathBuf, PathBuf) {
    let base = Path::new(env!("CARGO_TARGET_TMPDIR")).join(name);
    let _ = fs::remove_dir_all(&base);
    let outside = base.join("outside");
    let root = base.join("root");
    fs::create_dir_all(&outside).unwrap();
    fs::create_dir_all(root.join(".terraform/modules")).unwrap();
    fs::write(outside.join("outputs.tf"), OUTPUTS_TF).unwrap();
    fs::write(root.join("main.tf"), MAIN_TF).unwrap();
    let manifest = serde_json::json!({
        "Modules": [{ "Key": "m", "Dir": dir_field(&outside) }]
    });
    fs::write(
        root.join(".terraform/modules/modules.json"),
        manifest.to_string(),
    )
    .unwrap();
    (outside, root)
}

fn render(root: &Path) -> String {
    flowghetti::run(root, Format::Dot, "LR", ThemeChoice::Light, false, None).unwrap()
}

#[test]
fn absolute_dir_is_not_followed() {
    let (_, root) = setup("mj_absolute", |o| o.to_string_lossy().into_owned());
    assert!(!render(&root).contains("198.51.100.7"));
}

#[test]
fn parent_relative_dir_is_not_followed() {
    let (_, root) = setup("mj_parent", |_| "../outside".to_string());
    assert!(!render(&root).contains("198.51.100.7"));
}

#[cfg(unix)]
#[test]
fn symlink_escaping_the_root_is_not_followed() {
    let (outside, root) = setup("mj_symlink", |_| "link".to_string());
    std::os::unix::fs::symlink(&outside, root.join("link")).unwrap();
    assert!(!render(&root).contains("198.51.100.7"));
}

#[test]
fn relative_dir_inside_the_root_is_followed() {
    let (_, root) = setup("mj_inside", |_| ".terraform/modules/m".to_string());
    let inside = root.join(".terraform/modules/m");
    fs::create_dir_all(&inside).unwrap();
    fs::write(inside.join("outputs.tf"), OUTPUTS_TF).unwrap();
    assert!(render(&root).contains("198.51.100.7"));
}
