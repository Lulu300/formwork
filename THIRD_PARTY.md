# Third-party notices

Formwork is licensed under MIT OR Apache-2.0 (`LICENSE-MIT`, `LICENSE-APACHE`), except
the code below, which comes from other projects and keeps its licence. This file covers
code and fonts copied into this repository, and the dependencies named at the end; the
other crates Formwork depends on carry their own notices.

## crates/math: easydoc-math (Apache-2.0)

`crates/math` (`formwork-math`) is a modified copy of easydoc-math 0.1.2, the LaTeX ↔
OMML converter of the easydoc-rust project.

- Project: https://github.com/easy-4-rust/easydoc-rust, path `crates/easydoc-math`,
  commit `9d09c8f14f2dbeb5b00599faeba674efbc48cd66`; crate
  https://crates.io/crates/easydoc-math, version 0.1.2.
- Author: the easydoc-rust authors (easy-4-rust; crates.io owner Loong Wan).
- Licence: Apache License 2.0, in `crates/math/LICENSE`. Upstream ships no NOTICE file.
- Formwork's changes: `crates/math/CHANGES.md`, and a note at the top of each modified
  file. The modified crate stays under the Apache License 2.0.

easydoc-math derives from the projects below. Upstream credits them in its own
THIRD_PARTY.md, which lists dwml as MIT; dwml is Apache-2.0 (its LICENSE and setup.py).

### tex2word-math (MIT)

The design of `crates/math/src/latex_to_omml.rs` (recursive-descent LaTeX parser, math
AST, OMML rendering) and its symbol, function, n-ary and alphabet tables.
https://github.com/yfyang86/rstex2word

```text
MIT License

Copyright (c) 2026 Yifan Yang

Permission is hereby granted, free of charge, to any person obtaining a copy
of this software and associated documentation files (the "Software"), to deal
in the Software without restriction, including without limitation the rights
to use, copy, modify, merge, publish, distribute, sublicense, and/or sell
copies of the Software, and to permit persons to whom the Software is
furnished to do so, subject to the following conditions:

The above copyright notice and this permission notice shall be included in all
copies or substantial portions of the Software.

THE SOFTWARE IS PROVIDED "AS IS", WITHOUT WARRANTY OF ANY KIND, EXPRESS OR
IMPLIED, INCLUDING BUT NOT LIMITED TO THE WARRANTIES OF MERCHANTABILITY,
FITNESS FOR A PARTICULAR PURPOSE AND NONINFRINGEMENT. IN NO EVENT SHALL THE
AUTHORS OR COPYRIGHT HOLDERS BE LIABLE FOR ANY CLAIM, DAMAGES OR OTHER
LIABILITY, WHETHER IN AN ACTION OF CONTRACT, TORT OR OTHERWISE, ARISING FROM,
OUT OF OR IN CONNECTION WITH THE SOFTWARE OR THE USE OR OTHER DEALINGS IN THE
SOFTWARE.
```

### markitdown (MIT)

`crates/math/src/omml_to_latex.rs` and `crates/math/src/latex_dict.rs` are ported from
its `omml.py` and `latex_dict.py` (the OMML → LaTeX logic and its tables).
https://github.com/microsoft/markitdown

```text
MIT License

Copyright (c) Microsoft Corporation.

Permission is hereby granted, free of charge, to any person obtaining a copy
of this software and associated documentation files (the "Software"), to deal
in the Software without restriction, including without limitation the rights
to use, copy, modify, merge, publish, distribute, sublicense, and/or sell
copies of the Software, and to permit persons to whom the Software is
furnished to do so, subject to the following conditions:

The above copyright notice and this permission notice shall be included in all
copies or substantial portions of the Software.

THE SOFTWARE IS PROVIDED "AS IS", WITHOUT WARRANTY OF ANY KIND, EXPRESS OR
IMPLIED, INCLUDING BUT NOT LIMITED TO THE WARRANTIES OF MERCHANTABILITY,
FITNESS FOR A PARTICULAR PURPOSE AND NONINFRINGEMENT. IN NO EVENT SHALL THE
AUTHORS OR COPYRIGHT HOLDERS BE LIABLE FOR ANY CLAIM, DAMAGES OR OTHER
LIABILITY, WHETHER IN AN ACTION OF CONTRACT, TORT OR OTHERWISE, ARISING FROM,
OUT OF OR IN CONNECTION WITH THE SOFTWARE OR THE USE OR OTHER DEALINGS IN THE
SOFTWARE
```

### dwml (Apache-2.0)

The original of markitdown's OMML → LaTeX logic and tables, by xilei.
https://github.com/xiilei/dwml. Licensed under the Apache License 2.0, the text of
`LICENSE-APACHE`; its LICENSE leaves the copyright line unfilled, and it has no NOTICE
file.

### litchi (Apache-2.0)

The handling of `m:phant` (`\phantom`), `m:borderBox` (`\boxed`) and run styles
(`m:sty`, `m:scr`) in `crates/math/src/omml_to_latex.rs`, and the BMP symbol table of
`crates/math/src/latex_dict.rs`, follow litchi 0.0.1, by Ryker Zhu (DevExzh).
https://github.com/DevExzh/litchi. Licensed under the Apache License 2.0, the text of
`LICENSE-APACHE`; its LICENSE leaves the copyright line unfilled, and it has no NOTICE
file.

## crates/mermaid/fonts: Liberation Sans (OFL-1.1)

`crates/mermaid/fonts/LiberationSans-Regular.ttf` and `LiberationSans-Bold.ttf` are
unmodified copies from Liberation Fonts 2.1.5. The `formwork` CLI embeds them to measure
and outline the text of Mermaid diagrams.

- Project: https://github.com/liberationfonts/liberation-fonts, release 2.1.5
  (`liberation-fonts-ttf-2.1.5.tar.gz`).
- Copyright: Digitized data copyright (c) 2010 Google Corporation, with Reserved Font
  Arimo, Tinos and Cousine; copyright (c) 2012 Red Hat, Inc., with Reserved Font Name
  Liberation.
- Licence: SIL Open Font License 1.1, in `crates/mermaid/fonts/LICENSE`, shipped beside
  the fonts.

## Dependencies

### merman (MIT OR Apache-2.0)

`crates/mermaid` draws Mermaid diagrams with merman 0.11.0 (crates `merman`,
`merman-core`, `merman-render`, `merman-export`, `merman-model` and their siblings).
https://github.com/Latias94/merman, https://crates.io/crates/merman. Copyright (c) 2026
merman contributors. Formwork uses it under the MIT licence, the text of `LICENSE-MIT`.
Its `layout-elk` feature (EPL-2.0) is not built.

### MPL-2.0 crates

merman's CSS parsing pulls in `cssparser` 0.38.0, `cssparser-macros` 0.7.1 (build time
only) and `dtoa-short` 0.3.5, by the Servo project developers, and Formwork already used
`option-ext` 0.2.0 (through `directories`). They are under the Mozilla Public License 2.0,
file by file, and Formwork does not modify them. Their source code is available on
crates.io: https://crates.io/crates/cssparser, https://crates.io/crates/cssparser-macros,
https://crates.io/crates/dtoa-short and https://crates.io/crates/option-ext.
