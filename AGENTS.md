# AGENTS.md

Instructions for AI agents working in this repository.

## Commits

- Follow [Conventional Commits](https://www.conventionalcommits.org/): `type(scope): subject`.
- Allowed types: `feat`, `fix`, `chore`, `docs`, `refactor`, `perf`, `test`, `build`, `ci`, `style`, `revert`.
- Scope is optional and usually a crate name without the prefix, e.g. `feat(term): add scrollback ring buffer`.
- Write commit messages (subject and body), PR titles and PR descriptions in English.
- Subject in imperative mood, lowercase, no trailing period, 72 characters max.
- **Do not add a `Co-Authored-By` trailer** or any other attribution to Claude or other AI tools.
- Only commit or push when explicitly asked.

## Language

- Everything in the code and repository workflow is in **English**: branch names, code comments and doc comments (`//!`, `///`), identifiers, log and error messages, CI config, and all user-facing text in the app (UI labels, messages, config keys).
- Branch names use `type/short-description`, e.g. `feat/native-window`.
- The only exception is the project documentation in `docs/`, which stays in Spanish.

## Project

- Project documentation lives in `docs/`.
- Development follows lightweight SDD: see `docs/specs/README.md`. Write or update the spec before the code.
- Before finishing a task, make sure these pass:
  - `cargo fmt --all --check`
  - `cargo clippy --workspace --all-targets -- -D warnings`
  - `cargo test --workspace`
