// SPDX-License-Identifier: GPL-3.0-or-later
//! First-boot setup wizard: collects language, keyboard, timezone, user
//! account and theme answers through a pluggable prompter, validates them,
//! and produces an ordered plan of system changes. The prompter is the only
//! I/O boundary, so the wizard is fully testable headless and any UI
//! (TUI, GUI, installer page) can drive it.

use std::fmt;

/// Errors for wizard operations. Fail-fast: the first invalid answer that
/// exhausts its retries aborts the run.
#[derive(Debug, Clone, PartialEq, Eq)]
pub enum WizardError {
    /// Prompter failed or aborted (e.g. user cancelled)
    PromptFailed(String),
    /// Answer still invalid after the configured retries
    InvalidAnswer { step: &'static str, value: String },
}

impl fmt::Display for WizardError {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        match self {
            Self::PromptFailed(x) => write!(f, "prompt failed: {x}"),
            Self::InvalidAnswer { step, value } => {
                write!(f, "invalid answer for {step}: {value:?}")
            }
        }
    }
}

impl std::error::Error for WizardError {}

/// The ordered steps a first-boot wizard walks the user through.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum Step {
    Language,
    Keyboard,
    Timezone,
    UserAccount,
    Theme,
}

impl Step {
    /// Stable identifier used in errors and plan output.
    pub fn id(self) -> &'static str {
        match self {
            Self::Language => "language",
            Self::Keyboard => "keyboard",
            Self::Timezone => "timezone",
            Self::UserAccount => "user-account",
            Self::Theme => "theme",
        }
    }

    /// All steps in run order.
    pub fn all() -> [Step; 5] {
        [
            Step::Language,
            Step::Keyboard,
            Step::Timezone,
            Step::UserAccount,
            Step::Theme,
        ]
    }
}

/// Validated answers collected by the wizard.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct Answers {
    /// BCP-47-ish locale tag, e.g. `en`, `de`, `pt-BR`, `zh-CN`.
    pub language: String,
    /// Console/XKB keyboard layout name, e.g. `us`, `de-latin1-nodeadkeys`.
    pub keyboard: String,
    /// IANA timezone name, e.g. `Europe/Berlin`.
    pub timezone: String,
    /// Login name for the human user.
    pub username: String,
    /// Optional display name; empty means "same as username".
    pub fullname: String,
    /// Theme identifier to activate.
    pub theme: String,
}

/// One system change the wizard asks the installer to perform, in order.
#[derive(Debug, Clone, PartialEq, Eq)]
pub enum SetupAction {
    /// Write the locale (`/etc/locale.conf`, `locale-gen`).
    SetLocale { language: String },
    /// Write the keyboard layout (`/etc/vconsole.conf`, `/etc/X11/xorg.conf.d`).
    SetKeyboard { layout: String },
    /// Set the system timezone (`timedatectl set-timezone`).
    SetTimezone { zone: String },
    /// Create the user account with the chosen login and display name.
    CreateUser { username: String, fullname: String },
    /// Activate the chosen theme for the session.
    SetTheme { theme: String },
}

impl Answers {
    /// Ordered list of setup actions derived from the answers.
    pub fn actions(&self) -> Vec<SetupAction> {
        vec![
            SetupAction::SetLocale {
                language: self.language.clone(),
            },
            SetupAction::SetKeyboard {
                layout: self.keyboard.clone(),
            },
            SetupAction::SetTimezone {
                zone: self.timezone.clone(),
            },
            SetupAction::CreateUser {
                username: self.username.clone(),
                fullname: self.fullname.clone(),
            },
            SetupAction::SetTheme {
                theme: self.theme.clone(),
            },
        ]
    }
}

/// Anything that can answer a wizard prompt. Implementations may be a TUI
/// form, a GUI dialog, an unattended config file reader, or a test stub.
/// Returning `Err` aborts the run; returning `Ok("")` uses the default.
pub trait Prompter {
    /// Ask for `step`; `default` is offered when the user submits empty.
    fn ask(&mut self, step: Step, prompt: &str, default: &str) -> Result<String, String>;
}

/// Wizard configuration: defaults offered on empty input and retry budget.
#[derive(Debug, Clone)]
pub struct Wizard {
    defaults: Vec<(Step, String)>,
    max_retries: u32,
}

/// BCP-47-lite locale tag: `en`, `de`, `pt-BR`, `zh-Hans-CN` style.
fn valid_language(s: &str) -> bool {
    let mut parts = s.split('-');
    let first = parts.next().unwrap_or("");
    (2..=3).contains(&first.len())
        && first.chars().all(|c| c.is_ascii_lowercase())
        && parts.all(|p| (2..=8).contains(&p.len()) && p.chars().all(|c| c.is_ascii_alphanumeric()))
        && s.len() <= 35
}

