//! Image loading for MD → DOCX: path resolution, format conversion and the
//! inline drawing XML (SPEC §9).

use std::fs;
use std::io::Cursor;
use std::path::{Path, PathBuf};
use std::sync::atomic::{AtomicBool, Ordering};
use std::sync::{Arc, Mutex, PoisonError};

use base64::Engine;
use formwork_core::Warning;
use formwork_core::message::{self, Text};
use image::{ImageFormat, ImageReader};
use percent_encoding::percent_decode_str;
use quick_xml::events::Event;
use resvg::{tiny_skia, usvg};
use unicode_normalization::UnicodeNormalization;

use super::xml::esc;
use crate::markdown::is_remote;
use crate::package::REL_BASE;

/// EMUs per pixel at 96 DPI.
const EMU_PER_PIXEL: f64 = 9525.0;
/// EMUs per twip.
pub(crate) const EMU_PER_TWIP: u64 = 635;
/// Scale of the PNG fallback of an SVG, for a sharp print.
const SVG_FALLBACK_SCALE: f32 = 2.0;
/// Largest side of the PNG fallback, in pixels.
const SVG_FALLBACK_MAX: f32 = 4096.0;

/// The fonts Word ships inside its app on macOS (Calibri, Cambria…), which the readers of
/// a document made for Word have.
#[cfg(target_os = "macos")]
const WORD_FONTS: &str = "/Applications/Microsoft Word.app/Contents/Resources/DFonts";

/// System fonts for text inside SVG images and Mermaid diagrams: those of the OS and, on
/// macOS, those of Word (MER-03). The index keeps each face's names and style; a font file
/// is memory-mapped while it is read, never copied whole (FIX-25). Cached while in use and
/// droppable through [`crate::release_caches`] in long-lived hosts.
static FONTS: Mutex<Option<Arc<usvg::fontdb::Database>>> = Mutex::new(None);

/// Returns the cached system font database, indexing system fonts on demand.
pub(crate) fn system_fonts() -> Arc<usvg::fontdb::Database> {
    let mut guard = FONTS.lock().unwrap_or_else(PoisonError::into_inner);
    guard
        .get_or_insert_with(|| {
            let mut fonts = usvg::fontdb::Database::new();
            fonts.load_system_fonts();
            #[cfg(target_os = "macos")]
            fonts.load_fonts_dir(WORD_FONTS);
            Arc::new(fonts)
        })
        .clone()
}

/// The fonts usvg needs to read `svg`: the system fonts when it may show text, else none,
/// which spares indexing them for a drawing made of shapes only, such as an outlined
/// diagram. Text may come from a `text` element, an entity or a nested picture.
fn fonts_for(svg: &[u8]) -> Arc<usvg::fontdb::Database> {
    let holds = |needle: &[u8]| svg.windows(needle.len()).any(|w| w == needle);
    let text = [b"text".as_slice(), b"<!ENTITY", b"image"]
        .iter()
        .any(|needle| holds(needle));
    match text {
        true => system_fonts(),
        false => Arc::default(),
    }
}

/// Drops the cached system font database so long-lived hosts release its metadata when idle;
/// any in-flight render keeps its `Arc` until finished.
pub(crate) fn release_fonts() {
    *FONTS.lock().unwrap_or_else(PoisonError::into_inner) = None;
}

/// An image ready to embed.
#[derive(Debug, Clone, PartialEq)]
pub(crate) struct Picture {
    /// Raster bytes Word displays: the original PNG, JPEG, GIF or BMP, or a PNG.
    pub raster: Vec<u8>,
    /// File extension of `raster`.
    pub ext: &'static str,
    /// The SVG source, embedded next to its PNG fallback (IMG-04).
    pub svg: Option<Vec<u8>>,
    /// Native width in pixels.
    pub width: f64,
    /// Native height in pixels.
    pub height: f64,
}

/// Content type of an embedded image part with this extension.
pub(super) fn content_type(ext: &str) -> &'static str {
    match ext {
        "jpeg" => "image/jpeg",
        "gif" => "image/gif",
        "bmp" => "image/bmp",
        "svg" => "image/svg+xml",
        _ => "image/png",
    }
}

