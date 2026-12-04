//! This module provides functionality for extracting frontmatter from content.
//!
//! It includes functions to extract frontmatter in various formats (YAML, TOML, JSON) from a given string content, as well as utilities to detect the format of the frontmatter.

mod scan;

use crate::error::Error;
use crate::types::Format;
use scan::skip_lead;
pub(crate) use scan::{fenced_block, Fenced};

/// Extracts raw frontmatter from the content, detecting YAML, TOML, or JSON formats.
///
/// This function tries to extract frontmatter based on the common delimiters for
/// YAML (`---`), TOML (`+++`), and JSON (`{}`). If frontmatter is detected, it
/// returns the extracted frontmatter and the remaining content.
///
/// # Arguments
///
/// * `content` - The full content string that may contain frontmatter.
///
/// # Returns
///
/// A `Result` containing a tuple of two `&str` slices: the raw frontmatter and the remaining content.
/// If no valid frontmatter format is found, it returns `Error::InvalidFormat`.
///
/// # Errors
///
/// - `Error::InvalidFormat`: When the frontmatter format is not recognized.
/// - `Error::ExtractionError`: When there is an issue extracting frontmatter.
///
/// # Example
///
/// ```rust
/// use frontmatter_gen::extractor::{extract_delimited_frontmatter, extract_raw_frontmatter, extract_json_frontmatter};
/// let content = "---\ntitle: Example\n---\nContent here";
/// let result = extract_raw_frontmatter(content).unwrap();
/// assert_eq!(result.0, "title: Example");
/// assert_eq!(result.1, "Content here");
/// ```
pub fn extract_raw_frontmatter(
    content: &str,
) -> Result<(&str, &str), Error> {
    let (raw, body, _) = extract_fenced(content)?;
    Ok((raw, body))
}

/// Like [`extract_raw_frontmatter`], and also returns the format the
/// fence names: `---` is YAML, `+++` is TOML, a leading `{` is JSON.
/// The fence is authoritative; guessing from the block's text cannot
/// tell `faq: "H = n"` (YAML) from `url = "https://x"` (TOML).
pub(crate) fn extract_fenced(
    content: &str,
) -> Result<(&str, &str, Format), Error> {
    for (fence, format, name) in
        [("---", Format::Yaml, "YAML"), ("+++", Format::Toml, "TOML")]
    {
        match fenced_block(content, fence) {
            Fenced::Found { raw, body_offset } => {
                let body = content[body_offset..].trim_start();
                return Ok((raw, body, format));
            }
            Fenced::Unterminated => {
                return Err(Error::ExtractionError(format!(
                    "unterminated {name} front matter: no closing `{fence}` line"
                )));
            }
            Fenced::None => {}
        }
    }

    let (start, end) = json_span(content)?;
    Ok((
        &content[start..end],
        content[end..].trim_start(),
        Format::Json,
    ))
}

/// Extracts JSON frontmatter from the content by detecting balanced curly braces (`{}`).
///
/// This function attempts to locate a valid JSON object starting with `{` and checks for balanced
/// curly braces to identify the end of the frontmatter. If the JSON object is found, it returns
/// the frontmatter as a string slice. A maximum nesting depth is enforced to prevent deeply nested
/// JSON from causing stack overflow.
///
/// # Arguments
///
/// * `content` - The full content string that may contain JSON frontmatter.
///
/// # Returns
///
/// A `Result` containing the extracted JSON frontmatter string slice.
/// If no valid JSON frontmatter is detected, it returns an `Error`.
///
/// # Errors
///
/// - `Error::InvalidJson`: If the content does not start with `{` or contains unbalanced braces.
/// - `Error::JsonDepthLimitExceeded`: If the JSON object exceeds the allowed nesting depth.
///
/// # Example
///
/// ```rust
/// use frontmatter_gen::extractor::extract_json_frontmatter;
/// let content = "{ \"title\": \"Example\" }\nContent";
/// let frontmatter = extract_json_frontmatter(content).unwrap();
/// assert_eq!(frontmatter, "{ \"title\": \"Example\" }");
/// ```
pub fn extract_json_frontmatter(content: &str) -> Result<&str, Error> {
    let (start, end) = json_span(content)?;
    Ok(&content[start..end])
}

