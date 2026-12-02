# Shipped fonts

The font files the theme outputs use, built into the `formwork` CLI by `crates/fonts`:
the Typst PDF engine (`crates/typst-engine`) loads them, and the web page's font helper
(`crates/html-fonts`) embeds subsets of them. Each file is an unmodified copy from its upstream
release archive, downloaded on 2026-12-01; the SHA-256 of each archive and of each
file is listed below, so that a later download can be compared. Every family is under
the SIL Open Font License 1.1, whose text, with the family's copyright line, is the
`OFL.txt` beside its files. No GPL font is shipped: Typst's own embedded fonts are not
used.

Add a family by copying its files and its licence into `assets/fonts/<family>/` and
listing them here.

## `inter/`: Inter 4.1

- Archive: https://github.com/rsms/inter/releases/download/v4.1/Inter-4.1.zip
- Archive SHA-256: `9883fdd4a49d4fb66bd8177ba6625ef9a64aa45899767dde3d36aa425756b11e`
- Licence: SIL Open Font License 1.1 (`inter/OFL.txt`)

| File | Path in the archive | SHA-256 |
|---|---|---|
| `Inter-Bold.ttf` | `extras/ttf/Inter-Bold.ttf` | `288316099b1e0a47a4716d159098005eef7c0066921f34e3200393dbdb01947f` |
| `Inter-BoldItalic.ttf` | `extras/ttf/Inter-BoldItalic.ttf` | `948405a16cdc62701da5f4005ed068ca5f4d27061d98f7974ccfc37831d9581d` |
| `Inter-Italic.ttf` | `extras/ttf/Inter-Italic.ttf` | `bbc051dd204b5019a1aa0bc0ae2aa8a05ab13e7a3f979fa357631dc7feb6833a` |
| `Inter-Regular.ttf` | `extras/ttf/Inter-Regular.ttf` | `40d692fce188e4471e2b3cba937be967878f631ad3ebbbdcd587687c7ebe0c82` |
| `Inter-SemiBold.ttf` | `extras/ttf/Inter-SemiBold.ttf` | `78a843fade9d4612a5567302fb595b56976eb5fcebf4fea5a5912d638bafcde3` |

## `source-serif-4/`: Source Serif 4 4.005

- Archive: https://github.com/adobe-fonts/source-serif/releases/download/4.005R/source-serif-4.005_Desktop.zip
- Archive SHA-256: `549fdb8f9a682bd06944298621404969f6de77c2e422ff3b8244a1dcd6a0c425`
- Licence: SIL Open Font License 1.1 (`source-serif-4/OFL.txt`)

| File | Path in the archive | SHA-256 |
|---|---|---|
| `SourceSerif4-Bold.otf` | `source-serif-4.005_Desktop/OTF/SourceSerif4-Bold.otf` | `f5fb9a7b1611353fdfebcf8b1e46c7d9108470f25999b841816d8b643b1856ff` |
| `SourceSerif4-BoldIt.otf` | `source-serif-4.005_Desktop/OTF/SourceSerif4-BoldIt.otf` | `ebb5394e1e11e09480619c9bb10f020aded9530833edcbdb735a4702ae6fa09e` |
| `SourceSerif4-It.otf` | `source-serif-4.005_Desktop/OTF/SourceSerif4-It.otf` | `f8062257f4693e438a8e317c9fe2b4393f0d4eed84d897edcbfd733c30a1c1a1` |
| `SourceSerif4-Regular.otf` | `source-serif-4.005_Desktop/OTF/SourceSerif4-Regular.otf` | `edf160d0d584deee8a3bb2c3371b2a7624ca63580fbe02c57c1f4c91e84d8787` |

## `ibm-plex-sans/`: IBM Plex Sans 1.3.6

- Archive: https://github.com/IBM/plex/releases/download/%40ibm/plex-sans%401.3.6/ibm-plex-sans.zip
- Archive SHA-256: `a52bd405930040a6bfdb5c8aff67f1b7205538999986e2186d8f8895ca6a5de1`
- Licence: SIL Open Font License 1.1 (`ibm-plex-sans/OFL.txt`)

