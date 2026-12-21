use std::{fs, process::Command};

#[test]
fn no_argument_reads_decorator_yaml_from_the_working_directory() {
    let directory = tempfile::tempdir().unwrap();
    fs::write(directory.path().join("template.md"), "Literal output\n").unwrap();
    fs::write(
        directory.path().join("decorator.yaml"),
        "outputs:\n  - template: template.md\n    output: result.md\n    slots: {}\n",
    )
    .unwrap();
    let output = Command::new(env!("CARGO_BIN_EXE_decorator-anything"))
        .current_dir(directory.path())
        .output()
        .unwrap();
    assert!(
        output.status.success(),
        "{}",
        String::from_utf8_lossy(&output.stderr)
    );
    assert_eq!(
        fs::read_to_string(directory.path().join("result.md")).unwrap(),
        "Literal output\n"
    );
}

#[test]
fn repeating_a_skill_name_in_one_output_is_rejected() {
    let directory = tempfile::tempdir().unwrap();
    fs::write(directory.path().join("template.md"), "{{body}}\n").unwrap();
    fs::write(
        directory.path().join("skill.md"),
        "---\nname: repeated\ndescription: A skill.\n---\nBody\n",
    )
    .unwrap();
    let recipe = directory.path().join("decorator.yaml");
    fs::write(
        &recipe,
        "outputs:\n  - template: template.md\n    output: result.md\n    slots:\n      body:\n        parts:\n          - path: skill.md\n            format: skill\n          - path: skill.md\n            format: skill\n",
    )
    .unwrap();
    let error = match decorator_anything::prepare(&recipe) {
        Ok(_) => panic!("accepted a repeated skill name"),
        Err(error) => error,
    };
    assert!(error.to_string().contains("duplicate skill name"));
}
