//! Links in generated HTML: where they point, and whether they arrive.

use std::collections::HashSet;

/// `href` and `src` values in an HTML string (not `srcset`), unescaped.
pub fn references(html: &str) -> Vec<String> {
    let mut out = Vec::new();
    for attr in [" href=\"", " src=\""] {
        let mut rest = html;
        while let Some(i) = rest.find(attr) {
            rest = &rest[i + attr.len()..];
            let end = rest.find('"').unwrap_or(rest.len());
            out.push(rest[..end].replace("&amp;", "&").replace("&quot;", "\"").replace("&#39;", "'"));
            rest = &rest[end..];
        }
    }
    out
}

/// The path on this site a link from page `from` points at, or `None` if it
/// leaves the site (another host, `mailto:`, a fragment on the same page).
pub fn site_path(href: &str, from: &str, origin: &str) -> Option<String> {
    let href = href.split('#').next().unwrap_or_default();
    let href = href.split('?').next().unwrap_or_default();
    if href.is_empty() {
        return None;
    }
    let path = if let Some(rest) = href.strip_prefix(origin) {
        if !(rest.is_empty() || rest.starts_with('/')) {
            return None;
        }
        if rest.is_empty() { "/".to_owned() } else { rest.to_owned() }
    } else if href.starts_with("//") || has_scheme(href) {
        return None;
    } else if href.starts_with('/') {
        href.to_owned()
    } else {
        // Relative to the page's folder.
        let base = &from[..=from.rfind('/').unwrap_or(0)];
        format!("{base}{href}")
    };
    Some(normalise(&path))
}

fn has_scheme(href: &str) -> bool {
    href.split_once(':').is_some_and(|(scheme, _)| {
        !scheme.is_empty() && scheme.chars().all(|c| c.is_ascii_alphanumeric() || "+-.".contains(c))
    })
}

/// Resolves `.` and `..` segments.
fn normalise(path: &str) -> String {
    let mut parts: Vec<&str> = Vec::new();
    for seg in path.split('/') {
        match seg {
            "" | "." => {}
            ".." => {
                parts.pop();
            }
            s => parts.push(s),
        }
    }
    let trailing = path.ends_with('/') || path.ends_with("/.") || path.ends_with("/..");
    let mut out = format!("/{}", parts.join("/"));
    if trailing && out != "/" {
        out.push('/');
    }
    out
}

/// A page address in its canonical form, with a trailing slash.
pub fn as_page(path: &str) -> String {
    if path.ends_with('/') { path.to_owned() } else { format!("{path}/") }
}

/// Whether a site path resolves to a published file. Folders are served from
/// their `index.html`, and `/name` from `/name.html` or `/name/index.html`.
pub fn resolves(path: &str, published: &HashSet<String>) -> bool {
    let path = path.trim_end_matches('/');
    published.contains(path)
        || published.contains(&format!("{path}/index.html"))
        || published.contains(&format!("{path}.html"))
}

#[cfg(test)]
mod tests {
    use super::*;

    const O: &str = "https://example.com";

    #[test]
    fn paths() {
        assert_eq!(site_path("/a/", "/x/", O).as_deref(), Some("/a/"));
        assert_eq!(site_path("../b/", "/x/y/", O).as_deref(), Some("/x/b/"));
        assert_eq!(site_path("https://example.com/c#top", "/", O).as_deref(), Some("/c"));
        assert_eq!(site_path("https://example.com", "/", O).as_deref(), Some("/"));
        assert_eq!(site_path("https://example.community/", "/", O), None);
        assert_eq!(site_path("https://other.com/", "/", O), None);
        assert_eq!(site_path("mailto:a@b.c", "/", O), None);
        assert_eq!(site_path("#top", "/", O), None);
    }

    #[test]
    fn finds_references() {
        let html = r#"<a href="/a?x=1&amp;y=2">a</a><img src="/i.webp" srcset="/j.webp 1w">"#;
        assert_eq!(references(html), vec!["/a?x=1&y=2", "/i.webp"]);
    }

    #[test]
    fn resolving() {
        let published: HashSet<String> =
            ["/index.html", "/a/index.html", "/404.html", "/img/x.webp"].map(String::from).into();
        assert!(resolves("/", &published) && resolves("/a/", &published) && resolves("/a", &published));
        assert!(resolves("/img/x.webp", &published) && !resolves("/b/", &published));
    }
}
