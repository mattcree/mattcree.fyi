//! Resizes photos to WebP at a few widths, in parallel. Results are cached by
//! content hash, so only new or changed photos cost anything. Originals are
//! never published, and nothing of their metadata (EXIF, GPS) is carried over.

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

    Ok(Picture { width: largest, height: scaled(h, w, largest), variants })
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

fn slug(s: &str) -> String {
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
    fn scaling() {
        assert_eq!(scaled(2000, 3000, 640), 427);
        assert_eq!(scaled(1, 10_000, 640), 1);
    }
}
