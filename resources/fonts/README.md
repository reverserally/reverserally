# UI fonts

`FiraMono-Medium.ttf` is the unmodified full Fira Mono Medium font from
[Mozilla's Fira repository](https://github.com/mozilla/Fira/tree/fd8c8c0a3d353cd99e8ca1662942d165e6961407),
revision `fd8c8c0a3d353cd99e8ca1662942d165e6961407`, path
`ttf/FiraMono-Medium.ttf`.

SHA-256: `5f9173ce3d05fadef74c7eed06570d54e4f75bd0cd9860726fb2987a7f848292`.

The game embeds this font and replaces Bevy's default font asset before the first
text layout. All menus, HUDs, dialogs and loading screens continue using the
default handle with their existing sizes, spacing and smoothing. The full font
adds Latin accents, Greek and Cyrillic characters missing from Bevy's subset.
Medium matches the weight of Bevy's bundled Fira Mono subset.

Copyright 2012–2015 The Mozilla Foundation and Telefonica S.A. Distributed under
the SIL Open Font License 1.1; the unmodified upstream license is in `LICENSE`.
Portable packages include it as `FiraMono-LICENSE.txt`; no external font file or
system font installation is required at runtime.

`BarlowSemiCondensed-SemiBold.ttf` is the unmodified Barlow Semi Condensed
SemiBold font from
[Google Fonts](https://github.com/google/fonts/tree/3218ae2acc5bce7ccd97c477965b5b4094241fb0/ofl/barlowsemicondensed),
revision `3218ae2acc5bce7ccd97c477965b5b4094241fb0`, path
`ofl/barlowsemicondensed/BarlowSemiCondensed-SemiBold.ttf`.

SHA-256: `bd299f4bc5b44d30be8d42e9bad3a5df7d66af1cd55d0ed72a8b8916360a1424`.

Android touch controls use it for button labels. The Credits dialog
uses the same face for names and headings, and the Regular and Italic faces
from the same upstream revision for prose and titles. It covers Latin
and Vietnamese but not Greek or Cyrillic, so `crates/core/src/ui_font.rs` keeps a coverage
table from the file's character map and any text with other characters falls back
to Fira Mono. Regenerate that table when replacing the font.

Copyright 2017 The Barlow Project Authors. Distributed under the SIL Open Font
License 1.1; the unmodified upstream license is in `Barlow-LICENSE`. Portable
packages and the APK include it as `Barlow-LICENSE.txt`.

The optional track editor embeds egui's default fonts through
`epaint_default_fonts`. The unmodified upstream font notices are retained under
`editor/` and copied to `licenses/editor-fonts/` whenever packaging the editor.
They cover Hack, Ubuntu, Noto Emoji and emoji-icon-font. Their source is
`epaint_default_fonts` 0.36.2, egui revision
`49682f8baa058bf49e011035cfbd6e825f88a5ef`, under
[`crates/epaint_default_fonts/fonts`](https://github.com/emilk/egui/tree/49682f8baa058bf49e011035cfbd6e825f88a5ef/crates/epaint_default_fonts/fonts).
Update these notices with the embedded font dependency when needed.
