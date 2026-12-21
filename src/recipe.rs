use std::{collections::BTreeMap, path::PathBuf};

use serde::Deserialize;

use crate::Result;

pub fn parse(text: &str) -> Result<Recipe> {
    // Value rejects duplicate mapping keys before typed maps can discard them.
    let value: serde_yaml_ng::Value = serde_yaml_ng::from_str(text)?;
    let recipe: Recipe = serde_yaml_ng::from_value(value)?;
    if recipe.outputs.is_empty() {
        return Err("recipe must define at least one output".into());
    }
    for (name, sources) in &recipe.groups {
        if name.trim().is_empty() || sources.is_empty() {
            return Err(format!("group {name:?} must have a name and at least one source").into());
        }
    }
    for output in &recipe.outputs {
        if output.output.as_os_str().is_empty() || output.template.as_os_str().is_empty() {
            return Err("output and template paths must not be empty".into());
        }
        for (name, slot) in &output.slots {
            let mut chars = name.chars();
            let valid = chars
                .next()
                .is_some_and(|ch| ch.is_ascii_alphabetic() || ch == '_')
                && chars.all(|ch| ch.is_ascii_alphanumeric() || ch == '_' || ch == '-');
            if !valid || slot.parts.is_empty() {
                return Err(
                    format!("slot {name:?} must have a valid name and at least one part").into(),
                );
            }
            for part in &slot.parts {
                if let Part::Group(reference) = part
                    && !recipe.groups.contains_key(&reference.group)
                {
                    return Err(format!("slot {name}: unknown group {}", reference.group).into());
                }
            }
        }
    }
    Ok(recipe)
}

#[derive(Debug, Deserialize)]
#[serde(deny_unknown_fields)]
pub struct Recipe {
    #[serde(default)]
    pub groups: BTreeMap<String, Vec<SourceSpec>>,
    pub outputs: Vec<OutputSpec>,
}

#[derive(Debug, Deserialize)]
#[serde(deny_unknown_fields)]
pub struct OutputSpec {
    pub template: PathBuf,
    pub output: PathBuf,
    pub slots: BTreeMap<String, Slot>,
}

#[derive(Debug, Deserialize)]
#[serde(deny_unknown_fields)]
pub struct Slot {
    #[serde(default = "default_separator")]
    pub separator: String,
    pub parts: Vec<Part>,
}

fn default_separator() -> String {
    "\n\n".into()
}

#[derive(Debug, Deserialize)]
#[serde(untagged)]
pub enum Part {
    Group(GroupRef),
    Source(SourceSpec),
}

#[derive(Debug, Deserialize)]
#[serde(deny_unknown_fields)]
pub struct GroupRef {
    pub group: String,
}

#[derive(Debug, Deserialize)]
#[serde(deny_unknown_fields)]
pub struct SourceSpec {
    pub path: PathBuf,
    #[serde(default)]
    pub format: SourceFormat,
    #[serde(default)]
    pub section: bool,
    #[serde(default)]
    pub heading_offset: u8,
    pub link_base: Option<String>,
}

#[derive(Debug, Default, Deserialize, PartialEq, Eq)]
#[serde(rename_all = "lowercase")]
pub enum SourceFormat {
    #[default]
    Text,
    Skill,
}

#[cfg(test)]
mod tests {
    use super::*;

    const VALID: &str = "groups:\n  common:\n    - path: base.md\noutputs:\n  - template: page.md\n    output: built.md\n    slots:\n      body:\n        parts:\n          - group: common\n          - path: extra.md\n";

    #[test]
    fn accepts_ordered_sources_and_flat_reusable_groups() {
        let recipe = parse(VALID).unwrap();
        let slot = &recipe.outputs[0].slots["body"];
        assert_eq!(slot.separator, "\n\n");
        assert!(matches!(&slot.parts[0], Part::Group(reference) if reference.group == "common"));
        assert!(
            matches!(&slot.parts[1], Part::Source(source) if source.path == std::path::Path::new("extra.md"))
        );
    }

    #[test]
    fn rejects_missing_groups_empty_recipes_and_empty_slots() {
        for invalid in [
            "outputs: []".to_owned(),
            VALID.replace("group: common", "group: missing"),
            VALID.replace("    - path: base.md", "    []"),
            VALID.replace(
                "          - group: common\n          - path: extra.md",
                "          []",
            ),
            VALID.replace("      body:", "      'bad slot':"),
        ] {
            assert!(parse(&invalid).is_err(), "accepted: {invalid}");
        }
    }

    #[test]
    fn rejects_typos_and_nested_groups() {
        for invalid in [
            VALID.replace("output: built.md", "ouput: built.md"),
            VALID.replace("path: base.md", "group: another"),
            VALID.replace(
                "path: extra.md",
                "path: extra.md\n            mystery: true",
            ),
        ] {
            assert!(parse(&invalid).is_err(), "accepted: {invalid}");
        }
    }

    #[test]
    fn rejects_duplicate_yaml_keys_instead_of_discarding_instructions() {
        for invalid in [
            VALID.replace("groups:\n", "groups:\n  common:\n    - path: lost.md\n"),
            VALID.replace(
                "    slots:\n",
                "    slots:\n      body:\n        parts:\n          - path: lost.md\n",
            ),
        ] {
            assert!(
                parse(&invalid).is_err(),
                "accepted duplicate key: {invalid}"
            );
        }
    }
}
