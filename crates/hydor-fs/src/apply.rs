//! Applies a plan so that it can stop at any point and be repeated.

use std::borrow::Cow;
use std::cell::{Cell, RefCell};
use std::collections::{BTreeMap, BTreeSet};
use std::fs;
use std::io;
use std::ops::ControlFlow;
use std::path::{Path, PathBuf};

use hydor_core::blocks::BlockRecord;
use hydor_core::diagnostic::Diagnostic;
use hydor_core::id::{ContentHash, RelPath};
use hydor_core::json::{self, JsonEdit, JsonPlace, JsonPointer};
use hydor_core::reconcile::{FileOp, Observation, PLAN_CHANGED, Plan, TargetPlan};
use hydor_core::state::{
    Container, Created, Journal, JournalBlock, JournalFile, JournalJson, JsonRecord, Occurrences,
    State, TargetState, temp_name,
};

use hydor_core::trust::Approvals;
use tracing::debug;

use crate::approvals::ApprovalStore;
use crate::atomic;
use crate::blocks::write_block;
use crate::git_layout::GitLayout;
use crate::json_edit;
use crate::observe::{existing_folders, io_error, observe};
use crate::store::{FOLDER, STATE_FILE, STATE_TEMP, check_folder, write_error, write_lock};

/// Everything needed to apply a plan.
#[derive(Debug, Clone, Copy)]
pub struct Job<'a> {
    /// Root of the project.
    pub root: &'a Path,
    /// Repository that holds it, if there is one.
    pub git: Option<&'a GitLayout>,
    /// What to do. It must have no blockers.
    pub plan: &'a Plan,
    /// What Hydor registered before.
    pub state: &'a State,
    /// Temporary files of an interrupted run.
    pub temps: &'a [RelPath],
    /// Text of `hydor.lock`, unless it stays as it is.
    pub lock: Option<&'a str>,
    /// What the user approves, and where to store it once the plan is applied.
    pub approvals: Option<(&'a ApprovalStore, &'a Approvals)>,
}

/// Why a plan was not completely applied. What was done is registered.
#[derive(Debug, Clone, PartialEq, Eq)]
pub enum Stop {
    /// An operation failed or its destination changed after planning.
    Failed {
        /// Destination of the operation, if it was one.
        path: Option<RelPath>,
        /// Destinations of the operations that were done before.
        completed: BTreeSet<RelPath>,
        /// How many blocks were changed before.
        blocks: usize,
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
    let mut done = steps.run(checkpoint);
    if let Err(Stop::Failed {
        completed, blocks, ..
    }) = &mut done
    {
        *completed = steps.completed();
        *blocks = steps.blocks.borrow().len();
        let state = steps.partial_state();
        let folders = steps.folders.union(&steps.created).cloned().collect();
        steps.remove_folders(&folders, &state.targets)?;
        steps.save(&state)?;
    }
    done?;
    if let Some((store, approvals)) = job.approvals {
        store
            .write(approvals)
            .map_err(|error| failed(None, error))?;
        step(checkpoint)?;
    }
    if let Some(lock) = job.lock {
        write_lock(job.root, lock).map_err(|error| failed(None, error))?;
    }
    step(checkpoint)
}

fn step(checkpoint: &mut dyn FnMut() -> ControlFlow<()>) -> Result<(), Stop> {
    match checkpoint() {
        ControlFlow::Continue(()) => Ok(()),
        ControlFlow::Break(()) => Err(Stop::Interrupted),
    }
}

fn failed(path: Option<&RelPath>, error: Diagnostic) -> Stop {
    Stop::Failed {
        path: path.cloned(),
        completed: BTreeSet::new(),
        blocks: 0,
        error: Box::new(error),
    }
}

fn replace(root: &Path, path: &str, temp: &str, text: &str) -> Result<(), Stop> {
    atomic::replace(&root.join(path), &root.join(temp), text)
        .map_err(|error| failed(None, write_error(path, &error)))
}

/// What is done to one file. Every edit of a JSON file is one step.
struct FileStep<'a> {
    plan: &'a TargetPlan,
    path: &'a RelPath,
    /// Content that it must have, or nothing.
    before: Option<ContentHash>,
    /// Content that it will have, and whether it can be executed. Without it, it is deleted.
    after: Option<(Cow<'a, [u8]>, bool)>,
    temp: Option<RelPath>,
    /// Objects and arrays of Hydor that a JSON file will have, and what it loses.
    json: Option<(BTreeSet<JsonPointer>, Vec<Occurrences>)>,
}

struct Steps<'a> {
    job: Job<'a>,
    /// Deletions first, so that a file can take the place of a folder and the other way around.
    /// JSON files last, so that a hook is not active before its script exists.
    files: Vec<FileStep<'a>>,
    /// Folders that Hydor created before and that still hold something of it.
    created: BTreeSet<RelPath>,
    /// Folders that must be created, from the root.
    folders: BTreeSet<RelPath>,
    completed: Cell<usize>,
    /// What is registered about each block that was changed so far, in the order of the plan.
    blocks: RefCell<Vec<Option<BlockRecord>>>,
}

