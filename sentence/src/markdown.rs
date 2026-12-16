//! `CommonMark` with smart punctuation, where local photos become responsive
//! `<figure>`s drawn from the [`ImageStore`].

use std::path::{Path, PathBuf};

use pulldown_cmark::{CowStr, Event, Options, Parser, Tag, TagEnd, html};

use crate::{images::ImageStore, theme};

fn options() -> Options {
    Options::ENABLE_SMART_PUNCTUATION
        | Options::ENABLE_TABLES
        | Options::ENABLE_FOOTNOTES
        | Options::ENABLE_STRIKETHROUGH
}

/// True for a path relative to the document, as opposed to a URL or site path.
fn is_local(href: &str) -> bool {
    !(href.starts_with('/') || href.starts_with('#') || href.contains("://") || href.starts_with("data:"))
}

fn resolve(dir: &Path, href: &str) -> PathBuf {
    dir.join(percent_decode(href))
}

/// Photos the body refers to by relative path, resolved against `dir`.
pub fn local_photos(body: &str, dir: &Path) -> Vec<PathBuf> {
    Parser::new_ext(body, options())
        .filter_map(|e| match e {
            Event::Start(Tag::Image { dest_url, .. }) if is_local(&dest_url) => Some(resolve(dir, &dest_url)),
            _ => None,
        })
        .collect()
}

/// A photo as the body refers to it.
pub struct PhotoRef {
    pub file: PathBuf,
    pub alt: String,
    pub caption: Option<String>,
}

/// The body's local photos with their alt text and captions, in order.
pub fn photo_refs(body: &str, dir: &Path) -> Vec<PhotoRef> {
    let mut refs = Vec::new();
    let mut parser = Parser::new_ext(body, options());
    while let Some(event) = parser.next() {
        let Event::Start(Tag::Image { dest_url, title, .. }) = event else { continue };
        let mut alt = String::new();
        for e in parser.by_ref() {
            match e {
                Event::End(TagEnd::Image) => break,
                Event::Text(t) | Event::Code(t) => alt.push_str(&t),
                _ => {}
            }
        }
        if is_local(&dest_url) {
            refs.push(PhotoRef {
                file: resolve(dir, &dest_url),
                alt,
                caption: (!title.is_empty()).then(|| title.to_string()),
            });
        }
    }
    refs
}

/// True when the body is nothing but photos (and blank lines).
pub fn only_photos(body: &str) -> bool {
    let mut photos = 0;
    let mut depth = 0; // inside an image's alt text
    for e in Parser::new_ext(body, options()) {
        match e {
            Event::Start(Tag::Image { .. }) => {
                photos += 1;
                depth += 1;
            }
            Event::End(TagEnd::Image) => depth -= 1,
            Event::Start(Tag::Paragraph) | Event::End(TagEnd::Paragraph) | Event::SoftBreak | Event::HardBreak => {}
            Event::Text(t) if depth > 0 || t.trim().is_empty() => {}
            _ if depth > 0 => {}
            _ => return false,
        }
    }
    photos > 0
}

/// A short note: plain paragraphs and photos, nothing else. Its paragraphs
/// carry on the page's sentence; its photos are shown as a reel.
pub struct Note {
    /// Each paragraph's Markdown.
    pub paragraphs: Vec<String>,
    /// The photos' Markdown, in order.
    pub photos: String,
}

/// The body as a [`Note`], if it's only plain paragraphs and photos, with at
/// least one paragraph. Anything else (a heading, a list, a quote) is a post.
#[must_use]
pub fn note(body: &str) -> Option<Note> {
    let mut paragraphs = Vec::new();
    let mut photos = Vec::new();
    for block in blocks(body) {
        if only_photos(block) {
            photos.push(block);
        } else if is_plain_paragraph(block) {
            paragraphs.push(block.to_owned());
        } else {
            return None;
        }
    }
    (!paragraphs.is_empty()).then(|| Note { paragraphs, photos: photos.join("\n\n") })
}

/// The body's blocks, split at blank lines.
fn blocks(body: &str) -> Vec<&str> {
    let mut out = Vec::new();
    let mut start: Option<usize> = None;
    let mut offset = 0;
    for line in body.split_inclusive('\n') {
        if line.trim().is_empty() {
            if let Some(s) = start.take() {
                out.push(body[s..offset].trim());
            }
        } else if start.is_none() {
            start = Some(offset);
        }
        offset += line.len();
    }
    if let Some(s) = start {
        out.push(body[s..].trim());
    }
    out
}

/// One paragraph of text, links and emphasis: no images, no other blocks.
fn is_plain_paragraph(block: &str) -> bool {
    let mut paragraphs = 0;
    for e in Parser::new_ext(block, options()) {
        match e {
            Event::Start(Tag::Paragraph) => paragraphs += 1,
            Event::Start(Tag::Emphasis | Tag::Strong | Tag::Strikethrough | Tag::Link { .. })
            | Event::End(_)
            | Event::Text(_)
            | Event::Code(_)
            | Event::SoftBreak
            | Event::HardBreak => {}
            _ => return false,
        }
    }
    paragraphs == 1
}

/// How photos in a document are rendered.
pub struct Photos<'a> {
    pub store: &'a ImageStore,
    /// Folder that relative photo paths are resolved against.
    pub dir: &'a Path,
    /// The `sizes` attribute.
    pub sizes: &'a str,
    /// Load the first photo eagerly, as it's likely in view.
    pub eager_first: bool,
}

enum Item<'a> {
    Event(Event<'a>),
    Photo(String),
}

