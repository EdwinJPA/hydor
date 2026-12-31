//! `.hydor/state.json`: what Hydor generated in this copy of the project.

use std::collections::{BTreeMap, BTreeSet};

use serde::{Deserialize, Serialize};

use crate::blocks::{BlockFile, BlockRecord, lines_of};
use crate::diagnostic::{Code, Diagnostic, Diagnostics, Location, saturating_u32};
use crate::document::SourceText;
use crate::id::{ContentHash, RelPath, ResourceId};
use crate::json::{self, JsonFile, JsonPlace, JsonPointer};
use crate::reconcile::{Destination, Observation, Observed};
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
    /// Blocks in files that the user also edits.
    pub blocks: Vec<BlockRecord>,
    /// What a `sync` was about to do when it stopped.
    pub pending: Option<Journal>,
}

/// What a target generated.
#[derive(Debug, Clone, Default, PartialEq, Eq, Serialize, Deserialize)]
#[serde(deny_unknown_fields)]
pub struct TargetState {
    /// Whole files.
    pub files: BTreeMap<RelPath, Record>,
    /// Keys of objects of JSON files, sorted.
    pub json_keys: Vec<JsonRecord>,
    /// Entries of arrays of JSON files, sorted.
    pub json_entries: Vec<JsonRecord>,
}

impl TargetState {
    /// Whether something is registered at a destination.
    pub fn has(&self, destination: &Destination) -> bool {
        match &destination.pointer {
            None => self.files.contains_key(&destination.path),
            Some(pointer) => self
                .places()
                .any(|(file, place)| *file == destination.path && place.pointer() == pointer),
        }
    }

    /// Every file with something registered inside, and where.
    pub fn places(&self) -> impl Iterator<Item = (&RelPath, JsonPlace<'_>)> {
        places(&self.json_keys, &self.json_entries)
    }

    /// Whether nothing is registered.
    pub fn is_empty(&self) -> bool {
        self.files.is_empty() && self.json_keys.is_empty() && self.json_entries.is_empty()
    }
}

fn places<'a>(
    keys: &'a [JsonRecord],
    entries: &'a [JsonRecord],
) -> impl Iterator<Item = (&'a RelPath, JsonPlace<'a>)> {
    let keys = keys
        .iter()
        .map(|key| (&key.file, JsonPlace::Key(&key.pointer)));
    let entries = entries.iter();
    let entries = entries.map(|entry| (&entry.file, JsonPlace::Array(&entry.pointer)));
    keys.chain(entries)
}

/// Key of an object, or entry of an array, that Hydor manages.
#[derive(Debug, Clone, PartialEq, Eq, PartialOrd, Ord, Serialize, Deserialize)]
#[serde(deny_unknown_fields)]
pub struct JsonRecord {
    /// File.
    pub file: RelPath,
    /// The key, or the array of the entry.
    pub pointer: JsonPointer,
    /// Hash of the value, whatever its format.
    pub hash: ContentHash,
    /// Resource that generates it.
    pub resource: ResourceId,
    /// How it came to be managed.
    pub origin: Origin,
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
#[derive(Debug, Clone, Copy, PartialEq, Eq, PartialOrd, Ord, Serialize, Deserialize)]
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
    /// Objects and arrays of JSON files.
    pub json_containers: BTreeSet<Container>,
}

/// Object or array of a JSON file.
#[derive(Debug, Clone, PartialEq, Eq, PartialOrd, Ord, Serialize, Deserialize)]
#[serde(deny_unknown_fields)]
pub struct Container {
    /// File.
    pub file: RelPath,
    /// Position. The empty one is the whole file.
    pub pointer: JsonPointer,
}

/// What a `sync` is about to do.
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
#[serde(deny_unknown_fields)]
pub struct Journal {
    /// Every file that it touches.
    pub files: Vec<JournalFile>,
    /// Folders that it creates.
    pub dirs: BTreeSet<RelPath>,
    /// Blocks that it changes.
    pub blocks: Vec<JournalBlock>,
}

