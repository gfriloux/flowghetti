//! `port` / `port_range` / `protocol` given as references: a value that cannot
//! be resolved is never replaced silently by a made-up one. The binary says so
//! on stderr, and stays quiet when everything resolves.

use std::path::Path;
use std::process::Command;

fn run(fixture: &str) -> (String, String) {
    let dir = Path::new(env!("CARGO_MANIFEST_DIR"))
        .join("tests/fixtures")
        .join(fixture);
    let output = Command::new(env!("CARGO_BIN_EXE_flowghetti"))
        .arg(&dir)
        .output()
        .expect("flowghetti should run");
    assert!(output.status.success(), "best-effort: never a failure");
    (
        String::from_utf8(output.stdout).expect("utf-8 stdout"),
        String::from_utf8(output.stderr).expect("utf-8 stderr"),
    )
}

#[test]
fn resolvable_references_render_their_value_without_warning() {
    let (stdout, stderr) = run("port_refs");
    for label in ["tcp/443", "tcp/10000-10100", "udp/53", "tcp/22-2222"] {
        assert!(
            stdout.contains(&format!("label=\"{label}\"")),
            "missing {label} in:\n{stdout}"
        );
    }
    assert_eq!(stderr, "");
}

#[test]
fn unresolvable_values_are_reported_not_fabricated() {
    let (stdout, stderr) = run("port_unresolvable");

    // no fabricated bound, no fabricated protocol
    assert!(!stdout.contains("tcp/0"), "fabricated port in:\n{stdout}");
    assert!(
        !stdout.contains("label=\"tcp/8080\""),
        "fabricated protocol in:\n{stdout}"
    );
    assert!(stdout.contains("label=\"var.proto/8080\""), "{stdout}");

    // one warning per unresolved attribute, naming the flow and the expression
    for needle in [
        "internet_to_app_port",
        "var.undeclared",
        "internet_to_app_range",
        "data.aws_ssm_parameter.lo.value",
        "internet_to_app_proto",
        "var.proto",
    ] {
        assert!(stderr.contains(needle), "missing {needle} in:\n{stderr}");
    }
    assert_eq!(stderr.lines().count(), 3, "{stderr}");
}