/// The byte range of the JSON object at the top of `content`, after an
/// optional byte order mark and whitespace. Both offsets index
/// `content` itself, so slicing with them never lands inside a
/// multi-byte character.
fn json_span(content: &str) -> Result<(usize, usize), Error> {
    const MAX_DEPTH: usize = 100; // Limit maximum nesting depth
    let (lead, trimmed) = skip_lead(content);

    // If the content doesn't start with '{', it's not JSON frontmatter.
    if !trimmed.starts_with('{') {
        return Err(Error::InvalidJson);
    }

    let mut depth = 0_usize;
    let mut chars = trimmed.char_indices();

    // Walk the object, skipping strings, until the braces balance.
    while let Some((idx, ch)) = chars.next() {
        match ch {
            '"' => skip_json_string(&mut chars),
            '{' => {
                depth += 1;
                // Check if the maximum depth is exceeded
                if depth > MAX_DEPTH {
                    return Err(Error::JsonDepthLimitExceeded);
                }
            }
            '}' => {
                depth -= 1;
                // Once braces are balanced, we've reached the end of the JSON object.
                if depth == 0 {
                    return Ok((lead, lead + idx + 1));
                }
            }
            _ => {}
        }
    }

    // If no balanced braces are found, return an error.
    Err(Error::InvalidJson)
}

/// Advances `chars` past the closing quote of a JSON string whose
/// opening quote was just consumed, honouring backslash escapes.
fn skip_json_string(chars: &mut std::str::CharIndices<'_>) {
    while let Some((_, ch)) = chars.next() {
        match ch {
            '\\' => {
                let _ = chars.next();
            }
            '"' => return,
            _ => {}
        }
    }
}

/// Detects the format of the extracted frontmatter.
///
/// This function analyzes the raw frontmatter and determines whether it is in YAML,
/// TOML, or JSON format by examining the structure of the data: a leading
/// `---` or `{`, else the first line that is not blank or a comment, by
/// whether its key ends in `:` (YAML) or `=` (TOML) or it is a `[table]`
/// header (TOML). Callers that saw the fence should trust the fence;
/// [`crate::extract`] does.
///
/// # Arguments
///
/// * `raw_frontmatter` - The extracted frontmatter as a string slice.
///
/// # Returns
///
/// A `Result` containing the detected `Format` (either `Json`, `Toml`, or `Yaml`).
///
/// # Errors
///
/// - `Error::InvalidFormat`: If the format cannot be determined.
///
/// # Example
///
/// ```rust
/// use frontmatter_gen::extractor::detect_format;
/// use frontmatter_gen::Format;
/// let raw = "---\ntitle: Example\n---";
/// let format = detect_format(raw).unwrap();
/// assert_eq!(format, Format::Yaml);
/// ```
pub fn detect_format(raw_frontmatter: &str) -> Result<Format, Error> {
    let trimmed = raw_frontmatter.trim_start();

    // Check for YAML front matter marker
    if trimmed.starts_with("---") {
        return Ok(Format::Yaml);
    }

    // Check for JSON structure
    if trimmed.starts_with('{') {
        return Ok(Format::Json);
    }

    // Otherwise the first line that is neither blank nor a comment
    // decides: a `[table]` header or a key followed by `=` is TOML, a
    // key followed by `:` is YAML. Values are never looked at, since
    // either format may hold any character there.
    trimmed
        .lines()
        .map(str::trim)
        .find(|line| !line.is_empty() && !line.starts_with('#'))
        .and_then(line_format)
        .ok_or(Error::InvalidFormat)
}

/// The format a first significant line belongs to, judged by what
/// ends its key: the first `:` or `=` outside a quoted key.
fn line_format(line: &str) -> Option<Format> {
    if line.starts_with('[') {
        return Some(Format::Toml);
    }
    let mut quote = None;
    for ch in line.chars() {
        match (quote, ch) {
            (Some(q), c) if c == q => quote = None,
            (Some(_), _) => {}
            (None, '"' | '\'') => quote = Some(ch),
            (None, ':') => return Some(Format::Yaml),
            (None, '=') => return Some(Format::Toml),
            (None, _) => {}
        }
    }
    None
}

