//! Inline content: runs, equations, links and footnotes.

use formwork_core::metadata::Equation;
use formwork_core::profile::StyleRole;
use formwork_core::{Error, message};
use percent_encoding::percent_decode_str;

use super::container::starts_with_text;
use super::styles::StyleKey;
use super::walk::blocks_text;
use super::xml::{RunProps, element, esc, first_attr, push_text_run, run, text_run};
use super::{Ctx, MATH_BOOKMARK, Part, Writer};
use crate::markdown::is_relative_md_link;
use crate::math;
use crate::math::Display;
use crate::model::{Block, Inline};
use crate::package::{REL_BASE, REL_STYLES, max_attr_value};

const REL_HYPERLINK: &str =
    "http://schemas.openxmlformats.org/officeDocument/2006/relationships/hyperlink";

const REL_FOOTNOTES: &str =
    "http://schemas.openxmlformats.org/officeDocument/2006/relationships/footnotes";

const FOOTNOTES_PART: &str = "word/footnotes.xml";

const FOOTNOTES_CONTENT_TYPE: &str =
    "application/vnd.openxmlformats-officedocument.wordprocessingml.footnotes+xml";

/// A new footnotes part: the separator footnotes Word expects, then nothing.
const FOOTNOTES_XML: &str = concat!(
    r#"<?xml version="1.0" encoding="UTF-8" standalone="yes"?>"#,
    r#"<w:footnotes xmlns:w="http://schemas.openxmlformats.org/wordprocessingml/2006/main">"#,
    r#"<w:footnote w:type="separator" w:id="-1"><w:p><w:pPr><w:spacing w:after="0" w:line="240" w:lineRule="auto"/></w:pPr><w:r><w:separator/></w:r></w:p></w:footnote>"#,
    r#"<w:footnote w:type="continuationSeparator" w:id="0"><w:p><w:pPr><w:spacing w:after="0" w:line="240" w:lineRule="auto"/></w:pPr><w:r><w:continuationSeparator/></w:r></w:p></w:footnote>"#,
    r#"</w:footnotes>"#,
);

/// The footnotes part and the next free footnote id.
pub(super) struct Footnotes {
    pub(super) part: String,
    next_id: u32,
}

impl<'a> Writer<'a> {
    pub(super) fn inlines(
        &mut self,
        inlines: &[Inline],
        props: &RunProps,
        ctx: Ctx,
    ) -> Result<String, Error> {
        let mut out = String::new();
        for inline in inlines {
            self.inline(&mut out, inline, props, ctx)?;
        }
        Ok(out)
    }

    /// Writes one inline; nested formatting adds to `props`, so runs come out flat (INL-01).
    fn inline(
        &mut self,
        out: &mut String,
        inline: &Inline,
        props: &RunProps,
        ctx: Ctx,
    ) -> Result<(), Error> {
        let nested = |change: fn(&mut RunProps)| {
            let mut props = props.clone();
            change(&mut props);
            props
        };
        match inline {
            Inline::Text(text) => push_text_run(out, props, text),
            Inline::Emphasis(content) => {
                *out += &self.inlines(content, &nested(|p| p.italic = true), ctx)?;
            }
            Inline::Strong(content) => {
                *out += &self.inlines(content, &nested(|p| p.bold = true), ctx)?;
            }
            Inline::Strikethrough(content) => {
                *out += &self.inlines(content, &nested(|p| p.strike = true), ctx)?;
            }
            Inline::Underline(content) => {
                *out += &self.inlines(content, &nested(|p| p.underline = true), ctx)?;
            }
            Inline::Subscript(content) => {
                let props = nested(|p| p.vert_align = Some("subscript"));
                *out += &self.inlines(content, &props, ctx)?;
            }
            Inline::Superscript(content) => {
                let props = nested(|p| p.vert_align = Some("superscript"));
                *out += &self.inlines(content, &props, ctx)?;
            }
            Inline::Code(code) => *out += &self.code_run(props, code)?,
            Inline::Link {
                url,
                title,
                content,
            } => self.link(out, url, title.as_deref(), content, props, ctx)?,
            Inline::Image { src, alt, title } => {
                *out += &self.image(src, alt, title.as_deref(), props, ctx)?;
            }
            Inline::Footnote(content) => self.footnote(out, content, props, ctx)?,
            Inline::LineBreak => *out += &run(props, "<w:br/>"),
            Inline::Comment(text) => *out += &comment_run(props, text),
            Inline::Math(latex) => match math::to_omml(latex, Display::Inline) {
                Ok(omml) => {
                    let omml = with_run_props(&omml, props);
                    self.record_equation(latex, &omml, ctx.part);
                    *out += &omml;
                }
                Err(_) => {
                    let mark = format!("{MATH_BOOKMARK}{}", self.equations.len());
                    self.record_refused(latex, mark.clone());
                    let start = out.len();
                    *out += &self.code_run(props, latex)?;
                    self.wrap_in_bookmark(out, start, &mark);
                }
            },
        }
        Ok(())
    }

