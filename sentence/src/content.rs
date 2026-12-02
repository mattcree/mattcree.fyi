//! Reads `content/` into sections and entries.
//!
//! ```text
//! content/_index.md                 the home page's sentence
//! content/404.md                    the not-found page (optional)
//! content/<section>/_index.md       a section: title, sentence, colours
//! content/<section>/<slug>/index.md an entry, with its photos beside it
//! ```
//!
//! Markdown is `CommonMark` with YAML front matter. An entry's section folder is
//! its first tag; `tags` adds it to others. Every tag gets a page.

use std::{
    collections::{BTreeMap, HashMap, HashSet},
    fs,
    path::{Path, PathBuf},
    process::Command,
};

use anyhow::{Context, Result, bail};
use serde::{Deserialize, Deserializer, de};
use walkdir::WalkDir;

use crate::{
    config::{OwnedOverride, Palette},
    text,
};

/// A Markdown file split into its front matter and body.
pub struct Doc<T> {
    pub meta: T,
    pub body: String,
}

#[derive(Debug, Default, Deserialize)]
#[serde(deny_unknown_fields)]
pub struct PageMeta {
    pub title: Option<String>,
    pub description: Option<String>,
}

#[derive(Debug, Default, Clone, Copy, PartialEq, Eq, Deserialize)]
#[serde(rename_all = "lowercase")]
pub enum View {
    /// Entry titles, as a sentence.
    #[default]
    List,
    /// A grid of the entries' photos.
    Gallery,
}

#[derive(Debug, Default, Deserialize)]
#[serde(deny_unknown_fields)]
struct SectionMeta {
    title: Option<String>,
    description: Option<String>,
    #[serde(default)]
    view: View,
    #[serde(default)]
    colours: Palette,
    /// Rewords how its entries' `owned` dates are said.
    #[serde(default)]
    owned: OwnedOverride,
}

#[derive(Debug, Default, Deserialize)]
#[serde(deny_unknown_fields)]
struct EntryMeta {
    title: Option<String>,
    #[serde(default, deserialize_with = "scalar")]
    date: Option<String>,
    #[serde(default, deserialize_with = "scalar")]
    owned: Option<String>,
    description: Option<String>,
    image: Option<String>,
    #[serde(default)]
    tags: Vec<String>,
    #[serde(default)]
    draft: bool,
}

pub struct Section {
    pub name: String,
    pub url: String,
    pub title: String,
    pub description: Option<String>,
    pub view: View,
    pub colours: Palette,
    /// The section's own sentence, Markdown. May be empty.
    pub body: String,
    pub owned: OwnedOverride,
}

impl Section {
    /// The page for a tag that has no folder of its own.
    fn for_tag(tag: &str) -> Section {
        Section {
            name: tag.to_owned(),
            url: format!("/{tag}/"),
            title: title_case(tag),
            description: None,
            view: View::List,
            colours: Palette::default(),
            body: String::new(),
            owned: OwnedOverride::default(),
        }
    }
}

pub struct Entry {
    pub url: String,
    pub dir: PathBuf,
    /// The section folder it lives in, if any.
    pub section: Option<String>,
    pub title: String,
    /// ISO 8601 date: when it was written or taken.
    pub date: Option<String>,
    /// ISO 8601 interval of when it was owned.
    pub owned: Option<String>,
    pub description: Option<String>,
    /// Cover photo, relative to `dir`. Defaults to the first photo in the body.
    pub image: Option<String>,
    pub tags: Vec<String>,
    pub body: String,
}

pub struct Content {
    pub home: Doc<PageMeta>,
    pub not_found: Option<Doc<PageMeta>>,
    /// Every section, including one for each tag without a folder, by name.
    pub sections: BTreeMap<String, Section>,
    /// Newest first.
    pub entries: Vec<Entry>,
}

