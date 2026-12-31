//! Profiles: which resources of the packs a project uses.

use crate::diagnostic::Location;
use crate::id::{Name, ResourceId, ResourceKind};

/// Selection of resources by pattern.
#[derive(Debug, Clone, Default, PartialEq, Eq)]
pub struct Profile {
    /// Name in the manifest.
    pub name: String,
    /// What it includes. Without any pattern, everything.
    pub include: Vec<Pattern>,
    /// What it leaves out of what it includes.
    pub exclude: Vec<Pattern>,
}

impl Profile {
    /// Whether it includes a resource.
    pub fn includes(&self, id: &ResourceId) -> bool {
        let matches = |patterns: &[Pattern]| patterns.iter().any(|pattern| pattern.matches(id));
        (self.include.is_empty() || matches(&self.include)) && !matches(&self.exclude)
    }

    /// Patterns that match none of these resources.
    pub(crate) fn unmatched<'a>(
        &'a self,
        ids: impl Iterator<Item = &'a ResourceId> + Clone,
    ) -> impl Iterator<Item = &'a Pattern> {
        let patterns = self.include.iter().chain(&self.exclude);
        patterns.filter(move |pattern| !ids.clone().any(|id| pattern.matches(id)))
    }
}

/// Pattern of identifiers, such as `harness:skill/*`. What is missing matches anything.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct Pattern {
    /// As it is written.
    pub text: String,
    /// Where it is written.
    pub location: Location,
    /// Pack.
    pub(crate) pack: Option<Name>,
    kind: Option<ResourceKind>,
    name: Option<Name>,
}

/// What matches anything. It takes a whole part of the pattern.
const ANY: &str = "*";

impl Pattern {
    /// Reads a pattern, unless it is not valid.
    pub(crate) fn parse(text: &str, location: Location) -> Option<Self> {
        let (pack, rest) = text.split_once(':')?;
        let (kind, name) = match rest.split_once('/') {
            Some((kind, name)) => (kind, name),
            None if rest == ANY => (ANY, ANY),
            None => return None,
        };
        let read_name = |text| match text {
            ANY => Some(None),
            text => Name::parse(text).ok().map(Some),
        };
        let kind = match kind {
            ANY => None,
            kind => Some(ResourceKind::parse(kind)?),
        };
        Some(Self {
            text: text.to_owned(),
            location,
            pack: read_name(pack)?,
            kind,
            name: read_name(name)?,
        })
    }

    fn matches(&self, id: &ResourceId) -> bool {
        self.pack.as_ref().is_none_or(|pack| *pack == id.pack)
            && self.kind.is_none_or(|kind| kind == id.kind)
            && self.name.as_ref().is_none_or(|name| *name == id.name)
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    fn pattern(text: &str) -> Pattern {
        Pattern::parse(text, Location::start("hydor.toml")).unwrap()
    }

    fn profile(include: &[&str], exclude: &[&str]) -> Profile {
        Profile {
            name: "x".to_owned(),
            include: include.iter().map(|text| pattern(text)).collect(),
            exclude: exclude.iter().map(|text| pattern(text)).collect(),
        }
    }

    const IDS: &[&str] = &[
        "harness:skill/review",
        "harness:hook/format-js",
        "harness:hook/format-rust",
        "schemas:rule/arquitectura",
        "schemas:hook/check",
    ];

    fn included(profile: &Profile) -> Vec<&'static str> {
        let ids = IDS.iter().copied();
        let ids = ids.filter(|id| profile.includes(&ResourceId::parse(id).unwrap()));
        ids.collect()
    }

    #[test]
    fn includes_then_excludes() {
        let profile = profile(
            &["harness:*", "schemas:rule/arquitectura"],
            &["harness:hook/format-js"],
        );
        let expected = [IDS[0], IDS[2], IDS[3]];
        assert_eq!(included(&profile), expected);
    }

    #[test]
    fn empty_include_means_all() {
        assert_eq!(included(&profile(&[], &[])), IDS);
        assert_eq!(included(&profile(&[], &["harness:*"])), [IDS[3], IDS[4]]);
    }

    #[test]
    fn matches_kind_across_packs() {
        assert_eq!(included(&profile(&[], &["*:hook/*"])), [IDS[0], IDS[3]]);
        assert_eq!(
            included(&profile(&["harness:hook/*"], &[])),
            [IDS[1], IDS[2]]
        );
        assert_eq!(included(&profile(&["*:*/review"], &[])), [IDS[0]]);
        assert_eq!(included(&profile(&["*:*"], &[])), IDS);
    }

    #[test]
    fn rejects_partial_wildcard() {
        for text in [
            "",
            "*",
            "harness",
            "harness:",
            "harness:skill",
            "harness:skill/",
            "harness:skill/rev*",
            "harness:sk*/review",
            "har*:skill/review",
            "harness:nada/review",
            "harness:skill/a/b",
            "a:b:skill/c",
            " harness:*",
            "Harness:*",
        ] {
            assert_eq!(Pattern::parse(text, Location::start("a")), None, "{text}");
        }
    }

    #[test]
    fn finds_patterns_that_match_nothing() {
        let ids: Vec<ResourceId> = IDS
            .iter()
            .map(|id| ResourceId::parse(id).unwrap())
            .collect();
        let profile = profile(&["harness:*", "harness:rule/*"], &["harness:skill/revew"]);
        let unmatched = profile
            .unmatched(ids.iter())
            .map(|pattern| pattern.text.as_str());
        let unmatched: Vec<&str> = unmatched.collect();
        assert_eq!(unmatched, ["harness:rule/*", "harness:skill/revew"]);
    }
}
