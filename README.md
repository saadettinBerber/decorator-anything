# decorator-anything

Compose reusable text and skill instructions with a Rust CLI. Define shared
rules once, then combine them into different documents using YAML recipes.

## Install and run

From this checkout, with a current stable Rust toolchain:

```sh
cargo install --locked --path .
decorator-anything examples/basic/decorator.yaml
decorator-anything examples/basic/decorator.yaml --check
```

`--check` reports missing or stale outputs without writing. With no path argument,
the CLI reads `decorator.yaml` in the current directory.

## Define a recipe

Put `{{body}}` in `template.md`, create `shared.md` and `workflow.md`, then save:

```yaml
outputs:
  - template: template.md
    output: generated/notes.md
    slots:
      body:
        parts:
          - path: shared.md
          - path: workflow.md
```

Parts are inserted in order, separated by a blank line. Use `groups` to share
source lists across outputs, or `format: skill` to insert a skill's body without
its YAML frontmatter.

Paths resolve from the recipe's directory and must stay inside it. Each slot
must occur exactly once. Outputs cannot overwrite inputs; unchanged files are
left alone. Writes are atomic per file, not across all outputs.

[Examples](examples/README.md) · [Recipe reference](docs/guide.md#a-recipe) ·
[Options and limits](docs/guide.md#skill-sources-and-markdown-options) ·
[Architecture](docs/guide.md#architecture) · [Development](docs/guide.md#development-and-verification)
