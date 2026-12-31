//! What each person changes of a manifest without touching the one of the team.

use std::collections::{BTreeMap, BTreeSet};

use super::{
    FORMAT, Manifest, NOT_ALLOWED_IN_LAYER, TargetOptions, UNKNOWN_PROFILE, parse_manifest,
    read_options, table, unknown_profile,
};
use crate::diagnostic::{Checked, Diagnostic, Diagnostics, Findings, Location};
use crate::document::{Fields, Node, NodeValue, SourceText, check_schema_version};
use crate::id::TargetId;

/// Files with the configuration of a project, from the least to the most specific.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct Layers {
    /// Of the user, for every project.
    pub user: Option<SourceText>,
    /// Of the team: `hydor.toml`.
    pub project: SourceText,
    /// Of the user, only for this copy of the project.
    pub local: Option<SourceText>,
}

/// Reads the manifest of the team with the changes of the user.
///
/// # Errors
///
/// Returns every problem found, with its file and position.
pub fn load_manifest(
    layers: &Layers,
    known_targets: &BTreeSet<TargetId>,
) -> Result<Checked<Manifest>, Diagnostics> {
    let mut findings = Findings::default();
    let manifest = findings.absorb(parse_manifest(&layers.project, known_targets));
    let mut read = |layer: &Option<SourceText>| {
        let layer = layer.as_ref()?;
        findings.keep_all(read_layer(layer, known_targets))
    };
    let (user, local) = (read(&layers.user), read(&layers.local));
    let Some(mut manifest) = manifest else {
        return findings.into_result(None);
    };
    for (layer, is_weak) in [(user, true), (local, false)] {
        let Some(layer) = layer else { continue };
        for (target, options) in layer.options {
            let own = manifest.options.entry(target).or_default();
            for (key, value) in options {
                if !(is_weak && own.contains_key(&key)) {
                    own.insert(key, value);
                }
            }
        }
        let Some((profile, location)) = layer.profile else {
            continue;
        };
        if is_weak && manifest.active.is_some() {
            continue;
        }
        if manifest.profiles.contains_key(&profile) {
            manifest.active = Some(profile);
            continue;
        }
        findings.push(if is_weak {
            Diagnostic::info(
                UNKNOWN_PROFILE,
                format!("este proyecto no tiene tu perfil `{profile}`, así que no se usa"),
                "elige otro con `--profile` o en `hydor.local.toml`",
            )
            .at(location)
        } else {
            unknown_profile(&profile, &manifest.profiles).at(location)
        });
    }
    findings.into_result(Some(manifest))
}

/// What a person can change.
struct Layer {
    profile: Option<(String, Location)>,
    options: BTreeMap<TargetId, TargetOptions>,
}

