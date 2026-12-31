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

use hydor_core::blocks::Blocks;
use hydor_core::diagnostic::{Checked, Diagnostics, Location};
use hydor_core::document::SourceText;
use hydor_core::id::{Name, RelPath, ResourceId, ResourceKind, TargetId};
use hydor_core::ir::Ir;
use hydor_core::json::JsonPlace;
use hydor_core::manifest::TargetOptions;
use hydor_core::reconcile::{Current, Destination, Force, Mode, Plan, reconcile};
use hydor_core::state::{Recovered, State};
use hydor_core::target::{Artifact, Content, DesiredState, Target, Visibility};
use hydor_core::trust::Approvals;
use hydor_fs::apply::{Job, Stop, apply_until};
use hydor_fs::blocks::read_blocks;
use hydor_fs::git_layout::{GitLayout, git_layout};
use hydor_fs::observe::{existing_folders, observe, observe_json};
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

    fn may_edit(&self, file: &RelPath, _: JsonPlace<'_>) -> bool {
        file.as_str() == "out/s.json"
    }

    fn render(&self, _: &Ir, _: &TargetOptions) -> Result<Checked<DesiredState>, Diagnostics> {
        unreachable!("tests build the desired state")
    }
}

pub fn path(text: &str) -> RelPath {
    RelPath::parse(text).unwrap()
}

/// Files as `(path, content)`, all of one resource. `out/s.json#/hooks/Stop` is an entry of an
/// array of a JSON file, and `out/s.json#/keys/a`, a key.
pub type Files<'a> = &'a [(&'a str, &'a str)];

pub fn desired(files: Files<'_>) -> DesiredState {
    let artifacts = files.iter().map(|(place, text)| {
        let place = Destination::parse(place).unwrap();
        Artifact {
            resource: ResourceId {
                pack: Name::parse("p").unwrap(),
                kind: ResourceKind::Skill,
                name: Name::parse("a").unwrap(),
            },
            visibility: Visibility::Private,
            source: Location::start(place.path.as_str()),
            content: match place.pointer {
                Some(pointer) if pointer.keys()[0] == "keys" => Content::JsonKey {
                    pointer,
                    value: (*text).into(),
                },
                Some(array) => Content::JsonEntry {
                    array,
                    value: (*text).into(),
                },
                None => Content::File {
                    bytes: text.as_bytes().to_vec(),
                    executable: place.path.as_str().ends_with(".sh"),
                },
            },
            path: place.path,
        }
    });
    DesiredState::new("test", artifacts.collect(), BTreeMap::new()).unwrap()
}

/// What the user ignores, without a line break at the end.
pub const EXCLUDED: &str = "mío";

pub struct Project {
    pub folder: TempDir,
}

/// Plan together with what it was made from.
pub struct Prepared {
    pub plan: Plan,
    recovered: Recovered,
    git: Option<GitLayout>,
}

impl Project {
    pub fn new() -> Self {
        Self {
            folder: tempfile::tempdir().unwrap(),
        }
    }

    /// Project in a repository where the user already ignores something.
    pub fn in_repository() -> Self {
        let project = Self::new();
        project.make_repository();
        project
    }

    pub fn make_repository(&self) {
        self.write(".git/HEAD", "ref: refs/heads/main\n");
        self.write(".git/info/exclude", EXCLUDED);
        fs::create_dir(self.root().join(".git/objects")).unwrap();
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
        let mut observed = observe(self.root(), state.pending_paths()).unwrap();
        observe_json(self.root(), &mut observed, state.pending_places()).unwrap();
        let git = git_layout(self.root());
        let texts = read_blocks(self.root(), git.as_ref()).into_iter();
        observed.blocks = texts
            .filter_map(|(file, text)| Some((file, text.unwrap()?)))
            .collect();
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
        let paths = known
            .files
            .keys()
            .chain(known.places().map(|(file, _)| file));
        let mut observed = observe(self.root(), wanted.chain(paths)).unwrap();
        let places = desired.artifacts().iter();
        let places = places.filter_map(|artifact| Some((&artifact.path, artifact.place()?)));
        let places = places.chain(known.places());
        observe_json(self.root(), &mut observed, places).unwrap();
        let current = Current {
            known: &known,
            folders: &recovered.state.created.dirs,
            temps: &recovered.temps,
            observed: &observed,
            mode: Mode::Sync,
            force: &Force::default(),
            approvals: &Approvals::default(),
        };
        let target = reconcile(TargetId::new("out"), &desired, current);
        let private = desired.artifacts().iter();
        let private = private.map(|artifact| (&artifact.resource, &artifact.path));
        let known = known
            .files
            .iter()
            .map(|(path, record)| (&record.resource, path));
        let blocks = Blocks {
            repository: git.as_ref().map(|git| &git.repository),
            private: &private.collect(),
            known: &known.collect(),
            registered: &recovered.state.blocks,
            has_state: !target.state.is_empty(),
        };
        let blocks = blocks.plan(&read_blocks(self.root(), git.as_ref()));
        let plan = Plan {
            targets: vec![target],
            blocks,
        };
        Prepared {
            plan,
            recovered,
            git,
        }
    }

    pub fn apply(
        &self,
        prepared: &Prepared,
        checkpoint: &mut dyn FnMut() -> ControlFlow<()>,
    ) -> Result<(), Stop> {
        let job = Job {
            root: self.root(),
            git: prepared.git.as_ref(),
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
        found.retain(|name| {
            let is_own = name.starts_with(".hydor/") || name == "hydor.lock";
            !is_own && !name.starts_with(".git/")
        });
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