/// Loads the image `src` as written in Markdown. Remote, missing and
/// unsupported images give `None` and a warning (IMG-08, IMG-01, IMG-04).
pub(crate) fn load(src: &str, base_dir: &Path, warnings: &mut Vec<Warning>) -> Option<Picture> {
    let source = read_source(src, base_dir, warnings)?;
    convert_or_warn(src, source.bytes, source.svg_hint, warnings)
}

/// [`convert`] the bytes of the image `src`; a failure is warned about, not returned.
pub(crate) fn convert_or_warn(
    src: &str,
    bytes: Vec<u8>,
    svg_hint: bool,
    warnings: &mut Vec<Warning>,
) -> Option<Picture> {
    match convert(&short(src), bytes, svg_hint) {
        Ok(picture) => Some(picture),
        Err(text) => {
            warnings.push(Warning::new(text));
            None
        }
    }
}

/// The bytes of an image as written in Markdown.
pub(crate) struct Source {
    /// The bytes.
    pub bytes: Vec<u8>,
    /// Whether the name or MIME type says SVG.
    pub svg_hint: bool,
    /// The file they were read from, `None` for a `data:` URI.
    pub file: Option<PathBuf>,
}

/// Reads the image `src`: remote, missing and unreadable images give `None` and a warning
/// (IMG-08, IMG-01, IMG-04, IMG-10).
pub(crate) fn read_source(
    src: &str,
    base_dir: &Path,
    warnings: &mut Vec<Warning>,
) -> Option<Source> {
    if let Some(data) = src.strip_prefix("data:") {
        let decoded = decode_data_uri(data);
        if decoded.is_none() {
            warnings.push(Warning::new(message::img_04_bad_data_uri()));
        }
        return decoded.map(|(bytes, svg_hint)| Source {
            bytes,
            svg_hint,
            file: None,
        });
    }
    if is_remote(src) {
        warnings.push(Warning::new(message::img_08_remote_alt(src)));
        return None;
    }
    let svg_hint = normalize_path(src).to_lowercase().ends_with(".svg");
    let Some((file, case_changed)) = find_file(src, base_dir) else {
        warnings.push(Warning::new(message::img_01_not_found(src)));
        return None;
    };
    if case_changed {
        warnings.push(Warning::new(message::img_10_case(src, file.display())));
    }
    match fs::read(&file) {
        Ok(bytes) => Some(Source {
            bytes,
            svg_hint,
            file: Some(file),
        }),
        Err(e) => {
            warnings.push(Warning::new(message::img_01_unreadable(src, e)));
            None
        }
    }
}

/// The file a local image path of the Markdown names, from the Markdown's folder
/// `base_dir`, and whether it was found with a different case (IMG-01, ENC-04, IMG-10).
pub(crate) fn find_file(src: &str, base_dir: &Path) -> Option<(PathBuf, bool)> {
    let path = normalize_path(src);
    let (root, relative) = match path.strip_prefix('/') {
        Some(rest) => (Path::new("/"), rest),
        None => (base_dir, path.as_str()),
    };
    if let Some(file) = exact_file(root, relative) {
        return Some((file, false));
    }
    // Walk the real folder entries, so a case mismatch is caught even on a
    // case-insensitive file system (IMG-10). A path the walk cannot follow,
    // e.g. a Windows drive path, is tried as is.
    let walked = find_ignoring_case(root, relative);
    let direct = base_dir.join(&path);
    walked.or_else(|| direct.is_file().then_some((direct, false)))
}

/// The file `relative` from `root` when it exists and is written with the case and
/// normalization it has on disk, found without listing any folder: the path then equals
/// its canonical form. Anything else, such as a case mismatch on a case-insensitive file
/// system or a symlink, is left to [`find_ignoring_case`] (IMG-10, ENC-04).
fn exact_file(root: &Path, relative: &str) -> Option<PathBuf> {
    let file = root.join(relative);
    let real = file.canonicalize().ok()?;
    let mut expected = root.canonicalize().ok()?;
    for part in relative.split('/') {
        match part {
            "" | "." => {}
            ".." => {
                expected.pop();
            }
            _ => expected.push(part),
        }
    }
    (real == expected && real.is_file()).then_some(file)
}

