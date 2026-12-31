//! Text made to be slow is still read quickly.
#![allow(clippy::unwrap_used, reason = "test helpers may panic")]

use std::time::Instant;

use hydor_core::id::{Name, RelPath};
use hydor_core::manifest::TargetOptions;
use hydor_core::pack::{PackTree, parse_pack};
use hydor_core::select::assemble;
use hydor_core::target::Target;
use hydor_target_claude::ClaudeTarget;

#[test]
fn a_huge_command_is_read_once() {
    for piece in [".claude/skills/a/", "${CLAUDE_SKILL_DIR}/x ", "$1!"] {
        let text = format!(
            "---\ndescription: x\n---\n!`{}`\n",
            piece.repeat(500_000 / piece.len())
        );
        let manifest = "schema_version = 1\n[pack]\nname = \"p\"\n";
        let files = [
            ("hydor-pack.toml", manifest),
            ("skills/a/SKILL.md", text.as_str()),
        ];
        let files = files.map(|(path, text)| (RelPath::parse(path).unwrap(), text.into()));
        let tree = PackTree::new("p", files).unwrap();
        let pack = parse_pack(&Name::parse("p").unwrap(), &tree).unwrap().value;
        let ir = assemble(vec![pack], None).unwrap().value.ir;
        let start = Instant::now();
        let _ = ClaudeTarget.render(&ir, &TargetOptions::new());
        assert!(
            start.elapsed().as_secs() < 3,
            "{piece}: {:?}",
            start.elapsed()
        );
    }
}