| File | Path in the archive | SHA-256 |
|---|---|---|
| `IBMPlexSans-Bold.otf` | `ibm-plex-sans/fonts/complete/otf/IBMPlexSans-Bold.otf` | `ccc611754dfd57859d66e75cd530e3d23aa94bba1a6ce34913ee6d98818b4899` |
| `IBMPlexSans-BoldItalic.otf` | `ibm-plex-sans/fonts/complete/otf/IBMPlexSans-BoldItalic.otf` | `ca79a477072cd68cfd97977929a12b469b4db01f523a479da80202e3a80df2eb` |
| `IBMPlexSans-Italic.otf` | `ibm-plex-sans/fonts/complete/otf/IBMPlexSans-Italic.otf` | `d53c7dd829098aba22956eb51d502d5df459b3b241827fc6c05ecfa3c4578f35` |
| `IBMPlexSans-Regular.otf` | `ibm-plex-sans/fonts/complete/otf/IBMPlexSans-Regular.otf` | `ddbbb4cf24c2d4297cb9ba36dd00c27cea3e9065bfb1777809c49ae18809da93` |

## `ibm-plex-serif/`: IBM Plex Serif 2.0.0

- Archive: https://github.com/IBM/plex/releases/download/%40ibm/plex-serif%402.0.0/ibm-plex-serif.zip
- Archive SHA-256: `c006b095c47b919c6c8d78319e9e628745033f5db94507c1c9dfe4b35dd51f1e`
- Licence: SIL Open Font License 1.1 (`ibm-plex-serif/OFL.txt`)

| File | Path in the archive | SHA-256 |
|---|---|---|
| `IBMPlexSerif-Bold.otf` | `ibm-plex-serif/fonts/complete/otf/IBMPlexSerif-Bold.otf` | `d1f84bef08b08400c45db0bd937e6014953f2561e8f140ec7a747484d8b1e56c` |
| `IBMPlexSerif-BoldItalic.otf` | `ibm-plex-serif/fonts/complete/otf/IBMPlexSerif-BoldItalic.otf` | `977d902a36ad0ddd0e363241115a5da0ce807177b2a40d3430b870592583b7ca` |
| `IBMPlexSerif-Italic.otf` | `ibm-plex-serif/fonts/complete/otf/IBMPlexSerif-Italic.otf` | `cf47ee3d19497d67f73a20578a8ab915cbfc107b68c07197b8bf4e1f0af47df0` |
| `IBMPlexSerif-Regular.otf` | `ibm-plex-serif/fonts/complete/otf/IBMPlexSerif-Regular.otf` | `7c4b1adfb874ac4190cc8cb68c2dd282e7a73f8ac6c7822d98bd89b9a534633e` |

## `ibm-plex-mono/`: IBM Plex Mono 2.5.0

- Archive: https://github.com/IBM/plex/releases/download/%40ibm/plex-mono%402.5.0/ibm-plex-mono.zip
- Archive SHA-256: `6d23f01257663d8cc49a0d64c22ced630b79e0e2a0ac08a0da86e9a38bbc481c`
- Licence: SIL Open Font License 1.1 (`ibm-plex-mono/OFL.txt`)

| File | Path in the archive | SHA-256 |
|---|---|---|
| `IBMPlexMono-Bold.otf` | `ibm-plex-mono/fonts/complete/otf/IBMPlexMono-Bold.otf` | `27a69e26eb871f52431f45fef5e938acd45e752d9132faaf38aa4a045168b3b6` |
| `IBMPlexMono-Italic.otf` | `ibm-plex-mono/fonts/complete/otf/IBMPlexMono-Italic.otf` | `71a52792168111d6ed4263151fee8a2de652bd3623846ac14ad9d4234294d119` |
| `IBMPlexMono-Regular.otf` | `ibm-plex-mono/fonts/complete/otf/IBMPlexMono-Regular.otf` | `372fe8f8a459baef84ee346b0a478084e80c46bd299a0c27bcb0f3412f5a9d28` |

