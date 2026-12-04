//! A minimal reader for the ECB reference-rate envelope. There is no XML crate in Laravel
//! Rust's tree, and the feed is a fixed, tiny shape: nested `Cube` elements in the eurofxref
//! namespace. It checks well-formedness, refuses DTDs (and with them any entity expansion),
//! and applies the PHP twin's row rules (`EcbXmlParser`).

use std::collections::BTreeMap;

use crate::error::{ExchangeRateFetchFailed, MoneyError};
use crate::math::Decimal;

const NAMESPACE: &str = "http://www.ecb.int/vocabulary/2002-08-01/eurofxref";

/// The deepest element nesting read, libxml's default limit (the PHP twin's parser). The
/// envelope is four deep; a deeper document is refused before it can exhaust the stack.
const MAX_DEPTH: usize = 256;

/// Days (`Y-m-d`, newest first) to `code → canonical rate` (EUR = 1).
pub(crate) type Feed = Vec<(String, BTreeMap<String, String>)>;

/// Parses a feed.
pub(crate) fn parse(xml: &str) -> Result<Feed, MoneyError> {
    if xml.to_ascii_lowercase().contains("<!doctype") {
        return Err(malformed("a DOCTYPE is not allowed"));
    }
    let root = Reader::new(xml)
        .document()
        .ok_or_else(|| malformed("not well-formed XML"))?;
    let mut days: BTreeMap<String, BTreeMap<String, String>> = BTreeMap::new();
    let outer = root.children.iter().find(|child| child.is_cube());
    for day in outer
        .map(|outer| outer.children.iter().filter(|child| child.is_cube()))
        .into_iter()
        .flatten()
    {
        let date = day.attribute("time").unwrap_or_default();
        if !is_date(date) {
            return Err(malformed(&format!("invalid date [{date}]")));
        }
        for row in day.children.iter().filter(|child| child.is_cube()) {
            let code = row.attribute("currency").unwrap_or_default();
            let rate = row.attribute("rate").unwrap_or_default();
            let canonical = Decimal::parse(rate).ok().map(|decimal| decimal.to_canonical());
            let valid_code = code.len() == 3 && code.bytes().all(|byte| byte.is_ascii_uppercase());
            match canonical {
                Some(canonical) if valid_code && canonical != "0" && !rate.starts_with('-') => {
                    days.entry(date.to_owned())
                        .or_default()
                        .insert(code.to_owned(), canonical);
                }
                _ => return Err(malformed(&format!("invalid row [{code}] [{rate}] on {date}"))),
            }
        }
    }
    if days.is_empty() {
        return Err(malformed("no rates found"));
    }
    Ok(days.into_iter().rev().collect())
}

fn malformed(reason: &str) -> MoneyError {
    ExchangeRateFetchFailed::Malformed {
        reason: reason.to_owned(),
    }
    .into()
}

fn is_date(value: &str) -> bool {
    let bytes = value.as_bytes();
    bytes.len() == 10
        && bytes.iter().enumerate().all(|(index, byte)| {
            if index == 4 || index == 7 {
                *byte == b'-'
            } else {
                byte.is_ascii_digit()
            }
        })
}

/// An element: its namespace, local name, unprefixed attributes and child elements.
#[derive(Debug, Default)]
struct Element {
    namespace: Option<String>,
    name: String,
    attributes: Vec<(String, String)>,
    children: Vec<Element>,
}

impl Element {
    fn is_cube(&self) -> bool {
        self.name == "Cube" && self.namespace.as_deref() == Some(NAMESPACE)
    }

    fn attribute(&self, name: &str) -> Option<&str> {
        self.attributes
            .iter()
            .find(|(key, _)| key == name)
            .map(|(_, value)| value.as_str())
    }
}

/// A raw start tag before namespace resolution.
struct Tag {
    name: String,
    attributes: Vec<(String, String)>,
    empty: bool,
}

struct Reader<'a> {
    rest: &'a str,
}

impl<'a> Reader<'a> {
    fn new(xml: &'a str) -> Self {
        Self {
            rest: xml.strip_prefix('\u{feff}').unwrap_or(xml),
        }
    }

    /// The root element, when the whole input is one well-formed document.
    fn document(mut self) -> Option<Element> {
        self.misc()?;
        let tag = self.start_tag()?;
        let root = self.element(tag, &[], 1)?;
        self.misc()?;
        self.rest.is_empty().then_some(root)
    }

    /// Skips whitespace, comments and processing instructions.
    fn misc(&mut self) -> Option<()> {
        loop {
            self.rest = self.rest.trim_start_matches([' ', '\t', '\r', '\n']);
            if let Some(after) = self.rest.strip_prefix("<?") {
                self.rest = &after[after.find("?>")? + 2..];
            } else if let Some(after) = self.rest.strip_prefix("<!--") {
                self.rest = &after[after.find("-->")? + 3..];
            } else {
                return Some(());
            }
        }
    }

