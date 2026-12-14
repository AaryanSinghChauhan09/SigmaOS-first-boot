// SPDX-License-Identifier: GPL-3.0-or-later
//! sigmaos-first-boot: post-install wizard binary. Runs the wizard through a
//! console prompter, then applies the resulting setup actions (or prints them
//! with --print-plan). Applying needs root; --defaults skips prompting and
//! uses the built-in defaults (automated installs).

#![forbid(unsafe_code)]

use sigmaos_first_boot::wizard::{Answers, Prompter, SetupAction, Step, Wizard, WizardError};
use std::io::{self, Write};
use std::path::Path;
use std::process::Command;
use tracing::{error, info};

struct ConsolePrompter;

impl Prompter for ConsolePrompter {
    fn ask(&mut self, _step: Step, prompt: &str, default: &str) -> Result<String, String> {
        let shown = if default.is_empty() {
            prompt.to_string()
        } else {
            format!("{prompt} [{default}]")
        };
        print!("{shown}: ");
        io::stdout().flush().map_err(|e| e.to_string())?;
        let mut line = String::new();
        io::stdin()
            .read_line(&mut line)
            .map_err(|e| e.to_string())?;
        Ok(line)
    }
}

struct Defaults;

impl Prompter for Defaults {
    fn ask(&mut self, _step: Step, _prompt: &str, _default: &str) -> Result<String, String> {
        Ok(String::new())
    }
}

fn run_cmd(args: &[&str]) -> Result<(), String> {
    let status = Command::new(args[0])
        .args(&args[1..])
        .status()
        .map_err(|e| format!("{}: {e}", args[0]))?;
    if status.success() {
        Ok(())
    } else {
        Err(format!("{} exited with {status}", args[0]))
    }
}

/// Write `content` to `path` atomically: write to `<path>.tmp` then rename.
fn atomic_write(path: &str, content: &str) -> Result<(), String> {
    let tmp = format!("{path}.tmp");
    std::fs::write(&tmp, content).map_err(|e| format!("{tmp}: {e}"))?;
    std::fs::rename(&tmp, path).map_err(|e| format!("rename {tmp} -> {path}: {e}"))
}

fn apply_locale(language: &str) -> Result<(), String> {
    let locale = format!("{language}.UTF-8");
    atomic_write("/etc/locale.conf", &format!("LANG={locale}\n"))?;
    run_cmd(&["locale-gen", &locale])
}

fn apply_keyboard(layout: &str) -> Result<(), String> {
    atomic_write("/etc/vconsole.conf", &format!("KEYMAP={layout}\n"))?;
    let dir = "/etc/X11/xorg.conf.d";
    // create_dir_all is idempotent; no need to guard on existence
    std::fs::create_dir_all(dir).map_err(|e| e.to_string())?;
    atomic_write(
        &format!("{dir}/00-keyboard.conf"),
        &format!("Section \"InputClass\"\n  Identifier \"sigmaos-keyboard\"\n  MatchIsKeyboard \"yes\"\n  Option \"XkbLayout\" \"{layout}\"\nEndSection\n"),
    )
}

fn apply_timezone(zone: &str) -> Result<(), String> {
    run_cmd(&["timedatectl", "set-timezone", zone])
}

fn apply_user(username: &str, fullname: &str) -> Result<(), String> {
    if Command::new("id")
        .arg("-u")
        .arg(username)
        .output()
        .map(|o| o.status.success())
        .unwrap_or(false)
    {
        return Ok(());
    }
    let mut args = vec![
        "useradd".to_string(),
        "--create-home".to_string(),
        "--shell".to_string(),
        "/bin/bash".to_string(),
    ];
    if !fullname.is_empty() && fullname != username {
        args.push("--gecos".to_string());
        args.push(fullname.to_string());
    }
    args.push(username.to_string());
    let arg_refs: Vec<&str> = args.iter().map(String::as_str).collect();
    run_cmd(&arg_refs)?;
    // Grant wheel when the group exists so the user can sudo.
    if Path::new("/etc/group").exists()
        && std::fs::read_to_string("/etc/group")
            .map(|g| g.lines().any(|l| l.starts_with("wheel:")))
            .unwrap_or(false)
    {
        let _ = run_cmd(&["usermod", "-aG", "wheel", username]);
    }
    Ok(())
}