/// XKB layout names are lowercase tokens, optionally `-variant` suffixed.
fn valid_keyboard(s: &str) -> bool {
    !s.is_empty()
        && s.len() <= 64
        && s.chars()
            .all(|c| c.is_ascii_lowercase() || c.is_ascii_digit() || c == '-')
}

/// IANA zone names look like `Area/Location` (or a bare `UTC`-style name).
fn valid_timezone(s: &str) -> bool {
    !s.is_empty()
        && s.len() <= 64
        && s.chars()
            .all(|c| c.is_ascii_alphanumeric() || matches!(c, '/' | '_' | '-' | '+'))
        && !s.starts_with('/')
        && !s.ends_with('/')
        && !s.contains("..")
}

/// POSIX login name rules, minus the reserved system accounts.
fn valid_username(s: &str) -> bool {
    let ok = !s.is_empty()
        && s.len() <= 32
        && (s.starts_with(|c: char| c.is_ascii_lowercase() || c == '_'))
        && s.chars()
            .all(|c| c.is_ascii_lowercase() || c.is_ascii_digit() || matches!(c, '_' | '-'))
        && !s.ends_with('$')
        && !s.ends_with('-')
        && ![
            "root",
            "nobody",
            "daemon",
            "bin",
            "sys",
            "sync",
            "games",
            "man",
            "lp",
            "mail",
            "news",
            "uucp",
            "proxy",
            "www-data",
            "backup",
            "list",
            "irc",
            "gnats",
            "messagebus",
            "sshd",
        ]
        .contains(&s);
    ok && !s.starts_with("systemd-")
}

fn valid_text(s: &str, max: usize) -> bool {
    !s.trim().is_empty() && s.len() <= max
}

impl Wizard {
    /// Wizard with Debian-first-boot defaults: English, US keyboard, UTC,
    /// theme `sigmaos-dark`, 3 answer attempts per step.
    pub fn new() -> Self {
        Self {
            defaults: vec![
                (Step::Language, "en".into()),
                (Step::Keyboard, "us".into()),
                (Step::Timezone, "UTC".into()),
                (Step::UserAccount, "user".into()),
                (Step::Theme, "sigmaos-dark".into()),
            ],
            max_retries: 3,
        }
    }

    /// Override a step's default (e.g. preseeded from installer answers).
    pub fn with_default(mut self, step: Step, value: &str) -> Self {
        if let Some(entry) = self.defaults.iter_mut().find(|(s, _)| *s == step) {
            entry.1 = value.to_string();
        }
        self
    }

    /// Run the wizard against `prompter`, returning validated answers.
    pub fn run<P: Prompter>(&self, prompter: &mut P) -> Result<Answers, WizardError> {
        let language = self.ask_valid(prompter, Step::Language, "System language")?;
        let keyboard = self.ask_valid(prompter, Step::Keyboard, "Keyboard layout")?;
        let timezone = self.ask_valid(prompter, Step::Timezone, "Timezone")?;

        // User account is two prompts: login name, then optional display name.
        let username = self.ask_valid(prompter, Step::UserAccount, "Username")?;
        let fullname = self.ask_fullname(prompter, &username)?;

        let theme = self.ask_valid(prompter, Step::Theme, "Theme")?;

        Ok(Answers {
            language,
            keyboard,
            timezone,
            username,
            fullname,
            theme,
        })
    }

    fn default_for(&self, step: Step) -> &str {
        self.defaults
            .iter()
            .find(|(s, _)| *s == step)
            .map(|(_, d)| d.as_str())
            .unwrap_or("")
    }

    /// Ask until a valid answer arrives or retries run out.
    fn ask_valid<P: Prompter>(
        &self,
        prompter: &mut P,
        step: Step,
        prompt: &str,
    ) -> Result<String, WizardError> {
        let default = self.default_for(step);
        for _ in 0..self.max_retries {
            let raw = prompter
                .ask(step, prompt, default)
                .map_err(WizardError::PromptFailed)?;
            let value = raw.trim();
            let value = if value.is_empty() { default } else { value };
            if self.valid(step, value) {
                return Ok(value.to_string());
            }
        }
        Err(WizardError::InvalidAnswer {
            step: step.id(),
            value: String::new(),
        })
    }

    /// Full name is free text: empty falls back to the username.
    fn ask_fullname<P: Prompter>(
        &self,
        prompter: &mut P,
        username: &str,
    ) -> Result<String, WizardError> {
        let raw = prompter
            .ask(Step::UserAccount, "Full name (optional)", "")
            .map_err(WizardError::PromptFailed)?;
        let name = raw.trim();
        if name.is_empty() {
            return Ok(username.to_string());
        }
        if name.len() <= 128 {
            Ok(name.to_string())
        } else {
            Err(WizardError::InvalidAnswer {
                step: "full-name",
                value: name.to_string(),
            })
        }
    }

