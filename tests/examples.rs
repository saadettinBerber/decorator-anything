use std::fs;
use std::path::{Path, PathBuf};
use std::process::{Command, Output};

fn copy_example(name: &str, destination: &Path) -> PathBuf {
    fn copy_directory(source: &Path, destination: &Path) {
        fs::create_dir_all(destination).unwrap();
        for entry in fs::read_dir(source).unwrap() {
            let entry = entry.unwrap();
            if entry.file_name() == "generated" {
                continue;
            }
            let output = destination.join(entry.file_name());
            if entry.file_type().unwrap().is_dir() {
                copy_directory(&entry.path(), &output);
            } else {
                fs::copy(entry.path(), output).unwrap();
            }
        }
    }

    let source = Path::new(env!("CARGO_MANIFEST_DIR"))
        .join("examples")
        .join(name);
    let root = destination.join(name);
    copy_directory(&source, &root);
    root
}

fn run(recipe: &Path, cwd: &Path, check: bool) -> Output {
    let mut command = Command::new(env!("CARGO_BIN_EXE_decorator-anything"));
    command.arg(recipe).current_dir(cwd);
    if check {
        command.arg("--check");
    }
    command.output().unwrap()
}

fn assert_success(output: Output) {
    assert!(
        output.status.success(),
        "stdout: {}\nstderr: {}",
        String::from_utf8_lossy(&output.stdout),
        String::from_utf8_lossy(&output.stderr)
    );
}

#[test]
fn basic_example_generates_exact_output_from_another_directory() {
    let directory = tempfile::tempdir().unwrap();
    let root = copy_example("basic", directory.path());
    let recipe = root.join("decorator.yaml");

    assert_success(run(&recipe, directory.path(), false));
    assert_eq!(
        fs::read_to_string(root.join("generated/notes.md")).unwrap(),
        "# Project notes\n\nKeep shared instructions in one place.\n\nGenerate each output from an explicit recipe.\n"
    );
    assert_success(run(&recipe, directory.path(), true));
}

#[test]
fn skill_variants_share_sources_and_check_detects_staleness_without_writing() {
    let directory = tempfile::tempdir().unwrap();
    let root = copy_example("skills", directory.path());
    let recipe = root.join("decorator.yaml");
    let plain_path = root.join("generated/plain/SKILL.md");
    let visual_path = root.join("generated/visual/SKILL.md");

    assert_success(run(&recipe, directory.path(), false));
    let shared = "## Communication\n\nUse short, clear sentences.\n\n## Conversion\n\nConvert the supplied Markdown into HTML.";
    let delivery = "## Delivery\n\nShare the resulting HTML file.";
    let plain = format!(
        "---\nname: generate-page\ndescription: Create and deliver a page.\n---\n\n# Generate a page\n\n{shared}\n\n{delivery}\n"
    );
    let visual = format!(
        "---\nname: generate-verified-page\ndescription: Create, visually verify, and deliver a page.\n---\n\n# Generate and verify a page\n\n{shared}\n\n## Visual verification\n\nInspect the page in light and dark themes and at phone width.\n\n{delivery}\n"
    );
    assert_eq!(fs::read_to_string(&plain_path).unwrap(), plain);
    assert_eq!(fs::read_to_string(&visual_path).unwrap(), visual);
    assert_success(run(&recipe, directory.path(), true));

    let communication = root.join("shared/communication.md");
    let updated = fs::read_to_string(&communication).unwrap().replace(
        "Use short, clear sentences.",
        "Explain decisions with concrete examples.",
    );
    fs::write(communication, updated).unwrap();

    assert!(!run(&recipe, directory.path(), true).status.success());
    assert_eq!(fs::read_to_string(&plain_path).unwrap(), plain);
    assert_eq!(fs::read_to_string(&visual_path).unwrap(), visual);

    assert_success(run(&recipe, directory.path(), false));
    assert_eq!(
        fs::read_to_string(&plain_path).unwrap(),
        plain.replace(
            "Use short, clear sentences.",
            "Explain decisions with concrete examples."
        )
    );
    assert_eq!(
        fs::read_to_string(&visual_path).unwrap(),
        visual.replace(
            "Use short, clear sentences.",
            "Explain decisions with concrete examples."
        )
    );
    assert_success(run(&recipe, directory.path(), true));
}
