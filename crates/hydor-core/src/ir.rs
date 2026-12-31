//! Neutral model with the resources of every pack, independent of any tool.

use std::collections::BTreeMap;

use crate::diagnostic::Location;
use crate::document::LocatedValue;
use crate::id::{RelPath, ResourceId};

/// Resources of every pack, sorted by identifier.
#[derive(Debug, Clone, Default, PartialEq)]
pub struct Ir {
    /// Skills.
    pub skills: Vec<Skill>,
}

/// Fields shared by every resource.
#[derive(Debug, Clone, PartialEq)]
pub struct Meta {
    /// Identifier.
    pub id: ResourceId,
    /// What it is for.
    pub description: Option<String>,
    /// Main file of the resource, as the user knows it.
    pub file: String,
    /// Fields for a single target, by target and key. They reach the target untouched.
    pub extensions: BTreeMap<String, BTreeMap<String, LocatedValue>>,
}

/// Folder with instructions and support files.
#[derive(Debug, Clone, PartialEq)]
pub struct Skill {
    /// Shared fields. Skills always have a description.
    pub meta: Meta,
    /// Instructions, without frontmatter.
    pub body: String,
    /// Where the instructions start.
    pub body_location: Location,
    /// The other files of the folder.
    pub assets: Vec<Asset>,
    /// Who can invoke it.
    pub invocation: Invocation,
}

/// Support file of a resource.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct Asset {
    /// Path inside the folder of the resource.
    pub path: RelPath,
    /// Content.
    pub bytes: Vec<u8>,
}

/// Who can invoke a skill.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct Invocation {
    /// The user, by name.
    pub by_user: bool,
    /// The agent, on its own.
    pub by_model: bool,
}
