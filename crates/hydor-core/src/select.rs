//! Joins the resources of every pack into one model.

use crate::ir::Ir;
use crate::pack::ParsedPack;

/// Joins the packs into a model sorted by identifier.
pub fn assemble(packs: Vec<ParsedPack>) -> Ir {
    let mut skills: Vec<_> = packs.into_iter().flat_map(|pack| pack.skills).collect();
    skills.sort_by(|a, b| a.meta.id.cmp(&b.meta.id));
    Ir { skills }
}
