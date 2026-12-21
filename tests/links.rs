use decorator_anything::{recipe::SourceSpec, source::load};
use std::fs;
use tempfile::tempdir;

fn render(body: &str) -> decorator_anything::Result<String> {
    let dir = tempdir()?;
    fs::write(dir.path().join("note.md"), body)?;
    let spec: SourceSpec =
        serde_yaml_ng::from_str("path: note.md\nlink_base: https://example.com/repo/")?;
    Ok(load(dir.path(), &spec)?.content)
}

#[test]
fn encoded_file_names_are_encoded_exactly_once() {
    assert_eq!(
        render("[Space](guide%20name.md)\n[Unicode](%C3%A7izim.md?q=1#section)\n[Percent](100%25.md)\n[Literal](%2520.md)\n[Ref]: guide%20name.md").unwrap(),
        "[Space](https://example.com/repo/guide%20name.md)\n[Unicode](https://example.com/repo/%C3%A7izim.md?q=1#section)\n[Percent](https://example.com/repo/100%25.md)\n[Literal](https://example.com/repo/%2520.md)\n[Ref]: https://example.com/repo/guide%20name.md"
    );
}

#[test]
fn query_only_links_keep_the_source_file() {
    assert_eq!(
        render("[Query](?view=full#section)\n[Ref]: ?lang=tr\n[Anchor](#section)").unwrap(),
        "[Query](https://example.com/repo/note.md?view=full#section)\n[Ref]: https://example.com/repo/note.md?lang=tr\n[Anchor](#section)"
    );
}

#[test]
fn encoded_paths_cannot_escape_the_recipe_root() {
    for target in ["%2e%2e/outside.md", "%2E%2E%2Foutside.md", "%FF.md"] {
        assert!(
            render(&format!("[Invalid]({target})")).is_err(),
            "accepted {target}"
        );
    }
}