impl<'a> Steps<'a> {
    fn new(job: Job<'a>) -> Result<Self, Stop> {
        let mut files = Vec::new();
        for plan in &job.plan.targets {
            let mut edits: BTreeMap<&RelPath, Vec<(&JsonPointer, &JsonEdit)>> = BTreeMap::new();
            for operation in plan.changes.iter().flat_map(|change| &change.operations) {
                let after = match operation {
                    FileOp::EditJson {
                        path,
                        pointer,
                        edit,
                        ..
                    } => {
                        edits.entry(path).or_default().push((pointer, edit));
                        continue;
                    }
                    FileOp::Write {
                        bytes, executable, ..
                    } => Some((Cow::Borrowed(bytes.as_slice()), *executable)),
                    FileOp::Delete { .. } => None,
                };
                files.push(FileStep {
                    plan,
                    path: operation.path(),
                    before: operation.before(),
                    after,
                    temp: None,
                    json: None,
                });
            }
            for (path, edits) in edits {
                files.push(edit_file(job, plan, path, &edits)?);
            }
        }
        files.sort_by_key(|file| (file.after.is_some(), file.json.is_some(), file.path));

        let writes = files.iter().filter(|file| file.after.is_some());
        let parents: BTreeSet<RelPath> = writes.flat_map(|file| file.path.parents()).collect();
        let mut steps = Self {
            job,
            files,
            created: BTreeSet::new(),
            folders: BTreeSet::new(),
            completed: Cell::new(0),
            blocks: RefCell::default(),
        };
        steps.remove_old_temps()?;
        steps.remove_folders(&job.state.created.dirs, &job.state.targets)?;
        let kept = parents_of_records(&job.state.targets);
        steps.created = job
            .state
            .created
            .dirs
            .intersection(&kept)
            .cloned()
            .collect();
        let existing = existing_folders(job.root, &parents).map_err(|error| failed(None, error))?;
        steps.folders = parents.difference(&existing).cloned().collect();
        steps.name_temps();
        Ok(steps)
    }

    fn name_temps(&mut self) {
        let mut number = 0;
        for file in self.files.iter_mut().filter(|file| file.after.is_some()) {
            file.temp = loop {
                number += 1;
                let name = temp_name(file.path, number);
                let is_free = |name: &RelPath| {
                    fs::symlink_metadata(self.job.root.join(name.as_str())).is_err()
                };
                if name.as_ref().is_none_or(is_free) {
                    break name;
                }
            };
        }
    }

