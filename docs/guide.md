# Guide

Run commands from the repository root.

A Rust CLI for composing reusable text and skill instructions from explicit recipes.

Define shared instructions once, select the layers each output needs, and generate
self-contained documents. Recipes describe composition; the engine has no built-in
tool- or agent-specific workflow.

## Install and run

With a current stable Rust toolchain, from this checkout:

```sh
cargo install --locked --path .
decorator-anything examples/basic/decorator.yaml
decorator-anything examples/basic/decorator.yaml --check
```

Without installation, use `cargo run --locked -- examples/basic/decorator.yaml`.
With no path argument, the CLI reads `decorator.yaml` in the current directory.
Paths in a recipe are relative to the recipe file's directory, regardless of the
directory from which you invoke the command.

`--check` writes nothing. It exits successfully when every output is current,
and exits with an error listing missing or stale outputs otherwise. Normal runs
leave unchanged files alone, including their modification times.

## A recipe

Create `template.md`:

```markdown
# Project notes

{{instructions}}
```

Create `shared.md` and `workflow.md`, then define `decorator.yaml`:

```yaml
groups:
  common:
    - path: shared.md

outputs:
  - template: template.md
    output: generated/notes.md
    slots:
      instructions:
        separator: "\n\n"
        parts:
          - group: common
          - path: workflow.md
```

Each output has its own template, slots, and destination. A slot contains an
ordered list of source files or references to shared groups. Groups are flat
lists of sources; they cannot contain other groups. A separator defaults to two
newlines. The engine preserves your part order and never sorts or silently
deduplicates instructions.

Slots use exactly `{{name}}`, with a name matching `[a-zA-Z_][a-zA-Z0-9_-]*`.
Every declared slot must occur exactly once in its template. Unknown, missing,
and repeated slots are errors. Well-formed markers in templates are reserved,
including inside code blocks; there is no template escape syntax in this version.
Inserted source content is never scanned for more slots, so literal markers may
be placed in source files.

Inputs are UTF-8. File reads normalize CRLF and CR to LF. Source text is trimmed
at its outer edges; templates retain their surrounding whitespace and final
newline. Use `separator` and template whitespace to control the result.

## Skill sources and Markdown options

Plain `text` is the default source format. Set `format: skill` to validate YAML
frontmatter and insert only its instruction body:

```yaml
path: skills/research/SKILL.md
format: skill
```

A skill requires a nonempty `name`, `description`, and body. Names use lowercase
letters/digits separated by single hyphens. Duplicate skill names within one
output are errors. Template metadata stays in the template; source metadata is
not automatically merged into the output.

Optional source fields:

| Field | Default | Behavior |
| --- | --- | --- |
| `format` | `text` | Read plain text or a validated `skill` body. |
| `heading_offset` | `0` | Increase Markdown ATX heading levels; levels above six are rejected. |
| `link_base` | absent | Rebase relative Markdown links to this prefix, which must end in `/`. |
| `section` | `false` | Wrap a skill body with its name, description, and source link; requires `link_base`. |

For example, a portable skill section:

```yaml
path: skills/research/SKILL.md
format: skill
section: true
heading_offset: 2
link_base: https://github.com/owner/project/blob/main/
```

Skill frontmatter may use `metadata.source` to select a body from another file,
relative to that skill's directory. The target may have optional frontmatter;
if it declares a name, it must match. Only one redirect is followed. Source links
and relative Markdown links use the actual body file's location.

Markdown transforms support ordinary inline links such as `[guide](guide.md)`
and reference destinations such as `[guide]: guide.md`, retaining URL query and
fragment suffixes. Percent-encoded file names are decoded before path validation
and encoded once in the output; invalid UTF-8 and paths escaping the recipe root
are rejected. Query-only links such as `?view=full` retain the source file name.
Absolute URLs and local anchors stay unchanged. Fenced code,
indented code lines, and single-line inline code are preserved. This is a limited
Markdown transform, not a full CommonMark parser: link titles, parenthesized or
angle-bracket destinations, nested container syntax, and multiline inline code
are outside its supported syntax. Leave transformations off for arbitrary text.

See [runnable examples](../examples/README.md) for plain text and two skill variants
sharing the same source rules.

## Output safety

All inputs and output contents are prepared before writes start. Invalid recipes
and missing sources leave existing outputs unchanged. Unknown YAML fields,
duplicate YAML keys, empty groups, and empty slots are errors.

Source, template, redirected source, and output paths must remain inside the
recipe directory after symlink resolution. Outputs cannot replace the recipe or
any input, and cannot overlap each other as files and parent directories. Output
names differing only by ASCII case are rejected on every platform so recipes can
move between case-sensitive and case-insensitive filesystems.

Each changed file is written through a temporary file in its own directory.
Existing permissions are preserved. A destination that was absent during
inspection is never overwritten if it appears before writing, including through
filesystem name aliasing. Multiple output files do **not** form one transaction:
a later filesystem error can leave earlier outputs updated. Fix the error and
rerun the recipe. Avoid concurrent writers to the same outputs.

## Architecture

```text
CLI → load and validate recipe → load sources → compose all outputs → check/write
```

| Module | Responsibility |
| --- | --- |
| `recipe` | Recipe data and structural validation. |
| `source` | File reads, path resolution, text/skill handling, optional Markdown transforms. |
| `compose` | Pure, one-pass slot substitution; no file access or skill knowledge. |
| `output` | Freshness checks and file replacement. |
| `lib` / `main` | Preparation and the CLI entry point. |

Composition implements the decorator idea through data and explicit ordering.
`SourceFormat` selects text or skill handling using an enum, applying the Strategy
idea without a trait hierarchy. File effects stay outside the pure composition
core. Nested recipe graphs, plugin systems, Factory/Builder layers, and runtime
Decorator object chains are not needed for these workflows.

## Development and verification

Behavior changes follow TDD: write and run the failing test, commit the test,
implement the behavior, run the tests, and commit the implementation. Keep red
test commits and green implementation commits small and separate.
Documentation and refactoring are committed separately.

```sh
cargo fmt --check
cargo clippy --locked --all-targets -- -D warnings
cargo test --locked
```

Mutation regression tests use generated temporary fixtures, the compiled CLI,
and synthetic I/O errors. They do not require a particular checkout location,
locale, operating-system error mapping, or external repositories. Potentially
nonterminating CLI regressions are stopped by a child-process deadline.

To check that tests detect deliberate code changes:

```sh
cargo install cargo-mutants --locked
cargo mutants --jobs 4 --timeout-multiplier 10 --minimum-test-timeout 15 --build-timeout-multiplier 4 --cargo-arg=--locked
```

This runs all generated production mutants without file exclusions. A mutant
that cannot compile is not evidence of test coverage. Mutation results apply to
the generated changes and the tested environment, not every possible bug or OS.

