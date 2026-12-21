pub mod compose;
pub mod output;
pub mod recipe;
pub mod source;

pub type Result<T> = std::result::Result<T, Box<dyn std::error::Error>>;

use std::{
    collections::{BTreeMap, BTreeSet},
    fs,
    path::{Path, PathBuf},
};

/// Resolve every input and produce all output contents before any file is written.
pub fn prepare(recipe_path: &Path) -> Result<Vec<output::PreparedOutput>> {
    let recipe_path = fs::canonicalize(recipe_path)
        .map_err(|error| format!("{}: {error}", recipe_path.display()))?;
    let root = recipe_path
        .parent()
        .ok_or("recipe must have a parent directory")?;
    let recipe = recipe::parse(&source::read_text(&recipe_path)?)?;
    let mut inputs = BTreeSet::from([recipe_path.clone()]);
    let mut destinations = BTreeSet::new();
    let mut prepared = Vec::new();
    for spec in &recipe.outputs {
        let template_path = source::resolve_path(root, &spec.template)?;
        let template = source::read_text(&template_path)
            .map_err(|error| format!("{}: {error}", template_path.display()))?;
        inputs.insert(template_path);
        let mut slots = BTreeMap::new();
        let mut skill_names = BTreeSet::new();
        for (name, slot) in &spec.slots {
            let mut contents = Vec::new();
            for part in &slot.parts {
                let sources = match part {
                    recipe::Part::Source(spec) => std::slice::from_ref(spec),
                    recipe::Part::Group(reference) => recipe.groups[&reference.group].as_slice(),
                };
                for spec in sources {
                    let loaded = source::load(root, spec)?;
                    if let Some(name) = loaded.name
                        && !skill_names.insert(name.clone())
                    {
                        return Err(format!(
                            "{}: duplicate skill name {name}",
                            spec.path.display()
                        )
                        .into());
                    }
                    inputs.extend(loaded.inputs);
                    contents.push(loaded.content);
                }
            }
            slots.insert(name.clone(), contents.join(&slot.separator));
        }
        let path = source::resolve_path(root, &spec.output)?;
        if !destinations.insert(path.clone()) {
            return Err(format!("duplicate output: {}", path.display()).into());
        }
        let content = compose::compose(&template, &slots)
            .map_err(|error| format!("{}: {error}", spec.template.display()))?;
        prepared.push(output::PreparedOutput { path, content });
    }
    let mut portable_destinations = BTreeSet::new();
    for path in &destinations {
        if !portable_destinations.insert(path.to_string_lossy().to_ascii_lowercase()) {
            return Err(
                format!("output names differ only by ASCII case: {}", path.display()).into(),
            );
        }
    }
    for path in &destinations {
        if inputs.contains(path) {
            return Err(format!("output would overwrite an input: {}", path.display()).into());
        }
        if path.ancestors().skip(1).any(|parent| {
            portable_destinations.contains(&parent.to_string_lossy().to_ascii_lowercase())
        }) {
            return Err(format!(
                "overlapping outputs: {} has another output as its parent",
                path.display()
            )
            .into());
        }
    }
    Ok(prepared)
}

pub fn run(recipe_path: &Path, check: bool) -> Result<Vec<PathBuf>> {
    output::update(&prepare(recipe_path)?, check)
}
