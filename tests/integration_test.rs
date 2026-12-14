// Integration tests for SigmaOS-first-boot public API.
// These tests exercise the library crate from the outside, the same way a
// downstream consumer would, covering Plan, Component, Wizard, and Answers.

use sigmaos_first_boot::wizard::{Answers, SetupAction, Step, Wizard, WizardError};
use sigmaos_first_boot::{Component, Plan, PlanError};

// ---------------------------------------------------------------------------
// Plan API
// ---------------------------------------------------------------------------

#[test]
fn plan_runs_steps_in_order_and_returns_names() {
    let mut plan = Plan::new();
    plan.add_step("set-locale").unwrap();
    plan.add_step("set-keyboard").unwrap();
    plan.add_step("create-user").unwrap();

    let mut executed: Vec<String> = Vec::new();
    let done = plan
        .run(|s| {
            executed.push(s.to_string());
            Ok(())
        })
        .unwrap();

    assert_eq!(done, executed);
    assert_eq!(done, ["set-locale", "set-keyboard", "create-user"]);
}

#[test]
fn plan_aborts_on_first_failure() {
    let mut plan = Plan::new();
    plan.add_step("step-a").unwrap();
    plan.add_step("step-b").unwrap();
    plan.add_step("step-c").unwrap();

    let mut ran: Vec<String> = Vec::new();
    let err = plan
        .run(|s| {
            ran.push(s.to_string());
            if s == "step-b" {
                Err("boom".into())
            } else {
                Ok(())
            }
        })
        .unwrap_err();

    // Only step-a and step-b should have run.
    assert_eq!(ran, ["step-a", "step-b"]);
    assert!(matches!(err, PlanError::StepFailed(_)));
}

#[test]
fn plan_rejects_empty_step_description() {
    let mut plan = Plan::new();
    assert_eq!(plan.add_step(""), Err(PlanError::EmptyStep));
    assert_eq!(plan.add_step("   "), Err(PlanError::EmptyStep));
}

#[test]
fn empty_plan_fails_validation_and_run() {
    let plan = Plan::new();
    assert_eq!(plan.validate(), Err(PlanError::EmptyPlan));
    assert_eq!(plan.run(|_| Ok(())), Err(PlanError::EmptyPlan));
}

// ---------------------------------------------------------------------------
// Component handle
// ---------------------------------------------------------------------------

#[test]
fn component_name_is_non_empty() {
    let c = Component::new();
    assert!(!c.name().is_empty());
}

// ---------------------------------------------------------------------------
// Wizard + Answers API
// ---------------------------------------------------------------------------

use std::collections::VecDeque;

struct Stub {
    queue: VecDeque<String>,
}

impl Stub {
    fn from(answers: &[&str]) -> Self {
        Self {
            queue: answers.iter().map(|s| (*s).to_string()).collect(),
        }
    }
}

impl sigmaos_first_boot::wizard::Prompter for Stub {
    fn ask(&mut self, _step: Step, _prompt: &str, _default: &str) -> Result<String, String> {
        Ok(self.queue.pop_front().unwrap_or_default())
    }
}

#[test]
fn wizard_happy_path_produces_correct_actions() {
    let mut stub = Stub::from(&[
        "en",
        "us",
        "America/New_York",
        "alice",
        "Alice Smith",
        "sigmaos-dark",
    ]);
    let answers = Wizard::new().run(&mut stub).unwrap();

    let actions = answers.actions();
    assert_eq!(actions.len(), 5);
    assert_eq!(
        actions[0],
        SetupAction::SetLocale {
            language: "en".into()
        }
    );
    assert_eq!(
        actions[1],
        SetupAction::SetKeyboard {
            layout: "us".into()
        }
    );
    assert_eq!(
        actions[2],
        SetupAction::SetTimezone {
            zone: "America/New_York".into()
        }
    );
    assert_eq!(
        actions[3],
        SetupAction::CreateUser {
            username: "alice".into(),
            fullname: "Alice Smith".into()
        }
    );
    assert_eq!(
        actions[4],
        SetupAction::SetTheme {
            theme: "sigmaos-dark".into()
        }
    );
}

#[test]
fn wizard_defaults_on_empty_input() {
    let mut stub = Stub::from(&["", "", "", "", "", ""]);
    let answers = Wizard::new().run(&mut stub).unwrap();
    assert_eq!(answers.language, "en");
    assert_eq!(answers.keyboard, "us");
    assert_eq!(answers.timezone, "UTC");
    assert_eq!(answers.username, "user");
    // empty fullname falls back to username
    assert_eq!(answers.fullname, "user");
    assert_eq!(answers.theme, "sigmaos-dark");
}

#[test]
fn wizard_with_default_override_takes_effect() {
    let mut stub = Stub::from(&["", "", "", "", "", ""]);
    let answers = Wizard::new()
        .with_default(Step::Language, "de")
        .with_default(Step::Keyboard, "de-latin1")
        .with_default(Step::Timezone, "Europe/Berlin")
        .with_default(Step::UserAccount, "hans")
        .with_default(Step::Theme, "catppuccin-latte")
        .run(&mut stub)
        .unwrap();
    assert_eq!(answers.language, "de");
    assert_eq!(answers.keyboard, "de-latin1");
    assert_eq!(answers.timezone, "Europe/Berlin");
    assert_eq!(answers.username, "hans");
    assert_eq!(answers.theme, "catppuccin-latte");
}

#[test]
fn wizard_exhausted_retries_returns_invalid_answer_error() {
    // Supply three invalid language values → retries exhausted.
    let mut stub = Stub::from(&["INVALID", "123", "!!"]);
    let err = Wizard::new().run(&mut stub).unwrap_err();
    assert!(
        matches!(
            err,
            WizardError::InvalidAnswer {
                step: "language",
                ..
            }
        ),
        "expected InvalidAnswer for language, got {err:?}"
    );
}

#[test]
fn answers_actions_length_equals_step_count() {
    let answers = Answers {
        language: "fr".into(),
        keyboard: "fr".into(),
        timezone: "Europe/Paris".into(),
        username: "pierre".into(),
        fullname: "Pierre Dupont".into(),
        theme: "sigmaos-light".into(),
    };
    // One action per Step variant (5 total).
    assert_eq!(answers.actions().len(), Step::all().len());
}
