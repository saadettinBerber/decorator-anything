use std::collections::{BTreeMap, BTreeSet};
use std::sync::LazyLock;

use regex::Regex;

use crate::Result;

static SLOT: LazyLock<Regex> =
    LazyLock::new(|| Regex::new(r"\{\{([a-zA-Z_][a-zA-Z0-9_-]*)\}\}").unwrap());

/// Replaces each declared `{{name}}` exactly once in the original template.
/// Well-formed markers are always slots; inserted content is never interpreted.
pub fn compose(template: &str, slots: &BTreeMap<String, String>) -> Result<String> {
    let mut output = String::new();
    let mut cursor = 0;
    let mut seen = BTreeSet::new();
    for captures in SLOT.captures_iter(template) {
        let matched = captures.get(0).unwrap();
        let name = captures.get(1).unwrap().as_str();
        let content = slots
            .get(name)
            .ok_or_else(|| format!("unknown slot: {name}"))?;
        if !seen.insert(name) {
            return Err(format!("repeated slot: {name}").into());
        }
        output.push_str(&template[cursor..matched.start()]);
        output.push_str(content);
        cursor = matched.end();
    }
    for name in slots.keys() {
        if !seen.contains(name.as_str()) {
            return Err(format!("missing slot: {name}").into());
        }
    }
    output.push_str(&template[cursor..]);
    Ok(output)
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn rejects_unknown_slots() {
        let slots = BTreeMap::from([("body".to_owned(), "Content".to_owned())]);
        assert_eq!(
            compose("{{body}} {{unknown}}", &slots)
                .unwrap_err()
                .to_string(),
            "unknown slot: unknown"
        );
        assert_eq!(
            compose("{{unknown}}", &BTreeMap::new())
                .unwrap_err()
                .to_string(),
            "unknown slot: unknown"
        );
    }

    #[test]
    fn rejects_missing_slots() {
        let slots = BTreeMap::from([("body".to_owned(), "Content".to_owned())]);
        assert_eq!(
            compose("No insertion point", &slots)
                .unwrap_err()
                .to_string(),
            "missing slot: body"
        );
    }

    #[test]
    fn rejects_repeated_slots() {
        let slots = BTreeMap::from([("body".to_owned(), "Content".to_owned())]);
        assert_eq!(
            compose("{{body}} and {{body}}", &slots)
                .unwrap_err()
                .to_string(),
            "repeated slot: body"
        );
    }

    #[test]
    fn only_recognizes_exact_ascii_slot_syntax() {
        let literal = "{{body }} {{ body}} {{9body}} {{body.dot}} {{Türkçe}} {{}} {body}";
        assert_eq!(compose(literal, &BTreeMap::new()).unwrap(), literal);

        for name in ["a", "Z", "_", "a9", "a-b", "a_b"] {
            let slots = BTreeMap::from([(name.to_owned(), "Content".to_owned())]);
            assert_eq!(
                compose(&format!("{{{{{name}}}}}"), &slots).unwrap(),
                "Content"
            );
        }
    }

    #[test]
    fn replaces_slots_in_template_order_without_scanning_inserted_content() {
        let slots = BTreeMap::from([
            (
                "first".to_owned(),
                "First {{second}} {{unknown}}".to_owned(),
            ),
            ("second".to_owned(), "İkinci 🧩".to_owned()),
        ]);

        assert_eq!(
            compose("Before\r\n{{second}} / {{first}}\nAfter", &slots).unwrap(),
            "Before\r\nİkinci 🧩 / First {{second}} {{unknown}}\nAfter"
        );
    }

    #[test]
    fn preserves_text_without_slots_and_allows_empty_slot_content() {
        assert_eq!(
            compose("Literal {{ not-a-slot }}\r\n", &BTreeMap::new()).unwrap(),
            "Literal {{ not-a-slot }}\r\n"
        );
        assert_eq!(
            compose(
                "A{{_part-2}}B",
                &BTreeMap::from([("_part-2".to_owned(), String::new())])
            )
            .unwrap(),
            "AB"
        );
    }
}
