//! Blocks that Hydor keeps in text files of git: what it hides and what goes to new worktrees.
//!
//! The rows are the ones of `docs/specs/lock-and-state.md`.

use std::collections::{BTreeMap, BTreeSet};
use std::ops::Range;

use serde::{Deserialize, Serialize};

use crate::diagnostic::{Code, Diagnostic};
use crate::id::{ContentHash, RelPath, ResourceId, ResourceKind};

/// A mark of a block is missing or repeated.
pub const BROKEN_BLOCK: Code = Code::new("fs.broken_block");
/// Somebody wrote inside a block.
pub const BLOCK_RESTORED: Code = Code::new("fs.block_restored");
/// New worktrees do not get what Hydor generates.
pub const WORKTREE_UNSUPPORTED: Code = Code::new("fs.worktree_unsupported");

/// The project was moved and its old block is still there.
pub const BLOCK_LEFT: Code = Code::new("fs.block_left");

/// Every code of this module.
pub const CODES: &[Code] = &[
    BROKEN_BLOCK,
    BLOCK_RESTORED,
    BLOCK_LEFT,
    WORKTREE_UNSUPPORTED,
];

/// Text file where Hydor keeps a block.
#[derive(Debug, Clone, Copy, PartialEq, Eq, PartialOrd, Ord, Serialize, Deserialize)]
pub enum BlockFile {
    /// What git ignores only in this copy of the repository.
    #[serde(rename = ".git/info/exclude")]
    Exclude,
    /// What Claude Code copies to a new worktree.
    #[serde(rename = ".worktreeinclude")]
    WorktreeInclude,
}

impl BlockFile {
    /// Name for people.
    pub fn as_str(self) -> &'static str {
        match self {
            Self::Exclude => ".git/info/exclude",
            Self::WorktreeInclude => ".worktreeinclude",
        }
    }
}

/// Block that Hydor wrote.
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
#[serde(deny_unknown_fields)]
pub struct BlockRecord {
    /// File.
    pub file: BlockFile,
    /// Name of the block.
    pub id: String,
    /// Its lines.
    pub lines: BTreeSet<String>,
    /// Whether Hydor created the file.
    pub created_file: bool,
    /// Whether Hydor added a line break at the end of what there was.
    pub added_newline: bool,
}

/// What a block must have.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct Block {
    /// File.
    pub file: BlockFile,
    /// Name of the block: other projects and worktrees have theirs in the same file.
    pub id: String,
    /// Lines that it must have. Without any, it goes away.
    pub lines: BTreeSet<String>,
    /// What Hydor registered about it.
    pub registered: Option<BlockRecord>,
}

/// File after putting a block in it.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct Rewritten {
    /// New text, or nothing if the file should not exist.
    pub text: Option<String>,
    /// Whether it differs from what there was.
    pub has_changes: bool,
    /// What is registered about the block, if it stays.
    pub record: Option<BlockRecord>,
    /// Lines that the user wrote inside the block, which are now after it.
    pub moved: Vec<String>,
}

/// A mark of the block is missing or repeated.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct BrokenBlock;

impl Block {
    /// Puts the block in the text of its file, if it exists.
    ///
    /// # Errors
    ///
    /// Fails if it is not clear where the block starts and ends.
    pub fn rewrite(&self, text: Option<&str>) -> Result<Rewritten, BrokenBlock> {
        let old = text.unwrap_or_default();
        let found = find(old, &self.id)?;
        let registered = self.registered.as_ref().filter(|_| text.is_some());
        let line_break = if old.contains("\r\n") { "\r\n" } else { "\n" };
        let mut record = BlockRecord {
            file: self.file,
            id: self.id.clone(),
            lines: self.lines.clone(),
            created_file: registered.map_or(text.is_none(), |record| record.created_file),
            added_newline: registered.is_some_and(|record| record.added_newline),
        };
        let Some(place) = found else {
            if self.lines.is_empty() {
                return Ok(Rewritten::same(text));
            }
            let added = if old.is_empty() || old.ends_with('\n') {
                ""
            } else {
                line_break
            };
            record.added_newline = !added.is_empty();
            let block = self.text(line_break);
            return Ok(Rewritten {
                text: Some(format!("{old}{added}{block}")),
                has_changes: true,
                record: Some(record),
                moved: Vec::new(),
            });
        };
        let lines: Vec<&str> = old[place.inside.clone()].lines().collect();
        let is_ours = place.digest == Some(digest(lines.iter().copied()));
        if is_ours && !self.lines.is_empty() && lines.iter().copied().eq(self.lines.iter()) {
            return Ok(Rewritten {
                record: Some(record),
                ..Rewritten::same(text)
            });
        }
        let is_known = |line: &str| {
            let registered = registered.map(|record| &record.lines);
            let mut known = registered.into_iter().chain([&self.lines]);
            known.any(|known| known.contains(line))
        };
        let moved = lines.iter().filter(|line| !is_ours && !is_known(line));
        let moved: Vec<String> = moved.map(|line| (*line).to_owned()).collect();
        let kept = moved.iter().map(|line| format!("{line}{line_break}"));
        let after = format!("{}{}", kept.collect::<String>(), &old[place.whole.end..]);
        let mut before = &old[..place.whole.start];
        if self.lines.is_empty() {
            if record.added_newline && after.is_empty() {
                before = before.strip_suffix('\n').unwrap_or(before);
                before = before.strip_suffix('\r').unwrap_or(before);
            }
            let left = format!("{before}{after}");
            return Ok(Rewritten {
                text: (!(record.created_file && left.is_empty())).then_some(left),
                has_changes: true,
                record: None,
                moved,
            });
        }
        Ok(Rewritten {
            text: Some(format!("{before}{}{after}", self.text(line_break))),
            has_changes: true,
            record: Some(record),
            moved,
        })
    }

