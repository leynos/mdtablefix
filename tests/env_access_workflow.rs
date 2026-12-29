//! Contract coverage for the continuous-integration side of the policy.
//!
//! `tests/env_access_policy.rs` proves the Makefile's `lint` target enforces
//! the environment-access policy. It says nothing about whether CI runs any of
//! it. A
//! workflow can keep a perfectly good command and never execute it: `if: false`
//! on the step, `if: false` on the job, a condition that is simply never true
//! on a pull request, or a removed `pull_request` trigger all leave the `run`
//! value untouched while the gate stops running. A green tick would then mean
//! nothing.
//!
//! So this file asserts the path from the trigger to the command: the
//! `pull_request` trigger exists, and the job and the steps that run the lint
//! target and the test suite are each reachable and blocking.
//!
//! Two keys make a step non-blocking and they are not interchangeable. `if`
//! decides whether it runs at all; `continue-on-error` lets it run, fail, and
//! report success anyway. A contract that rejected only the first would accept
//! a gate that runs, finds the policy broken, and goes green.
//!
//! Three details matter. The lint step's *whole* `run` value must be the
//! command, not merely contain it, because `if false; then make lint; fi`
//! contains it while running nothing. The command and the condition are checked
//! on the *same* step: looked up separately, an unconditional step named `Lint`
//! that runs something else would vouch for a second step carrying the real
//! command behind `if: false`. And conditions are judged by presence rather
//! than by value: enumerating the spellings of a false condition is the same
//! losing game as enumerating the spellings of a disabled command, and a
//! condition that looks true can still be false on a pull request. Any
//! condition on these steps is a decision that deserves a fresh look at this
//! contract.
//!
//! Mutation proof (2026-09-07). Each mutation was applied to
//! `.github/workflows/ci.yml` alone, the suite run, and the mutation reverted:
//!
//! ```text
//! if: false on the Lint step
//!   -> the Lint step must carry no condition, found Some(Bool(false))
//! if: false on the build-test job
//!   -> the build-test job must carry no condition, found Some(Bool(false))
//! if: false on the Test and Measure Coverage step
//!   -> the Test and Measure Coverage step must carry no condition,
//!      found Some(Bool(false))
//! if: ${{ github.event_name == 'push' }} on the Lint step
//!   -> the Lint step must carry no condition, found Some(String(...))
//! wrap the run value in `if false; then make lint; fi`
//!   -> no step runs `make lint` as its whole command
//! change the run value to `make typecheck`
//!   -> no step runs `make lint` as its whole command
//! delete the pull_request trigger
//!   -> the workflow must run on pull_request, found ["workflow_dispatch"]
//! keep an unconditional step named Lint running something else, and put
//! `make lint` in a second step behind `if: false`
//!   -> every step that runs `make lint` as its whole command carries a
//!      condition, found [Bool(false)]
//! do the same for the coverage action
//!   -> every step that uses [the coverage action] carries a condition,
//!      found [Bool(false)]
//! continue-on-error: true on the Lint step
//!   -> every step that runs `make lint` as its whole command is non-blocking:
//!      sets continue-on-error to Bool(true), so its failure is ignored
//! continue-on-error: true on the build-test job
//!   -> the build-test job sets continue-on-error to Bool(true), so its
//!      failure is ignored
//! ```
//!
//! Adding a second, skipped step running `make lint` alongside the real one was
//! also applied, and passes: the gate still runs, so there is nothing to fail.
//!
//! Two of these were re-run on 2026-09-14, after [`JobName`] and [`Subject`]
//! replaced the bare `&str` arguments the helpers took, to confirm the
//! rewording did not weaken what they judge. Wrapping the step's `run` value in
//! `if false; then make lint; fi` still fails with "no step runs `make lint` as
//! its whole command", and `if: false` on that step still fails with "every
//! step that runs `make lint` as its whole command is non-blocking: carries the
//! condition Bool(false)".

use std::fmt;

