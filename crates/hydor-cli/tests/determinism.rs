//! Every operating system generates the same bytes.
#![allow(clippy::unwrap_used, reason = "test helpers may panic")]

mod support;

use std::fs;
use std::path::Path;

use hydor_core::id::FieldHasher;
use support::{Sandbox, repository};

/// Changes on purpose whenever the generated output changes.
const EXPECTED: &str = "sha256:d5b2f8e94c1e5e3116dd234074591c9ebee09baee76d42578a7f2951a9c493a6";

fn copy(from: &Path, to: &Path, edit: &dyn Fn(Vec<u8>) -> Vec<u8>) {
    fs::create_dir_all(to).unwrap();
    for entry in fs::read_dir(from).unwrap() {
        let entry = entry.unwrap();
        let target = to.join(entry.file_name());
        if entry.path().is_dir() {
            copy(&entry.path(), &target, edit);
        } else {
            fs::write(target, edit(fs::read(entry.path()).unwrap())).unwrap();
        }
    }
}

fn generated(edit: &dyn Fn(Vec<u8>) -> Vec<u8>) -> String {
    let sandbox = Sandbox::new();
    let reference = repository().join("tests/fixtures/packs/reference");
    copy(&reference, &sandbox.path("pack"), edit);
    let run = sandbox.run(&["sync", "--yes"]);
    assert_eq!((run.code, run.stderr.as_str()), (0, ""));
    let mut hasher = FieldHasher::new("tree");
    for (path, (bytes, _)) in sandbox.tree() {
        let path = path
            .strip_prefix(sandbox.path("project"))
            .unwrap()
            .to_owned();
        let path = path.to_str().unwrap().replace('\\', "/");
        if let Some(bytes) = bytes.filter(|_| path != ".hydor/sync.lock") {
            hasher.field(path.as_bytes());
            hasher.field(&bytes);
        }
    }
    hasher.finish().to_string()
}

#[test]
fn generated_tree_has_expected_hash() {
    let windows = |bytes: Vec<u8>| match String::from_utf8(bytes) {
        Ok(text) if !text.contains('\0') => text.replace('\n', "\r\n").into_bytes(),
        Ok(text) => text.into_bytes(),
        Err(error) => error.into_bytes(),
    };
    assert_eq!(generated(&windows), generated(&|bytes| bytes));
    assert_eq!(generated(&|bytes| bytes), EXPECTED);
}
