# Development Guide

## AI-Agent Rules for the Post-Install Wizard Domain

These rules apply to any AI agent or contributor working on `SigmaOS-first-boot`.

### Adding a New `SetupAction` Variant

1. Add the variant to `SetupAction` in `src/wizard.rs`. Document what system
   state it changes.
2. Add a corresponding `Step` variant (if user input is needed) or handle it
   as a derived action from an existing step.
3. Add a validator function (`valid_<concept>`) following the existing pattern
   (pure function, no I/O, returns `bool`).
4. Add the step to `Step::all()` and `Wizard::run` if it requires user input.
5. Add the action to `Answers::actions()` in the correct execution order.
6. Add an `apply_<concept>` function in `src/main.rs`. Use `atomic_write` for
   any file writes and `run_cmd` for any subprocess calls.
7. Add a match arm to `apply_action` and `describe` in `src/main.rs`.
8. Add unit tests in `src/wizard.rs` covering: valid input accepted, invalid
   input retried, default fallback, reserved-value rejection.
9. Run `cargo fmt`, `cargo clippy -- -D warnings`, `cargo test` before
   committing.

### Testing Strategy

- **Unit tests** (`src/wizard.rs` `#[cfg(test)]`): test the wizard in
  isolation using the `Stub` prompter. Cover happy path, retry logic,
  default fallback, and error cases.
- **Integration tests** (`tests/integration_test.rs`): test `Plan` and
  `Component` through the public API.
- **Headless apply tests**: apply functions that touch the filesystem should
  be tested against a temp directory. Use `std::env::temp_dir()` and pass the
  path as a parameter (or via a test-only feature flag) rather than
  hard-coding `/etc`.

Do not write new test harnesses or scripts; extend the existing `cargo test`
suite.

### Tracing Conventions

- Use `tracing::info!(action = %desc, "applied")` on successful `apply_action`.
- Use `tracing::error!(action = %desc, error = %e, "apply failed")` on failure.
- Use `tracing::debug!` for internal wizard state (step entered, value
  validated, retry count).
- Never log secret values (passwords, keys). The fullname and username fields
  are safe to log.
- The `SIGMAOS_LOG` environment variable controls the filter at runtime.
  Document any new module-level filter targets in `README.md`.

### Code Style

- Match existing formatting (`cargo fmt` with default settings).
- No `unsafe` code — `#![forbid(unsafe_code)]` is enforced in `lib.rs` and
  `main.rs`.
- Prefer `?` for error propagation; avoid `unwrap()` outside tests.
- Keep `apply_*` functions in `main.rs` and wizard logic in `src/wizard.rs`.
  Do not mix I/O into library code.

### CI

The GitHub Actions workflow (`.github/workflows/ci.yml`) runs on every push
and PR to `main`:

1. `cargo fmt -- --check`
2. `cargo clippy -- -D warnings`
3. `cargo build`
4. `cargo test`
5. `cargo audit`

All five steps must pass. Fix clippy warnings before merging; do not add
`#[allow(...)]` attributes without a comment explaining why.