use anyhow::{Context, Result, bail, ensure};
use serde_yaml::{Mapping, Value};

const WORKFLOW: &str = include_str!("../.github/workflows/ci.yml");

/// The job whose steps carry the policy into CI.
const GATE_JOB: JobName<'static> = JobName("build-test");

/// A job's name, as the workflow spells it.
///
/// A newtype rather than a bare `&str` so a job name cannot be passed where a
/// failure-message subject is wanted, and the other way round: the two are the
/// same Rust type and read alike at a call site.
#[derive(Clone, Copy)]
struct JobName<'a>(&'a str);

impl fmt::Display for JobName<'_> {
    fn fmt(&self, formatter: &mut fmt::Formatter<'_>) -> fmt::Result { formatter.write_str(self.0) }
}

/// What a failure message calls the thing being judged.
///
/// Carried as its own type for the same reason: it is prose for a human, not a
/// key to look anything up by.
#[derive(Clone, Copy)]
struct Subject<'a>(&'a str);

impl fmt::Display for Subject<'_> {
    fn fmt(&self, formatter: &mut fmt::Formatter<'_>) -> fmt::Result { formatter.write_str(self.0) }
}

/// The command the lint step must run.
const LINT_COMMAND: &str = "make lint";

/// The action that runs the test suite, which includes the policy contracts.
///
/// Matched on the part before the `@`, so a pin bump does not fail the
/// contract while a different action does.
const COVERAGE_ACTION: &str = "leynos/shared-actions/.github/actions/generate-coverage";

/// Parse the workflow into its top-level mapping.
fn workflow() -> Result<Mapping> { serde_yaml::from_str(WORKFLOW).context("parse the CI workflow") }

/// Return the workflow's trigger declaration.
///
/// YAML 1.1 reads a bare `on` key as the boolean `true`, so the key is looked
/// up both ways rather than relying on the file continuing to quote it.
fn triggers(workflow: &Mapping) -> Result<&Value> {
    workflow
        .get(Value::from("on"))
        .or_else(|| workflow.get(Value::Bool(true)))
        .context("the workflow should declare its triggers")
}

/// Return the event names a trigger declaration names.
///
/// GitHub accepts three forms and a workflow runs on a pull request under all
/// of them: a scalar (`on: pull_request`), a sequence
/// (`on: [pull_request, workflow_dispatch]`), and a mapping whose keys are the
/// events. Requiring the mapping form failed the two other spellings, which
/// satisfy the rule this contract exists to enforce. A contract that rejects
/// what the rule permits is a contract that gets rewritten rather than obeyed,
/// and the reachability it was guarding goes with it.
///
/// A form that names nothing yields nothing, which fails the assertion rather
/// than passing it vacuously.
fn trigger_events(triggers: &Value) -> Vec<&str> {
    match triggers {
        Value::String(name) => vec![name.as_str()],
        Value::Sequence(entries) => entries.iter().filter_map(Value::as_str).collect(),
        Value::Mapping(entries) => entries.keys().filter_map(Value::as_str).collect(),
        Value::Null | Value::Bool(_) | Value::Number(_) | Value::Tagged(_) => Vec::new(),
    }
}

/// Return a named job's mapping.
fn job<'a>(workflow: &'a Mapping, name: JobName<'_>) -> Result<&'a Mapping> {
    workflow
        .get(Value::from("jobs"))
        .and_then(Value::as_mapping)
        .and_then(|jobs| jobs.get(Value::from(name.0)))
        .and_then(Value::as_mapping)
        .with_context(|| format!("the workflow should declare a {name} job"))
}

/// Return a job's steps.
fn steps<'a>(job: &'a Mapping, name: JobName<'_>) -> Result<&'a Vec<Value>> {
    job.get(Value::from("steps"))
        .and_then(Value::as_sequence)
        .with_context(|| format!("the {name} job should declare steps"))
}

