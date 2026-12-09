//! Plain-text merge variables: `{{first_name}}`, `{{first_name|there}}` (with a fallback) and
//! custom fields by name, e.g. `{{trust}}`.

use std::collections::BTreeMap;

/// The variables every contact can fill, shown as hints in the editor.
pub const STANDARD: [&str; 14] = [
    "first_name",
    "last_name",
    "full_name",
    "email",
    "company",
    "job_title",
    "phone",
    "website",
    "industry",
    "city",
    "country",
    "sender_name",
    "sender_first_name",
    "sender_email",
];

#[derive(Debug, Clone, PartialEq, Eq)]
pub struct Variable {
    pub name: String,
    pub fallback: Option<String>,
}

/// Every `{{...}}` in the text, in order.
pub fn variables(text: &str) -> Vec<Variable> {
    let mut found = Vec::new();
    let mut rest = text;

    while let Some(start) = rest.find("{{") {
        let after = &rest[start + 2..];
        let Some(end) = after.find("}}") else { break };
        let inner = &after[..end];
        let (name, fallback) = match inner.split_once('|') {
            Some((name, fallback)) => (name, Some(fallback.trim().to_owned())),
            None => (inner, None),
        };
        found.push(Variable {
            name: name.trim().to_lowercase(),
            fallback,
        });
        rest = &after[end + 2..];
    }

    found
}

#[derive(Debug, PartialEq, Eq)]
pub struct Rendered {
    pub text: String,
    /// Variables that had neither a value nor a fallback.
    pub missing: Vec<String>,
}

pub fn render(text: &str, values: &BTreeMap<String, String>) -> Rendered {
    let mut output = String::with_capacity(text.len());
    let mut missing = Vec::new();
    let mut rest = text;

    while let Some(start) = rest.find("{{") {
        output.push_str(&rest[..start]);
        let after = &rest[start + 2..];
        let Some(end) = after.find("}}") else {
            output.push_str(&rest[start..]);
            rest = "";
            break;
        };

        let inner = &after[..end];
        let (name, fallback) = match inner.split_once('|') {
            Some((name, fallback)) => (name.trim().to_lowercase(), Some(fallback.trim())),
            None => (inner.trim().to_lowercase(), None),
        };

        match values
            .get(&name)
            .map(|value| value.trim())
            .filter(|value| !value.is_empty())
        {
            Some(value) => output.push_str(value),
            None => match fallback {
                Some(fallback) => output.push_str(fallback),
                None => {
                    if !missing.contains(&name) {
                        missing.push(name.clone());
                    }
                    output.push_str(&rest[start..start + 2 + end + 2]);
                }
            },
        }

        rest = &after[end + 2..];
    }

    output.push_str(rest);
    Rendered { text: output, missing }
}

/// Problems worth warning about in the editor, before anything is sent.
pub fn warnings(subject: &str, body: &str, known: &[String]) -> Vec<String> {
    let mut warnings = Vec::new();

    if subject.trim().is_empty() {
        warnings.push("The subject is empty.".to_owned());
    }
    if body.trim().is_empty() {
        warnings.push("The body is empty.".to_owned());
    }
    if subject.matches("{{").count() != subject.matches("}}").count()
        || body.matches("{{").count() != body.matches("}}").count()
    {
        warnings.push("A {{ isn't closed with }}.".to_owned());
    }

    let mut seen = Vec::new();
    for variable in variables(subject).into_iter().chain(variables(body)) {
        if seen.contains(&variable.name) {
            continue;
        }
        seen.push(variable.name.clone());

        let is_known = STANDARD.contains(&variable.name.as_str()) || known.contains(&variable.name);
        if !is_known {
            warnings.push(format!(
                "{{{{{}}}}} isn't a contact field or custom field yet; emails will be held unless it has a fallback.",
                variable.name
            ));
        } else if variable.fallback.is_none()
            && !matches!(variable.name.as_str(), "email" | "sender_name" | "sender_email")
        {
            warnings.push(format!(
                "{{{{{}}}}} has no fallback: contacts without it are held for review. Write {{{{{}|...}}}} to send anyway.",
                variable.name, variable.name
            ));
        }
    }

    warnings
}