    fn start_tag(&mut self) -> Option<Tag> {
        let after = self.rest.strip_prefix('<')?;
        let end = after.find(|c: char| c.is_whitespace() || c == '/' || c == '>')?;
        let name = &after[..end];
        if !is_name(name) {
            return None;
        }
        self.rest = &after[end..];
        let mut attributes: Vec<(String, String)> = Vec::new();
        loop {
            self.rest = self.rest.trim_start_matches([' ', '\t', '\r', '\n']);
            if let Some(after) = self.rest.strip_prefix("/>") {
                self.rest = after;
                return Some(Tag {
                    name: name.to_owned(),
                    attributes,
                    empty: true,
                });
            }
            if let Some(after) = self.rest.strip_prefix('>') {
                self.rest = after;
                return Some(Tag {
                    name: name.to_owned(),
                    attributes,
                    empty: false,
                });
            }
            let equals = self.rest.find('=')?;
            let key = self.rest[..equals].trim_end();
            if !is_name(key) || attributes.iter().any(|(existing, _)| existing == key) {
                return None;
            }
            let value = self.rest[equals + 1..].trim_start_matches([' ', '\t', '\r', '\n']);
            let quote = value.chars().next().filter(|quote| *quote == '"' || *quote == '\'')?;
            let close = value[1..].find(quote)?;
            let raw = &value[1..=close];
            if raw.contains('<') {
                return None;
            }
            attributes.push((key.to_owned(), unescape(raw)?));
            self.rest = &value[close + 2..];
        }
    }

    /// Reads the content of `tag` (at nesting `depth`) up to its end tag, with the namespace
    /// scope of its parents.
    fn element(&mut self, tag: Tag, scope: &[(String, String)], depth: usize) -> Option<Element> {
        if depth > MAX_DEPTH {
            return None;
        }
        let mut scope = scope.to_vec();
        let mut attributes = Vec::new();
        for (key, value) in tag.attributes {
            if key == "xmlns" {
                scope.push((String::new(), value));
            } else if let Some(prefix) = key.strip_prefix("xmlns:") {
                scope.push((prefix.to_owned(), value));
            } else if !key.contains(':') {
                attributes.push((key, value));
            }
        }
        let (prefix, local) = tag.name.split_once(':').unwrap_or(("", tag.name.as_str()));
        let namespace = scope
            .iter()
            .rev()
            .find(|(candidate, _)| candidate == prefix)
            .map(|(_, uri)| uri.clone());
        if !prefix.is_empty() && namespace.is_none() {
            return None;
        }
        let mut element = Element {
            namespace,
            name: local.to_owned(),
            attributes,
            children: Vec::new(),
        };
        if tag.empty {
            return Some(element);
        }
        loop {
            let text_end = self.rest.find('<')?;
            unescape(&self.rest[..text_end])?;
            self.rest = &self.rest[text_end..];
            if let Some(after) = self.rest.strip_prefix("</") {
                let close = after.find('>')?;
                if after[..close].trim_end() != tag.name {
                    return None;
                }
                self.rest = &after[close + 1..];
                return Some(element);
            }
            if let Some(after) = self.rest.strip_prefix("<!--") {
                self.rest = &after[after.find("-->")? + 3..];
            } else if let Some(after) = self.rest.strip_prefix("<![CDATA[") {
                self.rest = &after[after.find("]]>")? + 3..];
            } else if let Some(after) = self.rest.strip_prefix("<?") {
                self.rest = &after[after.find("?>")? + 2..];
            } else {
                let child = self.start_tag()?;
                element.children.push(self.element(child, &scope, depth + 1)?);
            }
        }
    }
}

fn is_name(name: &str) -> bool {
    let mut chars = name.chars();
    chars.next().is_some_and(|first| first.is_alphabetic() || first == '_')
        && chars.all(|c| c.is_alphanumeric() || matches!(c, '_' | '-' | '.' | ':'))
        && name.matches(':').count() <= 1
}

/// Decodes the predefined and numeric entities; any other entity is not well-formed.
fn unescape(text: &str) -> Option<String> {
    let mut out = String::with_capacity(text.len());
    let mut rest = text;
    while let Some(start) = rest.find('&') {
        out.push_str(&rest[..start]);
        let after = &rest[start + 1..];
        let end = after.find(';')?;
        let entity = &after[..end];
        let decoded = match entity {
            "amp" => '&',
            "lt" => '<',
            "gt" => '>',
            "quot" => '"',
            "apos" => '\'',
            _ => {
                let code = if let Some(hex) = entity.strip_prefix("#x") {
                    u32::from_str_radix(hex, 16).ok()?
                } else {
                    entity.strip_prefix('#')?.parse().ok()?
                };
                char::from_u32(code)?
            }
        };
        out.push(decoded);
        rest = &after[end + 1..];
    }
    out.push_str(rest);
    Some(out)
}