/// Extracts frontmatter enclosed by the given start and end delimiters.
///
/// This function checks for frontmatter enclosed by delimiters like `---` for YAML or `+++` for TOML.
/// It returns the extracted frontmatter if the delimiters are found.
///
/// # Arguments
///
/// * `content` - The full content string containing frontmatter.
/// * `start_delim` - The starting delimiter (e.g., `---\n` for YAML).
/// * `end_delim` - The ending delimiter (e.g., `\n---\n` for YAML).
///
/// # Returns
///
/// An `Option` containing the extracted frontmatter as a string slice. Returns `None`
/// if the content does not open with `start_delim` (after an optional byte
/// order mark and whitespace) or if `end_delim` does not follow it.
///
/// # Example
///
/// ```rust
/// use frontmatter_gen::extractor::extract_delimited_frontmatter;
/// let content = "---\ntitle: Example\n---\nContent";
/// let frontmatter = extract_delimited_frontmatter(content, "---\n", "\n---\n").unwrap();
/// assert_eq!(frontmatter, "title: Example");
/// ```
#[must_use]
pub fn extract_delimited_frontmatter<'a>(
    content: &'a str,
    start_delim: &str,
    end_delim: &str,
) -> Option<&'a str> {
    let (_, rest) = skip_lead(content);
    let block = rest.strip_prefix(start_delim)?;
    let end_index = block.find(end_delim)?;
    Some(block[..end_index].trim())
}

#[cfg(test)]
mod tests {
    use super::*;

    /// Tests for extracting raw frontmatter
    mod extract_raw_frontmatter {
        use super::*;

        #[test]
        fn test_extract_yaml() {
            let content = r"---
title: Example
---
Content here";
            let result = extract_raw_frontmatter(content).unwrap();
            assert_eq!(result.0, "title: Example");
            assert_eq!(result.1, "Content here");
        }