impl Content {
    pub fn load(dir: &Path, drafts: bool) -> Result<Content> {
        let home_file = dir.join("_index.md");
        if !home_file.exists() {
            bail!("{} is missing; it holds the home page's sentence", home_file.display());
        }
        let home = read_doc(&home_file)?;
        let not_found_file = dir.join("404.md");
        let not_found = not_found_file.exists().then(|| read_doc(&not_found_file)).transpose()?;
        let added = first_commit_dates(dir);

        let mut sections = BTreeMap::new();
        let mut entries = Vec::new();

        for item in WalkDir::new(dir).sort_by_file_name().into_iter().filter_entry(|e| !is_hidden(e.file_name())) {
            let item = item?;
            let name = item.file_name().to_string_lossy();
            if !item.file_type().is_file() || (name != "index.md" && name != "_index.md") {
                continue;
            }
            let folder = item.path().parent().unwrap_or(dir);
            let rel = folder.strip_prefix(dir)?;
            if rel.as_os_str().is_empty() {
                continue;
            }
            let parts: Vec<String> = rel.iter().map(|p| p.to_string_lossy().into_owned()).collect();
            let id = parts.join("/");
            let where_ = item.path().display();
            if let Some(bad) = parts.iter().find(|p| !is_name(p)) {
                bail!("{where_}: folder \"{bad}\" should be lowercase letters, digits and hyphens");
            }

            if name == "_index.md" {
                if parts.len() > 1 {
                    bail!("{where_}: sections are top-level folders only");
                }
                let doc: Doc<SectionMeta> = read_doc(item.path())?;
                sections.insert(
                    id.clone(),
                    Section {
                        title: doc.meta.title.unwrap_or_else(|| title_case(&id)),
                        url: format!("/{id}/"),
                        name: id,
                        description: doc.meta.description,
                        view: doc.meta.view,
                        colours: doc.meta.colours,
                        body: doc.body,
                        owned: doc.meta.owned,
                    },
                );
                continue;
            }

            let doc: Doc<EntryMeta> = read_doc(item.path())?;
            let m = doc.meta;
            if m.draft && !drafts {
                continue;
            }
            if let Some(d) = m.date.as_deref().filter(|d| !text::is_date(d)) {
                bail!("{where_}: date \"{d}\" should look like 2025-01-31");
            }
            if let Some(o) = m.owned.as_deref().filter(|o| !text::is_interval(o)) {
                bail!(
                    "{where_}: owned \"{o}\" should look like 2019, 2019/2023, 2019-03/.. (still owned) or ../2021 (start unknown)"
                );
            }
            if let Some(t) = m.tags.iter().find(|t| !is_name(t)) {
                bail!("{where_}: tag \"{t}\" should be lowercase letters, digits and hyphens");
            }
            let section = (parts.len() > 1).then(|| parts[0].clone());
            let mut tags: Vec<String> = section.iter().cloned().collect();
            for t in m.tags {
                if !tags.contains(&t) {
                    tags.push(t);
                }
            }
            entries.push(Entry {
                url: format!("/{id}/"),
                dir: folder.to_path_buf(),
                title: m.title.unwrap_or_else(|| title_case(parts.last().unwrap_or(&id))),
                date: m.date.or_else(|| added.get(&id).cloned()),
                owned: m.owned,
                description: m.description,
                image: m.image,
                section,
                tags,
                body: doc.body,
            });
        }

        // A tag without a folder still gets a page.
        for tag in entries.iter().flat_map(|e| &e.tags) {
            sections.entry(tag.clone()).or_insert_with(|| Section::for_tag(tag));
        }

        let mut urls = HashSet::new();
        for url in sections.values().map(|s| &s.url).chain(entries.iter().map(|e| &e.url)) {
            if !urls.insert(url) {
                bail!("{url} is both a section and an entry; rename one of them");
            }
        }

        entries.sort_by(|a, b| sort_key(b).cmp(sort_key(a)).then_with(|| a.title.cmp(&b.title)));
        Ok(Content { home, not_found, sections, entries })
    }
}

/// Newest first: by when it was owned (its start, or its end if the start
/// isn't known), then by its date.
fn sort_key(e: &Entry) -> &str {
    let owned = e.owned.as_deref().and_then(|o| o.split('/').find(|p| *p != ".."));
    owned.or(e.date.as_deref()).unwrap_or("")
}

/// Splits `---` YAML front matter from a Markdown file and parses it.
pub fn read_doc<T: for<'de> Deserialize<'de> + Default>(file: &Path) -> Result<Doc<T>> {
    let raw = fs::read_to_string(file).with_context(|| format!("can't read {}", file.display()))?;
    let (yaml, body) = split_front_matter(&raw);
    let meta = match yaml {
        Some(y) if !y.trim().is_empty() => {
            serde_saphyr::from_str(y).map_err(|e| anyhow::anyhow!("{}: front matter: {e}", file.display()))?
        }
        _ => T::default(),
    };
    Ok(Doc { meta, body: body.to_owned() })
}