    /// Records a formula written as the equation `omml` for the metadata, with its
    /// fingerprint (MTH-02).
    pub(super) fn record_equation(&mut self, latex: &str, omml: &str, part: Part) {
        self.math_parts.insert(part);
        self.equations.push(Equation {
            latex: latex.to_owned(),
            fingerprint: math::fingerprint(omml),
            ..Equation::default()
        });
    }

    /// Records a refused formula, kept as code, for the metadata, with the bookmark that
    /// marks its code (MTH-02).
    pub(super) fn record_refused(&mut self, latex: &str, mark: String) {
        self.equations.push(Equation {
            latex: latex.to_owned(),
            refused: true,
            code: Some(mark),
            ..Equation::default()
        });
    }

    /// Inline code in the `Code Char` style (INL-07, INL-08). In a link it keeps the
    /// link's color and underline as direct formatting, since a run has one character
    /// style (INL-10).
    fn code_run(&mut self, props: &RunProps, code: &str) -> Result<String, Error> {
        let mut props = RunProps {
            style: Some(self.role(StyleRole::CodeChar)?),
            ..props.clone()
        };
        if self.link_open.is_some() {
            props.underline = true;
            props.color = self.hyperlink_color()?;
        }
        Ok(text_run(&props, code))
    }

    /// The text color the `Hyperlink` style sets, if any.
    fn hyperlink_color(&mut self) -> Result<Option<String>, Error> {
        if let Some(color) = &self.hyperlink_color {
            return Ok(color.clone());
        }
        let id = self.role(StyleRole::Hyperlink)?;
        let styles = match self.package.main_related(REL_STYLES)? {
            Some(part) => self.package.part_str(&part).unwrap_or_default(),
            None => "",
        };
        let color = element(styles, "style", "styleId", &id)
            .and_then(|style| first_attr(style, "color", "val"))
            .filter(|color| color.len() == 6 && color.chars().all(|c| c.is_ascii_hexdigit()));
        self.hyperlink_color = Some(color.clone());
        Ok(color)
    }