/// Image path as a file path: percent-decoded, `/` separators, Unicode NFC (IMG-01, ENC-04).
fn normalize_path(src: &str) -> String {
    let decoded = percent_decode_str(src).decode_utf8_lossy();
    decoded.replace('\\', "/").nfc().collect()
}

/// Decodes the part of a `data:` URI after `data:`.
fn decode_data_uri(data: &str) -> Option<(Vec<u8>, bool)> {
    let (meta, payload) = data.split_once(',')?;
    let svg = meta.split(';').next() == Some("image/svg+xml");
    let bytes = if meta.ends_with(";base64") {
        let compact: String = payload.split_whitespace().collect();
        base64::engine::general_purpose::STANDARD
            .decode(compact)
            .ok()?
    } else {
        percent_decode_str(payload).collect()
    };
    Some((bytes, svg))
}

/// Walks `relative` from `base`, matching each name first exactly after NFC
/// normalization (ENC-04), then ignoring case (IMG-10). Returns the file and
/// whether a case-insensitive match was needed.
fn find_ignoring_case(base: &Path, relative: &str) -> Option<(PathBuf, bool)> {
    let fold = |s: &str| -> String { s.nfc().collect::<String>().to_lowercase() };
    let nfc = |s: &str| -> String { s.nfc().collect() };
    let mut current = base.to_path_buf();
    let mut case_changed = false;
    for part in relative.split('/') {
        match part {
            "" | "." => continue,
            ".." => {
                current.push("..");
                continue;
            }
            _ => {}
        }
        let names: Vec<(String, PathBuf)> = fs::read_dir(&current)
            .ok()?
            .filter_map(Result::ok)
            .map(|entry| {
                (
                    entry.file_name().to_string_lossy().into_owned(),
                    entry.path(),
                )
            })
            .collect();
        let exact = names.iter().find(|(name, _)| nfc(name) == part);
        let next = match exact {
            Some((_, path)) => path.clone(),
            None => {
                let folded = fold(part);
                case_changed = true;
                names
                    .iter()
                    .find(|(name, _)| fold(name) == folded)?
                    .1
                    .clone()
            }
        };
        current = next;
    }
    current.is_file().then_some((current, case_changed))
}

/// Turns image bytes into something Word shows: PNG, JPEG, GIF and BMP as is,
/// WebP and TIFF as PNG, SVG with a PNG fallback. A failure is the IMG-04 warning
/// naming the image `src`.
pub(crate) fn convert(src: &str, bytes: Vec<u8>, svg_hint: bool) -> Result<Picture, Text> {
    let undecodable = |e: image::ImageError| message::img_04_undecodable(src, e);
    match image::guess_format(&bytes) {
        Ok(
            format @ (ImageFormat::Png | ImageFormat::Jpeg | ImageFormat::Gif | ImageFormat::Bmp),
        ) => {
            let (width, height) = ImageReader::with_format(Cursor::new(&bytes), format)
                .into_dimensions()
                .map_err(undecodable)?;
            Ok(Picture {
                ext: match format {
                    ImageFormat::Jpeg => "jpeg",
                    ImageFormat::Gif => "gif",
                    ImageFormat::Bmp => "bmp",
                    _ => "png",
                },
                raster: bytes,
                svg: None,
                width: f64::from(width),
                height: f64::from(height),
            })
        }
        Ok(format @ (ImageFormat::WebP | ImageFormat::Tiff)) => {
            let image = image::load_from_memory_with_format(&bytes, format).map_err(undecodable)?;
            let mut png = Vec::new();
            image
                .write_to(&mut Cursor::new(&mut png), ImageFormat::Png)
                .map_err(undecodable)?;
            Ok(Picture {
                raster: png,
                ext: "png",
                svg: None,
                width: f64::from(image.width()),
                height: f64::from(image.height()),
            })
        }
        Ok(format) => Err(message::img_04_format(src, format!("{format:?}"))),
        Err(_) if svg_hint || looks_like_svg(&bytes) => render_svg(src, bytes),
        Err(_) => Err(message::img_04_unknown_format(src)),
    }
}

