//! Pictures and drawings, and the Mermaid diagrams found again from their picture.

use formwork_core::message;

use super::{Atom, Leaf};
use crate::model::Inline;
use crate::package::sha256_hex;
use crate::read::Reader;
use crate::read::sizes::{Change, cropped_blips};
use crate::read::xml::Node;

/// A picture of a diagram drawn by MD → DOCX: its fence where a block fits, else its image.
#[derive(Clone)]
pub(super) struct Diagram {
    /// The diagram source.
    pub(super) source: String,
    /// The image part, placed only when the picture reads as an image.
    part: String,
    alt: String,
    title: Option<String>,
}

impl Reader<'_> {
    /// A picture, text box, chart or other drawing inside a run (IMG-03, IMG-09, WRD-03, WRD-08).
    pub(super) fn drawing_like(&mut self, node: &Node, out: &mut Vec<Atom>) {
        let drawn = if node.name == "mc:AlternateContent" {
            // The choice is the modern form; the fallback only stands in for what it cannot show.
            match node
                .child("mc:Choice")
                .map(|c| self.drawing_content(c, out))
            {
                Some(false) | None => node
                    .child("mc:Fallback")
                    .is_some_and(|f| self.drawing_content(f, out)),
                Some(true) => true,
            }
        } else {
            self.drawing_content(node, out)
        };
        if !drawn {
            if node.name == "w:object" {
                self.warn(message::wrd_08_object());
            } else {
                self.warn(message::img_09_drawing());
            }
        }
    }

    /// Reads what a drawing holds. False when there is nothing Markdown can keep.
    fn drawing_content(&mut self, node: &Node, out: &mut Vec<Atom>) -> bool {
        // A text box in another one is read with it.
        let boxes = node.descendants("w:txbxContent", &["mc:Fallback", "w:txbxContent"]);
        if !boxes.is_empty() {
            self.warn(message::wrd_03_text_box());
            let (saved_code, saved_toc, saved_pending) = (
                self.in_code,
                self.toc_here,
                std::mem::take(&mut self.pending),
            );
            let mut items = Vec::new();
            for content in boxes {
                self.blocks_of(content.elements(), &mut items);
            }
            (self.in_code, self.toc_here, self.pending) = (saved_code, saved_toc, saved_pending);
            self.pending.extend(items);
            return true;
        }
        let properties = node.descendants("wp:docPr", &[]).into_iter().next();
        let alt = properties.and_then(|p| p.attr("descr")).unwrap_or_default();
        let title = properties
            .and_then(|p| p.attr("title"))
            .filter(|t| !t.is_empty());
        // Each picture's parts, best first: the SVG source before its PNG fallback,
        // so the image matches its manifest entry (IMG-04). And whether it is cropped.
        let crops = cropped_blips(node);
        let mut pictures: Vec<(Vec<&str>, bool)> = node
            .descendants("a:blip", &[])
            .into_iter()
            .map(|blip| {
                let ids = blip
                    .descendants("asvg:svgBlip", &[])
                    .into_iter()
                    .chain([blip])
                    .filter_map(|b| b.attr("r:embed"))
                    .collect();
                (ids, crops.contains(&std::ptr::from_ref(blip)))
            })
            .collect();
        pictures.extend(
            node.descendants("v:imagedata", &[])
                .into_iter()
                .filter_map(|d| d.attr("r:id").or(d.attr("o:relid")))
                .map(|id| (vec![id], false)),
        );
        let package = self.package;
        let mut found = false;
        // A size shared by several pictures, as in a group, is that of none of them.
        let alone = pictures.len() == 1;
        for (ids, cropped) in pictures {
            let Some((target, data)) = ids.into_iter().find_map(|id| {
                let rel = self.rels.get(id).filter(|r| !r.external)?;
                Some((rel.target.clone(), package.part(&rel.target)?))
            }) else {
                continue;
            };
            found = true;
            // A crop changes the size too: one warning says that both are lost.
            let change = if cropped {
                Some(Change::Cropped)
            } else if alone && self.is_resized(node, &target, data) {
                Some(Change::Resized)
            } else {
                None
            };
            if let Some(source) = self.matched_diagram(data, change) {
                let diagram = Diagram {
                    source,
                    part: target,
                    alt: alt.to_owned(),
                    title: title.map(str::to_owned),
                };
                let leaf = Leaf::Diagram(Box::new(diagram));
                self.push(out, Atom { fmt: 0, leaf });
                continue;
            }
            if let Some(change) = change {
                self.count_changed_picture(change);
            }
            let src = self.images.place(&target, data);
            let image = Inline::Image {
                src,
                alt: alt.to_owned(),
                title: title.map(str::to_owned),
            };
            self.push(
                out,
                Atom {
                    fmt: 0,
                    leaf: Leaf::Inline(image),
                },
            );
        }
        found
    }

    /// The source of the diagram whose SVG part is `data`: the first entry of the
    /// metadata with its hash that no picture has matched yet, so that duplicates match in
    /// order (MER-01). A cropped or resized picture still matches, with a warning that the
    /// `change` is lost.
    fn matched_diagram(&mut self, data: &[u8], change: Option<Change>) -> Option<String> {
        let entries = &self.metadata?.mermaid;
        // Without a diagram left to match, the picture need not be hashed.
        if self.diagrams_matched.iter().all(|matched| *matched) {
            return None;
        }
        let hash = sha256_hex(data);
        let index = entries
            .iter()
            .zip(&self.diagrams_matched)
            .position(|(entry, matched)| !matched && entry.hash == hash)?;
        self.diagrams_matched[index] = true;
        let source = entries[index].source.clone();
        match change {
            Some(Change::Cropped) => self.warn(crate::diagram::cropped(&source)),
            Some(Change::Resized) => self.warn(crate::diagram::resized(&source)),
            None => {}
        }
        Some(source)
    }

    /// The atoms with each diagram turned into its image, where its fence cannot stand:
    /// a paragraph with other content, a heading or a table cell (MER-01).
    pub(super) fn place_diagrams(&mut self, atoms: Vec<Atom>) -> Vec<Atom> {
        atoms
            .into_iter()
            .map(|atom| match atom.leaf {
                Leaf::Diagram(diagram) => {
                    self.warn(crate::diagram::placed(&diagram.source));
                    let data = self.package.part(&diagram.part).unwrap_or_default();
                    let image = Inline::Image {
                        src: self.images.place(&diagram.part, data),
                        alt: diagram.alt,
                        title: diagram.title,
                    };
                    Atom {
                        fmt: atom.fmt,
                        leaf: Leaf::Inline(image),
                    }
                }
                leaf => Atom { leaf, ..atom },
            })
            .collect()
    }
}