## `libertinus/`: Libertinus 7.051

- Archive: https://github.com/alerque/libertinus/releases/download/v7.051/Libertinus-7.051.zip
- Archive SHA-256: `4d9be29b5cb380c35af8ba967abcc752ad1e07be1f738a9789c33e0dd7478c92`
- Licence: SIL Open Font License 1.1 (`libertinus/OFL.txt`)

| File | Path in the archive | SHA-256 |
|---|---|---|
| `LibertinusMath-Regular.otf` | `Libertinus-7.051/static/OTF/LibertinusMath-Regular.otf` | `ded714b0d3808af527438ed7a85f16933133f66a12104c4a83db4cc248888011` |
| `LibertinusMono-Regular.otf` | `Libertinus-7.051/static/OTF/LibertinusMono-Regular.otf` | `c1872d14ecedecc5fbf069ebd778a242c5f20f2687c5443f3409ff0a3b945d0d` |
| `LibertinusSerif-Bold.otf` | `Libertinus-7.051/static/OTF/LibertinusSerif-Bold.otf` | `0264914210ed51b3231ebc92ce529e9f2e166ba9eebf0cd4a579558690a27b64` |
| `LibertinusSerif-BoldItalic.otf` | `Libertinus-7.051/static/OTF/LibertinusSerif-BoldItalic.otf` | `47a665259f09f554f5d133d7718cdad43ff462c6a6b2328f38023465e62d57ce` |
| `LibertinusSerif-Italic.otf` | `Libertinus-7.051/static/OTF/LibertinusSerif-Italic.otf` | `9a393d63d6e05f620d3dc0190dfd35a8ede58c0808cf0fc9de7fcb9c723e4c24` |
| `LibertinusSerif-Regular.otf` | `Libertinus-7.051/static/OTF/LibertinusSerif-Regular.otf` | `fcf06307a77367394fcb0ccb241e59eea70dba3d732be309647611224679c733` |

## `cmu/`: Computer Modern Unicode 0.7.0

The `article` theme's fonts: CMU Serif (roman, italic, bold, bold italic) and CMU
Typewriter Text (regular, italic), six of the 33 fonts of the release.

- Archive: https://mirrors.ctan.org/fonts/cm-unicode.zip (CTAN package `cm-unicode`)
- Archive SHA-256: `9631fe99640da97875755db86cbb85fe99bd06526b65f0c42b4df266e1091af0`
- Licence: SIL Open Font License 1.1 (`cmu/OFL.txt`, the archive's
  `cm-unicode/doc/OFL.txt`), as each file's name table also says

| File | Path in the archive | SHA-256 |
|---|---|---|
| `cmunbi.otf` | `cm-unicode/fonts/otf/cmunbi.otf` | `690cc3c1511a98e79f5bde8a58868405160da1b7d99f3482324c6a915b496b02` |
| `cmunbx.otf` | `cm-unicode/fonts/otf/cmunbx.otf` | `e956d496776533b0ca1b6e1acaeac896b81b81b908667cbf49840048ed16bd0c` |
| `cmunit.otf` | `cm-unicode/fonts/otf/cmunit.otf` | `140bf950cbf4addac395367990117c8e6f327526fef64bf1512928744cde0289` |
| `cmunrm.otf` | `cm-unicode/fonts/otf/cmunrm.otf` | `5089693f81ed5b83435be7167bf2f93c2608ce92fb3a7e13f6be238a733c38f2` |
| `cmunti.otf` | `cm-unicode/fonts/otf/cmunti.otf` | `fc38ce9ea06e49bda118a8be9f053791d043a547c248ae30c9e4fad956de3267` |
| `cmuntt.otf` | `cm-unicode/fonts/otf/cmuntt.otf` | `f4302554e94621459f33526dca714e7f9d537128b37556741568ae7115b252b5` |
