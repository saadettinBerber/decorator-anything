use std::{
    fs,
    path::Path,
    process::{Command, Output},
};

use tempfile::{TempDir, tempdir};

fn run(recipe: &Path, check: bool) -> Output {
    let mut command = Command::new(env!("CARGO_BIN_EXE_decorator-anything"));
    command.arg(recipe);
    if check {
        command.arg("--check");
    }
    command.current_dir(std::env::temp_dir()).output().unwrap()
}

fn fixture() -> TempDir {
    let temp = tempdir().unwrap();
    fs::write(temp.path().join("template.md"), "# Result\n\n{{body}}\n").unwrap();
    fs::write(temp.path().join("base.md"), "First {{untouched}}\n").unwrap();
    fs::write(temp.path().join("extra.md"), "Second\n").unwrap();
    fs::write(temp.path().join("decorator.yaml"), "groups:\n  common:\n    - path: base.md\noutputs:\n  - template: template.md\n    output: out/result.md\n    slots:\n      body:\n        parts:\n          - group: common\n          - path: extra.md\n").unwrap();
    temp
}

fn assert_error(output: Output, message: &str) {
    assert!(!output.status.success(), "command unexpectedly succeeded");
    let stderr = String::from_utf8_lossy(&output.stderr);
    assert!(
        stderr.contains(message),
        "expected {message:?}, got {stderr}"
    );
}

#[test]
fn builds_relative_to_recipe_and_checks_stale_outputs_without_writing() {
    let temp = fixture();
    let recipe = temp.path().join("decorator.yaml");
    let target = temp.path().join("out/result.md");
    assert_error(run(&recipe, true), "stale");
    assert!(!target.exists());
    let result = run(&recipe, false);
    assert!(
        result.status.success(),
        "{}",
        String::from_utf8_lossy(&result.stderr)
    );
    assert_eq!(
        fs::read_to_string(&target).unwrap(),
        "# Result\n\nFirst {{untouched}}\n\nSecond\n"
    );
    assert!(run(&recipe, true).status.success());
    fs::write(temp.path().join("extra.md"), "Changed").unwrap();
    assert_error(run(&recipe, true), "stale");
    assert!(fs::read_to_string(&target).unwrap().contains("Second"));
    assert!(run(&recipe, false).status.success());
    assert!(fs::read_to_string(target).unwrap().contains("Changed"));
}

#[test]
fn invalid_later_output_leaves_earlier_outputs_untouched() {
    let temp = fixture();
    let recipe = temp.path().join("decorator.yaml");
    let mut text = fs::read_to_string(&recipe).unwrap();
    text.push_str("  - template: missing.md\n    output: out/second.md\n    slots: {}\n");
    fs::write(&recipe, text).unwrap();
    let result = run(&recipe, false);
    assert!(!result.status.success());
    assert!(!temp.path().join("out").exists());
}

#[test]
fn rejects_output_paths_that_would_need_each_other_to_be_directories() {
    let temp = fixture();
    let recipe = temp.path().join("decorator.yaml");
    let mut text = fs::read_to_string(&recipe).unwrap();
    text.push_str("  - template: template.md\n    output: out/result.md/child.md\n    slots:\n      body:\n        parts:\n          - path: extra.md\n");
    fs::write(&recipe, text).unwrap();
    assert_error(run(&recipe, false), "overlapping outputs");
    assert!(!temp.path().join("out").exists());
}

#[test]
fn rejects_output_names_that_differ_only_by_ascii_case_before_writing() {
    let temp = fixture();
    let recipe = temp.path().join("decorator.yaml");
    let mut text = fs::read_to_string(&recipe).unwrap();
    text.push_str("  - template: template.md\n    output: OUT/RESULT.md\n    slots:\n      body:\n        parts:\n          - path: extra.md\n");
    fs::write(&recipe, text).unwrap();
    assert_error(run(&recipe, false), "case");
    assert!(!temp.path().join("out").exists());
}

#[test]
fn rejects_output_collisions_with_every_input_and_other_outputs() {
    for destination in ["base.md", "template.md", "decorator.yaml", "extra.md"] {
        let temp = fixture();
        let recipe = temp.path().join("decorator.yaml");
        let text = fs::read_to_string(&recipe)
            .unwrap()
            .replace("out/result.md", destination);
        fs::write(&recipe, &text).unwrap();
        assert_error(run(&recipe, false), "input");
        assert_eq!(fs::read_to_string(&recipe).unwrap(), text);
        assert_eq!(
            fs::read_to_string(temp.path().join("base.md")).unwrap(),
            "First {{untouched}}\n"
        );
    }
    let temp = fixture();
    let recipe = temp.path().join("decorator.yaml");
    let mut text = fs::read_to_string(&recipe).unwrap();
    text.push_str("  - template: template.md\n    output: out/../out/result.md\n    slots:\n      body:\n        parts:\n          - path: extra.md\n");
    fs::write(&recipe, text).unwrap();
    assert_error(run(&recipe, false), "duplicate output");
    assert!(!temp.path().join("out").exists());
}

#[cfg(unix)]
#[test]
fn refuses_symlink_escape_and_input_aliases() {
    use std::os::unix::fs::symlink;
    let temp = fixture();
    let outside = tempdir().unwrap();
    symlink(outside.path(), temp.path().join("out")).unwrap();
    assert!(
        !run(&temp.path().join("decorator.yaml"), false)
            .status
            .success()
    );
    assert!(!outside.path().join("result.md").exists());
    fs::remove_file(temp.path().join("out")).unwrap();
    fs::create_dir(temp.path().join("out")).unwrap();
    symlink(
        temp.path().join("base.md"),
        temp.path().join("out/result.md"),
    )
    .unwrap();
    assert_error(run(&temp.path().join("decorator.yaml"), false), "input");
}

#[test]
fn provides_help_version_and_rejects_unknown_flags() {
    let binary = env!("CARGO_BIN_EXE_decorator-anything");
    let help = Command::new(binary).arg("--help").output().unwrap();
    assert!(help.status.success());
    assert!(String::from_utf8_lossy(&help.stdout).contains("--check"));
    let version = Command::new(binary).arg("--version").output().unwrap();
    assert!(String::from_utf8_lossy(&version.stdout).contains("0.1.0"));
    assert!(
        !Command::new(binary)
            .arg("--unknown")
            .output()
            .unwrap()
            .status
            .success()
    );
}