fn read_layer(
    source: &SourceText,
    known_targets: &BTreeSet<TargetId>,
) -> Result<Layer, Diagnostics> {
    let root = Node::from_toml(source, &FORMAT)?;
    check_schema_version(&root, "el archivo", &FORMAT)?;
    let mut findings = Findings::default();
    let entries = match &root.value {
        NodeValue::Table(entries) => entries.as_slice(),
        _ => &[],
    };
    let known = [
        "schema_version",
        "project",
        "sources",
        "profiles",
        "targets",
    ];
    let fields = Fields::new(entries, root.location, &known, &FORMAT, &mut findings);
    let project = fields.get("project");
    let location = project.map_or_else(
        || Location::start(&source.file),
        |entry| entry.key_location.clone(),
    );
    let entries = project.map_or(&[][..], |entry| table(entry, &mut findings));
    let known = ["targets", "profile"];
    let project = Fields::new(entries, location, &known, &FORMAT, &mut findings);
    let of_the_team = [
        fields.get("sources"),
        fields.get("profiles"),
        project.get("targets"),
    ];
    for entry in of_the_team.into_iter().flatten() {
        findings.push(
            Diagnostic::error(
                NOT_ALLOWED_IN_LAYER,
                format!("`{}` solo puede estar en `hydor.toml`", entry.key),
                "aquí solo valen `profile` y las opciones de `[targets.*]`: lo demás es igual para todo el equipo",
            )
            .at(entry.key_location.clone()),
        );
    }
    let profile = project.get("profile").and_then(|entry| {
        let name = findings.keep(entry.text(&FORMAT))?;
        Some((name.to_owned(), entry.node.location.clone()))
    });
    let options = read_options(fields.get("targets"), known_targets, &mut findings);
    let layer = findings.into_result(Some(Layer { profile, options }));
    layer.map(|checked| checked.value)
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::diagnostic::Severity;

    const TEAM: &str = "schema_version = 1\n[project]\ntargets = [\"claude\"]\nprofile = \"b\"\n\
        [profiles.a]\n[profiles.b]\n[profiles.c]\n\
        [targets.claude]\nmode = \"team\"\nhooks_file = \"team\"\n";

    fn load(
        user: Option<&str>,
        project: &str,
        local: Option<&str>,
    ) -> Result<Checked<Manifest>, Diagnostics> {
        let layer = |file: &str, text: &str| SourceText {
            file: file.to_owned(),
            text: format!("schema_version = 1\n{text}"),
        };
        let layers = Layers {
            user: user.map(|text| layer("config.toml", text)),
            project: SourceText {
                file: "hydor.toml".to_owned(),
                text: project.to_owned(),
            },
            local: local.map(|text| layer("hydor.local.toml", text)),
        };
        load_manifest(&layers, &BTreeSet::from([TargetId::new("claude")]))
    }

    fn errors(user: Option<&str>, local: Option<&str>) -> Vec<(&'static str, String)> {
        let errors = load(user, TEAM, local).unwrap_err().into_vec();
        let found = errors.into_iter().map(|error| {
            let at = error.location.unwrap();
            (
                error.code.as_str(),
                format!("{}:{}:{}", at.file, at.line, at.column),
            )
        });
        found.collect()
    }

    #[test]
    fn local_wins_over_project_and_user() {
        let quiet = TEAM.replace("profile = \"b\"\n", "");
        let quiet = quiet.replace("mode = \"team\"\n", "");
        let user =
            "[project]\nprofile = \"a\"\n[targets.claude]\nmode = \"user\"\nother = \"user\"\n";
        let local = "[project]\nprofile = \"c\"\n[targets.claude]\nhooks_file = \"local\"\n";
        let run = |user, project: &str, local| {
            let manifest = load(user, project, local).unwrap().value;
            let options = manifest.options[&TargetId::new("claude")].clone();
            let options = options.into_iter();
            let options =
                options.map(|(key, one)| format!("{key}={}", one.value.as_str().unwrap()));
            (manifest.active.unwrap(), options.collect::<Vec<_>>())
        };
        let expect = |profile: &str, options: &[&str]| {
            let options = options.iter().map(|one| (*one).to_owned());
            (profile.to_owned(), options.collect::<Vec<_>>())
        };
        let team = ["hooks_file=team", "mode=team"];
        assert_eq!(run(None, TEAM, None), expect("b", &team));
        let expected = expect("b", &["hooks_file=team", "mode=team", "other=user"]);
        assert_eq!(run(Some(user), TEAM, None), expected);
        let expected = expect("a", &["hooks_file=team", "mode=user", "other=user"]);
        assert_eq!(run(Some(user), &quiet, None), expected);
        let expected = expect("c", &["hooks_file=local", "mode=user", "other=user"]);
        assert_eq!(run(Some(user), &quiet, Some(local)), expected);
        let expected = expect("c", &["hooks_file=local", "mode=team"]);
        assert_eq!(run(None, TEAM, Some(local)), expected);
    }

    #[test]
    fn keeps_location_of_each_layer() {
        let local = "[targets.claude]\nhooks_file = \"local\"\n";
        let manifest = load(None, TEAM, Some(local)).unwrap().value;
        let options = &manifest.options[&TargetId::new("claude")];
        assert_eq!(options["hooks_file"].location.file, "hydor.local.toml");
        assert_eq!(options["mode"].location.file, "hydor.toml");
        let missing = "[project]\nprofile = \"nada\"\n";
        let expected = [(
            "manifest.unknown_profile",
            "hydor.local.toml:3:11".to_owned(),
        )];
        assert_eq!(errors(None, Some(missing)), expected);
    }

    #[test]
    fn rejects_what_belongs_to_the_team() {
        for (text, position) in [
            ("[sources]\na = { path = \"../a\" }\n", "2:2"),
            ("[profiles.x]\n", "2:2"),
            ("[project]\ntargets = [\"claude\"]\n", "3:1"),
        ] {
            let code = "manifest.not_allowed_in_layer";
            let local = [(code, format!("hydor.local.toml:{position}"))];
            assert_eq!(errors(None, Some(text)), local);
            let user = [(code, format!("config.toml:{position}"))];
            assert_eq!(errors(Some(text), None), user);
        }
        for (text, code) in [
            ("nada = 1\n", "manifest.unknown_key"),
            ("[project]\nnada = 1\n", "manifest.unknown_key"),
            ("[project]\nprofile = 1\n", "manifest.invalid_value"),
            ("[targets.nada]\n", "manifest.unknown_target"),
            ("a = [\n", "manifest.invalid_toml"),
        ] {
            assert_eq!(errors(None, Some(text))[0].0, code, "{text}");
        }
    }

    #[test]
    fn a_profile_of_the_user_only_counts_where_it_exists() {
        let quiet = TEAM.replace("profile = \"b\"\n", "");
        let user = Some("[project]\nprofile = \"nada\"\n");
        let loaded = load(user, &quiet, None).unwrap();
        assert_eq!(loaded.value.active, None);
        let notes: Vec<_> = loaded
            .notes
            .iter()
            .map(|note| (note.severity, note.code.as_str()))
            .collect();
        assert_eq!(notes, [(Severity::Info, "manifest.unknown_profile")]);
        for local in [None, Some("[project]\nprofile = \"c\"\n")] {
            assert_eq!(load(user, TEAM, local).unwrap().notes, []);
        }
    }

    #[test]
    fn every_broken_layer_is_explained_at_once() {
        let broken = "[sources]\n";
        assert_eq!(errors(Some(broken), Some(broken)).len(), 2);
    }
}