/// Whether `bytes` are an SVG rather than a raster format: no raster signature, and a
/// `.svg` name or MIME type (`svg_hint`) or an `<svg` tag.
pub(crate) fn is_svg(bytes: &[u8], svg_hint: bool) -> bool {
    image::guess_format(bytes).is_err() && (svg_hint || looks_like_svg(bytes))
}

fn looks_like_svg(bytes: &[u8]) -> bool {
    let head = String::from_utf8_lossy(&bytes[..bytes.len().min(1024)]);
    head.contains("<svg")
}

/// An SVG with its PNG fallback, rendered at its native size. A failure is the IMG-04
/// warning naming the image `src`.
pub(crate) fn render_svg(src: &str, svg: Vec<u8>) -> Result<Picture, Text> {
    let options = usvg::Options {
        fontdb: fonts_for(&svg),
        ..usvg::Options::default()
    };
    let tree =
        usvg::Tree::from_data(&svg, &options).map_err(|e| message::img_04_invalid_svg(src, e))?;
    let size = tree.size();
    let scale = SVG_FALLBACK_SCALE.min(SVG_FALLBACK_MAX / size.width().max(size.height()));
    let width = (size.width() * scale).ceil().max(1.0) as u32;
    let height = (size.height() * scale).ceil().max(1.0) as u32;
    let mut pixmap =
        tiny_skia::Pixmap::new(width, height).ok_or_else(|| message::img_04_svg_size(src))?;
    resvg::render(
        &tree,
        tiny_skia::Transform::from_scale(scale, scale),
        &mut pixmap.as_mut(),
    );
    let raster = pixmap
        .encode_png()
        .map_err(|e| message::img_04_undecodable(src, e))?;
    Ok(Picture {
        raster,
        ext: "png",
        svg: Some(svg),
        width: f64::from(size.width()),
        height: f64::from(size.height()),
    })
}

/// The SVG `svg` of the image `src`, redrawn for a reader that opens no file, such as the
/// theme PDF's engine: its linked pictures are embedded and its text becomes outlines
/// drawn with the system fonts. A linked picture is read only inside `folder`, the SVG's
/// own folder ([`linked_picture`]). Also says whether a linked picture was left out, or a
/// nested SVG, linked or held as `data:`, lost its own links, and gives the native size
/// from the same parse, with nothing rasterized (IMG-04). An SVG usvg cannot read is the
/// IMG-04 warning naming `src`.
pub(crate) fn self_contained_svg(
    src: &str,
    svg: &[u8],
    folder: Option<&Path>,
) -> Result<Redrawn, Text> {
    let dropped = Arc::new(AtomicBool::new(false));
    let seen = Arc::clone(&dropped);
    let seen_nested = Arc::clone(&dropped);
    let folder = folder.and_then(|folder| folder.canonicalize().ok());
    let options = usvg::Options {
        fontdb: fonts_for(svg),
        image_href_resolver: usvg::ImageHrefResolver {
            // A `data:` SVG inside the SVG is drawn without its own links too (N10).
            resolve_data: Box::new(move |mime, data, options| {
                if looks_like_svg(&data) && own_links(&data) > 0 {
                    seen_nested.store(true, Ordering::Relaxed);
                }
                (usvg::ImageHrefResolver::default_data_resolver())(mime, data, options)
            }),
            resolve_string: Box::new(move |href, options| {
                let (image, complete) = linked_picture(href, folder.as_deref(), options);
                if image.is_none() || !complete {
                    seen.store(true, Ordering::Relaxed);
                }
                image
            }),
        },
        ..usvg::Options::default()
    };
    let tree =
        usvg::Tree::from_data(svg, &options).map_err(|e| message::img_04_invalid_svg(src, e))?;
    let written = tree.to_string(&usvg::WriteOptions::default());
    let size = tree.size();
    Ok(Redrawn {
        svg: written.into_bytes(),
        dropped: dropped.load(Ordering::Relaxed),
        width: f64::from(size.width()),
        height: f64::from(size.height()),
    })
}

/// An SVG redrawn self-contained ([`self_contained_svg`]).
pub(crate) struct Redrawn {
    /// The new SVG.
    pub svg: Vec<u8>,
    /// Whether a linked picture was left out or lost its own links.
    pub dropped: bool,
    /// Native width in pixels.
    pub width: f64,
    /// Native height in pixels.
    pub height: f64,
}

