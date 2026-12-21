use std::{
    fs,
    io::ErrorKind,
    path::{Component, Path, PathBuf},
};

use crate::{
    Result,
    recipe::{SourceFormat, SourceSpec},
};
use percent_encoding::{AsciiSet, NON_ALPHANUMERIC, percent_decode_str, utf8_percent_encode};
use regex::Regex;
use serde_yaml_ng::{Mapping, Value};
use std::sync::LazyLock;

static NAME: LazyLock<Regex> = LazyLock::new(|| Regex::new(r"^[a-z0-9]+(?:-[a-z0-9]+)*$").unwrap());
static FENCE: LazyLock<Regex> = LazyLock::new(|| Regex::new(r"^ {0,3}(`{3,}|~{3,})(.*)$").unwrap());
static BACKTICKS: LazyLock<Regex> = LazyLock::new(|| Regex::new(r"`+").unwrap());
static INLINE_LINK: LazyLock<Regex> =
    LazyLock::new(|| Regex::new(r"(\]\()([^\s()]+)(\))").unwrap());
static REFERENCE_LINK: LazyLock<Regex> =
    LazyLock::new(|| Regex::new(r"(^ {0,3}\[[^]]+\]:\s*)(\S+)(.*$)").unwrap());
static SCHEME: LazyLock<Regex> =
    LazyLock::new(|| Regex::new(r"^[a-zA-Z][a-zA-Z0-9+.-]*:").unwrap());
static HEADING: LazyLock<Regex> =
    LazyLock::new(|| Regex::new(r"^( {0,3})(#{1,6})(?:[ \t]+|$)").unwrap());
const PATH_ENCODING: &AsciiSet = &NON_ALPHANUMERIC
    .remove(b'/')
    .remove(b'-')
    .remove(b'.')
    .remove(b'_')
    .remove(b'~');

pub struct LoadedSource {
    pub content: String,
    pub name: Option<String>,
    pub inputs: Vec<PathBuf>,
}

pub fn load(root: &Path, spec: &SourceSpec) -> Result<LoadedSource> {
    if spec.section && (spec.format != SourceFormat::Skill || spec.link_base.is_none()) {
        return Err("section requires skill format and link_base".into());
    }
    if spec.heading_offset > 6 {
        return Err("heading_offset must be at most 6".into());
    }
    if let Some(base) = &spec.link_base
        && (base.trim().is_empty() || !base.ends_with('/'))
    {
        return Err("link_base must be nonempty and end with /".into());
    }
    let path = resolve_path(root, &spec.path)?;
    let mut content = read_text(&path)?.trim().to_owned();
    let mut inputs = vec![path.clone()];
    let mut name = None;
    let mut description = String::new();
    if spec.format == SourceFormat::Skill {
        let (data, body) = document(&content, &path, true)?;
        let skill_name = required_string(&data, "name", &path)?;
        description = required_string(&data, "description", &path)?
            .split_whitespace()
            .collect::<Vec<_>>()
            .join(" ");
        if !NAME.is_match(skill_name) {
            return Err(format!("{}: invalid skill name", path.display()).into());
        }
        content = body;
        if let Some(metadata) = data.get("metadata") {
            let metadata = metadata
                .as_mapping()
                .ok_or_else(|| format!("{}: metadata must be a mapping", path.display()))?;
            if metadata.contains_key("source") {
                let redirect = required_string(metadata, "source", &path)?;
                let target = resolve_path(root, &path.parent().unwrap().join(redirect))?;
                if target == path {
                    return Err(format!(
                        "{}: metadata.source cannot point to itself",
                        path.display()
                    )
                    .into());
                }
                let (target_data, body) = document(&read_text(&target)?, &target, false)?;
                if let Some(target_name) = target_data.get("name")
                    && target_name.as_str() != Some(skill_name)
                {
                    return Err(format!(
                        "{}: source skill name must match {skill_name}",
                        target.display()
                    )
                    .into());
                }
                content = body;
                inputs.push(target);
            }
        }
        name = Some(skill_name.to_owned());
    }
    if content.is_empty() {
        return Err(format!("{}: source is empty", path.display()).into());
    }
    let source = inputs.last().unwrap();
    content = portable_body(&content, source, root, spec)?;
    if spec.section {
        let relative = relative_path(source, root)?;
        let url = format!(
            "{}{}",
            spec.link_base.as_deref().unwrap(),
            utf8_percent_encode(&relative, PATH_ENCODING)
        );
        content = format!(
            "## {}\n\n{description}\n\nSource: [{relative}]({url})\n\n{content}",
            name.as_deref().unwrap()
        );
    }
    Ok(LoadedSource {
        content,
        name,
        inputs,
    })
}

