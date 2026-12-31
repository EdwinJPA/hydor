//! Neutral model with the resources of every pack, independent of any tool.

use std::collections::BTreeMap;
use std::num::NonZeroU32;

use crate::diagnostic::Location;
use crate::document::LocatedValue;
use crate::id::{RelPath, ResourceId, is_invisible};
use crate::interpolate::Template;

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
    /// Hooks.
    pub hooks: Vec<Hook>,
    /// Servers of the Model Context Protocol.
    pub mcp_servers: Vec<McpServer>,
}

impl Ir {
    /// Shared fields of every resource.
    pub fn metas(&self) -> impl Iterator<Item = &Meta> + Clone {
        let rules = self.rules.iter().map(|rule| &rule.meta);
        let skills = self.skills.iter().map(|skill| &skill.meta);
        let agents = self.agents.iter().map(|agent| &agent.meta);
        let commands = self.commands.iter().map(|command| &command.meta);
        let hooks = self.hooks.iter().map(|hook| &hook.meta);
        rules
            .chain(skills)
            .chain(agents)
            .chain(commands)
            .chain(hooks)
            .chain(self.mcp_servers.iter().map(|server| &server.meta))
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
    /// Servers that it can use.
    pub mcp_servers: Vec<R>,
}

/// Command that the tool runs when something happens.
#[derive(Debug, Clone, PartialEq)]
pub struct Hook {
    /// Shared fields.
    pub meta: Meta,
    /// When it runs.
    pub event: HookEvent,
    /// What it applies to. Each tool interprets it.
    pub matcher: Option<String>,
    /// What it runs.
    pub run: HookRun,
    /// Where the pack says what it runs.
    pub location: Location,
    /// Most seconds that it can take.
    pub timeout: Option<NonZeroU32>,
    /// Files that it needs.
    pub assets: Vec<Asset>,
}

/// Moment when a hook runs.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum HookEvent {
    /// A session starts.
    SessionStart,
    /// The user sends a message.
    UserPromptSubmit,
    /// Before the agent uses a tool.
    PreToolUse,
    /// After the agent uses a tool.
    PostToolUse,
    /// The agent finishes.
    Stop,
}

/// What a hook runs.
#[derive(Debug, Clone, PartialEq, Eq)]
pub enum HookRun {
    /// A line that a shell interprets.
    Shell {
        /// The line.
        command: Template,
        /// The shell, if the pack chooses one.
        shell: Option<ShellKind>,
    },
    /// A program with its arguments, without a shell.
    Exec {
        /// The program.
        program: Template,
        /// Its arguments.
        args: Vec<Template>,
    },
}

/// Shell of a hook.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum ShellKind {
    /// Bash, or `sh` where the tool uses it.
    Bash,
    /// `PowerShell`.
    PowerShell,
}

/// Server of the Model Context Protocol.
#[derive(Debug, Clone, PartialEq)]
pub struct McpServer {
    /// Shared fields.
    pub meta: Meta,
    /// How to reach it.
    pub transport: McpTransport,
    /// Where the pack says what it runs or connects to.
    pub location: Location,
}

/// How to reach a server.
#[derive(Debug, Clone, PartialEq, Eq)]
pub enum McpTransport {
    /// A program that talks through its input and output.
    Stdio {
        /// The program.
        command: Template,
        /// Its arguments.
        args: Vec<Template>,
        /// Environment variables that it gets.
        env: BTreeMap<String, Setting>,
    },
    /// A server on the network.
    Http {
        /// Address.
        url: Template,
        /// Headers that every request carries.
        headers: BTreeMap<String, Setting>,
    },
}

/// Value of a variable or of a header.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct Setting {
    /// The value.
    pub template: Template,
    /// Where it is written.
    pub location: Location,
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