/// Fail if `entry` carries an `if` condition.
///
/// Presence is what is judged, not truth. A condition's value can be a template
/// that is false only on a pull request, and enumerating the ways to write one
/// is the same losing game as enumerating the ways to disable a command.
fn ensure_unconditional(entry: &Mapping, subject: Subject<'_>) -> Result<()> {
    if let Some(reason) = non_blocking(entry) {
        bail!("the {subject} {reason}");
    }
    Ok(())
}

/// Scenario: the workflow's triggers are read.
/// Invariant: `pull_request` is among them, so the gate runs on the changes it
/// exists to judge. Without it every check is skipped and the pull request is
/// green because nothing looked.
#[test]
fn the_workflow_runs_on_pull_request() {
    let workflow = workflow().expect("the checked-in CI workflow should be valid YAML");
    let triggers = triggers(&workflow).expect("the CI workflow should declare triggers");
    let names = trigger_events(triggers);
    assert!(
        names.contains(&"pull_request"),
        "the workflow must run on pull_request, found {names:?}"
    );
}

/// Scenario: the job carrying the policy's gates is read.
/// Invariant: it exists and carries no condition, so it cannot be skipped
/// wholesale while its steps still look correct.
#[test]
fn the_gate_job_runs_unconditionally() {
    let workflow = workflow().expect("the checked-in CI workflow should be valid YAML");
    let job = job(&workflow, GATE_JOB).expect("the CI workflow should declare the gate job");
    ensure_unconditional(job, Subject(&format!("{GATE_JOB} job")))
        .expect("the gate job should run unconditionally");
}

/// Return why `entry` would not block a merge on failure, if it would not.
///
/// Two keys do it, and they are not interchangeable. `if` decides whether the
/// step or job runs at all; `continue-on-error` lets it run, fail, and report
/// success anyway. A contract that rejected only the first would accept a gate
/// that runs, finds the policy broken, and goes green.
fn non_blocking(entry: &Mapping) -> Option<String> {
    if let Some(condition) = entry.get(Value::from("if")) {
        return Some(format!("carries the condition {condition:?}"));
    }
    let value = entry.get(Value::from("continue-on-error"))?;
    if is_false(value) {
        return None;
    }
    Some(format!(
        "sets continue-on-error to {value:?}, so its failure is ignored"
    ))
}

/// Return whether a workflow value is provably the boolean false.
///
/// `continue-on-error: false` is what GitHub does anyway, and it preserves
/// failure propagation, so treating every present value as non-blocking
/// rejected jobs and steps that block exactly as the policy requires.
///
/// Only the boolean and its unambiguous string spelling qualify. An expression
/// such as `${{ github.event_name == 'push' }}` is decided at run time and
/// cannot be judged here; a contract that guesses at one is worse than a
/// contract that refuses it, which is the same reason a condition is judged by
/// presence rather than by value. Measured on femtologging #455: reading the
/// key as a plain boolean let `${{ true }}` through.
fn is_false(value: &Value) -> bool {
    matches!(value, Value::Bool(false)) || value.as_str() == Some("false")
}

/// Fail unless some step matching `selects` carries no condition.
///
/// The match and the condition check are deliberately the same step. Looking
/// the command up across every step and then the condition up on a step chosen
/// by name lets a workflow keep an unconditional step with the expected name
/// while a second step carries the real command behind `if: false`, at which
/// point both halves pass and the gate never runs.
///
/// One unconditional match is enough. A second, skipped step running the same
/// command changes nothing: the gate still runs.
fn ensure_some_step_runs_unconditionally(
    steps: &[Value],
    subject: Subject<'_>,
    selects: impl Fn(&Mapping) -> bool,
) -> Result<()> {
    let matching: Vec<&Mapping> = steps
        .iter()
        .filter_map(Value::as_mapping)
        .filter(|step| selects(step))
        .collect();
    ensure!(!matching.is_empty(), "no step {subject}");
    let excuses: Vec<String> = matching
        .iter()
        .filter_map(|step| non_blocking(step))
        .collect();
    ensure!(
        matching.len() > excuses.len(),
        "every step that {subject} is non-blocking: {}",
        excuses.join("; ")
    );
    Ok(())
}

