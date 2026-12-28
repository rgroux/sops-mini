//! One file per task, each exposing `pub(crate) const TASK: Task`; a new task is listed in `ALL`.

mod coverage;
mod deny;
mod dist;
mod e2e;
mod fuzz;
mod interop;
mod openbao;
mod outdated;
mod publish_check;
mod tools;
mod verify;

use crate::task::Task;

/// Every task, sorted by name (the order of the help).
pub(crate) const ALL: &[&Task] = &[
    &coverage::TASK,
    &deny::TASK,
    &dist::TASK,
    &e2e::TASK,
    &fuzz::TASK,
    &interop::TASK,
    &outdated::TASK,
    &publish_check::TASK,
    &tools::TASK,
    &verify::TASK,
];
