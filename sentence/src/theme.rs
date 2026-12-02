//! The page template and photo markup, and the theme's files. The default
//! theme is built into the binary; a site overrides any of its files by
//! putting one of the same name in its own `theme/` folder.

use std::{fs, path::Path};

use anyhow::{Context, Result};
use maud::{DOCTYPE, Markup, PreEscaped, html};

use crate::{
    config::{Palette, Site},
    images::Picture,
};

/// The `sizes` attribute for each place a photo appears. Keep in step with style.css.
pub mod sizes {
    pub const POST: &str = "(min-width: 40rem) 34rem, calc(100vw - 32px)";
    pub const PHOTO: &str = "(min-width: 68rem) 64rem, calc(100vw - 32px)";
    /// Gallery thumbnails are a fixed height, so their width follows their shape.
    pub const TILE: &str = "(min-width: 40rem) 15rem, 40vw";
}

const DEFAULT_CSS: &str = include_str!("../theme/style.css");
const DEFAULT_FADE: &str = include_str!("../theme/fade.js");
const DEFAULT_TYPE: &str = include_str!("../theme/type.js");
const DEFAULT_FONTS: [(&str, &[u8]); 3] = [
    (
        "instrument-sans-latin-wdth-normal.woff2",
        include_bytes!("../theme/fonts/instrument-sans-latin-wdth-normal.woff2"),
    ),
    (
        "instrument-sans-latin-wdth-italic.woff2",
        include_bytes!("../theme/fonts/instrument-sans-latin-wdth-italic.woff2"),
    ),
    ("OFL.txt", include_bytes!("../theme/fonts/OFL.txt")),
];

pub struct Theme {
    css: String,
    fade_js: String,
    type_js: String,
    /// Published under /fonts/.
    pub fonts: Vec<(String, Vec<u8>)>,
}

impl Theme {
    /// The default theme, with any files in `dir` (if it exists) taking precedence.
    pub fn load(dir: &Path) -> Result<Theme> {
        let text = |name: &str, default: &str| -> Result<String> {
            let file = dir.join(name);
            if file.exists() {
                fs::read_to_string(&file).with_context(|| format!("can't read {}", file.display()))
            } else {
                Ok(default.to_owned())
            }
        };
        let mut fonts: Vec<(String, Vec<u8>)> =
            DEFAULT_FONTS.iter().map(|(n, b)| ((*n).to_owned(), b.to_vec())).collect();
        let font_dir = dir.join("fonts");
        if font_dir.is_dir() {
            // A site with its own fonts uses only those.
            fonts.clear();
            for f in fs::read_dir(&font_dir)? {
                let f = f?;
                if f.file_type()?.is_file() {
                    fonts.push((f.file_name().to_string_lossy().into_owned(), fs::read(f.path())?));
                }
            }
            fonts.sort();
        }
        Ok(Theme {
            css: text("style.css", DEFAULT_CSS)?,
            fade_js: text("fade.js", DEFAULT_FADE)?,
            type_js: text("type.js", DEFAULT_TYPE)?,
            fonts,
        })
    }

    /// Upright web fonts, preloaded because the sentence needs them at once.
    fn preloads(&self) -> impl Iterator<Item = &str> {
        self.fonts.iter().map(|(n, _)| n.as_str()).filter(|n| {
            Path::new(n).extension().is_some_and(|e| e.eq_ignore_ascii_case("woff2")) && !n.contains("italic")
        })
    }
}

pub struct Page<'a> {
    pub url: &'a str,
    pub title: &'a str,
    pub description: Option<&'a str>,
    /// Published path of a photo for link previews.
    pub image: Option<&'a str>,
    pub palette: Palette,
    /// The sentence: one or more `<p>` elements.
    pub say: String,
    /// Whatever follows the sentence.
    pub after: String,
    pub noindex: bool,
}

