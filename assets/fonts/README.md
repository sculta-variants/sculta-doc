# Bundled Open Fonts (`OFL-1.1`)

All fonts in this directory are unmodified static distributions licensed under the **SIL Open Font License, Version 1.1** (see [`OFL.txt`](./OFL.txt)), bundled into `sculta-doc` so builds are reproducible across every host with zero system-font variance.

## Included Families

- **IBM Plex Sans** (`v3.005`, `nixpkgs#ibm-plex` `1.1.0`): `Regular`, `Italic`, `Medium`, `SemiBold`, `Bold`, `BoldItalic` (`.otf`)
  - *Copyright:* Copyright 2018 IBM Corp. All rights reserved.
  - *Reserved Font Name:* None
- **IBM Plex Serif** (`v3.001`, `nixpkgs#ibm-plex` `1.1.0`): `Regular`, `Italic`, `Bold`, `BoldItalic` (`.otf`)
  - *Copyright:* Copyright 2020 IBM Corp. All rights reserved.
  - *Reserved Font Name:* None
- **JetBrains Mono** (`v2.304`, `nixpkgs#jetbrains-mono` `2.304`): `Regular`, `Italic`, `Bold` (`.ttf`)
  - *Copyright:* Copyright 2020 The JetBrains Mono Project Authors (`https://github.com/JetBrains/JetBrainsMono`)
  - *Reserved Font Name:* JetBrains Mono

Typst's built-in `typst-assets` fonts (`Libertinus Serif`, `New Computer Modern`, `New Computer Modern Math`, `DejaVu Sans Mono`) remain embedded alongside these families as serif/math/symbol fallbacks.
