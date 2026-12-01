# Backlog

Ideas agreed on for later, roughly in the order they came up.

## Generate the home sentence from the sections

Right now the home sentence (`content/_index.md`) and each section's own
sentence (`content/<section>/_index.md`) are written separately and kept in
step by hand. Instead, each section would hold its part, and the generator
would assemble the home paragraph from them. Adding a section would then add
it to the home page.

To read naturally, sections that share an opening are joined into one
sentence. Each section would give that shared opening and its own clause:

```yaml
# content/watches/_index.md
frame: Over the years I’ve
clause: gathered a small [watch collection](/watches/)
order: 2
```

The home page joins clauses that share a frame with commas and `words.and`:
"Over the years I've tried lots of headphones, gathered a small watch
collection, had a few cars, and experimented with far too many chairs." Each
section's page uses only its own clause: "Over the years I've gathered a small
watch collection."

The cost is one phrase per section. Sentences that mention two sections
together, or that aren't about a section at all (the greeting, the contact
details), would still need writing by hand around the generated part.

## Things from around the same time

Use `owned` intervals and photo dates to link entries that overlap in time.
An entry would end with "Around the same time: the Telecaster, the HD 600 and
the Seiko." Time becomes a way through the collection alongside tags, which
fits the site being about memories of things.

## Year pages

`/2015/` would be a sentence of everything owned or photographed that year.

## Smaller things

- AVIF next to WebP, if encoding speed allows.
- Link-stacking (TiddlyWiki's "story river"): following a link types the next
  page's sentence beneath the current one instead of replacing it.
- Transclusion: quoting another entry's opening sentence in place, linked back.
- The CV, redesigned on its own: more creative, but clear about the details
  that matter. The old data and renderer are in `cv/`.

## Lines for entries, when we add text

Things said while adding photos, held back until entries get a line of text:

- Martin DXK2: “A lovely warm, mid-heavy sound, but quiet, with not much at
  the top end, and a little too busy for comping.” (Replaces the earlier
  “more like a tabletop” note.)
- Fender Classic Series ’50s Stratocaster: “I never liked this one. It sounded
  flat, with no energy and not much of a Strat sound.”
- Fender Hot Rod Deluxe: traded the Mesa for it and a bit of money; kept it a
  short while, then realised all I wanted was a small amp I could play loud.
- Boss Katana-Mini: where I started going towards mini amps; pretty impressed,
  but wanted to try other things.
- Yamaha THR5: just wasn’t for me.
- Peavey Classic VTX: “Bodhisattva” written down the side.
- Gretsch Electromatic G5122: “One of my most regretted sales. I needed
  something more versatile and more at home with distortion, and the Gretsch was
  so strong and characterful that it almost stood out too much. But it had an
  amazing glassy sound. Those Filter’Tron pickups are something else.”
- Harley Benton TE-90FLT: got it partly for its Filter’Tron-style pickups,
  wanting something like the Gretsch’s sound again. (Link to the Gretsch.)
