//! sentence: a static site generator for sites written as sentences.
//!
//! A site is a folder holding:
//!
//! ```text
//! site.yaml   title, greeting, address, colours, the generator's own words
//! content/    Markdown pages (see content.rs)
//! static/     copied to the output as is (favicon, robots.txt, _headers)
//! theme/      optional: style.css, fade.js, type.js or fonts/ to replace the defaults
//! ```
//!
//! `sentence` builds it into `dist/`, checking every link on the way.

mod config;
mod content;
mod feeds;
mod images;
mod links;
mod markdown;
mod pages;
mod text;
mod theme;

use std::{
    collections::HashSet,
    fs,
    path::{Path, PathBuf},
    process::ExitCode,
    time::Instant,
};

use anyhow::{Context, Result, bail};
use clap::Parser;
use walkdir::WalkDir;

use crate::{config::Site, content::Content, images::ImageStore, theme::Theme};

#[derive(Parser)]
#[command(version, about)]
struct Args {
    /// The site's folder.
    #[arg(default_value = ".")]
    site: PathBuf,
    /// Where to write the site. Emptied first.
    #[arg(long, default_value = "dist")]
    out: PathBuf,
    /// Include entries marked `draft: true`.
    #[arg(long, env = "DRAFTS", action = clap::ArgAction::SetTrue, value_parser = clap::builder::BoolishValueParser::new())]
    drafts: bool,
}

fn main() -> ExitCode {
    let args = Args::parse();
    match build(&args) {
        Ok(()) => ExitCode::SUCCESS,
        Err(e) => {
            eprintln!("Build failed: {e:#}");
            ExitCode::FAILURE
        }
    }
}

fn build(args: &Args) -> Result<()> {
    let started = Instant::now();
    let root = &args.site;
    let target = if args.out.is_absolute() { args.out.clone() } else { root.join(&args.out) };

    let site = Site::load(&root.join("site.yaml"))?;
    let theme = Theme::load(&root.join("theme"))?;
    let content = Content::load(&root.join("content"), args.drafts)?;
    let mut store = ImageStore::new(root.join(".cache").join("img"));
    pages::process_photos(&content, &mut store)?;
    let entries = pages::render_entries(&content, &store, &site.words)?;
    let pages = pages::build(&site, &theme, &content, &entries);
    let built =
        Built { site: &site, theme: &theme, content: &content, store: &store, entries: &entries, pages: &pages };

    // Build into a fresh folder beside the target and swap it in only once it
    // has passed its checks, so nothing ever serves a half-built site and a
    // failed build leaves the last good one in place.
    let staging = sibling(&target, "building");
    if staging.exists() {
        fs::remove_dir_all(&staging).with_context(|| format!("can't clear {}", staging.display()))?;
    }
    if let Err(e) = built.write(root, &staging) {
        let _ = fs::remove_dir_all(&staging);
        return Err(e);
    }
    swap_into_place(&staging, &target)?;

    let (files, bytes) = WalkDir::new(&target)
        .into_iter()
        .filter_map(Result::ok)
        .filter(|e| e.file_type().is_file())
        .fold((0, 0), |(n, b), e| (n + 1, b + e.metadata().map_or(0, |m| m.len())));
    #[allow(clippy::cast_precision_loss)]
    let mb = bytes as f64 / 1_048_576.0;
    println!(
        "{} pages, {} entries{}, {} photos. {files} files, {mb:.2} MB in {} in {} ms.",
        pages.len(),
        entries.len(),
        if args.drafts { " (drafts included)" } else { "" },
        store.all().count(),
        target.display(),
        started.elapsed().as_millis(),
    );
    Ok(())
}

/// Everything a build has made, ready to write out.
struct Built<'a> {
    site: &'a Site,
    theme: &'a Theme,
    content: &'a Content,
    store: &'a ImageStore,
    entries: &'a [pages::Rendered<'a>],
    pages: &'a [pages::Page],
}

