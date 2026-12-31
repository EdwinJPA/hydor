//! `.hydor/state.json`: what Hydor generated in this copy of the project.

use std::collections::{BTreeMap, BTreeSet};

use serde::{Deserialize, Serialize};

use crate::diagnostic::{Code, Diagnostic, Diagnostics, Location, saturating_u32};
use crate::document::SourceText;
use crate::id::{ContentHash, RelPath, ResourceId};
use crate::reconcile::{Observation, Observed};
use crate::target::Target;

/// The state cannot be read.
pub const INVALID: Code = Code::new("state.invalid");
/// The state is newer than this version of Hydor.
pub const UNSUPPORTED_VERSION: Code = Code::new("state.unsupported_version");
/// The state names something that Hydor would never generate.
pub const FOREIGN_DESTINATION: Code = Code::new("state.foreign_destination");

/// Every code of this module.
pub const CODES: &[Code] = &[INVALID, UNSUPPORTED_VERSION, FOREIGN_DESTINATION];

/// Everything that Hydor registered.
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
#[serde(deny_unknown_fields)]
pub struct State {
    schema_version: u32,
    /// What each target generated.
    pub targets: BTreeMap<String, TargetState>,
    /// What had to be created to hold it.
    pub created: Created,
    /// What a `sync` was about to do when it stopped.
    pub pending: Option<Journal>,
}

/// What a target generated.
#[derive(Debug, Clone, Default, PartialEq, Eq, Serialize, Deserialize)]
#[serde(deny_unknown_fields)]
pub struct TargetState {
    /// Whole files.
    pub files: BTreeMap<RelPath, Record>,
}

/// Something that Hydor manages.
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
#[serde(deny_unknown_fields)]
pub struct Record {
    /// Content that Hydor left.
    pub hash: ContentHash,
    /// Resource that generates it.
    pub resource: ResourceId,
    /// How it came to be managed.
    pub origin: Origin,
}

/// How something came to be managed.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "snake_case")]
pub enum Origin {
    /// Hydor wrote it.
    Created,
    /// It already existed with the desired content.
    Adopted,
}

/// What had to be created to hold the generated files.
#[derive(Debug, Clone, Default, PartialEq, Eq, Serialize, Deserialize)]
#[serde(deny_unknown_fields)]
pub struct Created {
    /// Folders.
    pub dirs: BTreeSet<RelPath>,
}

/// What a `sync` is about to do.
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
#[serde(deny_unknown_fields)]
pub struct Journal {
    /// Plan being applied.
    pub plan_hash: ContentHash,
    /// Every file that it touches.
    pub files: Vec<JournalFile>,
    /// Folders that it creates.
    pub dirs: BTreeSet<RelPath>,
}

/// One file of a journal.
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
#[serde(deny_unknown_fields)]
pub struct JournalFile {
    /// Destination.
    pub path: RelPath,
    /// Content before touching it, or nothing.
    pub before: Option<ContentHash>,
    /// Content after touching it, or nothing.
    pub after: Option<ContentHash>,
    /// Temporary file next to it.
    pub temp: Option<RelPath>,
    /// Target that it belongs to.
    pub target: String,
    /// What is registered once it is done.
    pub record: Option<Record>,
}

/// State after finding out how far an interrupted `sync` got.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct Recovered {
    /// State without a journal.
    pub state: State,
    /// Temporary files that it may have left behind.
    pub temps: Vec<RelPath>,
}

impl Default for State {
    fn default() -> Self {
        Self {
            schema_version: 1,
            targets: BTreeMap::new(),
            created: Created::default(),
            pending: None,
        }
    }
}

impl State {
    /// State with these records.
    pub fn new(targets: BTreeMap<String, TargetState>, created: Created) -> Self {
        Self {
            targets,
            created,
            ..Self::default()
        }
    }

    /// The same state while a journal is pending.
    #[must_use]
    pub fn with_journal(mut self, journal: Journal) -> Self {
        self.pending = Some(journal);
        self
    }

