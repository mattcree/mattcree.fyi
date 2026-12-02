//! An Atom feed of entries, and a sitemap of pages.

use std::fmt::Write;

use crate::{
    config::Site,
    pages::{Page, Rendered},
    text::smart,
};

const FEED_LENGTH: usize = 30;

fn xml(s: &str) -> String {
    s.replace('&', "&amp;").replace('<', "&lt;").replace('>', "&gt;").replace('"', "&quot;").replace('\'', "&apos;")
}

pub fn atom(site: &Site, entries: &[Rendered<'_>]) -> String {
    let mut dated: Vec<(&Rendered<'_>, &str)> =
        entries.iter().filter_map(|r| r.entry.date.as_deref().map(|d| (r, d))).collect();
    dated.sort_by(|a, b| b.1.cmp(a.1));
    dated.truncate(FEED_LENGTH);

    let base = xml(&site.url);
    let mut out = String::new();
    let _ = write!(
        out,
        r#"<?xml version="1.0" encoding="utf-8"?>
<feed xmlns="http://www.w3.org/2005/Atom" xml:lang="{lang}">
<title>{title}</title>
<link href="{base}/"/>
<link rel="self" href="{base}/feed.xml"/>
<id>{base}/</id>
<updated>{updated}T00:00:00Z</updated>
<author><name>{title}</name></author>
"#,
        lang = xml(&site.language),
        title = xml(&site.title),
        updated = dated.first().map_or("1970-01-01", |d| d.1),
    );
    for (r, date) in dated {
        let url = format!("{base}{}", xml(&r.entry.url));
        let _ = write!(
            out,
            r#"<entry>
<title>{}</title>
<link href="{url}"/>
<id>{url}</id>
<updated>{date}T00:00:00Z</updated>
<content type="html" xml:base="{url}">{}</content>
</entry>
"#,
            xml(&smart(&r.entry.title)),
            xml(&format!("{}{}", r.note.concat(), r.html)),
        );
    }
    out.push_str("</feed>\n");
    out
}

pub fn sitemap(site: &Site, pages: &[Page]) -> String {
    let mut out = String::from(
        "<?xml version=\"1.0\" encoding=\"utf-8\"?>\n<urlset xmlns=\"http://www.sitemaps.org/schemas/sitemap/0.9\">\n",
    );
    for p in pages.iter().filter(|p| !p.noindex) {
        let _ = writeln!(out, "<url><loc>{}{}</loc></url>", xml(&site.url), xml(&p.url));
    }
    out.push_str("</urlset>\n");
    out
}