    fn text(&self, line_break: &str) -> String {
        let (start, end) = marks(&self.id);
        let lines = self.lines.iter().map(String::as_str);
        let end = format!("{end} {}", digest(lines.clone()));
        let lines = [start.as_str()]
            .into_iter()
            .chain(lines)
            .chain([end.as_str()]);
        lines.map(|line| format!("{line}{line_break}")).collect()
    }
}

impl Rewritten {
    fn same(text: Option<&str>) -> Self {
        Self {
            text: text.map(str::to_owned),
            has_changes: false,
            record: None,
            moved: Vec::new(),
        }
    }
}

/// Marks of a block. The last one ends with a digest of the lines, which tells whether somebody
/// changed them even if nothing is registered.
fn marks(id: &str) -> (String, String) {
    (format!("# >>> hydor {id}"), format!("# <<< hydor {id}"))
}

/// Digits of the digest of a block.
const DIGITS: usize = 12;

fn digest<'a>(lines: impl Iterator<Item = &'a str>) -> String {
    let lines: String = lines.map(|line| format!("{line}\n")).collect();
    let hash = ContentHash::of(lines.as_bytes()).to_string();
    let digits = hash.trim_start_matches("sha256:").chars();
    digits.take(DIGITS).collect()
}

/// Where a block is: with its marks, and only its lines.
struct Place {
    whole: Range<usize>,
    inside: Range<usize>,
    digest: Option<String>,
}

fn find(text: &str, id: &str) -> Result<Option<Place>, BrokenBlock> {
    let (start, end) = marks(id);
    let mut starts = Vec::new();
    let mut ends = Vec::new();
    let mut position = 0;
    for line in text.split_inclusive('\n') {
        let next = position + line.len();
        let content = line.trim_end();
        let after = content
            .strip_prefix(&end)
            .and_then(|after| after.strip_prefix(' '));
        let is_digest = |after: &&str| {
            after.len() == DIGITS && after.bytes().all(|byte| byte.is_ascii_hexdigit())
        };
        if content == start.trim_end() {
            starts.push(position..next);
        } else if let Some(digest) = after.filter(is_digest) {
            ends.push((position..next, Some(digest.to_owned())));
        } else if content == end.trim_end() {
            ends.push((position..next, None));
        }
        position = next;
    }
    match (starts.as_slice(), ends.as_slice()) {
        ([], []) => Ok(None),
        ([start], [(end, digest)]) if start.end <= end.start => Ok(Some(Place {
            whole: start.start..end.end,
            inside: start.end..end.start,
            digest: digest.clone(),
        })),
        _ => Err(BrokenBlock),
    }
}

/// Lines that a block has now, if there is one and it is clear where it is.
pub fn lines_of(text: &str, id: &str) -> Option<BTreeSet<String>> {
    let place = find(text, id).ok()??;
    Some(text[place.inside].lines().map(str::to_owned).collect())
}

/// Repository that holds a project.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct Repository {
    /// Name of the block of this project in the files that all its copies share.
    pub id: String,
    /// Folder of the project inside the repository. Empty if it is the root.
    pub prefix: String,
}