    /// A hyperlink: `#slug` to a heading bookmark, anything else through an
    /// external relationship (LNK-01, LNK-08). A link inside another one, which Word
    /// cannot nest, closes the outer hyperlink and opens it again after itself (INL-10).
    fn link(
        &mut self,
        out: &mut String,
        url: &str,
        title: Option<&str>,
        content: &[Inline],
        props: &RunProps,
        ctx: Ctx,
    ) -> Result<(), Error> {
        let link_props = RunProps {
            style: Some(self.role(StyleRole::Hyperlink)?),
            ..props.clone()
        };
        let target = if let Some(slug) = url.strip_prefix('#') {
            let anchor = match self.bookmark_for(slug) {
                Some(bookmark) => bookmark,
                None => {
                    self.warn(message::lnk_01_no_heading(url));
                    slug.to_owned()
                }
            };
            format!(r#"w:anchor="{}""#, esc(&anchor))
        } else {
            if is_relative_md_link(url) {
                self.warn(message::lnk_08_relative(url));
            }
            let rid = self.hyperlink_relationship(ctx.part, url)?;
            format!(r#"r:id="{rid}" xmlns:r="{REL_BASE}""#)
        };
        let tooltip = title
            .map(|t| format!(r#" w:tooltip="{}""#, esc(t)))
            .unwrap_or_default();
        let open = format!(r#"<w:hyperlink {target}{tooltip} w:history="1">"#);
        let outer = self.link_open.replace(open.clone());
        let runs = self.inlines(content, &link_props, ctx);
        self.link_open.clone_from(&outer);
        // Closing and opening it again around inner links can leave it empty there.
        let link =
            format!("{open}{}</w:hyperlink>", runs?).replace(&format!("{open}</w:hyperlink>"), "");
        match outer {
            Some(outer) => *out += &format!("</w:hyperlink>{link}{outer}"),
            None => *out += &link,
        }
        Ok(())
    }

    /// Bookmark of the heading with this slug, as written or percent-encoded.
    fn bookmark_for(&self, slug: &str) -> Option<String> {
        let decoded = percent_decode_str(slug).decode_utf8_lossy();
        self.bookmark_names
            .get(slug)
            .or_else(|| self.bookmark_names.get(decoded.as_ref()))
            .cloned()
    }

    fn hyperlink_relationship(&mut self, part: Part, url: &str) -> Result<String, Error> {
        let key = (part, url.to_owned());
        if let Some(rid) = self.hyperlinks.get(&key) {
            return Ok(rid.clone());
        }
        let source = self.part_name(part);
        let rid = self
            .package
            .add_external_relationship(&source, REL_HYPERLINK, url)?;
        self.hyperlinks.insert(key, rid.clone());
        Ok(rid)
    }

    /// A Word footnote. A footnote inside a footnote cannot exist in Word: its
    /// text is written in parentheses instead (FTN-01). The footnote number goes in the
    /// first paragraph when the note starts with text; else in a paragraph of its own,
    /// never in a table cell, a hidden comment or a code line.
    fn footnote(
        &mut self,
        out: &mut String,
        content: &[Block],
        props: &RunProps,
        ctx: Ctx,
    ) -> Result<(), Error> {
        if ctx.part == Part::Footnotes {
            self.warn(message::ftn_01_nested());
            *out += &text_run(props, &format!(" ({})", blocks_text(content)));
            return Ok(());
        }
        let reference_style = esc(&self.style(StyleKey::FootnoteReference)?);
        let id = self.next_footnote_id()?;
        self.pending_runs = Some(format!(
            r#"<w:r><w:rPr><w:rStyle w:val="{reference_style}"/></w:rPr><w:footnoteRef/></w:r><w:r><w:t xml:space="preserve"> </w:t></w:r>"#
        ));
        let footnote_ctx = Ctx::fresh(Part::Footnotes, StyleRole::FootnoteText);
        let mut xml = String::new();
        if !content.first().is_some_and(starts_with_text) {
            self.styled_paragraph(&mut xml, StyleRole::FootnoteText, footnote_ctx, "")?;
        }
        // The note is no part of a link the reference sits in.
        let link = self.link_open.take();
        let written = self.blocks(&mut xml, content, footnote_ctx);
        self.link_open = link;
        written?;
        if self.pending_runs.is_some() {
            // No paragraph took the footnote number: give it one.
            self.styled_paragraph(&mut xml, StyleRole::FootnoteText, footnote_ctx, "")?;
        }
        let part = self.part_name(Part::Footnotes);
        self.package.append_to_part(
            &part,
            &format!(r#"<w:footnote w:id="{id}">{xml}</w:footnote>"#),
        )?;
        *out += &format!(
            r#"<w:r><w:rPr><w:rStyle w:val="{reference_style}"/></w:rPr><w:footnoteReference w:id="{id}"/></w:r>"#
        );
        Ok(())
    }

    /// The next footnote id, creating the footnotes part when the template has none.
    fn next_footnote_id(&mut self) -> Result<u32, Error> {
        if self.footnotes.is_none() {
            let part = match self.package.main_related(REL_FOOTNOTES)? {
                Some(part) => part,
                None => {
                    self.package.add_part(
                        FOOTNOTES_PART,
                        FOOTNOTES_CONTENT_TYPE,
                        &self.main,
                        REL_FOOTNOTES,
                        FOOTNOTES_XML.as_bytes().to_vec(),
                    )?;
                    FOOTNOTES_PART.to_owned()
                }
            };
            let xml = self.package.part_str(&part).unwrap_or_default();
            let next_id = max_attr_value(xml, r#"w:id=""#) + 1;
            self.footnotes = Some(Footnotes { part, next_id });
        }
        let footnotes = self.footnotes.as_mut().expect("footnotes part just set");
        let id = footnotes.next_id;
        footnotes.next_id += 1;
        Ok(id)
    }
}

/// The equation `omml` with the direct formatting of `props` on each of its runs, as
/// Word formats an equation in bold or struck text (INL-01). A character style, such as
/// a link's, stays on the text: equations keep their own font.
fn with_run_props(omml: &str, props: &RunProps) -> String {
    let direct = RunProps {
        style: None,
        ..props.clone()
    };
    let rpr = direct.xml();
    if rpr.is_empty() {
        return omml.to_owned();
    }
    let mut out = String::with_capacity(omml.len());
    let mut rest = omml;
    while let Some(at) = rest.find("<m:r>") {
        let mut end = at + "<m:r>".len();
        // The math properties of the run come before the run properties.
        if rest[end..].starts_with("<m:rPr>")
            && let Some(close) = rest[end..].find("</m:rPr>")
        {
            end += close + "</m:rPr>".len();
        }
        out += &rest[..end];
        out += &rpr;
        rest = &rest[end..];
    }
    out + rest
}

/// Hidden run holding an HTML comment with its delimiters, restored on return (HTM-02).
pub(super) fn comment_run(props: &RunProps, text: &str) -> String {
    let hidden = RunProps {
        hidden: true,
        ..props.clone()
    };
    text_run(&hidden, &format!("<!--{text}-->"))
}