/// The picture an SVG links to with `href`, read only when it is a relative path to a
/// file inside `folder` (canonical), so that an SVG cannot pull another file of the disk
/// into the output: no absolute path, no URL scheme, no `..` leading out of the folder,
/// no link leading out. A linked SVG is drawn without its own links, which usvg never
/// reads; the second value is false when it had some.
fn linked_picture(
    href: &str,
    folder: Option<&Path>,
    options: &usvg::Options,
) -> (Option<usvg::ImageKind>, bool) {
    let has_scheme = href
        .split_once(':')
        .is_some_and(|(scheme, _)| !scheme.contains(['/', '\\']));
    let relative = Path::new(href);
    if has_scheme || href.starts_with(['/', '\\']) || relative.is_absolute() {
        return (None, true);
    }
    let inside = folder.and_then(|folder| {
        let file = folder.join(relative).canonicalize().ok()?;
        (file.starts_with(folder) && file.is_file()).then_some(file)
    });
    let Some(data) = inside.and_then(|file| fs::read(file).ok()) else {
        return (None, true);
    };
    let svg = looks_like_svg(&data);
    let complete = !svg || own_links(&data) == 0;
    let mime = if svg { "image/svg+xml" } else { "text/plain" };
    let resolve = usvg::ImageHrefResolver::default_data_resolver();
    (resolve(mime, Arc::new(data), options), complete)
}

/// How many pictures an SVG links to by path rather than holding as `data:`.
fn own_links(svg: &[u8]) -> usize {
    let text = String::from_utf8_lossy(svg);
    let images = text.matches("<image").count();
    let embedded = text.matches("href=\"data:").count() + text.matches("href='data:").count();
    images.saturating_sub(embedded)
}

/// The native size in pixels, width then height, of an image as embedded. `None` when it
/// cannot be told, as for a metafile, or takes the system fonts, as for an SVG whose root
/// gives no size. Nothing is drawn, and nothing but the root of an SVG is read.
pub(crate) fn native_size(bytes: &[u8]) -> Option<(f64, f64)> {
    if let Ok(format) = image::guess_format(bytes) {
        let reader = ImageReader::with_format(Cursor::new(bytes), format);
        let (width, height) = reader.into_dimensions().ok()?;
        return Some((f64::from(width), f64::from(height)));
    }
    let mut reader = quick_xml::Reader::from_reader(bytes);
    let root = loop {
        match reader.read_event().ok()? {
            Event::Start(root) | Event::Empty(root) => break root,
            Event::Eof => return None,
            _ => {}
        }
    };
    let root = format!("<{}/>", &*root);
    let root = usvg::roxmltree::Document::parse(&root).ok()?;
    if !gives_size(root.root_element()) {
        return None;
    }
    let tree = usvg::Tree::from_xmltree(&root, &usvg::Options::default()).ok()?;
    Some((
        f64::from(tree.size().width()),
        f64::from(tree.size().height()),
    ))
}

/// Whether the `root` of an SVG gives its size, by a view box or by a width and a height
/// that are no share of one. Another SVG is sized by what it draws.
fn gives_size(root: usvg::roxmltree::Node) -> bool {
    let positive = |text: &str| text.parse::<f32>().is_ok_and(|value| value > 0.0);
    let length = |name| {
        root.attribute(name).is_some_and(|value| {
            positive(
                value
                    .trim()
                    .trim_end_matches(|c: char| c.is_ascii_alphabetic()),
            )
        })
    };
    let view_box = root.attribute("viewBox").is_some_and(|value| {
        let numbers: Vec<&str> = value
            .split(|c: char| c == ',' || c.is_whitespace())
            .filter(|number| !number.is_empty())
            .collect();
        matches!(numbers[..], [_, _, width, height] if positive(width) && positive(height))
    });
    view_box || (length("width") && length("height"))
}

/// The widest a picture may be in `room` twips, in EMUs: the `share` percent of it that
/// `images.max_width` allows (LAY-13), all of it by default (IMG-02).
pub(crate) fn max_width(room: u32, share: u8) -> u64 {
    u64::from(room) * EMU_PER_TWIP * u64::from(share) / 100
}

