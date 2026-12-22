//! Pictures, Mermaid diagrams and their captions.

use formwork_core::diagram::{DiagramRenderer, DiagramResult};
use formwork_core::message::Language;
use formwork_core::metadata::{ImageEntry, MermaidEntry};
use formwork_core::{Error, message};

use super::image::{Drawing, EMU_PER_TWIP, Picture};
use super::styles::StyleKey;
use super::table::jc_name;
use super::toc::field_runs;
use super::xml::{ParaProps, RunProps, run, text_run};
use super::{CAPTION_BOOKMARK, Ctx, Part, Writer, image};
use crate::diagram;
use crate::model::{Block, Inline};
use crate::package::sha256_hex;
use crate::template::page_numbers::jc_value;

const REL_IMAGE: &str = "http://schemas.openxmlformats.org/officeDocument/2006/relationships/image";

/// Room left under a diagram as tall as the text, for the spacing of its paragraph: 1 cm.
const DIAGRAM_SPACING: u32 = 567;

/// A picture placed in the document.
struct Placed {
    /// Its `w:drawing` element.
    xml: String,
    /// The hash of its part: the SVG when it has one (IMG-04).
    hash: String,
    /// The scale its native size was drawn at, 1 or less.
    scale: f64,
}

/// A picture read once for all its uses, with the hash of its part (IMG-07). Its
/// bytes move into the package when it is first embedded.
pub(super) struct Media {
    picture: Picture,
    /// The hash of its part: the SVG when it has one (IMG-04).
    hash: String,
}

impl Media {
    fn new(picture: Picture) -> Self {
        let hash = sha256_hex(picture.svg.as_deref().unwrap_or(&picture.raster));
        Self { picture, hash }
    }
}

impl<'a> Writer<'a> {
    /// Draws the Mermaid diagrams of `blocks` with one call to `renderer`, their text in
    /// the template's body font, unless `mermaid: false` (MER-01, MER-03).
    pub(super) fn draw_diagrams(
        &mut self,
        blocks: &[Block],
        renderer: &dyn DiagramRenderer,
    ) -> Result<(), Error> {
        if !diagram::enabled(&self.profile.options) {
            return Ok(());
        }
        let sources = diagram::sources(blocks);
        if sources.is_empty() {
            return Ok(());
        }
        let font = diagram::font(self.package, self.profile)?;
        self.warnings.extend(font.warnings);
        self.diagrams = diagram::draw(&sources, renderer, &font.value);
        Ok(())
    }

    /// An inline picture, read once and embedded once per part (IMG-07). An image that
    /// cannot be embedded leaves its alt text.
    pub(super) fn image(
        &mut self,
        src: &str,
        alt: &str,
        title: Option<&str>,
        props: &RunProps,
        ctx: Ctx,
    ) -> Result<String, Error> {
        let loaded = match self.pictures.remove(src) {
            Some(media) => Some(media),
            None => image::load(src, self.base_dir, &mut self.warnings).map(Media::new),
        };
        let Some(mut media) = loaded else {
            return Ok(text_run(props, alt));
        };
        let placed = self.picture(&mut media, alt, title, u64::MAX, ctx);
        self.pictures.insert(src.to_owned(), media);
        let placed = placed?;
        if self.image_hashes.insert(placed.hash.clone()) {
            self.image_entries.push(ImageEntry {
                hash: placed.hash,
                path: src.to_owned(),
                alt: alt.to_owned(),
            });
        }
        Ok(run(props, &placed.xml))
    }