impl Built<'_> {
    /// Writes the whole site into `out`, which must not exist yet, then checks its links.
    fn write(&self, root: &Path, out: &Path) -> Result<()> {
        fs::create_dir_all(out).with_context(|| format!("can't create {}", out.display()))?;
        let static_dir = root.join("static");
        if static_dir.is_dir() {
            copy_dir(&static_dir, out)?;
        }
        let minify = minify_html::Cfg { minify_css: true, minify_js: true, ..minify_html::Cfg::default() };
        for p in self.pages {
            write(&out.join(&p.file), &minify_html::minify(p.html.as_bytes(), &minify))?;
        }
        for pic in self.store.all() {
            for v in &pic.variants {
                copy(&v.file, &out.join(v.url.trim_start_matches('/')))?;
            }
        }
        // Other files in an entry's folder (a PDF, a recording) are published beside its page.
        for e in &self.content.entries {
            for f in fs::read_dir(&e.dir)? {
                let path = f?.path();
                let name = path.file_name().unwrap_or_default().to_string_lossy();
                if path.is_file() && name != "index.md" && !name.starts_with('.') && !images::is_photo(&path) {
                    copy(&path, &out.join(&e.url[1..]).join(&*name))?;
                }
            }
        }
        for (name, bytes) in &self.theme.fonts {
            write(&out.join("fonts").join(name), bytes)?;
        }
        write(&out.join("feed.xml"), feeds::atom(self.site, self.entries).as_bytes())?;
        write(&out.join("sitemap.xml"), feeds::sitemap(self.site, self.pages).as_bytes())?;
        check(self.site, self.content, self.pages, out)
    }
}

/// `dist` → `.dist.<what>-<pid>`, in the same folder.
fn sibling(target: &Path, what: &str) -> PathBuf {
    let name = target.file_name().unwrap_or_default().to_string_lossy();
    target.with_file_name(format!(".{name}.{what}-{}", std::process::id()))
}

/// Replaces `target` with `built`: two renames, so the gap is a moment, not a build.
fn swap_into_place(built: &Path, target: &Path) -> Result<()> {
    let old = sibling(target, "old");
    if target.exists() {
        fs::rename(target, &old).with_context(|| format!("can't move {} aside", target.display()))?;
    }
    fs::rename(built, target).with_context(|| format!("can't move the new build to {}", target.display()))?;
    if old.exists() {
        fs::remove_dir_all(&old).with_context(|| format!("can't remove {}", old.display()))?;
    }
    Ok(())
}

/// Fails on links to nothing; notes sections the home page doesn't mention.
fn check(site: &Site, content: &Content, pages: &[pages::Page], out: &Path) -> Result<()> {
    let origin = site.origin().unwrap_or_default();
    let published: HashSet<String> = WalkDir::new(out)
        .into_iter()
        .filter_map(Result::ok)
        .filter(|e| e.file_type().is_file())
        .filter_map(|e| e.path().strip_prefix(out).ok().map(|p| format!("/{}", p.to_string_lossy().replace('\\', "/"))))
        .collect();

    let mut broken = Vec::new();
    for p in pages {
        for href in links::references(&p.html) {
            if let Some(path) = links::site_path(&href, &p.url, origin)
                && !links::resolves(&path, &published)
            {
                broken.push(format!("{} links to {href}", p.url));
            }
        }
    }
    if !broken.is_empty() {
        bail!("broken links:\n  {}", broken.join("\n  "));
    }

    let home = &pages[0].html;
    for s in content.sections.values() {
        if !home.contains(&format!("href=\"{}\"", s.url)) {
            eprintln!("note: {} isn't linked from the home page", s.url);
        }
    }
    Ok(())
}

fn write(to: &Path, bytes: &[u8]) -> Result<()> {
    if let Some(dir) = to.parent() {
        fs::create_dir_all(dir).with_context(|| format!("can't create {}", dir.display()))?;
    }
    fs::write(to, bytes).with_context(|| format!("can't write {}", to.display()))
}

fn copy(from: &Path, to: &Path) -> Result<()> {
    if let Some(dir) = to.parent() {
        fs::create_dir_all(dir)?;
    }
    fs::copy(from, to).with_context(|| format!("can't copy {} to {}", from.display(), to.display()))?;
    Ok(())
}

fn copy_dir(from: &Path, to: &Path) -> Result<()> {
    for entry in WalkDir::new(from) {
        let entry = entry?;
        let target = to.join(entry.path().strip_prefix(from)?);
        if entry.file_type().is_dir() {
            fs::create_dir_all(&target)?;
        } else if entry.file_type().is_file() {
            copy(entry.path(), &target)?;
        }
    }
    Ok(())
}
