# Type

The game is set in three Skribble faces (the art bible, §7). Nothing here was drawn for the game: each is a hand-drawn cut of an open typeface, released under the [SIL Open Font License 1.1](https://openfontlicense.org) with no Reserved Font Name. Each licence file below travels with the faces it covers, in the repository and in every build.

| File | Face | Role | Drawn from | Licence |
| --- | --- | --- | --- | --- |
| `Skribble-Black-Latin.ttf` | Skribble Black | Display: names, stamps, the one primary action | [Recursive](https://github.com/arrowtype/recursive), by Arrow Type | OFL 1.1, [`SkribbleRecursive-LICENSE.txt`](SkribbleRecursive-LICENSE.txt) |
| `SkribbleMonoGentle-Bold-Latin.ttf` | SkribbleMonoGentle Bold | Figures: every number and uppercase label | [Recursive](https://github.com/arrowtype/recursive), by Arrow Type | OFL 1.1, [`SkribbleRecursive-LICENSE.txt`](SkribbleRecursive-LICENSE.txt) |
| `SkribbleNotoSketch-Latin.ttf` | Skribble Noto Sketch | Text: sentences | [Noto Sans](https://github.com/notofonts/latin-greek-cyrillic), by the Noto Project Authors; hand-drawn modifications by the [Skribble authors](https://github.com/openbudgetfun/skribble) | OFL 1.1, [`SkribbleNotoSketch-LICENSE.txt`](SkribbleNotoSketch-LICENSE.txt) |

## Where they come from

The originals are in the Skribble checkout the workspace already pulls in through `leptoskit_skribble`, at revision `20af150`:

| Original | SHA-256 |
| --- | --- |
| `packages/skribble_font_recursive/assets/fonts/Skribble-Black.ttf` | `d5a6279a7ceb0a178c3c1db7cfd3f22fb145d9d46988b7f81fccb871578e81ea` |
| `packages/skribble_font_recursive/assets/fonts/SkribbleMonoGentle-Bold.ttf` | `a881dc34ba86690cdf5631b8a21316dd007da4d4364e1a5de5f5279c93a1275f` |
| `packages/skribble_font_noto_sketch/assets/fonts/SkribbleNotoSketch-Regular.ttf` | `a629254ffc3259f95946d142b8c4f1476827388462cfdaca7e8f01bf712db99e` |

Each is cut down to the characters the game sets: Basic Latin, the no-break space, and the handful of others its strings use (§ ° ± ² · × é – — ‘ ’ “ ” • … ‰ π ω → − ≥), keeping every OpenType feature, so the Text face's three drawings of each letter still take turns. Together the three come to 328 KB instead of 1.7 MB. `crates/reapers_app/tests/fonts.rs` fails when a string in `locales/en.arb` uses a character a face does not draw: widen the list below and cut again from the originals. The cut was made with fontTools 4.46:

```sh
pyftsubset <original> \
  --unicodes="U+0020-007E,U+00A0,U+00A7,U+00B0,U+00B1,U+00B2,U+00B7,U+00D7,U+00E9,U+2013-2014,U+2018-2019,U+201C-201D,U+2022,U+2026,U+2030,U+2192,U+2212,U+2265,U+03C0,U+03C9,U+FFFD" \
  --layout-features='*' --name-IDs='*' --name-languages='*' --notdef-outline \
  --output-file=<name>-Latin.ttf
```

The OFL allows this: a subset is a Modified Version, and none of the three carries a Reserved Font Name.

Anything the cut leaves out (accented Latin beyond é, Greek, Cyrillic, Devanagari and the rest) falls back, as the bible's chain says, to the platform's Noto Sans. To set a language that needs them, cut it from the same originals rather than shipping a second family.

The landing page is still set in DM Sans and Fraunces (`DMSans.woff2`, `Fraunces.woff2`, each with its own OFL licence file here); the game no longer ships them. The page's copy is plain ASCII and its weights run from 400 to 600, so each is cut to Basic Latin and a few punctuation marks and its weight axis limited to 400–600, keeping the optical-size axis (fontTools `subset`, then `varLib.instancer` with `wght=(400, 600)`): 60 KB for the pair instead of 126 KB.

## Where they are credited

The game's colophon screen names all three faces and their licence, and the repository's README lists them in its licence table.