/// Text of each file that can have a block, if it exists, or why it cannot be used.
pub type BlockTexts = BTreeMap<BlockFile, Result<Option<String>, Diagnostic>>;

/// Everything needed to know which blocks a project needs.
#[derive(Debug, Clone, Copy)]
pub struct Blocks<'a> {
    /// Repository, unless the project is not in one.
    pub repository: Option<&'a Repository>,
    /// Files that Hydor generates and nobody commits.
    pub private: &'a BTreeSet<(&'a ResourceId, &'a RelPath)>,
    /// Blocks that Hydor registered before.
    pub registered: &'a [BlockRecord],
    /// Whether Hydor will have something registered.
    pub has_state: bool,
}

/// What to do with the blocks of a project.
#[derive(Debug, Clone, Default, PartialEq, Eq)]
pub struct BlockPlan {
    /// Blocks that change.
    pub edits: Vec<BlockEdit>,
    /// Blocks that will be registered once everything is applied.
    pub records: Vec<BlockRecord>,
    /// Reasons why nothing can be applied.
    pub blockers: Vec<Diagnostic>,
    /// Explains what is not done as the user could expect.
    pub notes: Vec<Diagnostic>,
}

/// Change of one block.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct BlockEdit {
    /// What the block must have.
    pub block: Block,
    /// Text of the file when planning.
    pub before: Option<String>,
    /// How the file would be then.
    pub after: Rewritten,
}

const STATE_FOLDER: &str = "/.hydor/";
const STATE_FILE: &str = "/.hydor/state.json";
const INCLUDE_FILE: &str = "/.worktreeinclude";
/// What a person changes only in one copy of a project.
const LOCAL_FILE: &str = "/hydor.local.toml";

impl Blocks<'_> {
    /// Compares the blocks that the project needs with the ones that it has.
    pub fn plan(&self, texts: &BlockTexts) -> BlockPlan {
        let mut plan = BlockPlan::default();
        let prefix = self.repository.map_or("", |one| one.prefix.as_str());
        let has_private = !self.private.is_empty();
        let is_root = self.repository.is_some() && prefix.is_empty();
        let included = self.lines("", &[STATE_FILE, INCLUDE_FILE, LOCAL_FILE]);
        let included = included.into_iter().filter(|_| is_root && has_private);
        let include = Block {
            file: BlockFile::WorktreeInclude,
            id: ".".to_owned(),
            lines: included.collect(),
            registered: self.registered(BlockFile::WorktreeInclude, "."),
        };
        self.add(&mut plan, include, texts);
        let Some(repository) = self.repository else {
            return plan;
        };
        let is_ours = plan.records.iter().any(|record| record.created_file);
        let own: &[&str] = match (self.has_state, is_ours) {
            (true, true) => &[STATE_FOLDER, LOCAL_FILE, INCLUDE_FILE],
            (true, false) => &[STATE_FOLDER, LOCAL_FILE],
            (false, _) => &[],
        };
        let exclude = Block {
            file: BlockFile::Exclude,
            id: repository.id.clone(),
            lines: self.lines(prefix, own),
            registered: self.registered(BlockFile::Exclude, &repository.id),
        };
        self.add(&mut plan, exclude, texts);
        let folder = if is_root { "." } else { prefix };
        let is_of_a_copy = |id: &str| {
            let after = id.strip_prefix(folder);
            after.is_some_and(|after| after.is_empty() || after.starts_with('@'))
        };
        for old in self
            .registered
            .iter()
            .filter(|old| old.file == BlockFile::Exclude)
        {
            let text = texts
                .get(&old.file)
                .and_then(|text| text.as_ref().ok()?.as_deref());
            let is_there = text.is_some_and(|text| lines_of(text, &old.id).is_some());
            if is_there && !is_of_a_copy(&old.id) {
                plan.notes.push(Diagnostic::warning(
                    BLOCK_LEFT,
                    format!(
                        "en `{}` sigue el bloque `{}`, de cuando el proyecto estaba en otra carpeta",
                        old.file.as_str(),
                        old.id
                    ),
                    "si ya no hay un proyecto ahí, bórralo a mano",
                ));
            }
        }
        if !is_root && has_private && !plan.edits.is_empty() {
            plan.notes.push(Diagnostic::info(
                WORKTREE_UNSUPPORTED,
                "un worktree nuevo no tendrá lo que genera Hydor: el proyecto no es la raíz del repositorio",
                "ejecuta `hydor sync` en cada worktree",
            ));
        }
        plan
    }

    fn registered(&self, file: BlockFile, id: &str) -> Option<BlockRecord> {
        let mut registered = self.registered.iter();
        registered
            .find(|one| one.file == file && one.id == id)
            .cloned()
    }

    fn lines(&self, prefix: &str, own: &[&str]) -> BTreeSet<String> {
        let folder = root_of(prefix);
        let own = own.iter().map(|path| format!("{folder}{}", &path[1..]));
        let mut lines = patterns(self.private.iter().copied(), prefix);
        lines.extend(own);
        lines
    }

    fn add(&self, plan: &mut BlockPlan, block: Block, texts: &BlockTexts) {
        let is_known = block.registered.is_some();
        if self.repository.is_none() && !is_known {
            return;
        }
        let file = block.file.as_str();
        let before = match texts.get(&block.file) {
            Some(Ok(text)) => text.clone(),
            Some(Err(error)) if is_known || !block.lines.is_empty() => {
                plan.blockers.push(error.clone());
                return;
            }
            Some(Err(_)) | None => return,
        };
        let Ok(after) = block.rewrite(before.as_deref()) else {
            let (start, end) = marks(&block.id);
            plan.blockers.push(Diagnostic::error(
                BROKEN_BLOCK,
                format!("no se sabe dónde empieza o termina el bloque de Hydor en `{file}`"),
                format!(
                    "deja una sola línea `{start}` y, después, una sola que empiece por `{end}`; o bórralas"
                ),
            ));
            return;
        };
        if !after.moved.is_empty() {
            let count = after.moved.len();
            plan.notes.push(Diagnostic::warning(
                BLOCK_RESTORED,
                format!("alguien cambió el bloque de Hydor en `{file}`: lo que añadió pasa después de él ({count})"),
                "escribe tus líneas fuera del bloque",
            ));
        }
        plan.records.extend(after.record.clone());
        if after.has_changes {
            plan.edits.push(BlockEdit {
                block,
                before,
                after,
            });
        }
    }
}