/// One block of a journal.
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
#[serde(deny_unknown_fields)]
pub struct JournalBlock {
    /// File.
    pub file: BlockFile,
    /// Name of the block.
    pub id: String,
    /// What is registered once it is done, if the block stays.
    pub record: Option<BlockRecord>,
}

/// One file of a journal.
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
#[serde(deny_unknown_fields)]
pub struct JournalFile {
    /// Destination.
    pub path: RelPath,
    /// Content after touching it, or nothing.
    pub after: Option<ContentHash>,
    /// Temporary file next to it.
    pub temp: Option<RelPath>,
    /// Target that it belongs to.
    pub target: String,
    /// What is registered once it is done, if it is a whole file.
    pub record: Option<Record>,
    /// What is registered once it is done, if it is a JSON file that the user also edits.
    pub json: Option<JournalJson>,
}

/// What an edit of a JSON file leaves registered, and how to know whether it was done.
#[derive(Debug, Clone, Default, PartialEq, Eq, Serialize, Deserialize)]
#[serde(deny_unknown_fields)]
pub struct JournalJson {
    /// Every key of Hydor in the file.
    pub keys: Vec<JsonRecord>,
    /// Every entry of Hydor in the file.
    pub entries: Vec<JsonRecord>,
    /// How many entries there were like each one that is removed or replaced.
    pub before: Vec<Occurrences>,
    /// Every object and array of Hydor in the file.
    pub containers: BTreeSet<JsonPointer>,
}

/// How many equal entries an array has.
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
#[serde(deny_unknown_fields)]
pub struct Occurrences {
    /// Array.
    pub pointer: JsonPointer,
    /// Hash of the entry.
    pub hash: ContentHash,
    /// How many there are.
    pub count: usize,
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
            blocks: Vec::new(),
            pending: None,
        }
    }
}

