//! `site.yaml`: the settings that apply to every page.

use std::{fmt, fs, path::Path};

use anyhow::{Context, Result, bail};
use serde::{Deserialize, de};

/// The whole site's settings.
#[derive(Debug, Deserialize)]
#[serde(deny_unknown_fields)]
pub struct Site {
    pub title: String,
    /// Plain text at the top of every page; a link home everywhere but home.
    pub greeting: String,
    /// Absolute address of the site, e.g. `https://example.com`.
    pub url: String,
    #[serde(default = "default_language")]
    pub language: String,
    #[serde(default)]
    pub description: Option<String>,
    pub colours: Palette,
    /// Milliseconds per typed word; 0 turns typing off.
    #[serde(default = "default_typing")]
    pub typing: u32,
    #[serde(default)]
    pub words: Words,
}

fn default_language() -> String {
    "en".into()
}

const fn default_typing() -> u32 {
    42
}

/// The colours a page is drawn in. Every one is required in `site.yaml`; a
/// section may set any of them to override the site's.
#[derive(Debug, Clone, Default, Deserialize)]
#[serde(deny_unknown_fields)]
pub struct Palette {
    pub ground: Option<Colour>,
    pub ink: Option<Colour>,
    pub muted: Option<Colour>,
    pub accent: Option<Colour>,
    pub plate: Option<Colour>,
}

impl Palette {
    fn slots(&self) -> [(&'static str, Option<&Colour>); 5] {
        [
            ("ground", self.ground.as_ref()),
            ("ink", self.ink.as_ref()),
            ("muted", self.muted.as_ref()),
            ("accent", self.accent.as_ref()),
            ("plate", self.plate.as_ref()),
        ]
    }

    /// This palette with anything unset taken from `base`.
    #[must_use]
    pub fn over(&self, base: &Palette) -> Palette {
        Palette {
            ground: self.ground.clone().or_else(|| base.ground.clone()),
            ink: self.ink.clone().or_else(|| base.ink.clone()),
            muted: self.muted.clone().or_else(|| base.muted.clone()),
            accent: self.accent.clone().or_else(|| base.accent.clone()),
            plate: self.plate.clone().or_else(|| base.plate.clone()),
        }
    }

    /// `--ground:#…;--ink:#…` for the colours that are set.
    #[must_use]
    pub fn css_vars(&self) -> String {
        self.slots().iter().filter_map(|(name, c)| c.map(|c| format!("--{name}:{c}"))).collect::<Vec<_>>().join(";")
    }

    #[must_use]
    pub fn ground(&self) -> &str {
        self.ground.as_ref().map_or("", |c| c.0.as_str())
    }
}

/// A CSS colour: a hex value or a colour function such as `oklch(…)`.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct Colour(String);

impl Colour {
    /// A colour the generator worked out itself, as `#rrggbb`.
    #[must_use]
    pub fn hex(s: &str) -> Colour {
        debug_assert!(is_colour(s), "{s}");
        Colour(s.to_owned())
    }
}

impl From<&crate::images::Tint> for Palette {
    /// A photo's tint as a palette: ground, muted and plate; the rest unset.
    fn from(t: &crate::images::Tint) -> Palette {
        Palette {
            ground: Some(Colour::hex(&t.ground)),
            muted: Some(Colour::hex(&t.muted)),
            plate: Some(Colour::hex(&t.plate)),
            ..Palette::default()
        }
    }
}

impl fmt::Display for Colour {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        f.write_str(&self.0)
    }
}

impl<'de> Deserialize<'de> for Colour {
    fn deserialize<D: de::Deserializer<'de>>(d: D) -> Result<Self, D::Error> {
        let s = String::deserialize(d)?;
        if is_colour(&s) {
            Ok(Colour(s))
        } else {
            Err(de::Error::custom(format!("\"{s}\" isn't a CSS colour (try #rrggbb or oklch(…))")))
        }
    }
}

fn is_colour(s: &str) -> bool {
    let hex = s
        .strip_prefix('#')
        .is_some_and(|h| matches!(h.len(), 3 | 4 | 6 | 8) && h.chars().all(|c| c.is_ascii_hexdigit()));
    let func = ["rgb(", "rgba(", "hsl(", "hsla(", "hwb(", "lab(", "lch(", "oklab(", "oklch("]
        .iter()
        .any(|f| s.starts_with(f) && s.ends_with(')') && !s.contains([';', '{', '}', '<']));
    hex || func
}

/// The few words the generator writes itself, so a site can be reworded or
/// written in another language.
#[derive(Debug, Deserialize)]
#[serde(deny_unknown_fields, default)]
pub struct Words {
    pub and: String,
    pub filed: String,
    pub mentioned: String,
    pub empty: String,
    /// Names the row of an entry's photos for screen readers.
    pub photos: String,
    pub not_found: String,
    pub months: Vec<String>,
    /// How an entry with `owned` dates is said.
    pub owned: Owned,
}

