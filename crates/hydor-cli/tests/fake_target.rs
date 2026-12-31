//! A second target works without changes in `hydor-core`.
#![allow(clippy::unwrap_used, reason = "test helpers may panic")]

use std::collections::{BTreeMap, BTreeSet};

use hydor_core::diagnostic::{Checked, Code, Diagnostic, Diagnostics, Location};
use hydor_core::document::SourceText;
use hydor_core::id::{Name, RelPath, TargetId};
use hydor_core::ir::Ir;
use hydor_core::manifest::{TargetOptions, parse_manifest};
use hydor_core::pack::{PackTree, parse_pack};
use hydor_core::reconcile::{Action, Current, Force, Mode, Observed, reconcile};
use hydor_core::select::assemble;
use hydor_core::target::{Artifact, Content, DesiredState, Target, Visibility};
use hydor_core::trust::Approvals;

const ID: TargetId = TargetId::new("notes");
const NEEDS_FOLDER: Code = Code::new("target.notes.needs_folder");

struct Notes;

impl Target for Notes {
    fn id(&self) -> TargetId {
        ID
    }

    fn may_own(&self, path: &RelPath) -> bool {
        path.as_str().ends_with(".txt")
    }

    fn render(
        &self,
        ir: &Ir,
        options: &TargetOptions,
    ) -> Result<Checked<DesiredState>, Diagnostics> {
        let folder = options
            .get("folder")
            .and_then(|option| option.value.as_str());
        let folder = folder.ok_or_else(|| Diagnostic::error(NEEDS_FOLDER, "falta", "ponla"))?;
        let artifacts = ir.skills.iter().map(|skill| Artifact {
            resource: skill.meta.id.clone(),
            visibility: Visibility::Shared,
            source: Location::start(&skill.meta.file),
            path: RelPath::parse(&format!("{folder}/{}.txt", skill.meta.id.name)).unwrap(),
            content: Content::File {
                bytes: skill.body.clone().into_bytes(),
                executable: false,
            },
        });
        let value = DesiredState::new("flat", artifacts.collect(), BTreeMap::new())?;
        Ok(Checked {
            value,
            notes: Vec::new(),
        })
    }
}

#[test]
fn second_target_needs_no_core_change() {
    let source = SourceText {
        file: "hydor.toml".into(),
        text: "schema_version = 1\n[project]\ntargets = [\"notes\"]\n[targets.notes]\nfolder = \"n\"\n".into(),
    };
    let manifest = parse_manifest(&source, &BTreeSet::from([ID]))
        .unwrap()
        .value;
    let file = |path: &str, text: &str| (RelPath::parse(path).unwrap(), text.as_bytes().to_vec());
    let tree = PackTree::new(
        "p",
        [
            file(
                "hydor-pack.toml",
                "schema_version = 1\n[pack]\nname = \"p\"\n",
            ),
            file("skills/a/SKILL.md", "---\ndescription: x\n---\nhola\n"),
        ],
    );
    let pack = parse_pack(&Name::parse("p").unwrap(), &tree.unwrap())
        .unwrap()
        .value;
    let ir = assemble(vec![pack], None).unwrap().value.ir;

    let desired = Notes.render(&ir, &manifest.options[&ID]).unwrap().value;
    let plan = reconcile(
        ID,
        &desired,
        Current {
            records: &BTreeMap::new(),
            keys: &[],
            entries: &[],
            folders: &BTreeSet::new(),
            temps: &[],
            observed: &Observed::default(),
            mode: Mode::Sync,
            force: &Force::default(),
            approvals: &Approvals::default(),
        },
    );
    assert_eq!(
        (plan.mode.as_str(), plan.changes[0].action),
        ("flat", Action::Create)
    );
    let error = Notes.render(&ir, &TargetOptions::new()).unwrap_err();
    assert_eq!(error.as_slice()[0].code, NEEDS_FOLDER);
}
