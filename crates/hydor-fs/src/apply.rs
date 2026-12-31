//! Applies a plan so that it can stop at any point and be repeated.

use std::cell::Cell;
use std::collections::{BTreeMap, BTreeSet};
use std::fs;
use std::io;
use std::ops::ControlFlow;
use std::path::{Path, PathBuf};

use hydor_core::diagnostic::Diagnostic;
use hydor_core::id::RelPath;
use hydor_core::reconcile::{FileOp, Observation, PLAN_CHANGED, Plan, TargetPlan};
use hydor_core::state::{Created, Journal, JournalFile, State, TargetState, temp_name};

use tracing::debug;

use crate::atomic;
use crate::observe::{io_error, observe};
use crate::store::{FOLDER, LOCK_FILE, STATE_FILE, check_folder, write_error};

/// Everything needed to apply a plan.
#[derive(Debug, Clone, Copy)]
pub struct Job<'a> {
    /// Root of the project.
    pub root: &'a Path,
    /// What to do. It must have no blockers.
    pub plan: &'a Plan,
    /// What Hydor registered before.
    pub state: &'a State,
    /// Temporary files of an interrupted run.
    pub temps: &'a [RelPath],
    /// Text of `hydor.lock`, unless it stays as it is.
    pub lock: Option<&'a str>,
}

/// Why a plan was not completely applied. What was done is registered.
#[derive(Debug, Clone, PartialEq, Eq)]
pub enum Stop {
    /// An operation failed or its destination changed after planning.
    Failed {
        /// Destination of the operation, if it was one.
        path: Option<RelPath>,
        /// What happened.
        error: Box<Diagnostic>,
    },
    /// The checkpoint asked to stop, as if the process had died.
    Interrupted,
}

/// Applies a plan.
///
/// # Errors
///
/// Stops at the first operation that fails and registers the previous ones.
pub fn apply(job: Job<'_>) -> Result<(), Stop> {
    apply_until(job, &mut || ControlFlow::Continue(()))
}

/// Applies a plan and calls `checkpoint` after each step that a crash could follow.
///
/// # Errors
///
/// Like [`apply`], and also when the checkpoint breaks.
pub fn apply_until(
    job: Job<'_>,
    checkpoint: &mut dyn FnMut() -> ControlFlow<()>,
) -> Result<(), Stop> {
    let steps = Steps::new(job)?;
    let done = steps.run(checkpoint);
    if let Err(Stop::Failed { .. }) = &done {
        steps.save(&steps.partial_state())?;
    }
    done?;
    if let Some(lock) = job.lock {
        replace(job.root, LOCK_FILE, LOCK_TEMP, lock)?;
    }
    step(checkpoint)
}

const STATE_TEMP: &str = ".hydor/state.tmp";
const LOCK_TEMP: &str = ".hydor/lock.tmp";

fn step(checkpoint: &mut dyn FnMut() -> ControlFlow<()>) -> Result<(), Stop> {
    match checkpoint() {
        ControlFlow::Continue(()) => Ok(()),
        ControlFlow::Break(()) => Err(Stop::Interrupted),
    }
}

fn failed(path: Option<&RelPath>, error: Diagnostic) -> Stop {
    Stop::Failed {
        path: path.cloned(),
        error: Box::new(error),
    }
}

fn replace(root: &Path, path: &str, temp: &str, text: &str) -> Result<(), Stop> {
    atomic::replace(&root.join(path), &root.join(temp), text)
        .map_err(|error| failed(None, write_error(path, &error)))
}

struct Steps<'a> {
    job: Job<'a>,
    /// Deletions first, so that a file can take the place of a folder and the other way around.
    operations: Vec<(&'a TargetPlan, &'a FileOp, Option<RelPath>)>,
    /// Folders that must be created, from the root.
    folders: BTreeSet<RelPath>,
    completed: Cell<usize>,
}

