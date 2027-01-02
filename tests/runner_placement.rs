//! Holds every Ubicloud lane to a stated ceiling.
//!
//! The inventory lives in [`placement`] and is driven against constructed
//! workflows in [`placement_cases`] before it is applied to the real files.
//! Which label a lane selects is not asserted here.
//!
//! The CV-005 `CodeScene` contract is not here: `make test-workflow-contracts`
//! runs it from the shared `cv005-contracts` library.

#[path = "runner_placement/matrix.rs"]
mod matrix;
#[path = "runner_placement/placement.rs"]
mod placement;
#[path = "runner_placement/placement_cases.rs"]
mod placement_cases;
#[path = "runner_placement/reader.rs"]
mod reader;
