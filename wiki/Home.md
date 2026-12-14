# SigmaOS-first-boot — Wiki Home

## Purpose

`SigmaOS-first-boot` is the post-install first-boot wizard for SigmaOS. It
runs once — immediately after the user logs in for the first time — and
guides them through the minimum system personalisation needed before the
desktop is usable:

1. **Locale** — sets `LANG` in `/etc/locale.conf` and runs `locale-gen`.
2. **Keyboard** — writes `/etc/vconsole.conf` and `/etc/X11/xorg.conf.d/00-keyboard.conf`.
3. **Timezone** — calls `timedatectl set-timezone`.
4. **User account** — creates the primary user account via `useradd`, adds it to `wheel`.
5. **Theme** — activates the chosen SigmaOS theme via `sigmaos-theme-set` (when present).

The design is inspired by Debian's `debconf` model: collect answers through a
pluggable `Prompter` interface, validate them, then produce an ordered list of
`SetupAction` values that an `apply_*` function executes. The prompter is the
only I/O boundary, so the entire wizard is testable headless.

## Quick Start

```sh
# Interactive (default)
sudo sigmaos-first-boot

# Automated / unattended
sudo sigmaos-first-boot --defaults --apply

# Preview without applying
sigmaos-first-boot --defaults --print-plan
```

Set `SIGMAOS_LOG=debug` for verbose structured output.

## Repository Layout

| Path | Contents |
|---|---|
| `src/lib.rs` | `Plan`, `PlanError`, `Component` — shared library types |
| `src/wizard.rs` | `Wizard`, `Prompter`, `Step`, `Answers`, `SetupAction`, validators |
| `src/main.rs` | CLI entry point, `ConsolePrompter`, `apply_*` functions |
| `tests/integration_test.rs` | Integration tests |
| `COMPONENT.toml` | Machine-readable cross-reference contract |
| `wiki/` | This documentation |

## See Also

- [Architecture](Architecture.md) — component diagram and design notes
- [Development](Development.md) — how to extend, test, and trace
- [Changelog](Changelog.md) — history of changes