    /// Reads and validates a state. A repository can bring one, so it is not trusted.
    ///
    /// # Errors
    ///
    /// Fails if it is not valid or names something that no target would generate.
    pub fn parse(source: &SourceText, targets: &[&dyn Target]) -> Result<Self, Diagnostics> {
        #[derive(Deserialize)]
        struct Version {
            schema_version: u32,
        }
        let text = &source.text;
        let version: Version =
            serde_json::from_str(text).map_err(|error| invalid(source, &error))?;
        if version.schema_version > 1 {
            return Err(Diagnostic::error(
                UNSUPPORTED_VERSION,
                format!(
                    "`{}` lo escribió una versión posterior de Hydor",
                    source.file
                ),
                "actualiza Hydor",
            )
            .into());
        }
        let state: Self = serde_json::from_str(text).map_err(|error| invalid(source, &error))?;
        state.check(source, targets)?;
        Ok(state)
    }

    fn check(&self, source: &SourceText, targets: &[&dyn Target]) -> Result<(), Diagnostic> {
        let foreign = |path: &RelPath| {
            Diagnostic::error(
                FOREIGN_DESTINATION,
                format!("`{}` registra `{path}`, que Hydor nunca generaría", source.file),
                "borra ese archivo del repositorio y ejecuta `hydor sync`; no te fíes de su contenido",
            )
            .at(Location::start(&source.file))
        };
        let find = |id: &str| {
            let mut found = targets.iter().filter(|target| target.id().as_str() == id);
            found.next().ok_or_else(|| {
                Diagnostic::error(
                    INVALID,
                    format!("`{}` nombra el target `{id}`, que no existe", source.file),
                    HELP,
                )
                .at(Location::start(&source.file))
            })
        };
        let journal: &[JournalFile] = self.pending.as_ref().map_or(&[], |journal| &journal.files);
        let mut paths = Vec::new();
        for (id, state) in &self.targets {
            let target = find(id)?;
            paths.extend(state.files.keys().map(|path| (target, path)));
        }
        for file in journal {
            paths.push((find(&file.target)?, &file.path));
        }
        let mut folders = BTreeSet::new();
        for (target, path) in paths {
            if !target.may_own(path) {
                return Err(foreign(path));
            }
            folders.extend(path.parents());
        }
        for file in journal {
            if let Some(temp) = file
                .temp
                .as_ref()
                .filter(|temp| !is_temp_of(temp, &file.path))
            {
                return Err(foreign(temp));
            }
        }
        let pending = self.pending.iter().flat_map(|journal| &journal.dirs);
        let mut created = self.created.dirs.iter().chain(pending);
        match created.find(|folder| !folders.contains(folder)) {
            Some(folder) => Err(foreign(folder)),
            None => Ok(()),
        }
    }

    /// Text of the file.
    ///
    /// # Errors
    ///
    /// Never fails in practice: every key is text.
    pub fn to_json(&self) -> serde_json::Result<String> {
        serde_json::to_string_pretty(self).map(|text| text + "\n")
    }

    /// Paths that must be observed to recover from an interrupted `sync`.
    pub fn pending_paths(&self) -> impl Iterator<Item = &RelPath> {
        let journal = self.pending.iter();
        journal.flat_map(|journal| journal.files.iter().map(|file| &file.path))
    }

    /// Finds out how far an interrupted `sync` got. `folders` are the ones that exist.
    pub fn recover(mut self, observed: &Observed, folders: &BTreeSet<RelPath>) -> Recovered {
        let mut temps = Vec::new();
        if let Some(journal) = self.pending.take() {
            for file in journal.files {
                let found = match observed.at(&file.path) {
                    Observation::Present(hash) => Some(*hash),
                    _ => None,
                };
                if found == file.after {
                    let files = &mut self.targets.entry(file.target).or_default().files;
                    match file.record {
                        Some(record) => files.insert(file.path, record),
                        None => files.remove(&file.path),
                    };
                }
                temps.extend(file.temp);
            }
            let created = journal.dirs.into_iter();
            let created = created.filter(|folder| folders.contains(folder));
            self.created.dirs.extend(created);
        }
        Recovered { state: self, temps }
    }
}

const HELP: &str = "revísalo, o bórralo y ejecuta `hydor sync`, que adopta lo que siga igual";

