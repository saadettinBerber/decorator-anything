use decorator_anything::{
    recipe::SourceSpec,
    source::{load, resolve_path},
};
use std::{fs, path::Path};
use tempfile::tempdir;

fn spec(yaml: &str) -> SourceSpec {
    serde_yaml_ng::from_str(yaml).unwrap()
}

#[test]
fn text_is_trimmed_normalized_and_tracks_its_canonical_input() {
    let dir = tempdir().unwrap();
    let root = dir.path().canonicalize().unwrap();
    fs::write(root.join("note.md"), " \r\nTürkçe\rsecond\r\n ").unwrap();
    let loaded = load(&root, &spec("path: note.md")).unwrap();
    assert_eq!(loaded.content, "Türkçe\nsecond");
    assert_eq!(loaded.name, None);
    assert_eq!(loaded.inputs, vec![root.join("note.md")]);
    fs::write(root.join("note.md"), " \n").unwrap();
    assert!(load(&root, &spec("path: note.md")).is_err());
}

#[test]
fn paths_allow_missing_outputs_but_never_escape_root() {
    let dir = tempdir().unwrap();
    let root = dir.path().canonicalize().unwrap();
    assert_eq!(
        resolve_path(&root, Path::new("future/sub/file.md")).unwrap(),
        root.join("future/sub/file.md")
    );
    assert_eq!(
        resolve_path(&root, &root.join("inside.md")).unwrap(),
        root.join("inside.md")
    );
    assert!(resolve_path(&root, Path::new("../outside.md")).is_err());
    assert!(resolve_path(&root, Path::new("/outside.md")).is_err());
}

#[cfg(unix)]
#[test]
fn symlinks_are_resolved_before_parent_traversal_and_cannot_escape() {
    use std::os::unix::fs::symlink;
    let dir = tempdir().unwrap();
    let outside = tempdir().unwrap();
    let root = dir.path().canonicalize().unwrap();
    fs::create_dir_all(root.join("real/deep")).unwrap();
    symlink(root.join("real/deep"), root.join("alias")).unwrap();
    assert_eq!(
        resolve_path(&root, Path::new("alias/../file")).unwrap(),
        root.join("real/file")
    );
    symlink(outside.path(), root.join("escape")).unwrap();
    assert!(resolve_path(&root, Path::new("escape/missing")).is_err());
    symlink(outside.path().join("absent"), root.join("dangling")).unwrap();
    assert!(resolve_path(&root, Path::new("dangling/file")).is_err());
}

#[test]
fn skill_metadata_is_validated_and_only_body_is_loaded() {
    let dir = tempdir().unwrap();
    let root = dir.path().canonicalize().unwrap();
    let source = spec("path: skill.md\nformat: skill");
    fs::write(root.join("skill.md"), "---\nname: research\ndescription: >\n  Read and\n  understand.\n---\n\n# Türkçe\n\n```yaml\n---\nexample\n```\n").unwrap();
    let loaded = load(&root, &source).unwrap();
    assert_eq!(loaded.name.as_deref(), Some("research"));
    assert_eq!(loaded.content, "# Türkçe\n\n```yaml\n---\nexample\n```");
    for invalid in [
        "No header",
        "---\nname: broken",
        "---\n- sequence\n---\nBody",
        "---\nname: Bad_Name\ndescription: x\n---\nBody",
        "---\nname: ok\ndescription: ''\n---\nBody",
        "---\nname: ok\ndescription: x\n---\n ",
        "---\nname: ok\ndescription: x\nmetadata: []\n---\nBody",
    ] {
        fs::write(root.join("skill.md"), invalid).unwrap();
        assert!(load(&root, &source).is_err(), "accepted {invalid}");
    }
}

#[test]
fn redirected_skill_tracks_both_inputs_and_checks_its_target() {
    let dir = tempdir().unwrap();
    let root = dir.path().canonicalize().unwrap();
    let source = spec("path: skill.md\nformat: skill");
    fs::write(
        root.join("skill.md"),
        "---\nname: research\ndescription: Read.\nmetadata:\n  source: body.md\n---\nStub",
    )
    .unwrap();
    fs::write(root.join("body.md"), "Actual rules.").unwrap();
    let loaded = load(&root, &source).unwrap();
    assert_eq!(loaded.content, "Actual rules.");
    assert_eq!(
        loaded.inputs,
        vec![root.join("skill.md"), root.join("body.md")]
    );
    fs::write(root.join("body.md"), "---\nname: wrong\n---\nRules").unwrap();
    assert!(load(&root, &source).is_err());
    fs::write(root.join("body.md"), "---\nname: research\n---\nRules").unwrap();
    assert_eq!(load(&root, &source).unwrap().content, "Rules");
    for target in ["skill.md", "../escape.md", "missing.md"] {
        fs::write(
            root.join("skill.md"),
            format!(
                "---\nname: research\ndescription: Read.\nmetadata:\n  source: {target}\n---\nStub"
            ),
        )
        .unwrap();
        assert!(load(&root, &source).is_err());
    }
}