        #[test]
        fn test_extract_toml() {
            let content = r#"+++
title = "Example"
+++
Content here"#;
            let result = extract_raw_frontmatter(content).unwrap();
            assert_eq!(result.0, r#"title = "Example""#);
            assert_eq!(result.1, "Content here");
        }

        #[test]
        fn test_extract_json() {
            let content = r#"{ "title": "Example" }
Content here"#;
            let result = extract_raw_frontmatter(content).unwrap();
            assert_eq!(result.0, r#"{ "title": "Example" }"#);
            assert_eq!(result.1, "Content here");
        }

        #[test]
        fn test_invalid_format() {
            let content = "Invalid frontmatter";
            let result = detect_format(content);
            assert!(matches!(result, Err(Error::InvalidFormat)));
        }

        #[test]
        fn test_extract_crlf_yaml_and_toml() {
            let yaml_crlf =
                "---\r\ntitle: Example\r\n---\r\nContent here";
            let (raw_yaml, body_yaml) =
                extract_raw_frontmatter(yaml_crlf).unwrap();
            assert_eq!(raw_yaml, "title: Example");
            assert_eq!(body_yaml, "Content here");

            let toml_crlf =
                "+++\r\ntitle = \"Example\"\r\n+++\r\nContent here";
            let (raw_toml, body_toml) =
                extract_raw_frontmatter(toml_crlf).unwrap();
            assert_eq!(raw_toml, "title = \"Example\"");
            assert_eq!(body_toml, "Content here");

            assert_eq!(
                detect_format("---\ntitle: Example\n---").unwrap(),
                Format::Yaml
            );
            assert!(matches!(
                extract_json_frontmatter("{ \"unclosed\": 1"),
                Err(Error::InvalidJson)
            ));
        }
    }

    /// Tests for JSON frontmatter extraction
    mod extract_json_frontmatter {
        use super::*;

        #[test]
        fn test_valid_json() {
            let content = r#"{ "title": "Example" }
Content here"#;
            let result = extract_json_frontmatter(content).unwrap();
            assert_eq!(result, r#"{ "title": "Example" }"#);
        }

        #[test]
        fn test_nested_json() {
            let content = r#"{ "a": { "b": { "c": { "d": { "e": {} }}}}}
Content here"#;
            let result = extract_json_frontmatter(content);
            assert!(result.is_ok());
            assert_eq!(
                result.unwrap(),
                r#"{ "a": { "b": { "c": { "d": { "e": {} }}}}}"#
            );
        }

        #[test]
        fn test_too_deep_json() {
            let mut content = String::from("{ ");
            for _ in 0..101 {
                content.push_str(r#""a": { "#);
            }
            content.push_str(&"}".repeat(101));
            content.push_str("\nContent here");

            let result = extract_json_frontmatter(&content);
            assert!(matches!(
                result,
                Err(Error::JsonDepthLimitExceeded)
            ));
        }

        #[test]
        fn test_escaped_characters() {
            let content = r#"{ "title": "Example with \"quotes\" and {braces}", "content": "Some text with \\ backslash" }
Actual content starts here"#;
            let result = extract_json_frontmatter(content).unwrap();
            assert_eq!(
                result,
                r#"{ "title": "Example with \"quotes\" and {braces}", "content": "Some text with \\ backslash" }"#
            );
        }

        #[test]
        fn test_invalid_json() {
            let content = "Not a JSON frontmatter";
            let result = extract_json_frontmatter(content);
            assert!(matches!(result, Err(Error::InvalidJson)));
        }
    }

    /// Tests for format detection
    mod detect_format {
        use super::*;

        #[test]
        fn test_yaml_format() {
            let content = "title: Example";
            let result = detect_format(content).unwrap();
            assert_eq!(result, Format::Yaml);
        }

        #[test]
        fn test_toml_format() {
            let content = "title = \"Example\"";
            let result = detect_format(content).unwrap();
            assert_eq!(result, Format::Toml);
        }

        #[test]
        fn test_json_format() {
            let content = r#"{ "title": "Example" }"#;
            let result = detect_format(content).unwrap();
            assert_eq!(result, Format::Json);
        }

        #[test]
        fn yaml_with_braces_and_equals_in_values_is_yaml() {
            // A YAML value may hold `{` and `=` (code, formulas).
            let content =
                "title: Cipher\nfaq: \"H = n\"\njs: \"`{s}`\"";
            assert_eq!(detect_format(content).unwrap(), Format::Yaml);
        }

        #[test]
        fn toml_with_a_colon_in_a_value_is_toml() {
            let content =
                "title = \"Home\"\nurl = \"https://example.com\"";
            assert_eq!(detect_format(content).unwrap(), Format::Toml);
        }

        #[test]
        fn toml_starting_with_a_table_header_is_toml() {
            let content =
                "# comment\n[extra]\nurl = \"https://example.com\"";
            assert_eq!(detect_format(content).unwrap(), Format::Toml);
        }

        #[test]
        fn a_colon_or_equals_inside_a_quoted_key_is_skipped() {
            let toml = "\"a:b\" = 1";
            assert_eq!(detect_format(toml).unwrap(), Format::Toml);
            let yaml = "'a=b': 1";
            assert_eq!(detect_format(yaml).unwrap(), Format::Yaml);
        }

        #[test]
        fn yaml_starting_with_a_comment_is_yaml() {
            let content = "# note: = {\ntitle: Example";
            assert_eq!(detect_format(content).unwrap(), Format::Yaml);
        }

        #[test]
        fn test_invalid_format() {
            let content = "Invalid content";
            let result = detect_format(content);
            assert!(matches!(result, Err(Error::InvalidFormat)));
        }
    }

    /// Tests for delimited frontmatter extraction
    mod extract_delimited_frontmatter {
        use super::*;

        #[test]
        fn test_valid_yaml() {
            let content = "---\ntitle: Example\n---\nContent here";
            let result = extract_delimited_frontmatter(
                content, "---\n", "\n---\n",
            )
            .unwrap();
            assert_eq!(result, "title: Example");
        }

        #[test]
        fn test_valid_toml() {
            let content = "+++\ntitle = \"Example\"\n+++\nContent here";
            let result = extract_delimited_frontmatter(
                content, "+++\n", "\n+++\n",
            )
            .unwrap();
            assert_eq!(result, r#"title = "Example""#);
        }

        #[test]
        fn test_valid_windows_format() {
            let content =
                "---\r\ntitle: Example\r\n---\r\nContent here";
            let result = extract_delimited_frontmatter(
                content,
                "---\r\n",
                "\r\n---\r\n",
            )
            .unwrap();
            assert_eq!(result, "title: Example");
        }

        #[test]
        fn test_missing_start_delimiter() {
            let content = "title: Example\n---\nContent here";
            let result = extract_delimited_frontmatter(
                content, "---\n", "\n---\n",
            );
            assert!(result.is_none());
        }

        #[test]
        fn test_missing_end_delimiter() {
            let content = "---\ntitle: Example\nContent here";
            let result = extract_delimited_frontmatter(
                content, "---\n", "\n---\n",
            );
            assert!(result.is_none());
        }
    }
}