pub fn page(site: &Site, theme: &Theme, p: &Page<'_>) -> Markup {
    let full_title = if p.url == "/" { site.title.clone() } else { format!("{} \u{2013} {}", p.title, site.title) };
    let canonical = format!("{}{}", site.url, p.url);
    html! {
        (DOCTYPE)
        html lang=(site.language) {
            head {
                meta charset="utf-8";
                meta name="viewport" content="width=device-width, initial-scale=1";
                title { (full_title) }
                @if let Some(d) = p.description.or(site.description.as_deref().filter(|_| p.url == "/")) {
                    meta name="description" content=(d);
                }
                @if p.noindex { meta name="robots" content="noindex"; } @else { link rel="canonical" href=(canonical); }
                meta property="og:title" content=(full_title);
                @if let Some(img) = p.image { meta property="og:image" content={ (site.url) (img) }; }
                meta name="theme-color" content=(p.palette.ground());
                link rel="icon" href="/favicon.svg" type="image/svg+xml";
                link rel="alternate" type="application/atom+xml" href="/feed.xml" title=(site.title);
                @for font in theme.preloads() {
                    link rel="preload" href={ "/fonts/" (font) } as="font" type="font/woff2" crossorigin;
                }
                style { (PreEscaped(format!(":root{{{}}}", p.palette.css_vars()))) (PreEscaped(&theme.css)) }
                script { (PreEscaped(&theme.fade_js)) }
            }
            body {
                main {
                    div class="say" data-ms=(site.typing) { (PreEscaped(p.say.trim())) }
                    script { (PreEscaped(&theme.type_js)) }
                    @if !p.after.is_empty() { div class="after" { (PreEscaped(&p.after)) } }
                }
            }
        }
    }
}

pub fn picture(pic: &Picture, alt: &str, sizes: &str, eager: bool) -> Markup {
    html! {
        img src=(pic.standard().url) srcset=(pic.srcset()) sizes=(sizes)
            width=(pic.width) height=(pic.height) alt=(alt)
            loading=[(!eager).then_some("lazy")] fetchpriority=[eager.then_some("high")] decoding="async";
    }
}

pub fn figure(pic: &Picture, alt: &str, sizes: &str, caption: Option<&str>, eager: bool) -> String {
    html! {
        figure {
            (picture(pic, alt, sizes, eager))
            @if let Some(c) = caption { figcaption { (c) } }
        }
    }
    .into_string()
}

pub fn plain_img(src: &str, alt: &str) -> String {
    html! { img src=(src) alt=(alt); }.into_string()
}

/// A photo with its words, for the viewer.
pub struct Shown<'a> {
    /// Its name on the page, from its file name: `#against-the-door` links to it.
    pub id: String,
    pub picture: &'a Picture,
    pub alt: &'a str,
    pub caption: Option<&'a str>,
}

/// An entry's photos, in rows that fill the width like a justified paragraph,
/// each row about as tall as the screen has room for (type.js works the rows
/// out; without it they simply wrap). On a phone they stack. A small old photo
/// is shown at most a quarter larger than it is, so it sits shorter rather
/// than blurred. Each photo has an id from its file name, so a link can open
/// it directly.
pub fn reel(photos: &[Shown<'_>], label: &str) -> String {
    html! {
        div class="reel" role="group" aria-label=(label) {
            @for (i, p) in photos.iter().enumerate() {
                @let pic = p.picture;
                @let aspect = f64::from(pic.width) / f64::from(pic.height.max(1));
                figure id=(p.id) style={ "--w:" (pic.width) "px;--h:" (pic.height) "px" }
                    data-ground=(pic.tint.ground) data-deep=(pic.tint.deep) {
                    (picture(pic, p.alt, &format!("(max-width: 40rem) calc(100vw - 32px), calc(70vh * {aspect:.3})"), i == 0))
                    @if let Some(c) = p.caption { figcaption { (c) } }
                }
            }
        }
    }
    .into_string()
}

pub struct Tile<'a> {
    pub url: &'a str,
    pub title: String,
    pub picture: &'a Picture,
}

pub fn gallery(tiles: &[Tile<'_>]) -> String {
    html! {
        div class="gallery" {
            @for t in tiles {
                // Small photos flowing like words; the title is the alt text and the tooltip.
                a href=(t.url) title=(t.title) { (picture(t.picture, &t.title, sizes::TILE, false)) }
            }
        }
    }
    .into_string()
}

/// A link, escaped.
pub fn link(url: &str, text: &str) -> String {
    html! { a href=(url) { (text) } }.into_string()
}

/// Text, escaped.
pub fn esc(text: &str) -> String {
    html! { (text) }.into_string()
}