impl<'a> Steps<'a> {
    fn new(job: Job<'a>) -> Result<Self, Stop> {
        let mut operations: Vec<(&TargetPlan, &FileOp, Option<RelPath>)> = Vec::new();
        for plan in &job.plan.targets {
            let changes = plan.changes.iter().flat_map(|change| &change.operations);
            operations.extend(changes.map(|operation| (plan, operation, None)));
        }
        operations.sort_by_key(|(_, operation, _)| (is_write(operation), operation.path()));

        let mut folders = BTreeSet::new();
        let mut number = 0;
        for (_, operation, temp) in &mut operations {
            if !is_write(operation) {
                continue;
            }
            let path = operation.path();
            let missing = |folder: &RelPath| !job.root.join(folder.as_str()).is_dir();
            folders.extend(path.parents().filter(missing));
            *temp = loop {
                number += 1;
                let name = temp_name(path, number);
                let is_free =
                    |name: &RelPath| fs::symlink_metadata(job.root.join(name.as_str())).is_err();
                if name.as_ref().is_none_or(is_free) {
                    break name;
                }
            };
        }
        let steps = Self {
            job,
            operations,
            folders,
            completed: Cell::new(0),
        };
        steps.remove_old_temps()?;
        Ok(steps)
    }

    fn run(&self, checkpoint: &mut dyn FnMut() -> ControlFlow<()>) -> Result<(), Stop> {
        if !self.operations.is_empty() {
            self.save(&self.journal())?;
            step(checkpoint)?;
        }
        let deletions = self
            .operations
            .iter()
            .take_while(|(_, operation, _)| !is_write(operation));
        for (_, operation, _) in deletions {
            let path = operation.path();
            self.check(operation)?;
            atomic::remove(&self.full(path))
                .map_err(|error| failed(Some(path), io_error(path, &error)))?;
            debug!("borrado {path}");
            self.completed.set(self.completed.get() + 1);
            step(checkpoint)?;
        }
        self.remove_folders();
        step(checkpoint)?;
        for (_, operation, temp) in &self.operations {
            if let (
                FileOp::Write {
                    path,
                    bytes,
                    executable,
                    ..
                },
                Some(temp),
            ) = (operation, temp)
            {
                self.check(operation)?;
                let write = self.write(path, temp, bytes, *executable);
                write.map_err(|error| failed(Some(path), io_error(path, &error)))?;
                step(checkpoint)?;
                if let Err(stop) = self.check(operation) {
                    let _ = fs::remove_file(self.full(temp));
                    return Err(stop);
                }
                atomic::rename(&self.full(temp), &self.full(path)).map_err(|error| {
                    let _ = fs::remove_file(self.full(temp));
                    failed(Some(path), io_error(path, &error))
                })?;
                debug!("escrito {path}");
                self.completed.set(self.completed.get() + 1);
                step(checkpoint)?;
            }
        }
        self.save(&self.partial_state())?;
        step(checkpoint)
    }

    fn full(&self, path: &RelPath) -> PathBuf {
        self.job.root.join(path.as_str())
    }

    /// Checks that a destination is still what the plan saw.
    fn check(&self, operation: &FileOp) -> Result<(), Stop> {
        let path = operation.path();
        let observed = observe(self.job.root, [path]).map_err(|error| failed(Some(path), error))?;
        let is_same = match (observed.at(path), operation.before()) {
            (Observation::Absent, None) => true,
            (Observation::Present(found), Some(before)) => *found == before,
            _ => false,
        };
        if is_same {
            return Ok(());
        }
        let error = Diagnostic::error(
            PLAN_CHANGED,
            format!("`{path}` cambió mientras Hydor aplicaba el plan"),
            "repite la orden: tu versión sigue ahí",
        );
        Err(failed(Some(path), error))
    }

    fn write(
        &self,
        path: &RelPath,
        temp: &RelPath,
        bytes: &[u8],
        executable: bool,
    ) -> io::Result<()> {
        for folder in path.parents() {
            match fs::create_dir(self.full(&folder)) {
                Err(error) if error.kind() != io::ErrorKind::AlreadyExists => return Err(error),
                _ => {}
            }
        }
        let written = atomic::write_temp(&self.full(temp), &self.full(path), bytes, executable);
        written.inspect_err(|_| {
            let _ = fs::remove_file(self.full(temp));
        })
    }

