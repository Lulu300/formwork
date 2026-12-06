//! Images of PDF pages, for profile previews (V3 D11). The pages are drawn with `hayro`,
//! a PDF renderer in pure Rust, so every OS gives the same images without any program
//! or library on the user's computer (PDF-06).

use formwork_core::{Error, message};
use hayro::hayro_interpret::InterpreterSettings;
use hayro::hayro_syntax::Pdf;
use hayro::vello_cpu::color::palette::css::WHITE;
use hayro::{PixmapSettings, RenderCache, RenderSettings, render};

use crate::Engine;

/// The first pages of a PDF as PNG images, with its page count.
#[derive(Debug, Clone, PartialEq)]
pub struct PageImages {
    /// Number of pages in the PDF.
    pub pages: usize,
    /// A PNG image of each of the first pages, in page order.
    pub images: Vec<Vec<u8>>,
}

/// [`page_images_owned`] of a PDF the caller keeps: it is copied first.
pub fn page_images(
    pdf: &[u8],
    engine: Engine,
    max_pages: usize,
    width: u32,
) -> Result<PageImages, Error> {
    page_images_owned(pdf.to_vec(), engine, max_pages, width)
}

/// Draws the first `max_pages` pages of `pdf` as PNG images about `width` pixels wide, on
/// white paper. `engine` exported the PDF: a PDF that cannot be read is its failure.
pub fn page_images_owned(
    pdf: Vec<u8>,
    engine: Engine,
    max_pages: usize,
    width: u32,
) -> Result<PageImages, Error> {
    let pdf = Pdf::new(pdf).map_err(|_| Error::Pdf(message::pdf_unreadable(engine)))?;
    let pages = pdf.pages();
    let cache = RenderCache::new();
    let settings = InterpreterSettings::default();
    let images = pages
        .iter()
        .take(max_pages)
        .map(|page| {
            let (page_width, _) = page.render_dimensions();
            let scale = width as f32 / page_width;
            let pixmap = render(
                page,
                &cache,
                &settings,
                &RenderSettings::default(),
                &PixmapSettings {
                    x_scale: scale,
                    y_scale: scale,
                    bg_color: WHITE,
                },
            );
            pixmap
                .into_png()
                .map_err(|_| Error::Pdf(message::pdf_page_not_drawn(engine)))
        })
        .collect::<Result<_, _>>()?;
    Ok(PageImages {
        pages: pages.len(),
        images,
    })
}

#[cfg(test)]
mod tests {
    use super::*;

    /// A PDF of `count` A4 pages, each with a black square in its top-left corner.
    fn pdf(count: usize) -> Vec<u8> {
        let content = b"0 0 0 rg 0 742 100 100 re f";
        let mut objects = vec![
            "<< /Type /Catalog /Pages 2 0 R >>".to_string(),
            format!(
                "<< /Type /Pages /Kids [{}] /Count {count} >>",
                (0..count)
                    .map(|n| format!("{} 0 R", n + 4))
                    .collect::<Vec<_>>()
                    .join(" ")
            ),
            format!(
                "<< /Length {} >>\nstream\n{}\nendstream",
                content.len(),
                String::from_utf8_lossy(content)
            ),
        ];
        for _ in 0..count {
            objects.push(
                "<< /Type /Page /Parent 2 0 R /MediaBox [0 0 595 842] /Contents 3 0 R >>".into(),
            );
        }
        let mut out = b"%PDF-1.4\n".to_vec();
        let mut offsets = Vec::new();
        for (n, object) in objects.iter().enumerate() {
            offsets.push(out.len());
            out.extend(format!("{} 0 obj\n{object}\nendobj\n", n + 1).bytes());
        }
        let xref = out.len();
        out.extend(format!("xref\n0 {}\n0000000000 65535 f \n", objects.len() + 1).bytes());
        for offset in offsets {
            out.extend(format!("{offset:010} 00000 n \n").bytes());
        }
        out.extend(
            format!(
                "trailer\n<< /Size {} /Root 1 0 R >>\nstartxref\n{xref}\n%%EOF\n",
                objects.len() + 1
            )
            .bytes(),
        );
        out
    }

    #[test]
    fn pdf_06_the_first_pages_become_pngs_of_the_asked_width() {
        let pages = page_images(&pdf(6), Engine::LibreOffice, 4, 800).unwrap();
        assert_eq!(pages.pages, 6);
        assert_eq!(pages.images.len(), 4);
        let image = image::load_from_memory(&pages.images[0]).unwrap().to_rgb8();
        assert_eq!(image.width(), 800);
        // A4 keeps its proportions.
        assert!(
            (1130..=1134).contains(&image.height()),
            "{}",
            image.height()
        );
        // The square is drawn at the top left, on white paper.
        assert_eq!(image.get_pixel(20, 20).0, [0, 0, 0]);
        assert_eq!(image.get_pixel(400, 600).0, [255, 255, 255]);
    }

    #[test]
    fn a_short_pdf_gives_all_its_pages_borrowed_or_owned() {
        let pages = page_images(&pdf(2), Engine::Word, 4, 800).unwrap();
        assert_eq!((pages.pages, pages.images.len()), (2, 2));
        assert_eq!(
            page_images_owned(pdf(2), Engine::Word, 4, 800).unwrap(),
            pages
        );
    }

    #[test]
    fn a_broken_pdf_is_the_engine_failure() {
        let error = page_images(b"not a pdf", Engine::Word, 4, 800).unwrap_err();
        assert_eq!(error.to_string(), "Word wrote a PDF that cannot be read");
    }
}