impl State {
    /// State with these records.
    pub fn new(
        targets: BTreeMap<String, TargetState>,
        created: Created,
        blocks: Vec<BlockRecord>,
    ) -> Self {
        Self {
            targets,
            created,
            blocks,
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
        let mut places = Vec::new();
        for (id, state) in &self.targets {
            let target = find(id)?;
            paths.extend(state.files.keys().map(|path| (target, path)));
            places.extend(state.places().map(|(file, place)| (target, file, place)));
        }
        for file in journal {
            let target = find(&file.target)?;
            let Some(json) = &file.json else {
                paths.push((target, &file.path));
                continue;
            };
            let mut records = json.keys.iter().chain(&json.entries);
            if records.any(|record| record.file != file.path) {
                return Err(foreign(&file.path));
            }
            let before = json.before.iter();
            let before = before.map(|before| (&file.path, JsonPlace::Array(&before.pointer)));
            let all = self::places(&json.keys, &json.entries).chain(before);
            places.extend(all.map(|(file, place)| (target, file, place)));
        }
        let mut folders = BTreeSet::new();
        for (target, path) in paths {
            if !target.may_own(path) {
                return Err(foreign(path));
            }
            folders.extend(path.parents());
        }
        let mut containers = BTreeSet::new();
        for (target, file, place) in places {
            if !target.may_edit(file, place) {
                return Err(foreign(file));
            }
            folders.extend(file.parents());
            let holders = place.containers().into_iter();
            containers.extend(holders.map(|pointer| (file, pointer)));
        }
        let created = self.created.json_containers.iter();
        let created = created.map(|one| (&one.file, &one.pointer));
        let planned = journal.iter().flat_map(|file| {
            let pointers = file.json.iter().flat_map(|json| &json.containers);
            pointers.map(|pointer| (&file.path, pointer))
        });
        let mut all = created.chain(planned);
        if let Some((file, _)) =
            all.find(|(file, pointer)| !containers.contains(&(*file, (*pointer).clone())))
        {
            return Err(foreign(file));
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

    /// Places of JSON files that must be observed to recover from an interrupted `sync`.
    pub fn pending_places(&self) -> impl Iterator<Item = (&RelPath, JsonPlace<'_>)> {
        let files = self.pending.iter().flat_map(|journal| &journal.files);
        files.flat_map(|file| {
            let old = self
                .targets
                .get(&file.target)
                .filter(|_| file.json.is_some());
            let old = old.into_iter().flat_map(TargetState::places);
            let new = file.json.iter();
            let new = new.flat_map(|json| places(&json.keys, &json.entries));
            old.chain(new).filter(|(path, _)| **path == file.path)
        })
    }

    /// Finds out how far an interrupted `sync` got. `folders` are the ones that exist.
    pub fn recover(mut self, observed: &Observed, folders: &BTreeSet<RelPath>) -> Recovered {
        let mut temps = Vec::new();
        if let Some(journal) = self.pending.take() {
            for file in journal.files {
                if let Some(json) = file.json {
                    let target = self.targets.entry(file.target).or_default();
                    let is_done = found_hash(observed, &file.path) == file.after;
                    let seen = observed
                        .json
                        .get(&file.path)
                        .and_then(|seen| seen.as_ref().ok());
                    let containers = &mut self.created.json_containers;
                    recover_json(&file.path, json, is_done, seen, target, containers);
                    temps.extend(file.temp);
                    continue;
                }
                if found_hash(observed, &file.path) == file.after {
                    let files = &mut self.targets.entry(file.target).or_default().files;
                    match file.record {
                        Some(record) => files.insert(file.path, record),
                        None => files.remove(&file.path),
                    };
                }
                temps.extend(file.temp);
            }
            for block in journal.blocks {
                let text = observed.blocks.get(&block.file);
                let found = text.and_then(|text| lines_of(text, &block.id));
                if found.as_ref() == block.record.as_ref().map(|record| &record.lines) {
                    let is_same = |one: &BlockRecord| one.file == block.file && one.id == block.id;
                    self.blocks.retain(|one| !is_same(one));
                    self.blocks.extend(block.record);
                }
            }
            let created = journal.dirs.into_iter();
            let created = created.filter(|folder| folders.contains(folder));
            self.created.dirs.extend(created);
        }
        Recovered { state: self, temps }
    }
}

fn found_hash(observed: &Observed, path: &RelPath) -> Option<ContentHash> {
    match observed.at(path) {
        Observation::Present(hash) => Some(*hash),
        _ => None,
    }
}

/// Decides what is registered of a JSON file. If somebody changed it after the edit, or instead of
/// it, each entry says whether it was done.
fn recover_json(
    path: &RelPath,
    journal: JournalJson,
    is_done: bool,
    seen: Option<&JsonFile>,
    target: &mut TargetState,
    containers: &mut BTreeSet<Container>,
) {
    let take = |records: &mut Vec<JsonRecord>| {
        let all = std::mem::take(records).into_iter();
        let (old, others) = all.partition(|record| record.file == *path);
        *records = others;
        old
    };
    let old_keys: Vec<JsonRecord> = take(&mut target.json_keys);
    let old: Vec<JsonRecord> = take(&mut target.json_entries);
    let (keys, entries) = (&mut target.json_keys, &mut target.json_entries);
    let mut possible = journal.containers;
    if is_done {
        keys.extend(journal.keys);
        entries.extend(journal.entries);
    } else {
        let nothing = JsonFile::default();
        let seen = seen.unwrap_or(&nothing);
        let count = |pointer: &JsonPointer, hash: ContentHash| {
            let entries = seen.entries(pointer).iter();
            entries.filter(|entry| json::hash(entry) == hash).count()
        };
        let is_same = |a: &JsonRecord, b: &JsonRecord| {
            (&a.pointer, a.hash, &a.resource) == (&b.pointer, b.hash, &b.resource)
        };
        let new = journal.entries.iter().filter(|new| {
            !old.iter().any(|old| is_same(old, new)) && count(&new.pointer, new.hash) > 0
        });
        let new: Vec<JsonRecord> = new.cloned().collect();
        let old = old.into_iter().filter(|old| {
            let mut before = journal.before.iter();
            let before = before.find(|one| one.pointer == old.pointer && one.hash == old.hash);
            let left = count(&old.pointer, old.hash);
            let is_wanted = journal.entries.contains(old);
            before.is_none_or(|before| left >= before.count) || (is_wanted && left > 0)
        });
        entries.extend(old);
        entries.extend(new);
        let has = |record: &JsonRecord| {
            let value = seen.keys.get(&record.pointer);
            value.is_some_and(|value| json::hash(value) == record.hash)
        };
        let new_keys = journal
            .keys
            .iter()
            .filter(|new| has(new) && !old_keys.contains(new));
        let new_keys: Vec<JsonRecord> = new_keys.cloned().collect();
        let old_keys = old_keys.into_iter().filter(|old| {
            let is_replaced = new_keys.iter().any(|new| new.pointer == old.pointer);
            !is_replaced && (has(old) || journal.keys.contains(old))
        });
        keys.extend(old_keys);
        keys.extend(new_keys);
        let mine = containers.iter().filter(|one| one.file == *path);
        possible.extend(mine.map(|one| one.pointer.clone()));
        possible.retain(|pointer| seen.containers.contains(pointer));
    }
    keys.sort();
    entries.sort();
    containers.retain(|one| one.file != *path);
    containers.extend(possible.into_iter().map(|pointer| Container {
        file: path.clone(),
        pointer,
    }));
}

const HELP: &str = "revísalo, o bórralo y ejecuta `hydor sync`, que adopta lo que siga igual";

fn invalid(source: &SourceText, error: &serde_json::Error) -> Diagnostic {
    let position = |value| saturating_u32(value).max(1);
    Diagnostic::error(INVALID, format!("`{}` no se entiende", source.file), HELP).at(Location {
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
    use serde_json::json;

    struct Fake;

    impl Target for Fake {
        fn id(&self) -> TargetId {
            TargetId::new("fake")
        }

        fn may_own(&self, path: &RelPath) -> bool {
            path.as_str().starts_with("out/")
        }

        fn may_edit(&self, file: &RelPath, place: JsonPlace<'_>) -> bool {
            let is_key = matches!(place, JsonPlace::Key(_));
            let start = if is_key { "servers" } else { "hooks" };
            file.as_str() == "cfg/s.json"
                && matches!(place.pointer().keys(), [first, _] if first == start)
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

    fn step(file: &str, after: Option<&str>) -> JournalFile {
        JournalFile {
            path: path(file),
            after: after.map(hash),
            temp: after.and_then(|_| temp_name(&path(file), 1)),
            target: "fake".into(),
            json: None,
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
                    ..TargetState::default()
                },
            )]),
            created: Created {
                dirs: BTreeSet::from([path("out")]),
                ..Created::default()
            },
            pending: Some(Journal {
                files: pending,
                dirs: BTreeSet::from([path("out/new")]),
                blocks: Vec::new(),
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
        let step = step("out/new/b", Some("dos"));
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
                "\"targets\": {\"otro\": {\"files\": {}, \"json_keys\": [], \"json_entries\": []}}"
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
            let mut step = step("out/a", Some("x"));
            step.temp = Some(path(temp));
            pending(step)
        };
        for valid in [
            registered("out/a"),
            with_temp("out/.hydor-0012.tmp"),
            pending(step("out/a", None)),
        ] {
            assert!(parse(valid.to_json().unwrap()).is_ok(), "{valid:?}");
        }
        let mut folder = registered("out/a");
        folder.created.dirs.insert(path("src"));
        for foreign in [
            registered("CLAUDE.md"),
            registered("src/main.rs"),
            pending(step("src/main.rs", None)),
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
            step("out/created", Some("n")),
            step("out/not-created", Some("n")),
            step("out/updated", Some("n")),
            step("out/not-updated", Some("n")),
            step("out/deleted", None),
            step("out/not-deleted", None),
            step("out/edited", Some("n")),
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
            ..Observed::default()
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

    const SETTINGS: &str = "cfg/s.json";

    fn array(name: &str) -> JsonPointer {
        JsonPointer::new(["hooks", name])
    }

    fn entry(owner: &str, name: &str, text: &str) -> JsonRecord {
        JsonRecord {
            file: path(SETTINGS),
            pointer: array(name),
            hash: json::hash(&json!(text)),
            resource: ResourceId::parse(&format!("p:hook/{owner}")).unwrap(),
            origin: Origin::Created,
        }
    }

    fn containers(name: &str) -> BTreeSet<JsonPointer> {
        array(name).with_parents().collect()
    }

    /// State that was changing the entries `old` for `new`. The old ones appeared once.
    fn editing(old: &[JsonRecord], new: &[JsonRecord]) -> State {
        let before = old.iter().filter(|old| !new.contains(old));
        let before = before.map(|old| Occurrences {
            pointer: old.pointer.clone(),
            hash: old.hash,
            count: 1,
        });
        let journal = JournalFile {
            json: Some(JournalJson {
                keys: Vec::new(),
                entries: new.to_vec(),
                before: before.collect(),
                containers: containers("Stop"),
            }),
            record: None,
            ..step(SETTINGS, Some("after"))
        };
        let mut state = state(&[], vec![]);
        let target = state.targets.get_mut("fake").unwrap();
        target.json_entries = old.to_vec();
        state.created.dirs = BTreeSet::from([path("cfg")]);
        let container = |pointer| Container {
            file: path(SETTINGS),
            pointer,
        };
        state.created.json_containers = containers("Stop").into_iter().map(container).collect();
        state.pending = Some(Journal {
            files: vec![journal],
            dirs: BTreeSet::new(),
            blocks: Vec::new(),
        });
        state
    }

    /// Entries and containers registered when the disk has a file with these entries.
    fn recovered(state: State, text: &str, entries: &[&str]) -> (Vec<JsonRecord>, usize) {
        let json = JsonFile {
            arrays: BTreeMap::from([(
                array("Stop"),
                entries.iter().map(|text| json!(text)).collect(),
            )]),
            containers: containers("Stop"),
            ..JsonFile::default()
        };
        let observed = Observed {
            files: BTreeMap::from([(path(SETTINGS), Observation::Present(hash(text)))]),
            json: BTreeMap::from([(path(SETTINGS), Ok(json))]),
            ..Observed::default()
        };
        let recovered = state.recover(&observed, &BTreeSet::new());
        let target = recovered.state.targets["fake"].json_entries.clone();
        (target, recovered.state.created.json_containers.len())
    }

    #[test]
    fn json_state_round_trips() {
        let state = editing(&[entry("a", "Stop", "S")], &[entry("a", "Stop", "D")]);
        assert_eq!(parse(state.to_json().unwrap()).unwrap(), state);
    }

    #[test]
    fn rejects_foreign_entries() {
        let change = |edit: &dyn Fn(&mut State)| {
            let mut state = editing(&[entry("a", "Stop", "S")], &[entry("a", "Stop", "D")]);
            edit(&mut state);
            code(state.to_json().unwrap())
        };
        let foreign = [
            change(&|state| {
                let target = state.targets.get_mut("fake").unwrap();
                target.json_entries[0].file = path("package.json");
            }),
            change(&|state| {
                let target = state.targets.get_mut("fake").unwrap();
                target.json_entries[0].pointer = JsonPointer::new(["permissions"]);
            }),
            change(&|state| {
                state.created.json_containers.insert(Container {
                    file: path(SETTINGS),
                    pointer: JsonPointer::new(["permissions"]),
                });
            }),
            change(&|state| {
                let json = state.pending.as_mut().unwrap().files[0]
                    .json
                    .as_mut()
                    .unwrap();
                json.entries[0].file = path("package.json");
            }),
            change(&|state| {
                let json = state.pending.as_mut().unwrap().files[0]
                    .json
                    .as_mut()
                    .unwrap();
                json.containers.insert(JsonPointer::new(["permissions"]));
            }),
            change(&|state| {
                state.pending.as_mut().unwrap().files[0].path = path("package.json");
            }),
        ];
        assert_eq!(foreign, [FOREIGN_DESTINATION; 6]);
    }

    #[test]
    fn a_key_is_not_an_array() {
        let mut state = editing(&[], &[]);
        state.pending = None;
        state.created.json_containers.clear();
        let mut key = entry("a", "Stop", "S");
        state
            .targets
            .get_mut("fake")
            .unwrap()
            .json_keys
            .push(key.clone());
        assert_eq!(code(state.to_json().unwrap()), FOREIGN_DESTINATION);
        key.pointer = JsonPointer::new(["servers", "db"]);
        state.targets.get_mut("fake").unwrap().json_keys = vec![key];
        assert!(parse(state.to_json().unwrap()).is_ok());
    }

    #[test]
    fn recovers_keys_after_later_edit() {
        let key = |name: &str, text: &str| JsonRecord {
            pointer: JsonPointer::new(["servers", name]),
            ..entry(name, "Stop", text)
        };
        let old = vec![key("a", "S"), key("b", "T"), key("c", "U")];
        let new = vec![key("a", "D"), key("b", "T"), key("d", "N")];
        let run = |values: &[(&str, &str)]| {
            let mut state = editing(&[], &[]);
            state.targets.get_mut("fake").unwrap().json_keys = old.clone();
            let journal = &mut state.pending.as_mut().unwrap().files[0];
            journal.json.as_mut().unwrap().keys = new.clone();
            let keys = values
                .iter()
                .map(|(name, text)| (JsonPointer::new(["servers", *name]), json!(text)));
            let json = JsonFile {
                keys: keys.collect(),
                ..JsonFile::default()
            };
            let observed = Observed {
                files: BTreeMap::from([(path(SETTINGS), Observation::Present(hash("editado")))]),
                json: BTreeMap::from([(path(SETTINGS), Ok(json))]),
                ..Observed::default()
            };
            let recovered = state.recover(&observed, &BTreeSet::new());
            recovered.state.targets["fake"].json_keys.clone()
        };
        let done = [("a", "D"), ("b", "T"), ("d", "N"), ("mío", "x")];
        assert_eq!(run(&done), new);
        assert_eq!(run(&[("a", "S"), ("b", "T"), ("c", "U")]), old);
        assert_eq!(run(&[("a", "x"), ("b", "x"), ("c", "x")]), [key("b", "T")]);
    }

    #[test]
    fn recovers_an_edit_that_was_done_or_not() {
        let (old, new) = (entry("a", "Stop", "S"), entry("a", "Stop", "D"));
        let state = || editing(std::slice::from_ref(&old), std::slice::from_ref(&new));
        assert_eq!(recovered(state(), "after", &["D"]), (vec![new.clone()], 3));
        assert_eq!(recovered(state(), "before", &["S"]), (vec![old.clone()], 3));
    }

    #[test]
    fn recovers_after_later_edit() {
        let (old, new) = (entry("a", "Stop", "S"), entry("a", "Stop", "D"));
        let same = entry("b", "Stop", "T");
        let from = [old.clone(), same.clone()];
        let changed = || editing(&from, &[new.clone(), same.clone()]);
        let found = |state, entries: &[&str]| recovered(state, "editado", entries).0;
        assert_eq!(
            found(changed(), &["mío", "D", "T"]),
            [same.clone(), new.clone()]
        );
        assert_eq!(found(changed(), &["mío", "S", "T"]), from);
        assert_eq!(found(changed(), &["mío"]), std::slice::from_ref(&same));
        let removed = || editing(&from, std::slice::from_ref(&same));
        assert_eq!(found(removed(), &["mío", "T"]), std::slice::from_ref(&same));
        assert_eq!(found(removed(), &["S", "T"]), from);
        let created = || editing(&[], std::slice::from_ref(&new));
        assert_eq!(found(created(), &["D"]), std::slice::from_ref(&new));
        assert_eq!(found(created(), &["mío"]), []);
    }

    #[test]
    fn recovers_when_there_are_equal_entries() {
        let (mine, other) = (entry("a", "Stop", "S"), entry("b", "Stop", "S"));
        let removed = |old: &[JsonRecord], new: &[JsonRecord]| {
            let mut state = editing(old, new);
            let journal = &mut state.pending.as_mut().unwrap().files[0];
            journal.json.as_mut().unwrap().before[0].count = 2;
            state
        };
        let found = |state, entries: &[&str]| recovered(state, "editado", entries).0;
        let state = || removed(std::slice::from_ref(&mine), &[]);
        assert_eq!(found(state(), &["S"]), []);
        assert_eq!(found(state(), &["S", "S"]), std::slice::from_ref(&mine));
        let both = [mine.clone(), other.clone()];
        let state = || removed(&both, std::slice::from_ref(&other));
        assert_eq!(found(state(), &["S"]), std::slice::from_ref(&other));
        assert_eq!(found(state(), &["S", "S"]), both);
        assert_eq!(found(state(), &["mío"]), []);
    }

    #[test]
    fn blocks_are_registered_only_if_they_were_written() {
        let blocks = |lines: &str| format!("mío\n# >>> hydor .\n{lines}# <<< hydor .\n");
        let record = |lines: &str| BlockRecord {
            file: BlockFile::Exclude,
            id: ".".to_owned(),
            lines: lines_of(&blocks(lines), ".").unwrap(),
            created_file: false,
            added_newline: true,
        };
        let run = |old: Option<BlockRecord>, new: Option<BlockRecord>, text: &str| {
            let mut state = state(&[], vec![]);
            state.blocks = old.into_iter().collect();
            state.pending.as_mut().unwrap().blocks = vec![JournalBlock {
                file: BlockFile::Exclude,
                id: ".".to_owned(),
                record: new,
            }];
            let observed = Observed {
                blocks: BTreeMap::from([(BlockFile::Exclude, text.to_owned())]),
                ..Observed::default()
            };
            state.recover(&observed, &BTreeSet::new()).state.blocks
        };
        let (old, new) = (record("/a\n"), record("/b\n"));
        assert_eq!(
            run(None, Some(new.clone()), &blocks("/b\n")),
            std::slice::from_ref(&new)
        );
        assert_eq!(run(None, Some(new.clone()), "mío\n"), []);
        let changed = |text: &str| run(Some(old.clone()), Some(new.clone()), text);
        assert_eq!(changed(&blocks("/b\n")), std::slice::from_ref(&new));
        assert_eq!(changed(&blocks("/a\n")), std::slice::from_ref(&old));
        let removed = |text: &str| run(Some(old.clone()), None, text);
        assert_eq!(removed("mío"), []);
        assert_eq!(removed(&blocks("/a\n")), std::slice::from_ref(&old));
    }

    #[test]
    fn containers_that_do_not_exist_are_forgotten() {
        let state = editing(&[], &[entry("a", "Stop", "D")]);
        let observed = Observed::default();
        let recovered = state.recover(&observed, &BTreeSet::new());
        assert!(recovered.state.created.json_containers.is_empty());
        assert!(recovered.state.targets["fake"].json_entries.is_empty());
    }

    #[test]
    fn folders_that_were_not_created_are_not_registered() {
        let only = BTreeSet::from([path("out")]);
        let recovered = state(&[], vec![]).recover(&Observed::default(), &only);
        assert_eq!(recovered.state.created.dirs, only);
    }
}
