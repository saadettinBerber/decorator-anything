use decorator_anything::{recipe, source};
use std::{
    fs,
    path::Path,
    process::{Command, Stdio},
    thread,
    time::{Duration, Instant},
};

fn source_spec(extra: &str) -> recipe::SourceSpec {
    serde_yaml_ng::from_str(&format!("path: note.md\n{extra}")).unwrap()
}

fn recipe_with(template: &str, output: &str, slot: &str) -> String {
    format!(
        "outputs:\n  - template: '{template}'\n    output: '{output}'\n    slots:\n      {slot}:\n        parts:\n          - path: note.md\n"
    )
}

#[test]
fn each_empty_recipe_path_is_rejected_independently() {
    assert!(recipe::parse(&recipe_with("", "out.md", "body")).is_err());
    assert!(recipe::parse(&recipe_with("template.md", "", "body")).is_err());
}

#[test]
fn valid_slot_underscores_and_hyphens_survive_recipe_parsing() {
    for slot in ["_", "a_b", "a-b"] {
        recipe::parse(&recipe_with("template.md", "out.md", slot)).unwrap();
    }
}

#[test]
fn heading_offset_limits_apply_even_without_headings() {
    let directory = tempfile::tempdir().unwrap();
    let root = directory.path();
    fs::write(root.join("note.md"), "Plain text").unwrap();
    assert_eq!(
        source::load(root, &source_spec("heading_offset: 6"))
            .unwrap()
            .content,
        "Plain text"
    );
    assert!(source::load(root, &source_spec("heading_offset: 7")).is_err());
}

#[test]
fn link_base_requires_a_trailing_slash() {
    let directory = tempfile::tempdir().unwrap();
    fs::write(directory.path().join("note.md"), "[Guide](guide.md)").unwrap();
    assert!(
        source::load(
            directory.path(),
            &source_spec("link_base: https://example.com/repo")
        )
        .is_err()
    );
}

#[test]
fn a_leading_dot_component_is_allowed() {
    let directory = tempfile::tempdir().unwrap();
    assert_eq!(
        source::resolve_path(directory.path(), Path::new("./note.md")).unwrap(),
        directory.path().canonicalize().unwrap().join("note.md")
    );
}

#[test]
fn level_six_is_a_valid_transformed_heading() {
    let directory = tempfile::tempdir().unwrap();
    fs::write(directory.path().join("note.md"), "# Heading").unwrap();
    assert_eq!(
        source::load(directory.path(), &source_spec("heading_offset: 5"))
            .unwrap()
            .content,
        "###### Heading"
    );
}

// Run potentially nonterminating Markdown scans in a child so regressions fail promptly.
fn render_with_cli(body: &str, extra: &str) -> String {
    let directory = tempfile::tempdir().unwrap();
    fs::write(directory.path().join("template.md"), "{{body}}").unwrap();
    fs::write(directory.path().join("note.md"), body).unwrap();
    let options: String = extra
        .lines()
        .map(|line| format!("            {line}\n"))
        .collect();
    let recipe = directory.path().join("decorator.yaml");
    fs::write(
        &recipe,
        format!(
            "outputs:\n  - template: template.md\n    output: result.md\n    slots:\n      body:\n        parts:\n          - path: note.md\n{options}"
        ),
    )
    .unwrap();
    let mut child = Command::new(env!("CARGO_BIN_EXE_decorator-anything"))
        .arg(recipe)
        .stdout(Stdio::null())
        .stderr(Stdio::piped())
        .spawn()
        .unwrap();
    let deadline = Instant::now() + Duration::from_secs(10);
    while child.try_wait().unwrap().is_none() {
        if Instant::now() >= deadline {
            child.kill().unwrap();
            child.wait().unwrap();
            panic!("Markdown transformation did not finish within 10 seconds");
        }
        thread::sleep(Duration::from_millis(10));
    }
    let output = child.wait_with_output().unwrap();
    assert!(
        output.status.success(),
        "{}",
        String::from_utf8_lossy(&output.stderr)
    );
    fs::read_to_string(directory.path().join("result.md")).unwrap()
}

#[test]
fn links_between_separate_code_spans_are_rebased() {
    assert_eq!(
        render_with_cli(
            "`first` [Guide](guide.md) `second`",
            "link_base: https://example.com/"
        ),
        "`first` [Guide](https://example.com/guide.md) `second`"
    );
}

#[test]
fn an_unclosed_backtick_is_literal_and_does_not_hang() {
    assert_eq!(
        render_with_cli("` [Guide](guide.md)", "link_base: https://example.com/"),
        "` [Guide](https://example.com/guide.md)"
    );
}

#[test]
fn zero_offset_with_and_without_links_keeps_headings_unchanged() {
    let body = "# Heading\n\n###### Six\n    Code\n`literal`\n~~~\n# Code\n~~~";
    for extra in ["heading_offset: 0", "link_base: https://example.com/"] {
        assert_eq!(render_with_cli(body, extra), body);
    }
}