fn document(text: &str, path: &Path, required: bool) -> Result<(Mapping, String)> {
    let mut lines = text.lines();
    if lines.next().map(str::trim) != Some("---") {
        return if required {
            Err(format!("{}: missing YAML frontmatter", path.display()).into())
        } else {
            Ok((Mapping::new(), text.trim().to_owned()))
        };
    }
    let mut header = Vec::new();
    loop {
        match lines.next() {
            Some(line) if line.trim() == "---" => break,
            Some(line) => header.push(line),
            None => return Err(format!("{}: unclosed YAML frontmatter", path.display()).into()),
        }
    }
    let mut value: Value = serde_yaml_ng::from_str(&header.join("\n"))
        .map_err(|error| format!("{}: {error}", path.display()))?;
    value
        .apply_merge()
        .map_err(|error| format!("{}: {error}", path.display()))?;
    let Value::Mapping(data) = value else {
        return Err(format!("{}: frontmatter must be a mapping", path.display()).into());
    };
    Ok((data, lines.collect::<Vec<_>>().join("\n").trim().to_owned()))
}

fn required_string<'a>(data: &'a Mapping, key: &str, path: &Path) -> Result<&'a str> {
    data.get(key)
        .and_then(Value::as_str)
        .filter(|value| !value.trim().is_empty())
        .ok_or_else(|| format!("{}: {key} must be a nonempty string", path.display()).into())
}

pub fn resolve_path(root: &Path, path: &Path) -> Result<PathBuf> {
    let root = fs::canonicalize(root)?;
    let relative = if path.is_absolute() {
        path.strip_prefix(&root)
            .map_err(|_| format!("{}: path escapes root {}", path.display(), root.display()))?
    } else {
        path
    };
    let mut resolved = root.clone();
    for component in relative.components() {
        match component {
            Component::CurDir => continue,
            Component::ParentDir => {
                resolved.pop();
            }
            Component::Normal(part) => {
                resolved.push(part);
                match fs::symlink_metadata(&resolved) {
                    Ok(_) => {
                        resolved = fs::canonicalize(&resolved)
                            .map_err(|error| format!("{}: {error}", resolved.display()))?
                    }
                    Err(error) => allow_missing(error)
                        .map_err(|error| format!("{}: {error}", resolved.display()))?,
                }
            }
            _ => return Err(format!("{}: invalid path", path.display()).into()),
        }
        if !resolved.starts_with(&root) {
            return Err(format!("{}: path escapes root {}", path.display(), root.display()).into());
        }
    }
    Ok(resolved)
}

pub fn read_text(path: &Path) -> Result<String> {
    Ok(std::fs::read_to_string(path)?
        .replace("\r\n", "\n")
        .replace('\r', "\n"))
}

fn allow_missing(error: std::io::Error) -> std::io::Result<()> {
    match error.kind() {
        ErrorKind::NotFound => Ok(()),
        _ => Err(error),
    }
}

fn relative_path(path: &Path, root: &Path) -> Result<String> {
    Ok(path
        .strip_prefix(fs::canonicalize(root)?)?
        .to_str()
        .ok_or("source path must be valid UTF-8")?
        .replace(std::path::MAIN_SEPARATOR, "/"))
}

