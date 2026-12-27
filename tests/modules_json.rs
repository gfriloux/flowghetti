//! `.terraform/modules/modules.json` is repo content, so an untrusted input:
//! a `Dir` that leaves the enclosing repository (nearest ancestor with a
//! `.git` entry, else the analysed root) must never be read.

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
const NEEDLE: &str = "198.51.100.7";

/// Layout under a fresh directory outside any git tree:
/// `<base>/repo/env` (analysed root), `<base>/repo/shared` and `<base>/outside`
/// each holding `outputs.tf`. `git` creates `<base>/repo/.git`.
struct Layout {
    base: PathBuf,
    env: PathBuf,
}

fn setup(name: &str, git: bool, dir_field: impl FnOnce(&Layout) -> String) -> Layout {
    let base = std::env::temp_dir().join(format!("flowghetti-{}-{name}", std::process::id()));
    let _ = fs::remove_dir_all(&base);
    let env = base.join("repo/env");
    fs::create_dir_all(env.join(".terraform/modules")).unwrap();
    for d in ["repo/shared", "outside"] {
        fs::create_dir_all(base.join(d)).unwrap();
        fs::write(base.join(d).join("outputs.tf"), OUTPUTS_TF).unwrap();
    }
    if git {
        fs::create_dir_all(base.join("repo/.git")).unwrap();
    }
    fs::write(env.join("main.tf"), MAIN_TF).unwrap();
    let layout = Layout { base, env };
    let manifest = serde_json::json!({ "Modules": [{ "Key": "m", "Dir": dir_field(&layout) }] });
    fs::write(
        layout.env.join(".terraform/modules/modules.json"),
        manifest.to_string(),
    )
    .unwrap();
    layout
}

fn render(root: &Path) -> String {
    flowghetti::run(root, Format::Dot, "LR", ThemeChoice::Light, false, None).unwrap()
}

#[test]
fn absolute_dir_is_not_followed() {
    let l = setup("absolute", true, |l| {
        l.base.join("repo/shared").to_string_lossy().into_owned()
    });
    assert!(!render(&l.env).contains(NEEDLE));
}

#[test]
fn sibling_dir_in_the_same_repo_is_followed() {
    let l = setup("sibling", true, |_| "../shared".to_string());
    assert!(render(&l.env).contains(NEEDLE));
}

#[test]
fn git_file_marks_the_boundary_too() {
    let l = setup("gitfile", false, |_| "../shared".to_string());
    fs::write(l.base.join("repo/.git"), "gitdir: elsewhere").unwrap();
    assert!(render(&l.env).contains(NEEDLE));
}

#[test]
fn dir_leaving_the_repo_is_not_followed() {
    let l = setup("leave", true, |_| "../../outside".to_string());
    assert!(!render(&l.env).contains(NEEDLE));
}

#[test]
fn without_git_parent_relative_dir_is_not_followed() {
    let l = setup("nogit", false, |_| "../shared".to_string());
    assert!(!render(&l.env).contains(NEEDLE));
}

#[test]
fn relative_dir_inside_the_root_is_followed_without_git() {
    let l = setup("inside", false, |_| ".terraform/modules/m".to_string());
    let inside = l.env.join(".terraform/modules/m");
    fs::create_dir_all(&inside).unwrap();
    fs::write(inside.join("outputs.tf"), OUTPUTS_TF).unwrap();
    assert!(render(&l.env).contains(NEEDLE));
}

#[cfg(unix)]
#[test]
fn symlink_escaping_the_repo_is_not_followed() {
    let l = setup("symlink", true, |_| "link".to_string());
    std::os::unix::fs::symlink(l.base.join("outside"), l.env.join("link")).unwrap();
    assert!(!render(&l.env).contains(NEEDLE));
}