    fn valid(&self, step: Step, value: &str) -> bool {
        match step {
            Step::Language => valid_language(value),
            Step::Keyboard => valid_keyboard(value),
            Step::Timezone => valid_timezone(value),
            Step::UserAccount => valid_username(value),
            Step::Theme => valid_text(value, 64),
        }
    }
}

impl Default for Wizard {
    fn default() -> Self {
        Self::new()
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use std::collections::VecDeque;

    /// Scripted prompter: pops canned answers, records prompts.
    struct Stub {
        answers: VecDeque<Result<String, String>>,
        seen: Vec<Step>,
    }

    impl Stub {
        fn new(answers: &[&str]) -> Self {
            Self {
                answers: answers.iter().map(|a| Ok((*a).to_string())).collect(),
                seen: Vec::new(),
            }
        }
    }

    impl Prompter for Stub {
        fn ask(&mut self, step: Step, _prompt: &str, _default: &str) -> Result<String, String> {
            self.seen.push(step);
            self.answers
                .pop_front()
                .unwrap_or_else(|| Ok(String::new()))
        }
    }

    #[test]
    fn happy_path_collects_all_steps() {
        let mut stub = Stub::new(&[
            "de",
            "de-latin1-nodeadkeys",
            "Europe/Berlin",
            "hans",
            "Hans Mustermann",
            "catppuccin-latte",
        ]);
        let answers = Wizard::new().run(&mut stub).unwrap();
        assert_eq!(answers.language, "de");
        assert_eq!(answers.keyboard, "de-latin1-nodeadkeys");
        assert_eq!(answers.timezone, "Europe/Berlin");
        assert_eq!(answers.username, "hans");
        assert_eq!(answers.fullname, "Hans Mustermann");
        assert_eq!(answers.theme, "catppuccin-latte");
        assert_eq!(stub.seen.len(), 6);
    }

    #[test]
    fn empty_answers_fall_back_to_defaults() {
        // language, keyboard, timezone, username, fullname(empty→username), theme
        let mut stub = Stub::new(&["", "", "", "", "", ""]);
        let answers = Wizard::new().run(&mut stub).unwrap();
        assert_eq!(answers.language, "en");
        assert_eq!(answers.keyboard, "us");
        assert_eq!(answers.timezone, "UTC");
        assert_eq!(answers.username, "user");
        assert_eq!(answers.fullname, "user");
        assert_eq!(answers.theme, "sigmaos-dark");
    }

    #[test]
    fn invalid_language_retries_then_accepts() {
        let mut stub = Stub::new(&["EN_US", "not a locale", "fr-CA", "x", "", ""]);
        let answers = Wizard::new().run(&mut stub).unwrap();
        assert_eq!(answers.language, "fr-CA");
    }

    #[test]
    fn persistent_invalid_answer_aborts() {
        let mut stub = Stub::new(&["!!!", "@@@", "###"]);
        let err = Wizard::new().run(&mut stub).unwrap_err();
        assert!(matches!(
            err,
            WizardError::InvalidAnswer {
                step: "language",
                ..
            }
        ));
    }

    #[test]
    fn reserved_usernames_rejected() {
        for bad in ["root", "daemon", "0abc", "-lead", "a$b"] {
            // bad username x3 (retries exhausted), then a valid fallback is
            // never reached because the run aborts at the username step.
            let mut stub = Stub::new(&["en", "us", "UTC", bad, bad, bad]);
            let err = Wizard::new().run(&mut stub).unwrap_err();
            assert!(
                matches!(
                    err,
                    WizardError::InvalidAnswer {
                        step: "user-account",
                        ..
                    }
                ),
                "{bad} should be rejected"
            );
        }
    }

    #[test]
    fn prompt_failure_aborts() {
        struct Fail;
        impl Prompter for Fail {
            fn ask(&mut self, _s: Step, _p: &str, _d: &str) -> Result<String, String> {
                Err("cancelled".into())
            }
        }
        let mut f = Fail;
        assert_eq!(
            Wizard::new().run(&mut f),
            Err(WizardError::PromptFailed("cancelled".into()))
        );
    }

    #[test]
    fn actions_follow_step_order() {
        let answers = Answers {
            language: "en".into(),
            keyboard: "us".into(),
            timezone: "UTC".into(),
            username: "u".into(),
            fullname: "U".into(),
            theme: "t".into(),
        };
        let actions = answers.actions();
        assert_eq!(actions.len(), 5);
        assert!(matches!(actions[0], SetupAction::SetLocale { .. }));
        assert!(matches!(actions[3], SetupAction::CreateUser { .. }));
        assert!(matches!(actions[4], SetupAction::SetTheme { .. }));
    }
}