/// The sentence for an entry with `owned` dates, one form for each kind of
/// interval. `{a}` is "a" or "an" to suit the title, `{title}` the title,
/// `{from}` and `{to}` the dates in words. A section can reword any of them
/// (places: "I lived in {title} from {from} to {to}.").
#[derive(Debug, Clone, Deserialize)]
#[serde(deny_unknown_fields, default)]
pub struct Owned {
    /// `2019/2023`
    pub during: String,
    /// `2019`
    #[serde(rename = "in")]
    pub within: String,
    /// `2019/..`
    pub since: String,
    /// `../2023`
    pub until: String,
}

impl Default for Owned {
    fn default() -> Self {
        Owned {
            during: "I had {a} {title} from {from} to {to}.".into(),
            within: "I had {a} {title} in {from}.".into(),
            since: "I’ve had {a} {title} since {from}.".into(),
            until: "I had {a} {title} until {to}.".into(),
        }
    }
}

/// A section's rewording of any of [`Owned`]'s forms.
#[derive(Debug, Clone, Default, Deserialize)]
#[serde(deny_unknown_fields)]
pub struct OwnedOverride {
    pub during: Option<String>,
    #[serde(rename = "in")]
    pub within: Option<String>,
    pub since: Option<String>,
    pub until: Option<String>,
}

impl OwnedOverride {
    /// These forms, with any not given taken from `base`.
    #[must_use]
    pub fn over(&self, base: &Owned) -> Owned {
        Owned {
            during: self.during.clone().unwrap_or_else(|| base.during.clone()),
            within: self.within.clone().unwrap_or_else(|| base.within.clone()),
            since: self.since.clone().unwrap_or_else(|| base.since.clone()),
            until: self.until.clone().unwrap_or_else(|| base.until.clone()),
        }
    }
}

impl Default for Words {
    fn default() -> Self {
        Words {
            and: "and".into(),
            filed: "Filed under".into(),
            mentioned: "Mentioned in".into(),
            empty: "Nothing here yet.".into(),
            photos: "Photos".into(),
            not_found: "There’s nothing at this address.".into(),
            owned: Owned::default(),
            months: [
                "January",
                "February",
                "March",
                "April",
                "May",
                "June",
                "July",
                "August",
                "September",
                "October",
                "November",
                "December",
            ]
            .map(String::from)
            .to_vec(),
        }
    }
}

impl Site {
    pub fn load(file: &Path) -> Result<Site> {
        let where_ = file.display();
        let text = fs::read_to_string(file).with_context(|| format!("can't read {where_}"))?;
        let mut site: Site = serde_saphyr::from_str(&text).map_err(|e| anyhow::anyhow!("{where_}: {e}"))?;

        let trimmed = site.url.trim_end_matches('/').len();
        site.url.truncate(trimmed);
        if site.origin().is_none() {
            bail!("{where_}: url \"{}\" should be an absolute address like https://example.com", site.url);
        }
        let missing: Vec<_> = site.colours.slots().iter().filter(|(_, c)| c.is_none()).map(|(n, _)| *n).collect();
        if !missing.is_empty() {
            bail!("{where_}: colours: {} required", missing.join(", "));
        }
        if site.words.months.len() != 12 {
            bail!("{where_}: words: months should list all twelve");
        }
        Ok(site)
    }

    /// `https://example.com` from the site's url, if it is one.
    #[must_use]
    pub fn origin(&self) -> Option<&str> {
        let rest = self.url.strip_prefix("https://").or_else(|| self.url.strip_prefix("http://"))?;
        let host_len = rest.find('/').unwrap_or(rest.len());
        if host_len == 0 {
            return None;
        }
        Some(&self.url[..self.url.len() - rest.len() + host_len])
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn colours() {
        assert!(is_colour("#f4ec9c"));
        assert!(is_colour("oklch(0.9 0.1 100)"));
        assert!(!is_colour("red"));
        assert!(!is_colour("#ggg"));
        assert!(!is_colour("rgb(0,0,0);}body{"));
    }

    #[test]
    fn palette_falls_back() {
        let base =
            Palette { ground: Some(Colour("#111".into())), ink: Some(Colour("#222".into())), ..Palette::default() };
        let top = Palette { ground: Some(Colour("#333".into())), ..Palette::default() };
        assert_eq!(top.over(&base).css_vars(), "--ground:#333;--ink:#222");
    }

    #[test]
    fn origin() {
        let mut site: Site =
            serde_saphyr::from_str("title: T\ngreeting: Hi.\nurl: https://example.com/blog\ncolours: {}\n").unwrap();
        assert_eq!(site.origin(), Some("https://example.com"));
        site.url = "example.com".into();
        assert_eq!(site.origin(), None);
    }

    #[test]
    fn unknown_keys_are_errors() {
        let r: Result<Site, _> =
            serde_saphyr::from_str("title: T\ngreeting: Hi.\nurl: https://x.y\ncolours: {}\ncolour: x\n");
        assert!(r.is_err());
    }
}