    /// Removes the folders that Hydor created and that hold nothing anymore, from the deepest.
    fn remove_folders(&self) {
        let needed = parents_of_records(&self.final_targets());
        for folder in self.job.state.created.dirs.iter().rev() {
            if !needed.contains(folder) {
                // One that is not empty holds something of the user, and it stays.
                let _ = fs::remove_dir(self.full(folder));
            }
        }
    }

    fn remove_old_temps(&self) -> Result<(), Stop> {
        for temp in self.job.temps {
            let found = observe(self.job.root, [temp]).map_err(|error| failed(None, error))?;
            if matches!(found.at(temp), Observation::Present(_)) {
                atomic::remove(&self.full(temp))
                    .map_err(|error| failed(None, io_error(temp, &error)))?;
            }
        }
        Ok(())
    }

    /// Records of every target once the plan is applied.
    fn final_targets(&self) -> BTreeMap<String, TargetState> {
        let plans = self.job.plan.targets.iter().map(|plan| {
            let state = TargetState {
                files: plan.records.clone(),
            };
            (plan.target.to_string(), state)
        });
        let mut targets = self.job.state.targets.clone();
        targets.extend(plans);
        targets
    }

    /// State with what has been completed so far.
    fn partial_state(&self) -> State {
        let mut targets = self.final_targets();
        for (plan, operation, _) in &self.operations[self.completed.get()..] {
            let id = plan.target.as_str();
            let path = operation.path();
            let old = self.job.state.targets.get(id);
            let old = old.and_then(|state| state.files.get(path));
            let files = &mut targets.entry(id.to_owned()).or_default().files;
            match old {
                Some(record) => files.insert(path.clone(), record.clone()),
                None => files.remove(path),
            };
        }
        targets.retain(|_, state| !state.files.is_empty());
        let needed = parents_of_records(&targets);
        let created = self.job.state.created.dirs.union(&self.folders);
        let created = created.filter(|folder| needed.contains(folder)).cloned();
        let dirs = created.collect();
        State::new(targets, Created { dirs })
    }

    fn journal(&self) -> State {
        let files = self.operations.iter().map(|(plan, operation, temp)| {
            let path = operation.path();
            let record = plan.records.get(path).filter(|_| is_write(operation));
            JournalFile {
                path: path.clone(),
                before: operation.before(),
                after: record.map(|record| record.hash),
                temp: temp.clone(),
                target: plan.target.to_string(),
                record: record.cloned(),
            }
        });
        let journal = Journal {
            plan_hash: self.job.plan.hash(),
            files: files.collect(),
            dirs: self.folders.clone(),
        };
        self.job.state.clone().with_journal(journal)
    }

    /// Writes the state, or deletes it if there is nothing to register.
    fn save(&self, state: &State) -> Result<(), Stop> {
        check_folder(self.job.root).map_err(|error| failed(None, error))?;
        fs::create_dir_all(self.job.root.join(FOLDER))
            .map_err(|error| failed(None, write_error(FOLDER, &error)))?;
        if *state == State::default() {
            return match atomic::remove(&self.job.root.join(STATE_FILE)) {
                Err(error) if error.kind() != io::ErrorKind::NotFound => {
                    Err(failed(None, write_error(STATE_FILE, &error)))
                }
                _ => Ok(()),
            };
        }
        let text = state.to_json().map_err(io::Error::from);
        let text = text.map_err(|error| failed(None, write_error(STATE_FILE, &error)))?;
        replace(self.job.root, STATE_FILE, STATE_TEMP, &text)
    }
}

fn is_write(operation: &FileOp) -> bool {
    matches!(operation, FileOp::Write { .. })
}

fn parents_of_records(targets: &BTreeMap<String, TargetState>) -> BTreeSet<RelPath> {
    let files = targets.values().flat_map(|state| state.files.keys());
    files.flat_map(RelPath::parents).collect()
}
