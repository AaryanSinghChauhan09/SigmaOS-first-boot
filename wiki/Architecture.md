# Architecture

## Position in the SigmaOS Stack

`SigmaOS-first-boot` is the post-install integration point. It is invoked by
`SigmaOS-ISO` after the initial installation completes and before the user
reaches the desktop. It calls out to mirror, config, update, and
arch-optimizer subsystems to complete system configuration.

```mermaid
graph TD
    ISO[SigmaOS-ISO] -->|first login triggers| FB[SigmaOS-first-boot]
    FB --> MIR[SigmaOS-mirror]
    FB --> CFG[SigmaOS-config-system]
    FB --> UPD[SigmaOS-update-system]
    FB --> OPT[SigmaOS-arch-system-optimizer]
```

## Internal Design

### The `Prompter` Trait

```rust
pub trait Prompter {
    fn ask(&mut self, step: Step, prompt: &str, default: &str) -> Result<String, String>;
}
```

`Prompter` is the sole I/O boundary. Any UI — TUI form, GUI dialog, unattended
config file reader, or test stub — implements this trait and is handed to
`Wizard::run`. The rest of the wizard is pure logic with no I/O.

### The `SetupAction` Enum

After collecting and validating `Answers`, the wizard converts them to an
ordered `Vec<SetupAction>`:

```rust
pub enum SetupAction {
    SetLocale   { language: String },
    SetKeyboard { layout: String   },
    SetTimezone { zone: String     },
    CreateUser  { username: String, fullname: String },
    SetTheme    { theme: String    },
}
```

Each variant maps 1-to-1 to an `apply_*` function in `main.rs`. The separation
keeps wizard logic (validation, ordering) independent of system-call details
(writing files, running commands).

### Atomic Writes

Every file written by an `apply_*` function goes through `atomic_write`:

```
write content → <path>.tmp
rename <path>.tmp → <path>   (atomic on POSIX)
```

This matches Debian's approach and ensures a power interruption during apply
never leaves a truncated system config file.

### Execution Flow

```
main()
  │
  ├─ parse CLI flags (--defaults, --print-plan, --apply, --no-apply)
  ├─ init tracing (SIGMAOS_LOG env var, default "info")
  │
  ├─ Wizard::run(prompter)
  │     └─ ask_valid() × 5 steps → Answers
  │
  ├─ answers.actions() → Vec<SetupAction>
  │
  └─ for each action:
        apply_action(action)   →  apply_locale / apply_keyboard / ...
            └─ atomic_write / run_cmd
```

### Tracing

Structured log events are emitted with `tracing::info!` on success and
`tracing::error!` on failure. The `SIGMAOS_LOG` environment variable controls
the filter level (default: `info`). This allows CI jobs and remote dashboards
to parse apply results without scraping free-text stdout.
