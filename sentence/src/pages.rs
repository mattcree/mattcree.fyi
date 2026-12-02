//! Turns content into pages. Every page but home begins with the greeting
//! from `site.yaml`, which stays put and links home, then the page's own
//! sentence:
//!
//! - home: the sentence in `content/_index.md`, with no greeting in front
//! - section: its own sentence (or its title), then its entries
//! - entry: "I’ve had a Title since 2019. Filed under a and b." An entry with a photo
//!   takes its colours from the photo (see `images::Tint`), not its section.

use std::{collections::HashMap, fmt::Write};

use anyhow::Result;

use crate::{
    config::{Palette, Site, Words},
    content::{Content, Entry, Section, View},
    images::{ImageStore, Picture},
    links, markdown,
    text::{self, list, month_year, smart},
    theme::{self, Theme, sizes},
};

/// An entry with its Markdown rendered and its links worked out.
pub struct Rendered<'a> {
    pub entry: &'a Entry,
    pub html: String,
    pub cover: Option<&'a Picture>,
    /// The body is only photos (or a note): shown as photographs, not a post.
    pub is_photo: bool,
    /// A note's paragraphs, each as HTML, to carry on the page's sentence.
    pub note: Vec<String>,
    /// Indexes of entries that link here.
    pub backlinks: Vec<usize>,
}

/// Resizes every photo the entries use.
pub fn process_photos(content: &Content, images: &mut ImageStore) -> Result<()> {
    images.process(content.entries.iter().flat_map(|e| {
        let mut photos = markdown::local_photos(&e.body, &e.dir);
        photos.extend(e.image.as_ref().map(|i| e.dir.join(i)));
        photos
    }))
}

/// Renders each entry, once its photos are processed.
pub fn render_entries<'a>(content: &'a Content, images: &'a ImageStore, words: &Words) -> Result<Vec<Rendered<'a>>> {
    let covers: Vec<_> = content.entries.iter().map(|e| e.image.as_ref().map(|i| e.dir.join(i))).collect();
    if let Some((e, c)) =
        content.entries.iter().zip(&covers).find(|(_, c)| c.as_ref().is_some_and(|c| images.get(c).is_none()))
    {
        anyhow::bail!(
            "{}: image {} wasn't found",
            e.url,
            c.as_ref().map(|c| c.display().to_string()).unwrap_or_default()
        );
    }

    let mut rendered: Vec<Rendered<'a>> = content
        .entries
        .iter()
        .zip(covers)
        .map(|(e, cover)| {
            // A short note (plain paragraphs and photos) reads as part of the
            // page's sentence, with its photos beneath like a photo entry's.
            let note = if markdown::only_photos(&e.body) { None } else { markdown::note(&e.body) };
            let is_photo = note.is_some() || markdown::only_photos(&e.body);
            let (photo_body, note): (String, Vec<String>) = match note {
                Some(n) => (n.photos, n.paragraphs.iter().map(|p| markdown::render(p, None)).collect()),
                None => (e.body.clone(), Vec::new()),
            };
            let cover = cover.or_else(|| markdown::local_photos(&e.body, &e.dir).into_iter().next());
            let photos = markdown::Photos {
                store: images,
                dir: &e.dir,
                sizes: if is_photo { sizes::PHOTO } else { sizes::POST },
                eager_first: true,
            };
            // Photos and nothing else: shown as a reel, one or many.
            let refs = if is_photo { markdown::photo_refs(&photo_body, &e.dir) } else { Vec::new() };
            let html = if refs.is_empty() {
                markdown::render(&e.body, Some(&photos))
            } else {
                let mut ids = std::collections::HashSet::new();
                let shown: Vec<theme::Shown<'_>> = refs
                    .iter()
                    .filter_map(|r| {
                        images.get(&r.file).map(|picture| theme::Shown {
                            id: unique_id(&r.file, &mut ids),
                            picture,
                            alt: &r.alt,
                            caption: r.caption.as_deref(),
                        })
                    })
                    .collect();
                theme::reel(&shown, &words.photos)
            };
            Rendered {
                entry: e,
                html,
                cover: cover.and_then(|c| images.get(&c)),
                is_photo,
                note,
                backlinks: Vec::new(),
            }
        })
        .collect();

    // Backlinks, from ordinary links between entries.
    let by_url: HashMap<&str, usize> = content.entries.iter().enumerate().map(|(i, e)| (e.url.as_str(), i)).collect();
    let mut found = Vec::new();
    for (from, r) in rendered.iter().enumerate() {
        let all = r.note.iter().map(String::as_str).chain([r.html.as_str()]);
        for href in all.flat_map(links::references) {
            let target = links::site_path(&href, &r.entry.url, "https://site.invalid")
                .and_then(|p| by_url.get(links::as_page(&p).as_str()).copied());
            if let Some(to) = target.filter(|&to| to != from) {
                found.push((to, from));
            }
        }
    }
    for (to, from) in found {
        if !rendered[to].backlinks.contains(&from) {
            rendered[to].backlinks.push(from);
        }
    }
    Ok(rendered)
}