/// Patterns that match exactly some files. A folder with the name of its resource goes whole. `prefix`
/// is the folder of the project inside the repository.
pub fn patterns<'a>(
    files: impl IntoIterator<Item = (&'a ResourceId, &'a RelPath)>,
    prefix: &str,
) -> BTreeSet<String> {
    let prefix = root_of(prefix);
    let patterns = files.into_iter().map(|(resource, path)| {
        let folder = match resource.kind {
            ResourceKind::Skill | ResourceKind::Hook => folder_of(resource, path),
            _ => None,
        };
        match folder {
            Some(folder) => format!("{prefix}{}/", escape(folder)),
            None => format!("{prefix}{}", escape(path.as_str())),
        }
    });
    patterns.collect()
}

/// Start of the patterns of a project in this folder of the repository.
fn root_of(prefix: &str) -> String {
    match prefix {
        "" => "/".to_owned(),
        folder => format!("/{}/", escape(folder)),
    }
}

/// Deepest folder of a path that has the name of the resource.
fn folder_of<'a>(resource: &ResourceId, path: &'a RelPath) -> Option<&'a str> {
    let path = path.as_str();
    let ends = path.match_indices('/').map(|(end, _)| &path[..end]);
    let name = resource.name.as_str();
    let mut own = ends.filter(|folder| folder.rsplit('/').next() == Some(name));
    own.next_back()
}

/// Writes a path so that git only finds that one. What cannot be in a line matches anything.
fn escape(path: &str) -> String {
    let mut escaped = String::with_capacity(path.len());
    for character in path.chars() {
        match character {
            '\\' | '*' | '?' | '[' => escaped.extend(['\\', character]),
            _ if character.is_control() || character == '\u{fffd}' => escaped.push('*'),
            _ => escaped.push(character),
        }
    }
    escaped
}

#[cfg(test)]
mod tests {
    use super::*;

    fn lines(lines: &[&str]) -> BTreeSet<String> {
        lines.iter().map(|line| (*line).to_owned()).collect()
    }

    fn block(wanted: &[&str], registered: Option<&BlockRecord>) -> Block {
        Block {
            file: BlockFile::Exclude,
            id: ".".to_owned(),
            lines: lines(wanted),
            registered: registered.cloned(),
        }
    }

    /// Block of the project with these lines.
    fn written(lines: &[&str]) -> String {
        put(lines, None).text.unwrap()
    }

    fn put(wanted: &[&str], text: Option<&str>) -> Rewritten {
        block(wanted, None).rewrite(text).unwrap()
    }