fn apply_theme(theme: &str) -> Result<(), String> {
    // Theme activation is a user-session concern; run sigmaos-theme-set when
    // it is installed, otherwise the session startup applies the saved choice.
    if which_exists("sigmaos-theme-set") {
        let _ = Command::new("sigmaos-theme-set").arg(theme).status();
    }
    Ok(())
}

fn which_exists(cmd: &str) -> bool {
    std::env::var_os("PATH")
        .map(|paths| std::env::split_paths(&paths).any(|dir| dir.join(cmd).is_file()))
        .unwrap_or(false)
}

fn apply_action(action: &SetupAction) -> Result<(), String> {
    match action {
        SetupAction::SetLocale { language } => apply_locale(language),
        SetupAction::SetKeyboard { layout } => apply_keyboard(layout),
        SetupAction::SetTimezone { zone } => apply_timezone(zone),
        SetupAction::CreateUser { username, fullname } => apply_user(username, fullname),
        SetupAction::SetTheme { theme } => apply_theme(theme),
    }
}

fn describe(action: &SetupAction) -> String {
    match action {
        SetupAction::SetLocale { language } => format!("set locale to {language}.UTF-8"),
        SetupAction::SetKeyboard { layout } => format!("set keyboard layout to {layout}"),
        SetupAction::SetTimezone { zone } => format!("set timezone to {zone}"),
        SetupAction::CreateUser { username, fullname } => {
            format!("create user {username} ({fullname})")
        }
        SetupAction::SetTheme { theme } => format!("activate theme {theme}"),
    }
}

fn usage() -> ! {
    eprintln!("Usage: sigmaos-first-boot [--defaults] [--print-plan] [--apply]");
    eprintln!("  (no flags)     Interactive wizard, then apply (needs root for apply steps)");
    eprintln!("  --defaults     Skip prompts; use built-in defaults");
    eprintln!("  --print-plan   Print the setup plan without applying it");
    eprintln!("  --apply        Apply without prompting (use with --defaults)");
    eprintln!();
    eprintln!("Environment:");
    eprintln!("  SIGMAOS_LOG    Log level filter (default: info). E.g. SIGMAOS_LOG=debug");
    std::process::exit(2)
}

fn main() {
    // Initialise tracing; driven by SIGMAOS_LOG, falls back to "info".
    let filter = std::env::var("SIGMAOS_LOG").unwrap_or_else(|_| "info".to_string());
    tracing_subscriber::fmt()
        .with_env_filter(
            tracing_subscriber::EnvFilter::try_new(&filter)
                .unwrap_or_else(|_| tracing_subscriber::EnvFilter::new("info")),
        )
        .init();

    let mut interactive = true;
    let mut print_plan = false;
    let mut apply = true;
    for arg in std::env::args().skip(1) {
        match arg.as_str() {
            "--defaults" => interactive = false,
            "--print-plan" => print_plan = true,
            "--apply" => apply = true,
            "--no-apply" => apply = false,
            "-h" | "--help" => usage(),
            _ => usage(),
        }
    }

    let answers: Answers = if interactive {
        match Wizard::new().run(&mut ConsolePrompter) {
            Ok(a) => a,
            Err(WizardError::PromptFailed(e)) => {
                error!(error = %e, "prompt failed");
                std::process::exit(1);
            }
            Err(e) => {
                error!(error = %e, "wizard error");
                std::process::exit(1);
            }
        }
    } else {
        match Wizard::new().run(&mut Defaults) {
            Ok(a) => a,
            Err(e) => {
                error!(error = %e, "wizard error");
                std::process::exit(1);
            }
        }
    };

    let actions = answers.actions();
    if print_plan {
        for action in &actions {
            println!("- {}", describe(action));
        }
        return;
    }
    if !apply {
        for action in &actions {
            println!("would {}", describe(action));
        }
        return;
    }

    let mut failed = false;
    for action in &actions {
        let desc = describe(action);
        match apply_action(action) {
            Ok(()) => {
                info!(action = %desc, "applied");
                println!("ok: {desc}");
            }
            Err(e) => {
                error!(action = %desc, error = %e, "apply failed");
                eprintln!("failed: {desc}: {e}");
                failed = true;
            }
        }
    }
    if failed {
        std::process::exit(1);
    }
}