pub struct Page {
    pub url: String,
    /// Output path relative to the output folder.
    pub file: String,
    pub html: String,
    pub noindex: bool,
}

pub fn build(site: &Site, theme: &Theme, content: &Content, entries: &[Rendered<'_>]) -> Vec<Page> {
    let b = Builder {
        site,
        theme,
        content,
        entries,
        greeting: format!(r#"<a class="keep" href="/">{}</a>"#, theme::esc(&smart(&site.greeting))),
    };
    let mut pages = vec![b.home()];
    pages.extend(content.sections.values().map(|s| b.section(s)));
    pages.extend(entries.iter().map(|r| b.entry(r)));
    pages.push(b.not_found());
    pages
}

struct Builder<'a> {
    site: &'a Site,
    theme: &'a Theme,
    content: &'a Content,
    entries: &'a [Rendered<'a>],
    /// The greeting as a link home.
    greeting: String,
}

impl Builder<'_> {
    fn make(&self, file: Option<&str>, p: &theme::Page<'_>) -> Page {
        Page {
            url: p.url.to_owned(),
            file: file.map_or_else(|| format!("{}index.html", &p.url[1..]), str::to_owned),
            noindex: p.noindex,
            html: theme::page(self.site, self.theme, p).into_string(),
        }
    }

    /// A section's own sentence, inline: from its `_index.md`, or its title.
    fn sentence(s: &Section) -> String {
        if s.body.trim().is_empty() {
            format!("{}.", theme::esc(&smart(&s.title)))
        } else {
            inline(&markdown::render(s.body.trim(), None)).to_owned()
        }
    }

    fn palette(&self, section: Option<&Section>) -> Palette {
        section.map_or_else(|| self.site.colours.clone(), |s| s.colours.over(&self.site.colours))
    }

    /// The home page is its own sentence, with no greeting in front: it's
    /// where the greeting would lead, so it can introduce itself in full.
    fn home(&self) -> Page {
        let home = &self.content.home;
        self.make(
            None,
            &theme::Page {
                url: "/",
                title: home.meta.title.as_deref().unwrap_or(&self.site.title),
                description: home.meta.description.as_deref(),
                image: None,
                palette: self.site.colours.clone(),
                say: markdown::render(home.body.trim(), None),
                after: String::new(),
                noindex: false,
            },
        )
    }

    fn section(&self, s: &Section) -> Page {
        let w = &self.site.words;
        let members: Vec<&Rendered<'_>> = self.entries.iter().filter(|r| r.entry.tags.contains(&s.name)).collect();
        let mut say = format!("<p>{} {}</p>", self.greeting, here(&Self::sentence(s), &s.url));
        let mut after = String::new();
        if members.is_empty() {
            let _ = write!(say, "<p>{}</p>", theme::esc(&w.empty));
        } else if s.view == View::Gallery {
            let tiles: Vec<theme::Tile<'_>> = members
                .iter()
                .filter_map(|r| {
                    r.cover.map(|picture| theme::Tile { url: &r.entry.url, title: smart(&r.entry.title), picture })
                })
                .collect();
            after = theme::gallery(&tiles);
        } else {
            let titles: Vec<String> =
                members.iter().map(|r| theme::link(&r.entry.url, &smart(&r.entry.title))).collect();
            let _ = write!(say, "<p>{}.</p>", list(&titles, w));
        }
        self.make(
            None,
            &theme::Page {
                url: &s.url,
                title: &s.title,
                description: s.description.as_deref(),
                image: None,
                palette: self.palette(Some(s)),
                say,
                after,
                noindex: false,
            },
        )
    }

    fn entry(&self, r: &Rendered<'_>) -> Page {
        let (w, e) = (&self.site.words, r.entry);
        // The section's sentence is the breadcrumb; other tags are listed after.
        let section = e.section.as_ref().and_then(|s| self.content.sections.get(s));
        let crumb = section.map(|s| format!("{} ", Self::sentence(s))).unwrap_or_default();
        let others: Vec<String> = e
            .tags
            .iter()
            .filter(|t| Some(*t) != e.section.as_ref())
            .map(|t| theme::link(&format!("/{t}/"), t))
            .collect();
        let filed =
            if others.is_empty() { String::new() } else { format!(" {} {}.", theme::esc(&w.filed), list(&others, w)) };
        // With `owned` dates the entry is a sentence ("I had a Gibson SG from
        // 2011 to 2021."), worded by its section if it likes; otherwise its
        // title, with a photo's date.
        let headline = match (&e.owned, &e.date) {
            (Some(o), _) => {
                let forms = section.map_or_else(|| w.owned.clone(), |s| s.owned.over(&w.owned));
                theme::esc(&smart(&text::owned(o, &e.title, &forms, w)))
            }
            (None, Some(d)) if r.is_photo => {
                format!("{}, {}.", theme::esc(&smart(&e.title)), theme::esc(&month_year(d, w)))
            }
            _ => format!("{}.", theme::esc(&smart(&e.title))),
        };
        let refs = if r.backlinks.is_empty() {
            String::new()
        } else {
            let from: Vec<String> = r
                .backlinks
                .iter()
                .map(|&i| &self.entries[i].entry)
                .map(|b| theme::link(&b.url, &smart(&b.title)))
                .collect();
            format!(r#"<p class="refs">{} {}.</p>"#, theme::esc(&w.mentioned), list(&from, w))
        };
        let kind = if r.is_photo { "photo" } else { "post" };
        self.make(
            None,
            &theme::Page {
                url: &e.url,
                title: &e.title,
                description: e.description.as_deref(),
                image: r.cover.map(|c| c.standard().url.as_str()),
                // A page with a photo sits in the photo's colours; the rest in its section's.
                palette: r
                    .cover
                    .map_or_else(|| self.palette(section), |c| Palette::from(&c.tint).over(&self.palette(section))),
                say: self.say(&crumb, &headline, &filed, &r.note),
                after: format!(r#"<div class="{kind}">{}</div>{refs}"#, r.html),
                noindex: false,
            },
        )
    }

    /// An entry's sentence: greeting, breadcrumb, "I had a Title from …" and any
    /// tags, then a note's first paragraph running on and the rest after it.
    fn say(&self, crumb: &str, headline: &str, filed: &str, note: &[String]) -> String {
        let mut say = format!("<p>{} {crumb}{headline}{filed}", self.greeting);
        let mut rest = note.iter();
        if let Some(first) = rest.next() {
            let _ = write!(say, " {}", inline(first));
        }
        say.push_str("</p>");
        for p in rest {
            say.push_str(p.trim());
        }
        say
    }

    fn not_found(&self) -> Page {
        let (title, body) = self.content.not_found.as_ref().map_or_else(
            || ("Not found".to_owned(), format!("<p>{}</p>", theme::esc(&self.site.words.not_found))),
            |d| (d.meta.title.clone().unwrap_or_else(|| "Not found".into()), markdown::render(d.body.trim(), None)),
        );
        self.make(
            Some("404.html"),
            &theme::Page {
                url: "/404",
                title: &title,
                description: None,
                image: None,
                palette: self.site.colours.clone(),
                say: greet(&body, &self.greeting),
                after: String::new(),
                noindex: true,
            },
        )
    }
}

/// A photo's id on its page, from its file name, unique among the page's photos.
fn unique_id(file: &std::path::Path, taken: &mut std::collections::HashSet<String>) -> String {
    let base = crate::images::slug(&file.file_stem().unwrap_or_default().to_string_lossy());
    let mut id = base.clone();
    let mut n = 2;
    while !taken.insert(id.clone()) {
        id = format!("{base}-{n}");
        n += 1;
    }
    id
}

/// A one-paragraph sentence without its `<p>`, so it can run on from another.
fn inline(html: &str) -> &str {
    let html = html.trim();
    match html.strip_prefix("<p>").and_then(|h| h.strip_suffix("</p>")) {
        Some(inner) if !inner.contains("<p>") => inner,
        _ => html,
    }
}

/// Marks links to the current page as where you are, rather than links.
fn here(html: &str, url: &str) -> String {
    let open = format!(r#"<a href="{url}">"#);
    let mut out = String::with_capacity(html.len());
    let mut rest = html;
    while let Some(i) = rest.find(&open) {
        let after = &rest[i + open.len()..];
        let Some(end) = after.find("</a>") else { break };
        out.push_str(&rest[..i]);
        out.push_str(r#"<span class="here">"#);
        out.push_str(&after[..end]);
        out.push_str("</span>");
        rest = &after[end + 4..];
    }
    out.push_str(rest);
    out
}

/// Puts `lead` in front of the first paragraph of a sentence.
fn greet(html: &str, lead: &str) -> String {
    match html.strip_prefix("<p>") {
        Some(rest) => format!("<p>{lead} {rest}"),
        None => format!("<p>{lead}</p>{html}"),
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn marks_the_current_page() {
        let html = r#"I've had a few <a href="/cars/">cars</a> and <a href="/chairs/">chairs</a>."#;
        assert_eq!(
            here(html, "/cars/"),
            r#"I've had a few <span class="here">cars</span> and <a href="/chairs/">chairs</a>."#
        );
    }

    #[test]
    fn inlines_one_paragraph() {
        assert_eq!(inline("<p>One.</p>\n"), "One.");
        assert_eq!(inline("<p>One.</p><p>Two.</p>"), "<p>One.</p><p>Two.</p>");
    }
}
