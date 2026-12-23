//! The fonts shipped with Formwork for its theme outputs, built into the `formwork` CLI
//! once: the Typst PDF engine loads them, and the web page's font helper embeds the faces
//! a page shows. Only the CLI links this crate.
//! They are the files of `assets/fonts`, under the SIL Open Font License
//! (`assets/fonts/SOURCES.md`).

/// The font files, each one face: OpenType or TrueType. A `static`, so that a binary
/// holds them once.
pub static SHIPPED: [&[u8]; 32] = [
    include_bytes!("../../../assets/fonts/cmu/cmunbi.otf"),
    include_bytes!("../../../assets/fonts/cmu/cmunbx.otf"),
    include_bytes!("../../../assets/fonts/cmu/cmunit.otf"),
    include_bytes!("../../../assets/fonts/cmu/cmunrm.otf"),
    include_bytes!("../../../assets/fonts/cmu/cmunti.otf"),
    include_bytes!("../../../assets/fonts/cmu/cmuntt.otf"),
    include_bytes!("../../../assets/fonts/ibm-plex-mono/IBMPlexMono-Bold.otf"),
    include_bytes!("../../../assets/fonts/ibm-plex-mono/IBMPlexMono-Italic.otf"),
    include_bytes!("../../../assets/fonts/ibm-plex-mono/IBMPlexMono-Regular.otf"),
    include_bytes!("../../../assets/fonts/ibm-plex-sans/IBMPlexSans-Bold.otf"),
    include_bytes!("../../../assets/fonts/ibm-plex-sans/IBMPlexSans-BoldItalic.otf"),
    include_bytes!("../../../assets/fonts/ibm-plex-sans/IBMPlexSans-Italic.otf"),
    include_bytes!("../../../assets/fonts/ibm-plex-sans/IBMPlexSans-Regular.otf"),
    include_bytes!("../../../assets/fonts/ibm-plex-serif/IBMPlexSerif-Bold.otf"),
    include_bytes!("../../../assets/fonts/ibm-plex-serif/IBMPlexSerif-BoldItalic.otf"),
    include_bytes!("../../../assets/fonts/ibm-plex-serif/IBMPlexSerif-Italic.otf"),
    include_bytes!("../../../assets/fonts/ibm-plex-serif/IBMPlexSerif-Regular.otf"),
    include_bytes!("../../../assets/fonts/inter/Inter-Bold.ttf"),
    include_bytes!("../../../assets/fonts/inter/Inter-BoldItalic.ttf"),
    include_bytes!("../../../assets/fonts/inter/Inter-Italic.ttf"),
    include_bytes!("../../../assets/fonts/inter/Inter-Regular.ttf"),
    include_bytes!("../../../assets/fonts/inter/Inter-SemiBold.ttf"),
    include_bytes!("../../../assets/fonts/libertinus/LibertinusMath-Regular.otf"),
    include_bytes!("../../../assets/fonts/libertinus/LibertinusMono-Regular.otf"),
    include_bytes!("../../../assets/fonts/libertinus/LibertinusSerif-Bold.otf"),
    include_bytes!("../../../assets/fonts/libertinus/LibertinusSerif-BoldItalic.otf"),
    include_bytes!("../../../assets/fonts/libertinus/LibertinusSerif-Italic.otf"),
    include_bytes!("../../../assets/fonts/libertinus/LibertinusSerif-Regular.otf"),
    include_bytes!("../../../assets/fonts/source-serif-4/SourceSerif4-Bold.otf"),
    include_bytes!("../../../assets/fonts/source-serif-4/SourceSerif4-BoldIt.otf"),
    include_bytes!("../../../assets/fonts/source-serif-4/SourceSerif4-It.otf"),
    include_bytes!("../../../assets/fonts/source-serif-4/SourceSerif4-Regular.otf"),
];
