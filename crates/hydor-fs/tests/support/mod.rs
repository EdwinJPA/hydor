//! Projects where a plan can be applied step by step.
#![allow(
    dead_code,
    clippy::unwrap_used,
    reason = "each test file uses a part, and test helpers may panic"
)]

use std::collections::{BTreeMap, BTreeSet};
use std::fs;
use std::ops::ControlFlow;
use std::path::Path;

use hydor_core::diagnostic::{Checked, Diagnostics, Location};
use hydor_core::document::SourceText;
use hydor_core::id::{Name, RelPath, ResourceId, ResourceKind, TargetId};
use hydor_core::ir::Ir;
use hydor_core::manifest::TargetOptions;
use hydor_core::reconcile::{Current, Force, Mode, Plan, reconcile};
use hydor_core::state::{Recovered, State};
use hydor_core::target::{Artifact, DesiredState, Target, Visibility};
use hydor_core::trust::Approvals;
use hydor_fs::apply::{Job, Stop, apply_until};
use hydor_fs::observe::{existing_folders, observe};
use hydor_fs::store::{STATE_FILE, read};
use tempfile::TempDir;

/// Target that owns the folder `out`.
struct Out;

impl Target for Out {
    fn id(&self) -> TargetId {
        TargetId::new("out")
    }

    fn may_own(&self, path: &RelPath) -> bool {
        path.as_str().starts_with("out/")
    }

    fn render(&self, _: &Ir, _: &TargetOptions) -> Result<Checked<DesiredState>, Diagnostics> {
        unreachable!("tests build the desired state")
    }
}

pub fn path(text: &str) -> RelPath {
    RelPath::parse(text).unwrap()
}

/// Files as `(path, content)`, all of one resource.
pub type Files<'a> = &'a [(&'a str, &'a str)];

pub fn desired(files: Files<'_>) -> DesiredState {
    let artifacts = files.iter().map(|(file, text)| Artifact {
        resource: ResourceId {
            pack: Name::parse("p").unwrap(),
            kind: ResourceKind::Skill,
            name: Name::parse("a").unwrap(),
        },
        visibility: Visibility::Private,
        path: path(file),
        source: Location::start(*file),
        bytes: text.as_bytes().to_vec(),
        executable: file.ends_with(".sh"),
    });
    DesiredState::new("test", artifacts.collect(), BTreeMap::new()).unwrap()
}

pub struct Project {
    pub folder: TempDir,
}

/// Plan together with what it was made from.
pub struct Prepared {
    pub plan: Plan,
    recovered: Recovered,
}

impl Project {
    pub fn new() -> Self {
        Self {
            folder: tempfile::tempdir().unwrap(),
        }
    }

    pub fn root(&self) -> &Path {
        self.folder.path()
    }

    pub fn write(&self, file: &str, text: &str) {
        let full = self.root().join(file);
        fs::create_dir_all(full.parent().unwrap()).unwrap();
        fs::write(full, text).unwrap();
    }

    pub fn text(&self, file: &str) -> Option<String> {
        fs::read_to_string(self.root().join(file)).ok()
    }

    pub fn state(&self) -> State {
        let Some(bytes) = read(self.root(), STATE_FILE).unwrap() else {
            return State::default();
        };
        let source = SourceText {
            file: STATE_FILE.into(),
            text: String::from_utf8(bytes).unwrap(),
        };
        State::parse(&source, &[&Out]).unwrap()
    }

    pub fn prepare(&self, files: Files<'_>) -> Prepared {
        let state = self.state();
        let observed = observe(self.root(), state.pending_paths()).unwrap();
        let folders = state.pending.iter().flat_map(|journal| &journal.dirs);
        let folders = existing_folders(self.root(), folders).unwrap();
        let recovered = state.recover(&observed, &folders);

        let desired = desired(files);
        let known = recovered
            .state
            .targets
            .get("out")
            .cloned()
            .unwrap_or_default();
        let wanted = desired.artifacts().iter().map(|artifact| &artifact.path);
        let observed = observe(self.root(), wanted.chain(known.files.keys())).unwrap();
        let current = Current {
            records: &known.files,
            folders: &recovered.state.created.dirs,
            temps: &recovered.temps,
            observed: &observed,
            mode: Mode::Sync,
            force: &Force::default(),
            approvals: &Approvals::default(),
        };
        let plan = Plan {
            targets: vec![reconcile(TargetId::new("out"), &desired, current)],
        };
        Prepared { plan, recovered }
    }

    pub fn apply(
        &self,
        prepared: &Prepared,
        checkpoint: &mut dyn FnMut() -> ControlFlow<()>,
    ) -> Result<(), Stop> {
        let job = Job {
            root: self.root(),
            plan: &prepared.plan,
            state: &prepared.recovered.state,
            temps: &prepared.recovered.temps,
            lock: Some("lock\n"),
            approvals: None,
        };
        apply_until(job, checkpoint)
    }

    /// Applies everything and expects no blockers.
    pub fn sync(&self, files: Files<'_>) -> Result<(), Stop> {
        let prepared = self.prepare(files);
        assert!(!prepared.plan.is_blocked(), "{:?}", prepared.plan);
        self.apply(&prepared, &mut || ControlFlow::Continue(()))
    }

    /// Files and folders under the root, except the ones of Hydor.
    pub fn tree(&self) -> BTreeSet<String> {
        fn visit(root: &Path, folder: &Path, found: &mut BTreeSet<String>) {
            for entry in fs::read_dir(folder).unwrap() {
                let full = entry.unwrap().path();
                let name = full.strip_prefix(root).unwrap().to_str().unwrap();
                let name = name.replace('\\', "/");
                if full.is_dir() {
                    visit(root, &full, found);
                    found.insert(name + "/");
                } else {
                    found.insert(name);
                }
            }
        }
        let mut found = BTreeSet::new();
        visit(self.root(), self.root(), &mut found);
        found.retain(|name| !name.starts_with(".hydor/") && name != "hydor.lock");
        found
    }
}

#[cfg(unix)]
pub fn link_folder(target: &Path, link: &Path) {
    std::os::unix::fs::symlink(target, link).unwrap();
}

#[cfg(windows)]
pub fn link_folder(target: &Path, link: &Path) {
    let made = std::process::Command::new("cmd")
        .args(["/C", "mklink", "/J"])
        .args([link, target])
        .output()
        .unwrap();
    assert!(made.status.success(), "mklink /J failed");
}

#[cfg(unix)]
pub fn link_file(target: &Path, link: &Path) {
    std::os::unix::fs::symlink(target, link).unwrap();
}

#[cfg(windows)]
pub fn link_file(target: &Path, link: &Path) {
    std::os::windows::fs::symlink_file(target, link).unwrap();
}

/// Whether the disk tells apart names that only differ in case.
pub fn tells_case_apart(folder: &Path) -> bool {
    fs::write(folder.join("probe"), "").unwrap();
    let apart = !folder.join("PROBE").exists();
    fs::remove_file(folder.join("probe")).unwrap();
    apart
}