fn invalid(source: &SourceText, error: &serde_json::Error) -> Diagnostic {
    let position = |value| saturating_u32(value).max(1);
    Diagnostic::error(
        INVALID,
        format!("`{}` no se entiende: {error}", source.file),
        HELP,
    )
    .at(Location {
        file: source.file.clone(),
        line: position(error.line()),
        column: position(error.column()),
    })
}

/// Name of a temporary file next to another one.
pub fn temp_name(path: &RelPath, number: usize) -> Option<RelPath> {
    let folder = path.as_str().rsplit_once('/').map(|(folder, _)| folder);
    let prefix = folder.map_or_else(String::new, |folder| format!("{folder}/"));
    RelPath::parse(&format!("{prefix}.hydor-{number:04}.tmp")).ok()
}

fn is_temp_of(temp: &RelPath, path: &RelPath) -> bool {
    let name = temp.components().last().unwrap_or_default();
    let number = name.strip_prefix(".hydor-");
    let number = number.and_then(|rest| rest.strip_suffix(".tmp"));
    let is_number = |digits: &&str| digits.bytes().all(|digit| digit.is_ascii_digit());
    let number = number
        .filter(is_number)
        .and_then(|digits| digits.parse().ok());
    number.and_then(|number| temp_name(path, number)).as_ref() == Some(temp)
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::diagnostic::Checked;
    use crate::id::{Name, ResourceKind, TargetId};
    use crate::ir::Ir;
    use crate::manifest::TargetOptions;
    use crate::target::DesiredState;

    struct Fake;

    impl Target for Fake {
        fn id(&self) -> TargetId {
            TargetId::new("fake")
        }

        fn may_own(&self, path: &RelPath) -> bool {
            path.as_str().starts_with("out/")
        }

        fn render(
            &self,
            _ir: &Ir,
            _options: &TargetOptions,
        ) -> Result<Checked<DesiredState>, Diagnostics> {
            unreachable!("the state never renders")
        }
    }

    fn path(text: &str) -> RelPath {
        RelPath::parse(text).unwrap()
    }

    fn hash(text: &str) -> ContentHash {
        ContentHash::of(text.as_bytes())
    }

    fn record(text: &str, origin: Origin) -> Record {
        Record {
            hash: hash(text),
            resource: ResourceId {
                pack: Name::parse("p").unwrap(),
                kind: ResourceKind::Skill,
                name: Name::parse("a").unwrap(),
            },
            origin,
        }
    }

    fn step(file: &str, before: Option<&str>, after: Option<&str>) -> JournalFile {
        JournalFile {
            path: path(file),
            before: before.map(hash),
            after: after.map(hash),
            temp: after.and_then(|_| temp_name(&path(file), 1)),
            target: "fake".into(),
            record: after.map(|text| record(text, Origin::Created)),
        }
    }

    fn state(files: &[(&str, &str)], pending: Vec<JournalFile>) -> State {
        let files = files
            .iter()
            .map(|(file, text)| (path(file), record(text, Origin::Adopted)));
        State {
            targets: BTreeMap::from([(
                "fake".to_owned(),
                TargetState {
                    files: files.collect(),
                },
            )]),
            created: Created {
                dirs: BTreeSet::from([path("out")]),
            },
            pending: Some(Journal {
                plan_hash: hash("plan"),
                files: pending,
                dirs: BTreeSet::from([path("out/new")]),
            }),
            ..State::default()
        }
    }

    fn parse(text: String) -> Result<State, Diagnostics> {
        let source = SourceText {
            file: ".hydor/state.json".into(),
            text,
        };
        State::parse(&source, &[&Fake])
    }

    fn code(text: String) -> Code {
        parse(text).unwrap_err().as_slice()[0].code
    }

    #[test]
    fn state_round_trips() {
        let step = step("out/new/b", None, Some("dos"));
        let state = state(&[("out/a", "uno")], vec![step]);
        assert_eq!(parse(state.to_json().unwrap()).unwrap(), state);
    }

    #[test]
    fn rejects_text_that_is_not_a_state() {
        let valid = State::default().to_json().unwrap();
        for text in ["", "{", "[]", "{}", "{\"schema_version\": 1}"] {
            assert_eq!(code(text.to_owned()), INVALID, "{text}");
        }
        assert_eq!(code(valid.replace("created", "creado")), INVALID);
        assert_eq!(
            code(valid.replace(
                "\"targets\": {}",
                "\"targets\": {\"otro\": {\"files\": {}}}"
            )),
            INVALID
        );
        assert_eq!(
            code("{\"schema_version\": 2, \"new\": 1}".to_owned()),
            UNSUPPORTED_VERSION
        );
    }

    #[test]
    fn rejects_foreign_destinations() {
        let registered = |file: &str| {
            let mut state = state(&[(file, "x")], vec![]);
            state.created.dirs.clear();
            state.pending = None;
            state
        };
        let pending = |step: JournalFile| {
            let mut state = state(&[], vec![step]);
            state.created.dirs.clear();
            if let Some(journal) = &mut state.pending {
                journal.dirs.clear();
            }
            state
        };
        let with_temp = |temp: &str| {
            let mut step = step("out/a", None, Some("x"));
            step.temp = Some(path(temp));
            pending(step)
        };
        for valid in [
            registered("out/a"),
            with_temp("out/.hydor-0012.tmp"),
            pending(step("out/a", Some("x"), None)),
        ] {
            assert!(parse(valid.to_json().unwrap()).is_ok(), "{valid:?}");
        }
        let mut folder = registered("out/a");
        folder.created.dirs.insert(path("src"));
        for foreign in [
            registered("CLAUDE.md"),
            registered("src/main.rs"),
            pending(step("src/main.rs", Some("x"), None)),
            with_temp("src/main.rs"),
            with_temp("out/main.rs"),
            with_temp("out/x/.hydor-0001.tmp"),
            with_temp("out/.hydor-.tmp"),
            with_temp("out/.hydor-1a.tmp"),
            folder,
        ] {
            assert_eq!(
                code(foreign.to_json().unwrap()),
                FOREIGN_DESTINATION,
                "{foreign:?}"
            );
        }
        let escaping = registered("out/a")
            .to_json()
            .unwrap()
            .replace("out/a", "../a");
        assert_eq!(code(escaping), INVALID);
    }

    #[test]
    fn recovers_each_step() {
        let steps = vec![
            step("out/created", None, Some("n")),
            step("out/not-created", None, Some("n")),
            step("out/updated", Some("v"), Some("n")),
            step("out/not-updated", Some("v"), Some("n")),
            step("out/deleted", Some("v"), None),
            step("out/not-deleted", Some("v"), None),
            step("out/edited", Some("v"), Some("n")),
        ];
        let known = [
            "updated",
            "not-updated",
            "deleted",
            "not-deleted",
            "edited",
            "other",
        ];
        let known: Vec<String> = known.iter().map(|name| format!("out/{name}")).collect();
        let known: Vec<(&str, &str)> = known.iter().map(|name| (name.as_str(), "v")).collect();
        let disk = [
            ("out/created", "n"),
            ("out/updated", "n"),
            ("out/not-updated", "v"),
            ("out/not-deleted", "v"),
            ("out/edited", "mío"),
        ];
        let observed = Observed {
            files: disk
                .iter()
                .map(|(file, text)| (path(file), Observation::Present(hash(text))))
                .collect(),
        };
        let folders = BTreeSet::from([path("out"), path("out/new")]);
        let recovered = state(&known, steps).recover(&observed, &folders);

        let files = &recovered.state.targets["fake"].files;
        let new = record("n", Origin::Created);
        let old = record("v", Origin::Adopted);
        let expected = BTreeMap::from([
            (path("out/created"), new.clone()),
            (path("out/updated"), new),
            (path("out/not-updated"), old.clone()),
            (path("out/not-deleted"), old.clone()),
            (path("out/edited"), old.clone()),
            (path("out/other"), old),
        ]);
        assert_eq!(files, &expected);
        assert_eq!(recovered.state.pending, None);
        assert_eq!(recovered.state.created.dirs, folders);
        assert_eq!(recovered.temps, vec![path("out/.hydor-0001.tmp"); 5]);
    }

    #[test]
    fn folders_that_were_not_created_are_not_registered() {
        let only = BTreeSet::from([path("out")]);
        let recovered = state(&[], vec![]).recover(&Observed::default(), &only);
        assert_eq!(recovered.state.created.dirs, only);
    }
}