    /// Text of a block with the line `/a`.
    const A: &str = "# >>> hydor .\n/a\n# <<< hydor . 2dcc5f529a27\n";

    #[test]
    fn row_b1_appends() {
        let new = put(&["/a"], None);
        assert_eq!(new.text.as_deref(), Some(A));
        let record = new.record.unwrap();
        assert!(record.created_file && !record.added_newline && new.has_changes);
        let after = put(&["/a"], Some("mío\n"));
        assert_eq!(after.text, Some(format!("mío\n{A}")));
        assert!(!after.record.as_ref().unwrap().created_file);
        let after = put(&["/a"], Some("mío"));
        assert_eq!(after.text, Some(format!("mío\n{A}")));
        assert!(after.record.unwrap().added_newline);
        let empty = put(&["/a"], Some(""));
        assert_eq!(empty.text.as_deref(), Some(A));
        assert!(!empty.record.unwrap().created_file);
    }

    #[test]
    fn row_b2_does_nothing() {
        let text = format!("mío\n{A}suyo\n");
        let first = put(&["/a"], Some("mío")).record.unwrap();
        for registered in [None, Some(&first)] {
            let after = block(&["/a"], registered).rewrite(Some(&text)).unwrap();
            assert_eq!(
                (after.text.as_deref(), after.has_changes),
                (Some(text.as_str()), false)
            );
            let expected = registered.is_some_and(|record| record.added_newline);
            assert_eq!(after.record.unwrap().added_newline, expected);
        }
    }

    #[test]
    fn row_b3_replaces_in_place() {
        let first = put(&["/a"], Some("mío\n")).record.unwrap();
        let text = format!("mío\n{A}suyo\n");
        let expected = format!("mío\n{}suyo\n", written(&["/b", "/c"]));
        for registered in [None, Some(&first)] {
            let after = block(&["/b", "/c"], registered);
            let after = after.rewrite(Some(&text)).unwrap();
            assert_eq!(after.text.as_ref(), Some(&expected));
            assert_eq!(after.moved, Vec::<String>::new());
        }
    }

    #[test]
    fn row_b4_moves_lines_of_the_user_out() {
        let first = put(&["/a"], Some("")).record.unwrap();
        let text = A.replace("/a\n", "/a\nmío\n# nota\n") + "suyo\n";
        let after = block(&["/b"], Some(&first)).rewrite(Some(&text)).unwrap();
        let expected = written(&["/b"]) + "mío\n# nota\nsuyo\n";
        assert_eq!(after.text, Some(expected));
        assert_eq!(after.moved, ["mío", "# nota"]);
        let unknown = block(&["/b"], None).rewrite(Some(&text)).unwrap();
        assert_eq!(unknown.moved, ["/a", "mío", "# nota"]);
        for text in ["# >>> hydor .\n# <<< hydor .\n", &A.replace("/a\n", "")] {
            let after = put(&["/a"], Some(text));
            assert_eq!((after.text.as_deref(), after.moved.len()), (Some(A), 0));
        }
    }

    #[test]
    fn row_b5_rejects_broken_marks() {
        for text in [
            "# >>> hydor .\n/a\n",
            "/a\n# <<< hydor .\n",
            "# <<< hydor .\n/a\n# >>> hydor .\n",
            "# >>> hydor .\n# >>> hydor .\n# <<< hydor .\n",
            "# >>> hydor .\n# <<< hydor .\n# >>> hydor .\n# <<< hydor .\n",
            "# >>> hydor .\n/a\n# <<< hydor . otra cosa\n",
        ] {
            for wanted in [&["/a"][..], &[]] {
                let found = block(wanted, None).rewrite(Some(text));
                assert_eq!(found, Err(BrokenBlock), "{text}");
            }
        }
    }

    #[test]
    fn row_b6_removes() {
        for original in [
            None,
            Some(""),
            Some("mío"),
            Some("mío\n"),
            Some("a\r\nb\r\n"),
            Some("a\r\nb"),
        ] {
            let added = put(&["/a"], original);
            let record = added.record.unwrap();
            let after = block(&[], Some(&record)).rewrite(added.text.as_deref());
            let after = after.unwrap();
            assert_eq!(
                (after.text.as_deref(), after.record),
                (original, None),
                "{original:?}"
            );
        }
        assert!(!put(&[], Some("mío\n")).has_changes);
        assert_eq!(put(&[], None).text, None);
    }

