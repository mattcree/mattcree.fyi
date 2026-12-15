//! Resizes photos to WebP at a few widths, in parallel. Results are cached by
//! content hash, so only new or changed photos cost anything. Originals are
//! never published, and nothing of their metadata (EXIF, GPS) is carried over.
//! Each photo also gets a tint: colours drawn from it, for a page to sit
//! in while the photo is shown.

use std::{
    collections::HashMap,
    fs,
    io::Cursor,
    path::{Path, PathBuf},
};

use anyhow::{Context, Result, anyhow};
use image::{DynamicImage, ImageDecoder, ImageReader, imageops::FilterType};
use rayon::prelude::*;

const WIDTHS: [u32; 5] = [320, 640, 1280, 1920, 2560];
const QUALITY: f32 = 80.0;

/// File types read as photos. Anything else in an entry folder is published as is.
pub const EXTENSIONS: [&str; 7] = ["jpg", "jpeg", "png", "webp", "gif", "tif", "tiff"];

pub fn is_photo(path: &Path) -> bool {
    path.extension().and_then(|e| e.to_str()).is_some_and(|e| EXTENSIONS.contains(&e.to_ascii_lowercase().as_str()))
}

pub struct Variant {
    pub width: u32,
    /// Published path, e.g. `/img/front-1a2b3c4d5e-1280.webp`.
    pub url: String,
    /// The file in the cache to publish.
    pub file: PathBuf,
}

pub struct Picture {
    /// Size of the largest variant, for `width` and `height` attributes.
    pub width: u32,
    pub height: u32,
    /// Smallest first.
    pub variants: Vec<Variant>,
    pub tint: Tint,
}

/// Colours for a page that shows a photo, as `#rrggbb`: a light, clear ground
/// in the photo's main hue, a darker shade of it for text, one between for the
/// space behind photos while they load, and a deep one to show the photo large
/// on. The text keeps a contrast of at least 4.5:1, whatever the photo.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct Tint {
    pub ground: String,
    pub muted: String,
    pub plate: String,
    /// A deep shade of the hue, for the photo shown large on its own.
    pub deep: String,
}

impl Picture {
    /// The variant to use where only one will do: at least 1280 wide if possible.
    #[must_use]
    pub fn standard(&self) -> &Variant {
        self.variants.iter().find(|v| v.width >= 1280).or(self.variants.last()).expect("a picture has variants")
    }

    #[must_use]
    pub fn srcset(&self) -> String {
        self.variants.iter().map(|v| format!("{} {}w", v.url, v.width)).collect::<Vec<_>>().join(", ")
    }
}

pub struct ImageStore {
    cache: PathBuf,
    done: HashMap<PathBuf, Picture>,
}

impl ImageStore {
    #[must_use]
    pub fn new(cache: PathBuf) -> ImageStore {
        ImageStore { cache, done: HashMap::new() }
    }

    /// Processes every photo not already done, in parallel.
    pub fn process(&mut self, files: impl IntoIterator<Item = PathBuf>) -> Result<()> {
        fs::create_dir_all(&self.cache).with_context(|| format!("can't create {}", self.cache.display()))?;
        let mut todo: Vec<PathBuf> = files.into_iter().filter(|f| !self.done.contains_key(f)).collect();
        todo.sort();
        todo.dedup();
        let made: Vec<(PathBuf, Picture)> = todo
            .into_par_iter()
            .map(|f| make(&f, &self.cache).with_context(|| format!("photo {}", f.display())).map(|p| (f, p)))
            .collect::<Result<_>>()?;
        self.done.extend(made);
        Ok(())
    }

    #[must_use]
    pub fn get(&self, file: &Path) -> Option<&Picture> {
        self.done.get(file)
    }

    pub fn all(&self) -> impl Iterator<Item = &Picture> {
        self.done.values()
    }
}

fn make(file: &Path, cache: &Path) -> Result<Picture> {
    let bytes = fs::read(file).context("can't read it")?;
    let hash = blake3::hash(&bytes).to_hex();
    let stem = slug(&file.file_stem().unwrap_or_default().to_string_lossy());

    // Sizes come from the header alone; the photo is only decoded if a variant is missing.
    let mut decoder = ImageReader::new(Cursor::new(&bytes)).with_guessed_format()?.into_decoder()?;
    let orientation = decoder.orientation()?;
    let (w, h) = decoder.dimensions();
    let (w, h) = if rotates(orientation) { (h, w) } else { (w, h) };

    let largest = w.min(WIDTHS[WIDTHS.len() - 1]);
    let mut widths: Vec<u32> = WIDTHS.iter().copied().filter(|&x| x < largest).collect();
    widths.push(largest);

    let variants: Vec<Variant> = widths
        .iter()
        .map(|&width| {
            let name = format!("{stem}-{}-{width}.webp", &hash.as_str()[..10]);
            Variant { width, url: format!("/img/{name}"), file: cache.join(name) }
        })
        .collect();

    if variants.iter().any(|v| !v.file.exists()) {
        let mut img = DynamicImage::from_decoder(decoder)?;
        img.apply_orientation(orientation);
        for v in variants.iter().filter(|v| !v.file.exists()) {
            let height = scaled(h, w, v.width);
            let resized =
                if v.width == w { img.clone() } else { img.resize_exact(v.width, height, FilterType::Lanczos3) };
            write_webp(&resized, &v.file)?;
        }
    }

    // The smallest variant is plenty to judge colour from, and cheap to read.
    let small = image::open(&variants[0].file).context("can't read back the smallest size")?.to_rgb8();
    Ok(Picture { width: largest, height: scaled(h, w, largest), variants, tint: tint(&small) })
}