#[test]
fn portable_skill_section_preserves_code_and_url_parts() {
    let dir = tempdir().unwrap();
    let root = dir.path().canonicalize().unwrap();
    fs::create_dir(root.join("skills")).unwrap();
    fs::write(root.join("skills/örnek.md"), "---\nname: sample\ndescription: >\n  Clear\n  guidance.\n---\n# Rules\n[Guide](../çizim.md?q=1#şekil)\n[Ref]: ../other.md\n[Mail](mailto:a@example.com)\n[Anchor](#local)\n`[Code](../other.md)`\n```markdown\n# Heading\n[Code](../other.md)\n```\n").unwrap();
    let loaded = load(&root, &spec("path: skills/örnek.md\nformat: skill\nsection: true\nheading_offset: 2\nlink_base: https://example.com/repo/")).unwrap();
    assert_eq!(
        loaded.content,
        "## sample\n\nClear guidance.\n\nSource: [skills/örnek.md](https://example.com/repo/skills/%C3%B6rnek.md)\n\n### Rules\n[Guide](https://example.com/repo/%C3%A7izim.md?q=1#şekil)\n[Ref]: https://example.com/repo/other.md\n[Mail](mailto:a@example.com)\n[Anchor](#local)\n`[Code](../other.md)`\n```markdown\n# Heading\n[Code](../other.md)\n```"
    );
}

#[test]
fn transform_options_are_explicit_and_reject_invalid_headings() {
    let dir = tempdir().unwrap();
    let root = dir.path().canonicalize().unwrap();
    fs::write(root.join("text.md"), "# Heading").unwrap();
    assert_eq!(
        load(&root, &spec("path: text.md\nheading_offset: 1"))
            .unwrap()
            .content,
        "## Heading"
    );
    for yaml in [
        "path: text.md\nsection: true",
        "path: text.md\nheading_offset: 6",
        "path: text.md\nheading_offset: 7",
        "path: text.md\nlink_base: ''",
    ] {
        assert!(load(&root, &spec(yaml)).is_err(), "accepted {yaml}");
    }
    fs::write(
        root.join("skill.md"),
        "---\nname: good\ndescription: x\n---\nBody",
    )
    .unwrap();
    assert!(load(&root, &spec("path: skill.md\nformat: skill\nsection: true")).is_err());
    fs::write(root.join("text.md"), "[Escape](../outside.md)").unwrap();
    assert!(
        load(
            &root,
            &spec("path: text.md\nlink_base: https://example.com/")
        )
        .is_err()
    );
}

#[test]
fn file_read_errors_preserve_io_kind_for_missing_output_detection() {
    let dir = tempdir().unwrap();
    let error = decorator_anything::source::read_text(&dir.path().join("missing")).unwrap_err();
    assert_eq!(
        error.downcast_ref::<std::io::Error>().unwrap().kind(),
        std::io::ErrorKind::NotFound
    );
}

#[test]
fn literal_backticks_and_indented_code_are_not_rewritten() {
    let dir = tempdir().unwrap();
    let root = dir.path().canonicalize().unwrap();
    let body = "`` before ` [Code](inside.md) ` after `` [Real](guide.md)\n    [Indented](inside.md)\n~~~text\n[Code](inside.md)\n~~~~\n[After](guide.md)";
    fs::write(root.join("note.md"), body).unwrap();
    let content = load(
        &root,
        &spec("path: note.md\nlink_base: https://example.com/"),
    )
    .unwrap()
    .content;
    assert_eq!(
        content,
        "`` before ` [Code](inside.md) ` after `` [Real](https://example.com/guide.md)\n    [Indented](inside.md)\n~~~text\n[Code](inside.md)\n~~~~\n[After](https://example.com/guide.md)"
    );
}
