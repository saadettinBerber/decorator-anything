# Runnable examples

Run these commands from the repository root:

```sh
cargo run --locked -- examples/basic/decorator.yaml
cargo run --locked -- examples/basic/decorator.yaml --check
cargo run --locked -- examples/skills/decorator.yaml
cargo run --locked -- examples/skills/decorator.yaml --check
```

With an installed CLI, use `decorator-anything` instead of `cargo run --locked --`.
All recipe paths resolve from the directory containing `decorator.yaml`, so the
command can run from another working directory. Generated files stay under each
example's `generated/` directory and are ignored by Git.

## Basic text composition

`basic/decorator.yaml` inserts two text files into the `{{body}}` slot of
`basic/template.md`. The recipe lists their order explicitly; the default
separator is a blank line. The output is `basic/generated/notes.md`.

## Shared skill instructions with two workflows

`skills/decorator.yaml` declares a `shared` group with communication and
conversion skills. Both outputs include that group. `format: skill` reads each
skill's instruction body and removes its YAML frontmatter. Each template supplies
the final skill's own name and description.

- `skills/generated/plain/SKILL.md` contains the shared instructions and delivery.
- `skills/generated/visual/SKILL.md` adds visual verification before delivery.

Edit `skills/shared/communication.md` once and regenerate to update both outputs.
Run `--check` after editing to see a nonzero exit status without changing either
output. After regeneration, the same check succeeds.

Groups contain source files, not other groups or generated outputs. The recipe
places each group and workflow in order; the tool does not infer execution order
or resolve contradictory instructions.

The CLI integration tests copy these examples to temporary directories, compare
the complete output, and verify shared updates and read-only checks:

```sh
cargo test --locked --test examples
```