/// Return whether `step`'s whole `run` value is `command`.
fn runs_command(step: &Mapping, command: &str) -> bool {
    step.get(Value::from("run"))
        .and_then(Value::as_str)
        .is_some_and(|run| run.trim() == command)
}

/// Return whether `step` uses `action`, whatever it is pinned to.
fn uses_action(step: &Mapping, action: &str) -> bool {
    step.get(Value::from("uses"))
        .and_then(Value::as_str)
        .is_some_and(|uses| uses.split('@').next() == Some(action))
}

/// Scenario: the steps are searched for one that runs the lint target.
/// Invariant: at least one step both runs the command as its whole `run` value
/// and carries no condition. Binding the two to the same step is the point:
/// checked separately, an unconditional step named `Lint` that runs something
/// else would vouch for a second step carrying `make lint` behind `if: false`.
/// Matching a substring rather than the whole value would accept
/// `if false; then make lint; fi`, which runs nothing while reading correctly.
#[test]
fn a_step_runs_the_lint_target_unconditionally() {
    let workflow = workflow().expect("the checked-in CI workflow should be valid YAML");
    let job = job(&workflow, GATE_JOB).expect("the CI workflow should declare the gate job");
    let steps = steps(job, GATE_JOB).expect("the gate job should declare steps");
    ensure_some_step_runs_unconditionally(
        steps,
        Subject(&format!("runs `{LINT_COMMAND}` as its whole command")),
        |step| runs_command(step, LINT_COMMAND),
    )
    .expect("an unconditional step should run the lint target");
}

/// Scenario: the steps are searched for one that runs the test suite.
/// Invariant: at least one step both uses the coverage action and carries no
/// condition, bound to the same step for the same reason. The policy contracts
/// are tests, so a skipped test step is a skipped contract, and every other
/// assertion in this file would still pass.
#[test]
fn a_step_runs_the_test_suite_unconditionally() {
    let workflow = workflow().expect("the checked-in CI workflow should be valid YAML");
    let job = job(&workflow, GATE_JOB).expect("the CI workflow should declare the gate job");
    let steps = steps(job, GATE_JOB).expect("the gate job should declare steps");
    let subject = format!("uses {COVERAGE_ACTION}");
    ensure_some_step_runs_unconditionally(steps, Subject(&subject), |step| {
        uses_action(step, COVERAGE_ACTION)
    })
    .expect("an unconditional step should run the test suite");
}

// The fixture cases for the trigger forms and for `continue-on-error` live in
// their own file, per the repository's 400-line cap. The path is relative to
// this file's own directory, `tests/`.
#[path = "env_access_workflow/forms.rs"]
mod forms;

/// The first blocking lint run must have its driver installed from a fixed revision.
#[test]
fn pinned_whitaker_install_precedes_lint() -> Result<()> {
    let workflow = workflow()?;
    let gate = job(&workflow, GATE_JOB)?;
    let steps = steps(gate, GATE_JOB)?;
    let before_lint = steps
        .iter()
        .filter_map(Value::as_mapping)
        .take_while(|step| !runs_command(step, LINT_COMMAND) || non_blocking(step).is_some());
    let installer = "leynos/shared-actions/.github/actions/install-whitaker";
    let has_pinned_step = before_lint
        .filter(|step| uses_action(step, installer) && non_blocking(step).is_none())
        .filter_map(|step| step.get(Value::from("uses")).and_then(Value::as_str))
        .filter_map(|uses| uses.split_once('@'))
        .any(|(_, pin)| pin.len() == 40 && pin.bytes().all(|byte| byte.is_ascii_hexdigit()));
    ensure!(
        has_pinned_step,
        "expected unconditional SHA-pinned {installer} before lint"
    );
    Ok(())
}