/// The photo's main hue: the strongest in a histogram of hues, each pixel
/// counted by how colourful it is, so a red guitar on grey carpet reads red.
/// A photo with little colour gets a near-grey tint in whatever hue it has.
fn tint(img: &image::RgbImage) -> Tint {
    const BINS: usize = 24;
    const BINS_F: f64 = 24.0;
    let mut weight = [0.0_f64; BINS];
    let mut sat = [0.0_f64; BINS];
    let (mut sum_w, mut count) = (0.0, 0.0);
    for px in img.pixels().step_by(2) {
        let (h, s, l) = hsl(px.0);
        let w = s * (1.0 - (2.0 * l - 1.0).abs());
        #[allow(clippy::cast_possible_truncation, clippy::cast_sign_loss)]
        let bin = ((h / 360.0 * BINS_F) as usize).min(BINS - 1);
        weight[bin] += w;
        sat[bin] += w * s;
        sum_w += w;
        count += 1.0;
    }
    let best = (0..BINS).max_by(|&a, &b| weight[a].total_cmp(&weight[b])).unwrap_or(0);
    // A weighted mean of the best bin and its neighbours, going round the circle.
    let (mut x, mut y, mut w_near, mut s_near) = (0.0_f64, 0.0_f64, 0.0, 0.0);
    for d in [BINS - 1, 0, 1] {
        let bin = (best + d) % BINS;
        let angle = (f64::from(u8::try_from(bin).unwrap_or(0)) + 0.5) / BINS_F * std::f64::consts::TAU;
        x += weight[bin] * angle.cos();
        y += weight[bin] * angle.sin();
        w_near += weight[bin];
        s_near += sat[bin];
    }
    let hue = y.atan2(x).to_degrees().rem_euclid(360.0);
    let colourful = if count > 0.0 { sum_w / count } else { 0.0 };
    let s = if w_near > 0.0 { s_near / w_near } else { 0.0 };
    // How much colour to carry: a little for a grey photo, up to about as
    // strong as the sections' own grounds.
    let strength = (colourful / 0.05).clamp(0.0, 1.0);
    let ground_s = 0.2 + (s * 1.6).min(0.6) * strength;
    let muted_s = 0.12 + (s * 0.6).min(0.40) * strength;
    // The text darkens until it reads on the ground (WCAG AA): a light yellow
    // needs a much darker shade than a light blue does.
    let ground = rgb(hue, ground_s, 0.80);
    let mut muted_l = 0.36;
    while contrast(rgb(hue, muted_s, muted_l), ground) < 4.5 && muted_l > 0.0 {
        muted_l -= 0.01;
    }
    Tint {
        ground: hex(hue, ground_s, 0.80),
        muted: hex(hue, muted_s, muted_l),
        plate: hex(hue, ground_s, 0.71),
        deep: hex(hue, muted_s * 0.8, 0.13),
    }
}

/// The WCAG contrast ratio of two colours, from 1 to 21.
fn contrast(a: [u8; 3], b: [u8; 3]) -> f64 {
    let luminance = |c: [u8; 3]| {
        let [r, g, b] = c.map(|v| {
            let v = f64::from(v) / 255.0;
            if v <= 0.040_45 { v / 12.92 } else { ((v + 0.055) / 1.055).powf(2.4) }
        });
        0.2126 * r + 0.7152 * g + 0.0722 * b
    };
    let (la, lb) = (luminance(a), luminance(b));
    (la.max(lb) + 0.05) / (la.min(lb) + 0.05)
}

#[allow(clippy::many_single_char_names)] // the usual names in colour maths
fn hsl([r, g, b]: [u8; 3]) -> (f64, f64, f64) {
    let (r, g, b) = (f64::from(r) / 255.0, f64::from(g) / 255.0, f64::from(b) / 255.0);
    let (max, min) = (r.max(g).max(b), r.min(g).min(b));
    let l = f64::midpoint(max, min);
    let d = max - min;
    if d < 1e-9 {
        return (0.0, 0.0, l);
    }
    let s = d / (1.0 - (2.0 * l - 1.0).abs());
    let h = if (max - r).abs() < 1e-9 {
        60.0 * ((g - b) / d).rem_euclid(6.0)
    } else if (max - g).abs() < 1e-9 {
        60.0 * ((b - r) / d + 2.0)
    } else {
        60.0 * ((r - g) / d + 4.0)
    };
    (h, s, l)
}

#[allow(clippy::many_single_char_names)]
fn hex(h: f64, s: f64, l: f64) -> String {
    let [r, g, b] = rgb(h, s, l);
    format!("#{r:02x}{g:02x}{b:02x}")
}

