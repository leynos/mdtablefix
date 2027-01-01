//! The Ubicloud lane inventory: which jobs can land there, and for how long.
//!
//! An Ubicloud runner is a self-hosted just-in-time runner that GitHub's
//! six-hour cap for hosted jobs does not bound, so each such job states its own
//! ceiling. Which label a lane selects is not judged here.

use serde_yaml::{Mapping, Value};

use super::{matrix, reader};

/// Returns the runner text of each place a job can land on Ubicloud, or an
/// empty list when it cannot.
///
/// A `runs-on` that reads the matrix is judged through its rows alone (see
/// [`matrix::matrix_placements`]), so a matrix property whose name mentions
/// Ubicloud places nothing by its name; any other `runs-on` that names Ubicloud,
/// whatever its shape, stands for itself, and the judgement rejects it unless
/// it is the runner-selection expression.
fn runner_texts(job: &Mapping) -> Vec<String> {
    let Some(runs_on) = reader::get(job, "runs-on") else {
        return Vec::new();
    };
    if matrix::reads_matrix(runs_on) {
        return matrix::matrix_placements(job, runs_on);
    }
    let text = matrix::value_text(runs_on);
    if text.contains("ubicloud") {
        vec![text]
    } else {
        Vec::new()
    }
}

/// Returns whether a job can run on an Ubicloud runner, however it says so.
fn names_ubicloud(job: &Mapping) -> bool { !runner_texts(job).is_empty() }

/// One lane whose runner can be an Ubicloud one.
#[derive(Debug, PartialEq, Eq)]
pub struct Placed {
    /// The workflow file name.
    pub workflow: String,
    /// The job id.
    pub job: String,
    /// The `timeout-minutes` the job states, or `None` when it states none
    /// or states something other than a whole number.
    pub ceiling: Option<u64>,
}

/// Returns every job whose `runs-on` names an Ubicloud runner, in file and
/// job order, with the ceiling it states.
pub fn placed_jobs(all: &reader::Workflows) -> Vec<Placed> {
    all.iter()
        .flat_map(|(workflow, document)| {
            reader::jobs(document)
                .into_iter()
                .filter(|(_, job)| names_ubicloud(job))
                .map(move |(job, mapping)| Placed {
                    workflow: workflow.clone(),
                    job: job.to_owned(),
                    ceiling: reader::get(mapping, "timeout-minutes").and_then(Value::as_u64),
                })
        })
        .collect()
}
