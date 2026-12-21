# Development

- Keep composition deterministic and independent of file access.
- Use explicit recipe order. Do not infer, reorder, or deduplicate instructions.
- Keep skill and Markdown rules outside the composition engine.
- Develop behavior with TDD: run a failing test, commit it, implement, run tests, commit.
- Make small Conventional Commits as each step is completed; never defer all changes to a final commit.
- Run `cargo fmt --check`, `cargo clippy --locked --all-targets -- -D warnings`, and `cargo test --locked` before delivery.