    /// A Mermaid fence: a picture of its diagram in its own paragraph, recorded for the way
    /// back, or its code with a warning when the diagram was not drawn (MER-01, MER-02).
    pub(super) fn diagram(
        &mut self,
        out: &mut String,
        source: &str,
        ctx: Ctx,
    ) -> Result<(), Error> {
        self.diagrams_seen += 1;
        let number = self.diagrams_seen;
        let (notes, drawn) = match self.diagrams.get_mut(source) {
            Some(DiagramResult::Svg { svg, notes }) => {
                let media = match self.diagram_media.remove(source) {
                    Some(media) => Ok(media),
                    // Rasterized once: the cache keeps the picture from now on.
                    None => {
                        image::render_svg(&format!("Mermaid diagram {number}"), std::mem::take(svg))
                            .map(Media::new)
                            .map_err(|text| text.render(Language::En))
                    }
                };
                (notes.clone(), media)
            }
            Some(DiagramResult::Refused(reason)) => (Vec::new(), Err(reason.clone())),
            None => (Vec::new(), Err("not drawn".to_owned())),
        };
        for text in notes {
            self.warn(diagram::note(number, source, &text));
        }
        let drawn = drawn.map_err(|reason| {
            // Its next fences give the same reason.
            self.diagrams
                .insert(source.to_owned(), DiagramResult::Refused(reason.clone()));
            diagram::refusal(number, source, &reason)
        });
        let mut media = match drawn {
            Ok(media) => media,
            Err(text) => {
                self.warn(text);
                return self.code_block(out, Some(diagram::LANGUAGE), true, source, ctx);
            }
        };
        let (alt, title) = diagram::alt_and_title(source, self.lang);
        let max_height = u64::from(self.text_height.saturating_sub(DIAGRAM_SPACING)) * EMU_PER_TWIP;
        let placed = self.picture(&mut media, &alt, title.as_deref(), max_height, ctx);
        self.diagram_media.insert(source.to_owned(), media);
        let placed = placed?;
        if let Some(text) = diagram::small_text(number, source, placed.scale) {
            self.warn(text);
        }
        self.mermaid.push(MermaidEntry {
            source: source.to_owned(),
            hash: placed.hash,
        });
        let runs = run(&RunProps::default(), &placed.xml);
        self.picture_paragraph(out, ctx, &runs, title.as_deref())
    }

    /// A paragraph that holds a picture and nothing else, in the style of `ctx`, with the
    /// alignment `images.align` asks for unless its style already gives it (LAY-14, LAY-05).
    /// With `images.captions`, a picture of the main part with a `title` keeps with the
    /// caption written under it (LAY-19).
    pub(super) fn picture_paragraph(
        &mut self,
        out: &mut String,
        ctx: Ctx,
        runs: &str,
        title: Option<&str>,
    ) -> Result<(), Error> {
        let caption = title
            .map(str::trim)
            .filter(|title| self.layout.captions && ctx.part == Part::Main && !title.is_empty());
        let style = self.role(ctx.role)?;
        let props = ParaProps {
            indent: ctx.indent_for(ctx.role),
            align: self.image_alignment(&style)?,
            keep_next: caption.is_some(),
            ..ParaProps::styled(&style)
        };
        self.paragraph(out, &props, runs);
        match caption {
            Some(title) => self.caption(out, ctx, title),
            None => Ok(()),
        }
    }