/// Renders Markdown to HTML. Without `photos`, images are plain `<img>`s.
pub fn render(body: &str, photos: Option<&Photos<'_>>) -> String {
    let mut items: Vec<Item<'_>> = Vec::new();
    let mut eager = photos.is_some_and(|p| p.eager_first);
    let mut parser = Parser::new_ext(body, options());

    while let Some(event) = parser.next() {
        let Event::Start(Tag::Image { dest_url, title, .. }) = event else {
            items.push(Item::Event(event));
            continue;
        };
        let mut alt = String::new();
        for e in parser.by_ref() {
            match e {
                Event::End(TagEnd::Image) => break,
                Event::Text(t) | Event::Code(t) => alt.push_str(&t),
                _ => {}
            }
        }
        let caption = (!title.is_empty()).then(|| title.to_string());
        let picture = photos
            .filter(|_| is_local(&dest_url))
            .and_then(|p| p.store.get(&resolve(p.dir, &dest_url)).map(|pic| (p, pic)));
        items.push(Item::Photo(match picture {
            Some((p, pic)) => {
                let html = theme::figure(pic, &alt, p.sizes, caption.as_deref(), eager);
                eager = false;
                html
            }
            None => theme::plain_img(&dest_url, &alt),
        }));
    }

    unwrap_photo_paragraphs(&mut items);

    let events = items.into_iter().map(|i| match i {
        Item::Event(e) => e,
        Item::Photo(html) => Event::Html(CowStr::from(html)),
    });
    let mut out = String::new();
    html::push_html(&mut out, events);
    out
}

/// A paragraph holding only photos becomes the figures themselves: a
/// `<figure>` can't sit inside a `<p>`.
fn unwrap_photo_paragraphs(items: &mut Vec<Item<'_>>) {
    let mut i = 0;
    while i < items.len() {
        if matches!(items[i], Item::Event(Event::Start(Tag::Paragraph))) {
            let end = (i + 1..items.len()).find(|&j| matches!(items[j], Item::Event(Event::End(TagEnd::Paragraph))));
            if let Some(end) = end {
                let inner = &items[i + 1..end];
                let has_photo = inner.iter().any(|x| matches!(x, Item::Photo(_)));
                let only = inner.iter().all(|x| match x {
                    Item::Photo(_) | Item::Event(Event::SoftBreak | Event::HardBreak) => true,
                    Item::Event(Event::Text(t)) => t.trim().is_empty(),
                    Item::Event(_) => false,
                });
                if has_photo && only {
                    items.drain(end..=end);
                    items.retain_mut_range(i + 1..end, |x| matches!(x, Item::Photo(_)));
                    items.remove(i);
                    continue;
                }
            }
        }
        i += 1;
    }
}

trait RetainRange<T> {
    /// Keeps only the elements in `range` for which `keep` is true.
    fn retain_mut_range(&mut self, range: std::ops::Range<usize>, keep: impl Fn(&T) -> bool);
}

impl<T> RetainRange<T> for Vec<T> {
    fn retain_mut_range(&mut self, range: std::ops::Range<usize>, keep: impl Fn(&T) -> bool) {
        let tail = self.split_off(range.end);
        let middle: Vec<T> = self.drain(range.start..).filter(|x| keep(x)).collect();
        self.extend(middle);
        self.extend(tail);
    }
}

fn percent_decode(s: &str) -> String {
    let bytes = s.as_bytes();
    let mut out = Vec::with_capacity(bytes.len());
    let mut i = 0;
    while i < bytes.len() {
        if bytes[i] == b'%'
            && let Some(b) = s.get(i + 1..i + 3).and_then(|h| u8::from_str_radix(h, 16).ok())
        {
            out.push(b);
            i += 3;
            continue;
        }
        out.push(bytes[i]);
        i += 1;
    }
    String::from_utf8_lossy(&out).into_owned()
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn notes() {
        let n = note("The best chair.\n\nThin padding.\n\n![Front](a.jpg)\n\n![Back](b.jpg)\n").unwrap();
        assert_eq!(n.paragraphs, ["The best chair.", "Thin padding."]);
        assert_eq!(n.photos, "![Front](a.jpg)\n\n![Back](b.jpg)");
        assert!(note("## Heading\n\n![Front](a.jpg)").is_none());
        let n = note("Just words.\n\nMore words.").unwrap();
        assert_eq!(n.paragraphs, ["Just words.", "More words."]);
        assert!(n.photos.is_empty());
        assert!(note("![Front](a.jpg)").is_none());
    }

    #[test]
    fn photo_only_bodies() {
        assert!(only_photos("![a](a.jpg)\n\n![b](b.jpg)\n"));
        assert!(!only_photos("![a](a.jpg)\n\nWords.\n"));
        assert!(!only_photos("Just words."));
    }

    #[test]
    fn paragraphs_of_photos_are_unwrapped() {
        let mut items = vec![
            Item::Event(Event::Start(Tag::Paragraph)),
            Item::Photo("<figure></figure>".into()),
            Item::Event(Event::SoftBreak),
            Item::Photo("<figure></figure>".into()),
            Item::Event(Event::End(TagEnd::Paragraph)),
        ];
        unwrap_photo_paragraphs(&mut items);
        assert_eq!(items.len(), 2);
        assert!(items.iter().all(|i| matches!(i, Item::Photo(_))));
    }

    #[test]
    fn smart_punctuation_and_plain_images() {
        let html = render("It's \"here\" -- ![x](https://e.com/a.png)", None);
        assert!(html.contains("It\u{2019}s \u{201c}here\u{201d} \u{2013}"), "{html}");
        assert!(html.contains(r#"<img src="https://e.com/a.png" alt="x">"#), "{html}");
    }

    #[test]
    fn decoding() {
        assert_eq!(percent_decode("my%20photo.jpg"), "my photo.jpg");
        assert_eq!(percent_decode("100%"), "100%");
    }
}
