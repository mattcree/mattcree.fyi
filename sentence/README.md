# sentence

A static site generator for sites written as sentences. Each page opens with a
sentence that types itself in, and links inside that sentence are how you
move around. A greeting stays at the top of every page and leads home. Each
section can have its own colours, and the background fades from one page's
colours to the next as you follow links.

Nothing in the generator is specific to one person. Point it at a folder with
a `site.yaml` and some Markdown files and it builds the site.

```sh
cargo run --release -p sentence -- [SITE_DIR] [--out dist] [--drafts]
```

`DRAFTS=1` in the environment has the same effect as `--drafts`.

## A site

```text
site.yaml                         settings (below)
content/_index.md                 the home page's sentence
content/404.md                    optional not-found page
content/<section>/_index.md       a section: its title, sentence and colours
content/<section>/<slug>/index.md an entry, with its photos beside it
static/                           copied as is (favicon.svg, robots.txt, _headers…)
theme/                            optional: replaces any of the default theme's files
```

Folder names are lowercase letters, digits and hyphens. They become the
addresses: `content/guitars/telecaster/` is published at `/guitars/telecaster/`.

### site.yaml

```yaml
title: Ada Lovelace
greeting: Hello, I'm Ada.          # at the top of every other page, linking home
url: https://example.com
language: en-GB
description: Engines, poetry and photographs.
colours:                           # all five are required here
  ground: "#f4ec9c"                # background
  ink: "#2e2c27"                   # links and post text
  muted: "#6d6334"                 # the rest of each sentence
  accent: "#e0337f"                # cursor, hover, the word being typed
  plate: "#ddd28a"                 # behind photos while they load
typing: 42                         # ms per word; 0 turns typing off
words:                             # optional; the generator's own words
  and: and
  owned:                           # how an entry's owned dates are said
    during: I had {a} {title} from {from} to {to}.
    in: I had {a} {title} in {from}.
    since: I’ve had {a} {title} since {from}.
    until: I had {a} {title} until {to}.
  filed: Filed under
  empty: Nothing here yet.
  photos: Photos                   # names a row of photos for screen readers
  not_found: There’s nothing at this address.
  months: [January, February, …]
```

Unknown keys are errors, so a typo stops the build and names the file.

### The home page

`content/_index.md` holds the home page's sentence as ordinary Markdown. The
greeting isn't added in front of it, so the home page can introduce itself at
more length than the greeting does on every other page. Its links are the
site's navigation:

```markdown
Hello, I'm Ada, a mathematician from London. I collect [headphones](/headphones/)
and take [photographs](/photographs/).
```

The build fails on a link that leads nowhere. It also notes any section the
home page doesn't link to.

### Sections

A folder with an `_index.md` is a section. Its page shows the greeting, its
sentence (or its title), then its entries, either as a sentence of titles or
as a gallery of photos. The section's sentence is also the breadcrumb on its
entries' pages, between the greeting and the entry's own sentence. A link to
the page you're on is shown as where you are instead of as a link.

```yaml
---
title: Photographs
view: gallery          # list (the default) or gallery
colours:               # any of the five, over the site's
  ground: "#babcf5"
  muted: "#464671"
---
I take [photographs](/photographs/), mostly in [Belfast](/belfast/).
```

### Entries

An entry is a folder with an `index.md`. Its section folder is its first tag,
and `tags` adds it to other sections. Every tag gets a page, whether or not it
has a folder.

```yaml
---
title: Fender Telecaster
owned: 2015-03/..      # ISO 8601: 2015, 2015/2019, 2015-03/.. for "since", ../2019 for "until"
date: 2025-01-14       # when written or taken; defaults to the first commit
tags: [music]
description: For link previews.
image: front.jpg       # cover photo; defaults to the first photo in the text
draft: true            # only built with --drafts
---
Bought it in a shop in [Belfast](/belfast/).

![The front of the guitar](front.jpg "An optional caption")
```

Photos are ordinary Markdown images, written as paths relative to the entry.
The generator resizes them to WebP at 640, 1280, 1920 and 2560 pixels wide.
It publishes only those copies, without the originals or any of their
metadata, which includes GPS position. Resized photos are cached by content
hash in `.cache/img`. An entry whose text is nothing but photos is shown as a
photograph rather than a post.

An entry with a photo takes its colours from it rather than from its section:
a light, clear ground in the photo's main hue, about as strong as a section's,
with text in a shade of it dark enough to read (at least 4.5:1).
An entry that's a short note (plain paragraphs and any photos, nothing else) reads
as part of its page's sentence: the paragraphs are typed in after the title,
and the photos follow as below. Anything longer, with headings, lists or
quotes, is shown as an ordinary post.

An entry whose text is only photos shows them in rows that fill the width,
each about a screen tall (stacked on a phone).
A click on any photo shows it as large as fits the window, whole, on a deep
shade of its own colour, with arrows (and the arrow keys) to move through the
page's photos; the left and right thirds of the window move between them, and a
click in the middle zooms into that spot, with the pointer looking
around (on a touch screen, a finger drags the photo instead). Each photo has an address from its file name, such as
`/guitars/telecaster/#front`, which opens it directly.

Any other file in an entry folder, such as a PDF, is published beside the
entry's page.

## Output

The output has one minified HTML page per section and per entry. Each page
inlines its CSS and the small script that types the sentence in. The output
also includes:

- the resized photos in `/img/`
- the fonts in `/fonts/`
- `feed.xml` (Atom)
- `sitemap.xml`
- `404.html`

Without JavaScript the sentence is simply there. The typing also stays off
for people who ask for reduced motion.

## The theme

The default theme is built into the binary. It has four parts:

- `style.css`
- `fade.js`, which runs in `<head>` and starts each page in the colours the last
  page showed as it was left, even partway through its own fade
- `type.js`, which types the sentence in
- Instrument Sans (SIL Open Font License) in `fonts/`

To replace any of these, put a file of the same name in the site's `theme/`
folder. A site that has its own `theme/fonts/` folder uses only those fonts.