    fn run(&self, checkpoint: &mut dyn FnMut() -> ControlFlow<()>) -> Result<(), Stop> {
        let edits = &self.job.plan.blocks.edits;
        if !(self.files.is_empty() && edits.is_empty()) {
            self.save(&self.journal())?;
            step(checkpoint)?;
        }
        let deletions = self.files.iter().take_while(|file| file.after.is_none());
        for file in deletions {
            let path = file.path;
            self.check(file)?;
            atomic::remove(&self.full(path))
                .map_err(|error| failed(Some(path), io_error(path, &error)))?;
            debug!("borrado {path}");
            self.completed.set(self.completed.get() + 1);
            step(checkpoint)?;
        }
        self.remove_folders(&self.created, &self.final_targets())?;
        step(checkpoint)?;
        for file in &self.files {
            let path = file.path;
            if let (Some((bytes, executable)), Some(temp)) = (&file.after, &file.temp) {
                self.check(file)?;
                let write = self.write(path, temp, bytes, *executable);
                write.map_err(|error| failed(Some(path), io_error(path, &error)))?;
                step(checkpoint)?;
                if let Err(stop) = self.check(file) {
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
        for edit in edits {
            let record = write_block(self.job.root, self.job.git, &edit.block);
            let record = record.map_err(|error| failed(None, error))?;
            debug!("escrito {}", edit.block.file.as_str());
            self.blocks.borrow_mut().push(record);
            step(checkpoint)?;
        }
        self.save(&self.partial_state())?;
        step(checkpoint)
    }

    fn full(&self, path: &RelPath) -> PathBuf {
        self.job.root.join(path.as_str())
    }

    /// Checks that a destination is still what the plan saw.
    fn check(&self, file: &FileStep<'_>) -> Result<(), Stop> {
        let path = file.path;
        let observed = observe(self.job.root, [path]).map_err(|error| failed(Some(path), error))?;
        let is_same = match (observed.at(path), file.before) {
            (Observation::Absent, None) => true,
            (Observation::Present(found), Some(before)) => *found == before,
            _ => false,
        };
        if is_same { Ok(()) } else { Err(changed(path)) }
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
        atomic::write_temp(&self.full(temp), &self.full(path), bytes, executable)
    }

    /// Removes, from the deepest, the folders of a list that hold no file of these targets. One
    /// that is not empty holds something of the user, and it stays. So does one behind a link.
    fn remove_folders(
        &self,
        folders: &BTreeSet<RelPath>,
        targets: &BTreeMap<String, TargetState>,
    ) -> Result<(), Stop> {
        let needed = parents_of_records(targets);
        let unneeded = folders.difference(&needed);
        let existing = existing_folders(self.job.root, unneeded);
        for folder in existing.map_err(|error| failed(None, error))?.iter().rev() {
            let _ = fs::remove_dir(self.full(folder));
        }
        Ok(())
    }

    /// Destinations of the operations done so far.
    fn completed(&self) -> BTreeSet<RelPath> {
        let done = self.files[..self.completed.get()].iter();
        done.map(|file| file.path.clone()).collect()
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
        let plans = self.job.plan.targets.iter();
        let plans = plans.map(|plan| (plan.target.to_string(), plan.state.clone()));
        let mut targets = self.job.state.targets.clone();
        targets.extend(plans);
        targets
    }

    /// State with what has been completed so far.
    fn partial_state(&self) -> State {
        let mut targets = self.final_targets();
        let (done, missing) = self.files.split_at(self.completed.get());
        for file in missing {
            let id = file.plan.target.as_str();
            let old = self.job.state.targets.get(id);
            let state = targets.entry(id.to_owned()).or_default();
            match old.and_then(|state| state.files.get(file.path)) {
                Some(record) => state.files.insert(file.path.clone(), record.clone()),
                None => state.files.remove(file.path),
            };
            let restore = |now: &mut Vec<JsonRecord>, before: &[JsonRecord]| {
                now.retain(|record| record.file != *file.path);
                let before = before.iter().filter(|record| record.file == *file.path);
                now.extend(before.cloned());
                now.sort();
            };
            let nothing = TargetState::default();
            let old = old.unwrap_or(&nothing);
            restore(&mut state.json_keys, &old.json_keys);
            restore(&mut state.json_entries, &old.json_entries);
        }
        targets.retain(|_, state| !state.is_empty());
        let needed = parents_of_records(&targets);
        let created = self.created.union(&self.folders);
        let created = created.filter(|folder| needed.contains(folder)).cloned();

        let mut containers = self.job.state.created.json_containers.clone();
        for file in done {
            if let Some((pointers, _)) = &file.json {
                containers.retain(|container| container.file != *file.path);
                containers.extend(pointers.iter().map(|pointer| Container {
                    file: file.path.clone(),
                    pointer: pointer.clone(),
                }));
            }
        }
        let used = used_containers(&targets);
        containers.retain(|container| used.contains(container));
        let created = Created {
            dirs: created.collect(),
            json_containers: containers,
        };
        State::new(targets, created, self.blocks())
    }

    /// Blocks registered with what has been completed so far.
    fn blocks(&self) -> Vec<BlockRecord> {
        let plan = &self.job.plan.blocks;
        let mut blocks = plan.records.clone();
        let done = self.blocks.borrow();
        for (index, edit) in plan.edits.iter().enumerate() {
            let is_same =
                |one: &&BlockRecord| one.file == edit.block.file && one.id == edit.block.id;
            let old = self.job.state.blocks.iter().find(is_same);
            let record = done.get(index).map_or(old, Option::as_ref);
            blocks.retain(|one| !is_same(&one));
            blocks.extend(record.cloned());
        }
        blocks.sort_by(|a, b| (a.file, &a.id).cmp(&(b.file, &b.id)));
        blocks
    }

    fn journal(&self) -> State {
        let files = self.files.iter().map(|file| {
            let after = file.after.as_ref();
            let is_whole = file.json.is_none();
            let record = file.plan.state.files.get(file.path);
            JournalFile {
                path: file.path.clone(),
                after: after.map(|(bytes, _)| ContentHash::of(bytes)),
                temp: file.temp.clone(),
                target: file.plan.target.to_string(),
                record: record.filter(|_| is_whole && after.is_some()).cloned(),
                json: file.json.as_ref().map(|(containers, before)| {
                    let in_file = |records: &[JsonRecord]| -> Vec<JsonRecord> {
                        let records = records.iter();
                        let records = records.filter(|record| record.file == *file.path);
                        records.cloned().collect()
                    };
                    JournalJson {
                        keys: in_file(&file.plan.state.json_keys),
                        entries: in_file(&file.plan.state.json_entries),
                        before: before.clone(),
                        containers: containers.clone(),
                    }
                }),
            }
        });
        let blocks = self.job.plan.blocks.edits.iter();
        let blocks = blocks.map(|edit| JournalBlock {
            file: edit.block.file,
            id: edit.block.id.clone(),
            record: edit.after.record.clone(),
        });
        let journal = Journal {
            files: files.collect(),
            dirs: self.folders.clone(),
            blocks: blocks.collect(),
        };
        let mut state = self.job.state.clone();
        state.created.dirs.clone_from(&self.created);
        let used = used_containers(&state.targets);
        state
            .created
            .json_containers
            .retain(|container| used.contains(container));
        state.with_journal(journal)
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

fn changed(path: &RelPath) -> Stop {
    let error = Diagnostic::error(
        PLAN_CHANGED,
        format!("`{path}` cambió mientras Hydor aplicaba el plan"),
        "repite la orden: tu versión sigue ahí",
    );
    failed(Some(path), error)
}

/// Every edit of a JSON file as one step.
fn edit_file<'a>(
    job: Job<'a>,
    plan: &'a TargetPlan,
    path: &'a RelPath,
    edits: &[(&JsonPointer, &JsonEdit)],
) -> Result<FileStep<'a>, Stop> {
    let bytes = match fs::read(job.root.join(path.as_str())) {
        Ok(bytes) => Some(bytes),
        Err(error) if error.kind() == io::ErrorKind::NotFound => None,
        Err(error) => return Err(failed(Some(path), io_error(path, &error))),
    };
    let operations = plan.changes.iter().flat_map(|change| &change.operations);
    let mut edited = operations.filter(|operation| operation.path() == path);
    let before = edited.next().and_then(FileOp::before);
    let text = bytes.as_deref().map(std::str::from_utf8);
    let text = text.transpose().map_err(|_| changed(path))?;
    if bytes.as_deref().map(ContentHash::of) != before {
        return Err(changed(path));
    }
    let containers = job.state.created.json_containers.iter();
    let ours = containers.filter(|container| container.file == *path);
    let ours = ours.map(|container| container.pointer.clone()).collect();
    let result = json_edit::apply_edits(text, edits, &ours).map_err(|_| changed(path))?;
    let arrays = edits.iter().filter_map(|(pointer, edit)| match edit {
        JsonEdit::Set { .. } | JsonEdit::Unset { .. } => None,
        _ => Some(JsonPlace::Array(pointer)),
    });
    let old = text.map(|text| json_edit::read(text, arrays));
    let old = old.transpose().map_err(|_| changed(path))?;
    let old = old.unwrap_or_default();
    let mut lost = Vec::new();
    for (array, edit) in edits {
        if let JsonEdit::Replace { old: hash, .. } | JsonEdit::Remove { old: hash, .. } = edit {
            let entries = old.entries(array).iter();
            lost.push(Occurrences {
                pointer: (*array).clone(),
                hash: *hash,
                count: entries.filter(|entry| json::hash(entry) == *hash).count(),
            });
        }
    }
    Ok(FileStep {
        plan,
        path,
        before,
        after: result
            .text
            .map(|text| (Cow::Owned(text.into_bytes()), false)),
        temp: None,
        json: Some((result.containers, lost)),
    })
}

/// Objects and arrays that hold some key or entry of Hydor.
fn used_containers(targets: &BTreeMap<String, TargetState>) -> BTreeSet<Container> {
    let places = targets.values().flat_map(TargetState::places);
    let containers = places.flat_map(|(file, place)| {
        place.containers().into_iter().map(|pointer| Container {
            file: file.clone(),
            pointer,
        })
    });
    containers.collect()
}

fn parents_of_records(targets: &BTreeMap<String, TargetState>) -> BTreeSet<RelPath> {
    let files = targets.values().flat_map(|state| {
        let shared = state.places().map(|(file, _)| file);
        state.files.keys().chain(shared)
    });
    files.flat_map(RelPath::parents).collect()
}