    #[test]
    fn removing_keeps_what_the_user_added() {
        let record = put(&["/a"], None).record.unwrap();
        let text = A.replace("/a\n", "/a\nmío\n");
        let after = block(&[], Some(&record)).rewrite(Some(&text)).unwrap();
        assert_eq!(
            (after.text.as_deref(), after.moved),
            (Some("mío\n"), vec!["mío".to_owned()])
        );
        let text = format!("{A}suyo");
        let after = block(&[], Some(&record)).rewrite(Some(&text)).unwrap();
        assert_eq!(after.text.as_deref(), Some("suyo"));
    }

    #[test]
    fn other_blocks_are_not_touched() {
        let other = "# >>> hydor .@otro\n/x\n# <<< hydor .@otro\n# >>> hydor apps/web\n";
        let after = put(&["/a"], Some(other));
        assert_eq!(after.text, Some(format!("{other}{A}")));
    }

    #[test]
    fn a_folder_that_ends_with_a_space_has_only_one_block() {
        let mut block = block(&["/a"], None);
        block.id = "web\u{a0}".to_owned();
        let first = block.rewrite(None).unwrap();
        let again = block.rewrite(first.text.as_deref()).unwrap();
        assert!(!again.has_changes);
        block.lines.clear();
        assert_eq!(
            block
                .rewrite(first.text.as_deref())
                .unwrap()
                .text
                .as_deref(),
            Some("")
        );
    }

    #[test]
    fn follows_the_line_breaks_of_the_file() {
        let after = put(&["/a"], Some("mío\r\n")).text.unwrap();
        assert_eq!(after, format!("mío\r\n{}", A.replace('\n', "\r\n")));
        assert!(!put(&["/a"], Some(&after)).has_changes);
    }

    /// Blocks of the notes about a project in this folder after having been in another one.
    fn left_after_moving(from: &str, id: &str, prefix: &str, is_there: bool) -> usize {
        let repository = Repository {
            id: id.to_owned(),
            prefix: prefix.to_owned(),
        };
        let mut old = block(&["/a"], None);
        old.id = from.to_owned();
        let old = old.rewrite(None).unwrap();
        let blocks = Blocks {
            repository: Some(&repository),
            private: &BTreeSet::new(),
            registered: &[old.record.unwrap()],
            has_state: true,
        };
        let plan = blocks.plan(&BTreeMap::from([(
            BlockFile::Exclude,
            Ok(old.text.filter(|_| is_there)),
        )]));
        let mut notes = plan.notes.iter();
        notes
            .by_ref()
            .filter(|note| note.code == BLOCK_LEFT)
            .count()
    }

    #[test]
    fn a_moved_project_hears_about_its_old_block() {
        assert_eq!(
            left_after_moving("apps/web", "apps/site", "apps/site", true),
            1
        );
        assert_eq!(left_after_moving(".", "apps/site", "apps/site", true), 1);
        assert_eq!(
            left_after_moving("apps/web", "apps/web@otro", "apps/web", true),
            0
        );
        assert_eq!(left_after_moving(".@uno", ".@otro", "", true), 0);
        assert_eq!(left_after_moving(".", ".", "", true), 0);
        assert_eq!(
            left_after_moving("apps/web", "apps/site", "apps/site", false),
            0
        );
    }

    #[test]
    fn hides_folders_of_one_resource() {
        let files = [
            ("p:skill/review", ".claude/skills/review/SKILL.md"),
            ("p:skill/review", ".claude/skills/review/docs/a.md"),
            ("p:rule/rules", ".claude/rules/rules.md"),
            ("p:skill/skills", ".claude/skills/skills/SKILL.md"),
            ("p:hook/check", ".claude/settings.local.json"),
            ("p:hook/check", ".claude/hydor/p/check/a.sh"),
            ("p:command/a", ".claude/commands/con [corchetes].md"),
        ];
        let files = files.map(|(id, path)| {
            (
                ResourceId::parse(id).unwrap(),
                RelPath::parse(path).unwrap(),
            )
        });
        let find = |prefix| patterns(files.iter().map(|(id, path)| (id, path)), prefix);
        let expected = lines(&[
            "/.claude/skills/review/",
            "/.claude/skills/skills/",
            "/.claude/rules/rules.md",
            "/.claude/settings.local.json",
            "/.claude/hydor/p/check/",
            "/.claude/commands/con \\[corchetes].md",
        ]);
        assert_eq!(find(""), expected);
        let inside = find("apps/a*b#c ");
        assert!(
            inside.contains("/apps/a\\*b#c /.claude/skills/review/"),
            "{inside:?}"
        );
    }
}
