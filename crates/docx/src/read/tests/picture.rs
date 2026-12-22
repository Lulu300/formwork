//! Images taken out of a document and where they are placed.

use super::*;

#[test]
fn img_03_and_05_inline_and_floating_images_keep_alt_and_title() {
    for kind in ["inline", "anchor"] {
        let (out, placer) = read_with(&p(&drawing(kind, "")), None);
        assert_eq!(
            out.value,
            vec![Block::Paragraph(vec![Inline::Image {
                src: "doc_assets/image-001.png".into(),
                alt: "A cat".into(),
                title: Some("Cat".into()),
            }])]
        );
        assert_eq!(placer.into_files().len(), 1);
    }
}

#[test]
fn img_06_only_images_of_the_body_are_extracted() {
    let (_, placer) = read_with(&p(&r("no image here")), None);
    assert!(placer.into_files().is_empty());
}

#[test]
fn img_09_charts_use_their_fallback_image_or_are_dropped() {
    let chart = |fallback: &str| {
        p(&format!(
            r#"<w:r><mc:AlternateContent><mc:Choice><w:drawing><wp:inline><a:graphic><a:graphicData uri="chart"/></a:graphic></wp:inline></w:drawing></mc:Choice><mc:Fallback>{fallback}</mc:Fallback></mc:AlternateContent></w:r>"#
        ))
    };
    let (out, _) = read_with(
        &chart(r#"<w:pict><v:shape><v:imagedata r:id="rId5"/></v:shape></w:pict>"#),
        None,
    );
    assert!(
        matches!(&out.value[..], [Block::Paragraph(p)] if matches!(p[..], [Inline::Image { .. }]))
    );
    assert!(out.warnings.is_empty());

    let out = read(&chart(""));
    assert!(out.value.is_empty());
    assert_eq!(out.warnings[0].id, "IMG-09");
}

#[test]
fn image_placement_follows_the_manifest_and_never_overwrites() {
    let temp = tempfile::tempdir().unwrap();
    let dir = temp.path().to_path_buf();
    std::fs::create_dir_all(dir.join("img")).unwrap();
    std::fs::create_dir_all(dir.join("doc_assets")).unwrap();
    std::fs::write(dir.join("img/same.png"), b"same").unwrap();
    std::fs::write(dir.join("doc_assets/far.png"), b"other file").unwrap();
    let entry = |data: &[u8], path: &str| ImageEntry {
        hash: hash(data),
        path: path.into(),
        alt: String::new(),
    };
    let manifest = vec![
        entry(b"same", "img/same.png"),
        entry(b"new", "img/new.png"),
        entry(b"far", "../elsewhere/far.png"),
        entry(b"abs", "/abs/path/abs.png"),
    ];
    let mut placer = ImagePlacer::new(&dir.join("doc.md"), manifest);
    assert_eq!(placer.place("word/media/a.png", b"same"), "img/same.png");
    assert_eq!(placer.place("word/media/c.png", b"new"), "img/new.png");
    assert_eq!(
        placer.place("word/media/d.png", b"far"),
        "doc_assets/far-2.png"
    );
    assert_eq!(
        placer.place("word/media/e.png", b"abs"),
        "doc_assets/abs.png"
    );
    assert_eq!(
        placer.place("word/media/f.jpeg", b"unknown"),
        "doc_assets/image-001.jpeg"
    );
    assert_eq!(placer.place("word/media/a.png", b"same"), "img/same.png");
    // File paths use the OS separator; compare them as paths.
    let written: Vec<_> = placer.into_files().into_iter().map(|f| f.path).collect();
    let expected: Vec<_> = [
        "img/new.png",
        "doc_assets/far-2.png",
        "doc_assets/abs.png",
        "doc_assets/image-001.jpeg",
    ]
    .map(std::path::PathBuf::from)
    .into();
    assert_eq!(written, expected);
}

#[test]
fn image_placement_puts_uris_and_absolute_paths_in_the_assets_folder() {
    let temp = tempfile::tempdir().unwrap();
    let dir = temp.path().to_path_buf();
    let png = [PNG_MAGIC, b"inline"].concat();
    // The absolute path exists on disk: it is still outside the Markdown folder.
    let absolute = dir.join("outside.png");
    std::fs::write(&absolute, b"original").unwrap();
    let entry = |data: &[u8], path: &str| ImageEntry {
        hash: hash(data),
        path: path.into(),
        alt: String::new(),
    };
    let manifest = vec![
        entry(&png, "data:image/png;base64,iVBORw0KGgo/AAAA"),
        entry(b"absolute", &absolute.to_string_lossy()),
        entry(b"drive", r"C:\pics\drive.png"),
    ];
    let mut placer = ImagePlacer::new(&dir.join("doc.md"), manifest);
    assert_eq!(
        placer.place("word/media/a.png", &png),
        "doc_assets/image-001.png"
    );
    assert_eq!(
        placer.place("word/media/b.png", b"absolute"),
        "doc_assets/outside.png"
    );
    assert_eq!(
        placer.place("word/media/c.png", b"drive"),
        "doc_assets/drive.png"
    );
    assert_eq!(placer.into_files().len(), 3);
}

/// The magic number of a PNG, which is all format detection reads.
const PNG_MAGIC: &[u8] = b"\x89PNG\r\n\x1a\n";

#[test]
fn img_04_an_unchanged_image_reuses_its_original_file() {
    let temp = tempfile::tempdir().unwrap();
    let dir = temp.path().to_path_buf();
    std::fs::create_dir_all(dir.join("img")).unwrap();
    // The WebP on disk was embedded as PNG: the bytes differ, the image is the same.
    std::fs::write(dir.join("img/photo.webp"), b"RIFF....WEBP").unwrap();
    let converted = [PNG_MAGIC, b"photo"].concat();
    let manifest = vec![ImageEntry {
        hash: hash(&converted),
        path: "img/photo.webp".into(),
        alt: String::new(),
    }];
    let mut placer = ImagePlacer::new(&dir.join("doc.md"), manifest);
    assert_eq!(
        placer.place("word/media/a.png", &converted),
        "img/photo.webp"
    );
    assert!(placer.into_files().is_empty());
}

#[test]
fn img_04_converted_bytes_are_never_written_under_their_original_extension() {
    let converted = [PNG_MAGIC, b"photo"].concat();
    let manifest = vec![ImageEntry {
        hash: hash(&converted),
        path: "img/photo.webp".into(),
        alt: String::new(),
    }];
    let temp = tempfile::tempdir().unwrap();
    let mut placer = ImagePlacer::new(&temp.path().join("doc.md"), manifest);
    assert_eq!(
        placer.place("word/media/a.png", &converted),
        "img/photo.png"
    );
    assert_eq!(placer.into_files()[0].path, Path::new("img/photo.png"));
}

#[test]
fn img_04_the_svg_part_is_read_instead_of_its_png_fallback() {
    let picture = |svg_rid: &str| {
        p(&format!(
            r#"<w:r><w:drawing><wp:inline><wp:docPr id="1" descr="d"/><a:graphic><a:graphicData><a:blip r:embed="rId5"><a:extLst><a:ext><asvg:svgBlip xmlns:asvg="http://schemas.microsoft.com/office/drawing/2016/SVG/main" r:embed="{svg_rid}"/></a:ext></a:extLst></a:blip></a:graphicData></a:graphic></wp:inline></w:drawing></w:r>"#
        ))
    };
    // `rId6` stands for the SVG part: its hash is the one in the manifest.
    let manifest = vec![ImageEntry {
        hash: hash(PNG_TEMPLATE),
        path: "pics/diagram.svg".into(),
        alt: String::new(),
    }];
    let src = |svg_rid: &str| {
        let mut placer = ImagePlacer::new(Path::new("out/doc.md"), manifest.clone());
        let out = read_body(&package(), &picture(svg_rid), &profile(), None, &mut placer);
        match out.unwrap().value.as_slice() {
            [Block::Paragraph(content)] => match content.as_slice() {
                [Inline::Image { src, .. }] => src.clone(),
                other => panic!("{other:?}"),
            },
            other => panic!("{other:?}"),
        }
    };
    assert_eq!(src("rId6"), "pics/diagram.svg");
    // A missing SVG part falls back to the PNG.
    assert_eq!(src("rId404"), "doc_assets/image-001.png");
}