    /// The `w:jc` a paragraph in the style `style` needs for `images.align`: none when the
    /// rule is unset or the style already gives it (LAY-14, LAY-05).
    fn image_alignment(&mut self, style: &str) -> Result<Option<&'static str>, Error> {
        let Some(wanted) = self.layout.image_align else {
            return Ok(None);
        };
        let wanted = jc_value(wanted);
        let added = self.styles.added();
        let styles = match &mut self.read_styles {
            Some((at, styles)) if *at == added => styles,
            slot => {
                let styles = crate::read::Styles::read(self.package, self.profile)?;
                &slot.insert((added, styles)).1
            }
        };
        let given = styles
            .paragraph_property(Some(style), "w:jc")
            .and_then(|(jc, _)| jc.attr("w:val"));
        Ok((jc_name(given) != wanted).then_some(wanted))
    }

    /// The caption under a picture whose title is `title` (LAY-19): `Label n: title` in
    /// the caption style, added when the template lacks it (TPL-15), with `n` a `SEQ`
    /// field, the title typeset (TYP-01), in a hidden bookmark named after `n`. The label
    /// is the variant language's, else `Figure` with one warning per document.
    fn caption(&mut self, out: &mut String, ctx: Ctx, title: &str) -> Result<(), Error> {
        self.captions += 1;
        let number = self.captions.to_string();
        let label = caption_label(self.lang).unwrap_or_else(|| {
            if self.captions == 1 {
                self.warn(message::lay_19_label(self.lang));
            }
            "Figure"
        });
        // The colon is typeset with the title, as in `1 : Titre` in French.
        let plain = format!("{number}: {title}");
        let typeset = self.typography.map(|t| t.text(&plain, true));
        let rest = typeset
            .as_deref()
            .unwrap_or(&plain)
            .strip_prefix(number.as_str())
            .map_or_else(|| format!(": {title}"), str::to_owned);
        let (open, close) = field_runs(&format!("SEQ {label} \\* ARABIC"), "");
        let text = |text: &str| text_run(&RunProps::default(), text);
        let runs = format!(
            "{}{open}{}{close}{}",
            text(&format!("{label} ")),
            text(&number),
            text(&rest)
        );
        let style = self.style(StyleKey::Caption)?;
        let props = ParaProps {
            indent: ctx.indent_for(ctx.role),
            align: self.image_alignment(&style)?,
            ..ParaProps::styled(&style)
        };
        let start = out.len();
        self.paragraph(out, &props, &runs);
        self.wrap_in_bookmark(out, start, &format!("{CAPTION_BOOKMARK}{number}"));
        Ok(())
    }

    /// Embeds the picture of `media` once per part (IMG-07) and gives its drawing, at its
    /// native size capped to the text width left in `ctx` and to `max_height` EMUs (IMG-02).
    /// Its bytes move into the package on its first embedding.
    fn picture(
        &mut self,
        media: &mut Media,
        alt: &str,
        title: Option<&str>,
        max_height: u64,
        ctx: Ctx,
    ) -> Result<Placed, Error> {
        let hash = media.hash.clone();
        let native = (media.picture.width, media.picture.height);
        let picture = &mut media.picture;
        let key = (ctx.part, hash.clone());
        let (raster_rid, svg_rid) = match self.images.get(&key) {
            Some(rids) => rids.clone(),
            None => {
                let stem = format!("word/media/formwork-{}", &hash[..16]);
                let raster_name = format!("{stem}.{}", picture.ext);
                let raster = std::mem::take(&mut picture.raster);
                let raster_rid = self.embed(ctx.part, &raster_name, raster)?;
                let svg_rid = match picture.svg.as_mut().map(std::mem::take) {
                    Some(svg) => Some(self.embed(ctx.part, &format!("{stem}.svg"), svg)?),
                    None => None,
                };
                self.images
                    .insert(key, (raster_rid.clone(), svg_rid.clone()));
                (raster_rid, svg_rid)
            }
        };
        let room = self.text_width.saturating_sub(ctx.indent());
        let max_width = image::max_width(room, self.layout.image_max_width);
        let id = self.next_drawing_id;
        self.next_drawing_id += 1;
        let (extent, scale) = image::extent(native, max_width, max_height);
        if let Some(widest) = &mut self.cell_picture {
            let width = u32::try_from(extent.0 / EMU_PER_TWIP).unwrap_or(u32::MAX);
            *widest = (*widest).max(width);
        }
        let drawing = Drawing {
            raster_rid: &raster_rid,
            svg_rid: svg_rid.as_deref(),
            extent,
            id,
            alt,
            title,
        };
        Ok(Placed {
            xml: drawing.xml(),
            hash,
            scale,
        })
    }

    /// Adds the media part `name` with `data`, or links to it when another part already
    /// embedded it. Returns the relationship id.
    fn embed(&mut self, part: Part, name: &str, data: Vec<u8>) -> Result<String, Error> {
        let source = self.part_name(part);
        if self.package.part(name).is_some() {
            return self.package.link_part(&source, REL_IMAGE, name);
        }
        let ext = name.rsplit('.').next().unwrap_or_default();
        self.package
            .add_part(name, image::content_type(ext), &source, REL_IMAGE, data)
    }
}

/// Whether `content` is a picture and nothing else but spaces, and the picture is
/// embedded in `runs` (not left as its alt text): a *picture paragraph* (LAY-14).
pub(super) fn is_picture_paragraph(content: &[Inline], runs: &str) -> bool {
    let mut pictures = 0;
    for inline in content {
        match inline {
            Inline::Image { .. } => pictures += 1,
            Inline::Text(text) if text.trim().is_empty() => {}
            _ => return false,
        }
    }
    pictures == 1 && runs.contains("<w:drawing>")
}

/// The title of the picture of a picture paragraph's `content` (IMG-05).
pub(super) fn picture_title(content: &[Inline]) -> Option<&str> {
    content.iter().find_map(|inline| match inline {
        Inline::Image { title, .. } => title.as_deref(),
        _ => None,
    })
}

/// The caption label of the language `lang` (LAY-19); `None` for a language without one.
fn caption_label(lang: &str) -> Option<&'static str> {
    let primary = lang.split(['-', '_']).next().unwrap_or_default();
    match primary.to_ascii_lowercase().as_str() {
        "en" | "fr" => Some("Figure"),
        "de" => Some("Abbildung"),
        "es" | "it" | "pt" => Some("Figura"),
        "nl" => Some("Figuur"),
        _ => None,
    }
}