fn destination(target: &str, source: &Path, root: &Path, base: &str) -> Result<String> {
    if SCHEME.is_match(target) || target.starts_with("//") || target.starts_with('#') {
        return Ok(target.to_owned());
    }
    let suffix_start = target.find(['?', '#']).unwrap_or(target.len());
    let (path, suffix) = target.split_at(suffix_start);
    let decoded = percent_decode_str(path).decode_utf8()?;
    let path = if decoded.is_empty() {
        source.to_path_buf()
    } else {
        resolve_path(root, &source.parent().unwrap().join(decoded.as_ref()))?
    };
    Ok(format!(
        "{base}{}{suffix}",
        utf8_percent_encode(&relative_path(&path, root)?, PATH_ENCODING)
    ))
}

fn rewrite_links(
    text: &str,
    pattern: &Regex,
    source: &Path,
    root: &Path,
    base: &str,
) -> Result<String> {
    let mut output = String::new();
    let mut end = 0;
    for captures in pattern.captures_iter(text) {
        let matched = captures.get(0).unwrap();
        output.push_str(&text[end..matched.start()]);
        output.push_str(&captures[1]);
        output.push_str(&destination(&captures[2], source, root, base)?);
        output.push_str(&captures[3]);
        end = matched.end();
    }
    output.push_str(&text[end..]);
    Ok(output)
}

fn portable_body(body: &str, source: &Path, root: &Path, spec: &SourceSpec) -> Result<String> {
    let mut output = Vec::new();
    let mut fence: Option<(u8, usize)> = None;
    for line in body.lines() {
        let marker = FENCE.captures(line);
        if let Some((kind, length)) = fence {
            if let Some(marker) = &marker
                && marker[1].as_bytes()[0] == kind
                && marker[1].len() >= length
                && marker[2].trim().is_empty()
            {
                fence = None;
            }
            output.push(line.to_owned());
            continue;
        }
        if let Some(marker) = marker {
            fence = Some((marker[1].as_bytes()[0], marker[1].len()));
            output.push(line.to_owned());
            continue;
        }
        if line.starts_with("    ") || line.starts_with('\t') {
            output.push(line.to_owned());
            continue;
        }
        let mut converted = if let Some(base) = &spec.link_base {
            let rewrite = |text| {
                rewrite_links(
                    &rewrite_links(text, &INLINE_LINK, source, root, base)?,
                    &REFERENCE_LINK,
                    source,
                    root,
                    base,
                )
            };
            let mut converted = String::new();
            let mut end = 0;
            for code in inline_code_ranges(line) {
                converted.push_str(&rewrite(&line[end..code.start])?);
                converted.push_str(&line[code.clone()]);
                end = code.end;
            }
            converted.push_str(&rewrite(&line[end..])?);
            converted
        } else {
            line.to_owned()
        };
        if let Some(heading) = HEADING.captures(&converted) {
            let level = heading[2].len() + usize::from(spec.heading_offset);
            if level > 6 {
                return Err(format!(
                    "{}: heading_offset would exceed heading level 6",
                    source.display()
                )
                .into());
            }
            let start = heading.get(2).unwrap().start();
            converted.insert_str(start, &"#".repeat(usize::from(spec.heading_offset)));
        }
        output.push(converted);
    }
    Ok(output.join("\n"))
}

fn inline_code_ranges(line: &str) -> Vec<std::ops::Range<usize>> {
    let runs: Vec<_> = BACKTICKS.find_iter(line).collect();
    let mut remaining = runs.iter();
    let mut ranges = Vec::new();
    while let Some(opening) = remaining.next() {
        let mut after_closing = remaining.clone();
        if let Some(closing) = after_closing.find(|run| run.len() == opening.len()) {
            ranges.push(opening.start()..closing.end());
            remaining = after_closing;
        }
    }
    ranges
}

#[cfg(test)]
mod tests {
    use super::*;
    use std::io;

    #[test]
    fn only_missing_files_are_accepted_as_absent() {
        assert!(allow_missing(io::Error::new(ErrorKind::NotFound, "missing")).is_ok());
        for kind in [
            ErrorKind::PermissionDenied,
            ErrorKind::NotADirectory,
            ErrorKind::InvalidInput,
            ErrorKind::Other,
        ] {
            let error = allow_missing(io::Error::new(kind, "original error")).unwrap_err();
            assert_eq!(error.kind(), kind);
            assert_eq!(error.to_string(), "original error");
        }
    }
}
