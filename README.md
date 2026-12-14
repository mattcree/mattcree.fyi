# mattcree.fyi

This is a personal site written as sentences. It's built by
[sentence](sentence/README.md), a small Rust static site generator kept in
this repo, and served as static assets by Cloudflare Workers. There's no
Worker script.

## Adding something

Add a folder under `content/` with an `index.md` and its photos. For example,
`content/headphones/hd-600/index.md`. See
[sentence/README.md](sentence/README.md#entries) for the front matter.
Section colours and opening sentences are set in each section's `_index.md`.
Site-wide settings are in `site.yaml`.

Put photos in at full size. The build resizes them, strips their metadata and
caches the results in `.cache/`. It's still worth keeping the originals in the
repo to a few MB each.

## Commands

```sh
cargo run --release   # build dist/
npm run dev           # build with drafts and serve locally (wrangler dev); rebuilds on change
npm run deploy        # build and deploy (wrangler deploy)
cargo test            # the generator's tests
```

`wrangler dev` and `wrangler deploy` both run the build first, as set in
`wrangler.jsonc`. Wrangler is the only Node dependency.

## Layout

| Path | Contents |
| --- | --- |
| `site.yaml`, `content/`, `static/` | The site |
| `sentence/` | The generator and its default theme |
| `wrangler.jsonc` | Deploy settings. `dist/` is served as it is, with `404.html` for missing pages |
| `cv/` | The previous CV's data and renderer. Kept for reference and not built while the CV is redone |