#[allow(clippy::many_single_char_names)]
fn rgb(h: f64, s: f64, l: f64) -> [u8; 3] {
    let c = (1.0 - (2.0 * l - 1.0).abs()) * s;
    let x = c * (1.0 - ((h / 60.0).rem_euclid(2.0) - 1.0).abs());
    let m = l - c / 2.0;
    let (r, g, b) = match h {
        h if h < 60.0 => (c, x, 0.0),
        h if h < 120.0 => (x, c, 0.0),
        h if h < 180.0 => (0.0, c, x),
        h if h < 240.0 => (0.0, x, c),
        h if h < 300.0 => (x, 0.0, c),
        _ => (c, 0.0, x),
    };
    #[allow(clippy::cast_possible_truncation, clippy::cast_sign_loss)]
    let byte = |v: f64| ((v + m) * 255.0).round().clamp(0.0, 255.0) as u8;
    [byte(r), byte(g), byte(b)]
}

fn write_webp(img: &DynamicImage, to: &Path) -> Result<()> {
    let encoded = if img.color().has_alpha() {
        let rgba = img.to_rgba8();
        encode(&webp::Encoder::from_rgba(&rgba, rgba.width(), rgba.height()))?
    } else {
        let rgb = img.to_rgb8();
        encode(&webp::Encoder::from_rgb(&rgb, rgb.width(), rgb.height()))?
    };
    // Write then rename, so an interrupted build never leaves half a file in the cache.
    let tmp = to.with_extension("webp.part");
    fs::write(&tmp, encoded)?;
    fs::rename(&tmp, to)?;
    Ok(())
}

fn encode(encoder: &webp::Encoder<'_>) -> Result<Vec<u8>> {
    let mut config = webp::WebPConfig::new().map_err(|()| anyhow!("can't set up the WebP encoder"))?;
    config.quality = QUALITY;
    config.method = 5;
    config.alpha_compression = 1;
    Ok(encoder.encode_advanced(&config).map_err(|e| anyhow!("WebP encoding failed: {e:?}"))?.to_vec())
}

fn rotates(o: image::metadata::Orientation) -> bool {
    use image::metadata::Orientation::{Rotate90, Rotate90FlipH, Rotate270, Rotate270FlipH};
    matches!(o, Rotate90 | Rotate270 | Rotate90FlipH | Rotate270FlipH)
}

fn scaled(h: u32, w: u32, to_w: u32) -> u32 {
    let h = (u64::from(h) * u64::from(to_w) + u64::from(w) / 2) / u64::from(w.max(1));
    u32::try_from(h).unwrap_or(u32::MAX).max(1)
}

pub(crate) fn slug(s: &str) -> String {
    let mut out = String::new();
    for c in s.chars().flat_map(char::to_lowercase) {
        if c.is_ascii_alphanumeric() {
            out.push(c);
        } else if !out.ends_with('-') && !out.is_empty() {
            out.push('-');
        }
    }
    let out = out.trim_end_matches('-');
    if out.is_empty() { "photo".into() } else { out.to_owned() }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn slugs() {
        assert_eq!(slug("IMG_2041 (Edit)"), "img-2041-edit");
        assert_eq!(slug("___"), "photo");
    }

    #[test]
    fn tints() {
        // A red guitar on grey: the tint is red, light enough to read on.
        let mut img = image::RgbImage::from_pixel(40, 40, image::Rgb([128, 128, 128]));
        for x in 10..30 {
            for y in 10..30 {
                img.put_pixel(x, y, image::Rgb([180, 30, 40]));
            }
        }
        let t = tint(&img);
        let ground = u32::from_str_radix(&t.ground[1..], 16).unwrap();
        let (r, g, b) = (ground >> 16, (ground >> 8) & 255, ground & 255);
        assert!(r > g && r > b && r > 200, "{}", t.ground);
        // A grey photo: a grey ground.
        let grey = tint(&image::RgbImage::from_pixel(8, 8, image::Rgb([90, 90, 90])));
        let bytes = u32::from_str_radix(&grey.ground[1..], 16).unwrap().to_be_bytes();
        assert!(hsl([bytes[1], bytes[2], bytes[3]]).1 < 0.25, "{}", grey.ground);
        // Text reads on the ground in every hue, a light yellow included.
        for hue in (0..360).step_by(15) {
            let px = image::Rgb(rgb(f64::from(hue), 0.9, 0.5));
            let t = tint(&image::RgbImage::from_pixel(8, 8, px));
            let bytes = |h: &str| u32::from_str_radix(&h[1..], 16).unwrap().to_be_bytes();
            let (g, m) = (bytes(&t.ground), bytes(&t.muted));
            assert!(contrast([g[1], g[2], g[3]], [m[1], m[2], m[3]]) >= 4.5, "{hue}: {} on {}", t.muted, t.ground);
        }
        assert_eq!(hex(0.0, 0.0, 1.0), "#ffffff");
    }

    #[test]
    fn scaling() {
        assert_eq!(scaled(2000, 3000, 640), 427);
        assert_eq!(scaled(1, 10_000, 640), 1);
    }
}