/// Size in EMUs and the scale applied to a picture of the size `native` in pixels: native
/// size at 96 DPI, scaled down to fit `max_width` and `max_height` (IMG-02, MER-01).
pub(crate) fn extent(native: (f64, f64), max_width: u64, max_height: u64) -> ((u64, u64), f64) {
    let width = native.0 * EMU_PER_PIXEL;
    let height = native.1 * EMU_PER_PIXEL;
    let scale = (max_width as f64 / width)
        .min(max_height as f64 / height)
        .min(1.0);
    (
        (
            (width * scale).round() as u64,
            (height * scale).round() as u64,
        ),
        scale,
    )
}

/// What an inline picture shows and where its parts are.
pub(super) struct Drawing<'a> {
    /// Relationship id of the raster image.
    pub raster_rid: &'a str,
    /// Relationship id of the SVG image, if any.
    pub svg_rid: Option<&'a str>,
    /// Width and height in EMUs.
    pub extent: (u64, u64),
    /// Unique drawing id in the document.
    pub id: u32,
    /// Alt text (IMG-05).
    pub alt: &'a str,
    /// Title (IMG-05).
    pub title: Option<&'a str>,
}

impl Drawing<'_> {
    /// The `w:drawing` element of an inline picture; alt text and title go into `docPr` (IMG-05).
    pub(super) fn xml(&self) -> String {
        let (cx, cy) = self.extent;
        let id = self.id;
        let title = self
            .title
            .map(|t| format!(r#" title="{}""#, esc(t)))
            .unwrap_or_default();
        let svg = self
            .svg_rid
            .map(|rid| {
                format!(
                    r#"<a:extLst><a:ext uri="{{96DAC541-7B7A-43D3-8B79-37D633B846F1}}"><asvg:svgBlip xmlns:asvg="http://schemas.microsoft.com/office/drawing/2016/SVG/main" r:embed="{rid}"/></a:ext></a:extLst>"#
                )
            })
            .unwrap_or_default();
        format!(
            concat!(
                r#"<w:drawing><wp:inline distT="0" distB="0" distL="0" distR="0" xmlns:wp="http://schemas.openxmlformats.org/drawingml/2006/wordprocessingDrawing">"#,
                r#"<wp:extent cx="{cx}" cy="{cy}"/><wp:effectExtent l="0" t="0" r="0" b="0"/>"#,
                r#"<wp:docPr id="{id}" name="Picture {id}" descr="{alt}"{title}/>"#,
                r#"<wp:cNvGraphicFramePr><a:graphicFrameLocks xmlns:a="http://schemas.openxmlformats.org/drawingml/2006/main" noChangeAspect="1"/></wp:cNvGraphicFramePr>"#,
                r#"<a:graphic xmlns:a="http://schemas.openxmlformats.org/drawingml/2006/main"><a:graphicData uri="http://schemas.openxmlformats.org/drawingml/2006/picture">"#,
                r#"<pic:pic xmlns:pic="http://schemas.openxmlformats.org/drawingml/2006/picture"><pic:nvPicPr><pic:cNvPr id="0" name="Picture {id}"/><pic:cNvPicPr/></pic:nvPicPr>"#,
                r#"<pic:blipFill><a:blip r:embed="{rid}" xmlns:r="{r}">{svg}</a:blip><a:stretch><a:fillRect/></a:stretch></pic:blipFill>"#,
                r#"<pic:spPr><a:xfrm><a:off x="0" y="0"/><a:ext cx="{cx}" cy="{cy}"/></a:xfrm><a:prstGeom prst="rect"><a:avLst/></a:prstGeom></pic:spPr>"#,
                r#"</pic:pic></a:graphicData></a:graphic></wp:inline></w:drawing>"#,
            ),
            cx = cx,
            cy = cy,
            id = id,
            alt = esc(self.alt),
            title = title,
            rid = self.raster_rid,
            r = REL_BASE,
            svg = svg,
        )
    }
}

/// `src` shortened for messages, so a long `data:` URI stays readable.
fn short(src: &str) -> String {
    match src.char_indices().nth(60) {
        Some((i, _)) => format!("{}…", &src[..i]),
        None => src.to_owned(),
    }
}