fn split_front_matter(raw: &str) -> (Option<&str>, &str) {
    let raw = raw.strip_prefix('\u{feff}').unwrap_or(raw);
    let Some(rest) = raw.strip_prefix("---\n").or_else(|| raw.strip_prefix("---\r\n")) else {
        return (None, raw);
    };
    let mut offset = 0;
    for line in rest.split_inclusive('\n') {
        if line.trim_end() == "---" {
            return (Some(&rest[..offset]), &rest[offset + line.len()..]);
        }
        offset += line.len();
    }
    (None, raw)
}

/// Accepts a YAML string or number as text: `2019` reads as a number.
fn scalar<'de, D: Deserializer<'de>>(d: D) -> Result<Option<String>, D::Error> {
    struct V;
    impl de::Visitor<'_> for V {
        type Value = Option<String>;
        fn expecting(&self, f: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
            f.write_str("a date or year")
        }
        fn visit_str<E: de::Error>(self, v: &str) -> Result<Self::Value, E> {
            Ok(Some(v.to_owned()))
        }
        fn visit_i64<E: de::Error>(self, v: i64) -> Result<Self::Value, E> {
            Ok(Some(v.to_string()))
        }
        fn visit_u64<E: de::Error>(self, v: u64) -> Result<Self::Value, E> {
            Ok(Some(v.to_string()))
        }
        fn visit_unit<E: de::Error>(self) -> Result<Self::Value, E> {
            Ok(None)
        }
        fn visit_none<E: de::Error>(self) -> Result<Self::Value, E> {
            Ok(None)
        }
    }
    d.deserialize_any(V)
}

fn is_name(s: &str) -> bool {
    !s.is_empty() && s.bytes().all(|b| b.is_ascii_lowercase() || b.is_ascii_digit() || b == b'-') && !s.starts_with('-')
}

fn is_hidden(name: &std::ffi::OsStr) -> bool {
    name.to_str().is_some_and(|n| n.starts_with('.') && n.len() > 1)
}

fn title_case(slug: &str) -> String {
    let words = slug.replace('-', " ");
    let mut chars = words.chars();
    chars.next().map_or_else(String::new, |c| c.to_uppercase().chain(chars).collect())
}

/// When each entry folder was first committed: a fallback date for entries
/// without one. One `git log` for the whole tree; empty outside a checkout.
fn first_commit_dates(dir: &Path) -> HashMap<String, String> {
    let mut dates = HashMap::new();
    let Ok(out) = Command::new("git")
        .args(["log", "--diff-filter=A", "--name-only", "--relative", "--format=%x00%as", "--", "."])
        .current_dir(dir)
        .output()
    else {
        return dates;
    };
    if !out.status.success() {
        return dates;
    }
    // Newest commit first, so older dates overwrite newer ones.
    for chunk in String::from_utf8_lossy(&out.stdout).split('\0').skip(1) {
        let mut lines = chunk.trim().lines();
        let date = lines.next().unwrap_or_default();
        for name in lines {
            if let Some(id) = name.strip_suffix("/index.md") {
                dates.insert(id.to_owned(), date.to_owned());
            }
        }
    }
    dates
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn front_matter() {
        assert_eq!(split_front_matter("---\na: 1\n---\nbody"), (Some("a: 1\n"), "body"));
        assert_eq!(split_front_matter("---\r\na: 1\r\n---\r\nbody"), (Some("a: 1\r\n"), "body"));
        assert_eq!(split_front_matter("no front matter"), (None, "no front matter"));
        assert_eq!(split_front_matter("---\nunclosed"), (None, "---\nunclosed"));
    }

    #[test]
    fn entry_meta_reads_years_as_text_and_rejects_typos() {
        let m: EntryMeta = serde_saphyr::from_str("owned: 2019\ntags: [music]\n").unwrap();
        assert_eq!(m.owned.as_deref(), Some("2019"));
        assert!(serde_saphyr::from_str::<EntryMeta>("titel: x\n").is_err());
    }

    #[test]
    fn names() {
        assert!(is_name("hd-600") && !is_name("HD600") && !is_name("-x") && !is_name("a b"));
        assert_eq!(title_case("toy-software"), "Toy software");
    }
}
