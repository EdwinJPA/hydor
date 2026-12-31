//! Neutral model with the resources of every pack, independent of any tool.

use std::collections::BTreeMap;

use crate::diagnostic::Location;
use crate::document::LocatedValue;
use crate::id::{RelPath, ResourceId, is_invisible};

/// Resources of every pack, sorted by identifier.
#[derive(Debug, Clone, Default, PartialEq)]
pub struct Ir {
    /// Rules.
    pub rules: Vec<Rule>,
    /// Skills.
    pub skills: Vec<Skill>,
    /// Agents.
    pub agents: Vec<Agent>,
    /// Commands.
    pub commands: Vec<Command>,
}

impl Ir {
    /// Shared fields of every resource.
    pub fn metas(&self) -> impl Iterator<Item = &Meta> {
        let rules = self.rules.iter().map(|rule| &rule.meta);
        let skills = self.skills.iter().map(|skill| &skill.meta);
        let agents = self.agents.iter().map(|agent| &agent.meta);
        let commands = self.commands.iter().map(|command| &command.meta);
        rules.chain(skills).chain(agents).chain(commands)
    }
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

/// Instructions, sometimes only for some paths of the project.
#[derive(Debug, Clone, PartialEq)]
pub struct Rule {
    /// Shared fields.
    pub meta: Meta,
    /// Instructions, without frontmatter.
    pub body: String,
    /// Paths where it applies. Without any, it always applies.
    pub paths: Vec<Glob>,
}

/// Pattern of paths of the project. Each tool interprets it.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct Glob(String);

impl Glob {
    /// Reads a pattern, unless it is empty or points out of the project.
    pub fn parse(text: &str) -> Option<Self> {
        let is_outside = text.starts_with('/') || text.split('/').any(|part| part == "..");
        let is_unsafe = |character: char| {
            character == '\\' || character.is_control() || is_invisible(character)
        };
        let is_valid = !text.trim().is_empty() && !is_outside && !text.contains(is_unsafe);
        is_valid.then(|| Self(text.to_owned()))
    }

    /// The pattern as text.
    pub fn as_str(&self) -> &str {
        &self.0
    }
}

/// Prompt that the user invokes by name.
#[derive(Debug, Clone, PartialEq)]
pub struct Command {
    /// Shared fields.
    pub meta: Meta,
    /// Prompt, without frontmatter.
    pub body: String,
    /// Where the prompt starts.
    pub body_location: Location,
    /// What to write after its name.
    pub argument_hint: Option<String>,
}

/// Agent with its own prompt. `R` is how it names other resources.
#[derive(Debug, Clone, PartialEq)]
pub struct Agent<R = ResourceId> {
    /// Shared fields. Agents always have a description.
    pub meta: Meta,
    /// Prompt, without frontmatter.
    pub prompt: String,
    /// Suggested model.
    pub model: Option<String>,
    /// Skills that it always knows.
    pub skills: Vec<R>,
}

/// Name of another resource as a pack writes it.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct RawRef {
    /// Short name or identifier.
    pub text: String,
    /// Where it is written.
    pub location: Location,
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
