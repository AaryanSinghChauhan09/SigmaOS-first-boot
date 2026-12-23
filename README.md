# SigmaOS-first-boot

Post-install first-boot wizard for SigmaOS. Guides users through locale,
keyboard, timezone, user account, and theme setup on the first login after
installation — taking design inspiration from Debian's `debconf` model.

- **Language:** Rust
- **License:** GPL-3.0-or-later

## Build & Test

```sh
cargo build
cargo test
cargo clippy -- -D warnings
cargo fmt -- --check
```

## Usage

```
sigmaos-first-boot [--defaults] [--print-plan] [--apply]
```

| Flag | Behaviour |
|---|---|
| _(none)_ | Interactive wizard, then apply (needs root for apply steps) |
| `--defaults` | Skip all prompts; use built-in defaults (automated/unattended installs) |
| `--print-plan` | Print the planned setup actions without applying them |
| `--apply` | Apply without additional confirmation (combine with `--defaults` for fully automated runs) |

### Examples

Interactive session:
```sh
sudo sigmaos-first-boot
```

Fully automated with built-in defaults:
```sh
sudo sigmaos-first-boot --defaults --apply
```

Preview what would be applied:
```sh
sigmaos-first-boot --defaults --print-plan
```

## Environment Variables

| Variable | Default | Description |
|---|---|---|
| `SIGMAOS_LOG` | `info` | Log level filter passed to `tracing-subscriber`. Accepts `trace`, `debug`, `info`, `warn`, `error`, or a module-level filter like `sigmaos_first_boot=debug`. |

Example:
```sh
SIGMAOS_LOG=debug sudo sigmaos-first-boot --defaults --apply
```

## Architecture

The binary drives a `Wizard` struct (in `src/wizard.rs`) through a `Prompter`
trait. After collecting validated `Answers`, it converts them to an ordered
list of `SetupAction` variants and runs `apply_action` on each. All file
writes use atomic rename (`write to .tmp` → `rename`) to prevent partial
writes on power loss.

See `wiki/Architecture.md` for a full diagram.

## Component Contract

See `COMPONENT.toml` for the machine-readable cross-reference map.

Part of the SigmaOS multi-repository component ecosystem.

## What's next

- Harden edge cases, extend differential tests against the reference behavior, and wire the component into the ISO image / dependent suites.
- Agent entry points: `AGENTS.md` (rules), `STATUS.md` (current state + fleet connections), `COMPONENT.toml` (contract), `wiki/` (full docs).

## See Also

- [SigmaOS](https://github.com/AaryanSinghChauhan09/SigmaOS) — fleet connector & registry
- [SigmaOS-meta](https://github.com/AaryanSinghChauhan09/SigmaOS-meta) — fleet status & agent guide
- [SigmaOS-ISO](https://github.com/AaryanSinghChauhan09/SigmaOS-ISO) — bootable images + installers
