//! Pictures and their captions.

use super::*;

#[test]
fn data_uri_images_are_embedded() {
    use base64::Engine;
    let uri = format!(
        "data:image/png;base64,{}",
        base64::engine::general_purpose::STANDARD.encode(png(2, 2))
    );
    let (out, _) = write(&[image(&uri)]);
    assert!(out.value.xml.contains("<w:drawing>"));
    assert_eq!(out.value.images.len(), 1);
}

#[test]
fn missing_image_keeps_its_alt_text() {
    let (out, _) = write(&[image("nowhere/missing.png")]);
    assert!(out.value.xml.contains(">Alt</w:t>"));
    assert_eq!(ids(&out), ["IMG-01"]);
    assert!(out.value.images.is_empty());
}

#[test]
fn img_01_paths_are_decoded_and_normalized() {
    let dir = tempfile::tempdir().unwrap();
    fs::create_dir(dir.path().join("my images")).unwrap();
    fs::write(dir.path().join("my images/a b.png"), png(3, 2)).unwrap();
    let mut package = package();
    let out = write_into(
        &[image(r"my%20images\a b.png")],
        &mut package,
        &profile(),
        dir.path(),
    );
    assert!(out.warnings.is_empty(), "{:?}", out.warnings);
    assert_eq!(out.value.images[0].path, r"my%20images\a b.png");
    assert!(out.value.xml.contains("<w:drawing>"));
}

#[test]
fn img_02_images_keep_native_size_capped_to_text_width() {
    let dir = tempfile::tempdir().unwrap();
    fs::write(dir.path().join("small.png"), png(10, 20)).unwrap();
    fs::write(dir.path().join("wide.png"), png(2000, 100)).unwrap();
    let out = write_into(
        &[image("small.png"), image("wide.png")],
        &mut package(),
        &profile(),
        dir.path(),
    );
    let xml = &out.value.xml;
    assert!(xml.contains(r#"<wp:extent cx="95250" cy="190500"/>"#));
    // Text width 9072 twips = 5 760 720 EMU; height scaled by the same ratio.
    assert!(xml.contains(r#"<wp:extent cx="5760720" cy="288036"/>"#));
}

/// The body of `blocks` written with the `layout` record, pictures read from `dir`.
fn pictures_with_layout(
    blocks: &[Block],
    layout: serde_json::Value,
    styles: &str,
    dir: &Path,
) -> String {
    let profile = profile_with_layout(layout);
    write_into(blocks, &mut package_with_styles(styles), &profile, dir)
        .value
        .xml
}

#[test]
fn lay_13_max_width_caps_pictures_at_a_share_of_the_text_width() {
    let dir = tempfile::tempdir().unwrap();
    fs::write(dir.path().join("small.png"), png(10, 20)).unwrap();
    fs::write(dir.path().join("wide.png"), png(2000, 100)).unwrap();
    let blocks = [image("small.png"), image("wide.png")];
    let layout = serde_json::json!({ "images": { "max_width": 50 } });
    let xml = pictures_with_layout(&blocks, layout, "", dir.path());
    // A narrower picture keeps its size; the wide one gets half of 5 760 720 EMU, with
    // its proportions.
    assert!(xml.contains(r#"<wp:extent cx="95250" cy="190500"/>"#));
    assert!(xml.contains(r#"<wp:extent cx="2880360" cy="144018"/>"#));
    // An inline picture in a text paragraph is capped too.
    let inline = para(vec![
        text("See "),
        Inline::Image {
            src: "wide.png".into(),
            alt: "Alt".into(),
            title: None,
        },
    ]);
    let layout = serde_json::json!({ "images": { "max_width": 50 } });
    let xml = pictures_with_layout(&[inline], layout, "", dir.path());
    assert!(xml.contains(r#"<wp:extent cx="2880360" cy="144018"/>"#));
    // 100 % is the IMG-02 cap, and a profile without the key writes the same.
    let full = serde_json::json!({ "images": { "max_width": 100 } });
    let plain = serde_json::json!({});
    assert_eq!(
        pictures_with_layout(&blocks, full, "", dir.path()),
        pictures_with_layout(&blocks, plain, "", dir.path())
    );
}

#[test]
fn lay_14_picture_paragraphs_take_the_alignment_unless_their_style_gives_it() {
    let dir = tempfile::tempdir().unwrap();
    fs::write(dir.path().join("a.png"), png(10, 20)).unwrap();
    let align = |value: &str| serde_json::json!({ "images": { "align": value } });
    let centred = |blocks: &[Block], value: &str, styles: &str| {
        pictures_with_layout(blocks, align(value), styles, dir.path())
    };
    let xml = centred(&[image("a.png")], "center", "");
    assert!(xml.contains(r#"<w:pPr><w:pStyle w:val="Normal"/><w:jc w:val="center"/></w:pPr>"#));
    // A picture among text, or one that could not be read, keeps its paragraph as it was.
    let among = para(vec![
        text("See "),
        Inline::Image {
            src: "a.png".into(),
            alt: "Alt".into(),
            title: None,
        },
    ]);
    assert!(!centred(&[among, image("missing.png")], "center", "").contains("<w:jc "));
    // In a table cell the column alignment stays (TBL-05).
    let picture = vec![Inline::Image {
        src: "a.png".into(),
        alt: "Alt".into(),
        title: None,
    }];
    let cell = Block::Table(Table {
        alignments: vec![Alignment::Left],
        header: vec![vec![text("h")]],
        rows: vec![vec![picture]],
    });
    let xml = centred(&[cell], "center", "");
    assert_eq!(count(&xml, r#"<w:jc w:val="left"/>"#), 2);
    assert!(!xml.contains(r#"w:val="center""#));
    // A style that already gives the alignment writes nothing (LAY-05); another one does.
    let quote = || vec![Block::Quote(vec![image("a.png")])];
    let styled = r#"<w:style w:type="paragraph" w:styleId="Quote"><w:name w:val="Quote"/><w:pPr><w:jc w:val="center"/></w:pPr></w:style>"#;
    assert!(!centred(&quote(), "center", styled).contains("<w:jc "));
    assert!(centred(&quote(), "right", styled).contains(r#"<w:jc w:val="right"/>"#));
    // `left` is the default of a style without `w:jc`.
    assert!(!centred(&[image("a.png")], "left", "").contains("<w:jc "));
}

#[test]
fn img_04_svg_gets_a_png_fallback_and_others_become_png() {
    let dir = tempfile::tempdir().unwrap();
    fs::write(
        dir.path().join("logo.svg"),
        r#"<svg xmlns="http://www.w3.org/2000/svg" width="40" height="20"><rect width="40" height="20" fill="red"/></svg>"#,
    )
    .unwrap();
    fs::write(
        dir.path().join("photo.webp"),
        encoded(::image::ImageFormat::WebP, 4),
    )
    .unwrap();
    fs::write(
        dir.path().join("scan.tiff"),
        encoded(::image::ImageFormat::Tiff, 5),
    )
    .unwrap();
    fs::write(dir.path().join("old.pnm"), "P6\n1 1\n255\n\0\0\0").unwrap();
    let mut package = package();
    let out = write_into(
        &[
            image("logo.svg"),
            image("photo.webp"),
            image("scan.tiff"),
            image("old.pnm"),
        ],
        &mut package,
        &profile(),
        dir.path(),
    );
    let xml = &out.value.xml;
    assert!(xml.contains(r#"<asvg:svgBlip xmlns:asvg="http://schemas.microsoft.com/office/drawing/2016/SVG/main" r:embed="rId4"/>"#));
    assert!(xml.contains(r#"<wp:extent cx="381000" cy="190500"/>"#));
    let media: Vec<&str> = package
        .part_names()
        .filter(|n| n.starts_with("word/media/"))
        .collect();
    assert_eq!(media.iter().filter(|n| n.ends_with(".png")).count(), 3);
    assert_eq!(media.iter().filter(|n| n.ends_with(".svg")).count(), 1);
    for name in &media {
        let data = package.part(name).unwrap();
        if name.ends_with(".png") {
            assert_eq!(
                ::image::guess_format(data).unwrap(),
                ::image::ImageFormat::Png
            );
        }
    }
    let content_types = part(&package, "[Content_Types].xml");
    assert!(content_types.contains(r#"ContentType="image/svg+xml""#));
    assert_eq!(ids(&out), ["IMG-04"]);
    assert!(xml.ends_with(r#"<w:t xml:space="preserve">Alt</w:t></w:r></w:p>"#));
    assert_eq!(out.value.images.len(), 3);
}

#[test]
fn img_05_alt_text_and_title_go_into_doc_pr() {
    let dir = tempfile::tempdir().unwrap();
    fs::write(dir.path().join("a.png"), png(1, 1)).unwrap();
    let out = write_into(
        &[para(vec![Inline::Image {
            src: "a.png".into(),
            alt: "A \"red\" square".into(),
            title: Some("Title & more".into()),
        }])],
        &mut package(),
        &profile(),
        dir.path(),
    );
    assert!(out.value.xml.contains(
        r#"<wp:docPr id="1" name="Picture 1" descr="A &quot;red&quot; square" title="Title &amp; more"/>"#
    ));
    assert_eq!(out.value.images[0].alt, "A \"red\" square");
}

#[test]
fn img_07_an_image_used_twice_is_embedded_once() {
    let dir = tempfile::tempdir().unwrap();
    fs::write(dir.path().join("a.png"), png(1, 1)).unwrap();
    fs::write(dir.path().join("copy.png"), png(1, 1)).unwrap();
    let mut package = package();
    let out = write_into(
        &[image("a.png"), image("copy.png")],
        &mut package,
        &profile(),
        dir.path(),
    );
    assert_eq!(
        package
            .part_names()
            .filter(|n| n.starts_with("word/media/"))
            .count(),
        1
    );
    assert_eq!(out.value.images.len(), 1);
    assert_eq!(out.value.images[0].path, "a.png");
    assert_eq!(count(&out.value.xml, r#"r:embed="rId3""#), 2);
    assert!(out.value.xml.contains(r#"<wp:docPr id="2""#));
    let rels = part(&package, "word/_rels/document.xml.rels");
    assert_eq!(count(&rels, "/image\""), 1);
}

#[test]
fn img_07_an_image_in_body_and_footnote_shares_one_media_part() {
    let dir = tempfile::tempdir().unwrap();
    fs::write(dir.path().join("a.png"), png(1, 1)).unwrap();
    let picture = Inline::Image {
        src: "a.png".into(),
        alt: "Alt".into(),
        title: None,
    };
    let mut package = package();
    let out = write_into(
        &[para(vec![
            picture.clone(),
            Inline::Footnote(vec![para(vec![picture])]),
        ])],
        &mut package,
        &profile(),
        dir.path(),
    );
    let media: Vec<&str> = package
        .part_names()
        .filter(|n| n.starts_with("word/media/"))
        .collect();
    assert_eq!(media.len(), 1);
    let file = media[0].trim_start_matches("word/");
    let body_rels = part(&package, "word/_rels/document.xml.rels");
    let footnote_rels = part(&package, "word/_rels/footnotes.xml.rels");
    assert!(body_rels.contains(&format!(r#"Target="{file}""#)));
    assert!(footnote_rels.contains(&format!(r#"Target="{file}""#)));
    assert!(part(&package, "word/footnotes.xml").contains("<w:drawing>"));
    assert_eq!(out.value.images.len(), 1);
    assert_eq!(count(&part(&package, "[Content_Types].xml"), file), 1);
}

#[test]
fn img_08_remote_images_are_not_fetched() {
    let (out, _) = write(&[image("https://example.com/a.png")]);
    assert_eq!(ids(&out), ["IMG-08"]);
    assert!(out.value.xml.contains(">Alt</w:t>"));
    assert!(!out.value.xml.contains("<w:drawing>"));
}

#[test]
fn img_10_path_case_is_resolved_without_case() {
    let dir = tempfile::tempdir().unwrap();
    fs::create_dir(dir.path().join("Img")).unwrap();
    fs::write(dir.path().join("Img/Logo.png"), png(1, 1)).unwrap();
    let out = write_into(
        &[image("img/logo.png")],
        &mut package(),
        &profile(),
        dir.path(),
    );
    assert!(out.value.xml.contains("<w:drawing>"));
    assert_eq!(ids(&out), ["IMG-10"]);
}

#[test]
fn img_07_a_repeated_picture_is_read_and_embedded_once() {
    let dir = tempfile::tempdir().unwrap();
    fs::write(dir.path().join("a.png"), png(4, 2)).unwrap();
    let blocks = [
        image("a.png"),
        image("a.png"),
        image("missing.png"),
        image("missing.png"),
    ];
    let mut package = package();
    let out = write_into(&blocks, &mut package, &profile(), dir.path());
    assert_eq!(count(&out.value.xml, "<w:drawing>"), 2);
    assert_eq!(out.value.images.len(), 1);
    // A picture that cannot be read warns at each use, as `check` reports each.
    assert_eq!(ids(&out), ["IMG-01", "IMG-01"]);
    let media = package
        .part_names()
        .filter(|n| n.starts_with("word/media/"))
        .count();
    assert_eq!(media, 1);
}

/// A picture paragraph of `src` with the title `title`.
fn titled(src: &str, title: &str) -> Block {
    para(vec![Inline::Image {
        src: src.into(),
        alt: "Alt".into(),
        title: Some(title.into()),
    }])
}

/// The body `blocks` make with captions on, in a variant of the language `lang` with its
/// default typography, the extra styles `styles` and the other picture rules `images`.
fn captioned(
    blocks: &[Block],
    lang: &str,
    styles: &str,
    images: serde_json::Value,
    dir: &Path,
) -> Output<WrittenBody> {
    let mut images = images;
    images["captions"] = true.into();
    let profile = profile_with_layout(serde_json::json!({ "images": images }));
    let rules = formwork_core::typography::TypographyRules::defaults(lang);
    let typographer = Typographer::new(rules, lang).value;
    let mut package = package_with_styles(styles);
    write_body(
        blocks,
        &mut package,
        &profile,
        dir,
        Some(&typographer),
        &NoRenderer,
        lang,
    )
    .unwrap()
}

#[test]
fn lay_19_a_titled_picture_gets_a_numbered_caption_in_a_hidden_bookmark() {
    let dir = tempfile::tempdir().unwrap();
    fs::write(dir.path().join("a.png"), png(10, 20)).unwrap();
    let among = para(vec![
        text("See "),
        Inline::Image {
            src: "a.png".into(),
            alt: "Alt".into(),
            title: Some("Among text".into()),
        },
    ]);
    let blocks = [
        titled("a.png", "First"),
        image("a.png"),
        among,
        titled("a.png", "It's second"),
    ];
    let out = captioned(&blocks, "en", "", serde_json::json!({}), dir.path());
    let xml = &out.value.xml;
    // The caption style comes from the Formwork defaults when the template lacks it.
    assert_eq!(ids(&out), ["TPL-15"]);
    let (open, close) = field_runs("SEQ Figure \\* ARABIC", "");
    let id = |n: &str| {
        let at = xml
            .find(&format!(r#"" w:name="_FormworkCaption{n}"/>"#))
            .unwrap();
        let start = xml[..at].rfind('"').unwrap() + 1;
        xml[start..at].to_owned()
    };
    let first = format!(
        r#"<w:p><w:pPr><w:pStyle w:val="Caption"/></w:pPr><w:bookmarkStart w:id="{}" w:name="_FormworkCaption1"/><w:r><w:t xml:space="preserve">Figure </w:t></w:r>{open}<w:r><w:t xml:space="preserve">1</w:t></w:r>{close}<w:r><w:t xml:space="preserve">: First</w:t></w:r><w:bookmarkEnd w:id="{}"/></w:p>"#,
        id("1"),
        id("1")
    );
    assert!(xml.contains(&first), "{xml}");
    // Pictures without a title or among text get none and are not counted; the title is
    // typeset (TYP-01).
    assert!(xml.contains(r#"<w:t xml:space="preserve">: It’s second</w:t>"#));
    assert!(xml.contains("_FormworkCaption2") && !xml.contains("_FormworkCaption3"));
    // Each captioned picture keeps with its caption.
    assert_eq!(count(xml, "<w:keepNext/>"), 2);
    // A template's own caption style is used as it is.
    let style =
        r#"<w:style w:type="paragraph" w:styleId="Legende"><w:name w:val="Caption"/></w:style>"#;
    let own = captioned(&blocks, "en", style, serde_json::json!({}), dir.path());
    assert!(ids(&own).is_empty());
    assert_eq!(count(&own.value.xml, r#"<w:pStyle w:val="Legende"/>"#), 2);
    // Without the rule, or with it off, nothing changes.
    let plain = pictures_with_layout(&blocks, serde_json::json!({}), "", dir.path());
    let off = serde_json::json!({ "images": { "captions": false } });
    assert_eq!(pictures_with_layout(&blocks, off, "", dir.path()), plain);
    assert!(!plain.contains("_FormworkCaption") && !plain.contains("<w:keepNext/>"));
}

#[test]
fn lay_19_the_label_follows_the_language_and_the_caption_the_alignment() {
    let dir = tempfile::tempdir().unwrap();
    fs::write(dir.path().join("a.png"), png(10, 20)).unwrap();
    let blocks = [titled("a.png", "Titre"), titled("a.png", "Autre")];
    let caption = |lang: &str| captioned(&blocks, lang, "", serde_json::json!({}), dir.path());
    // French typography puts a no-break space before the colon (TYP-01).
    let fr = caption("fr-CA");
    assert!(fr.value.xml.contains(">Figure </w:t>"));
    assert!(
        fr.value
            .xml
            .contains("> SEQ Figure \\* ARABIC </w:instrText>")
    );
    assert!(fr.value.xml.contains(">\u{a0}: Titre</w:t>"));
    for (lang, label) in [("de", "Abbildung"), ("pt-BR", "Figura"), ("nl", "Figuur")] {
        let xml = caption(lang).value.xml;
        assert!(xml.contains(&format!(" SEQ {label} \\* ARABIC ")), "{lang}");
        assert!(xml.contains(&format!(">{label} </w:t>")), "{lang}");
    }
    // Another language gets `Figure` and one warning per document.
    let other = caption("ja");
    assert_eq!(ids(&other), ["LAY-19", "TPL-15"]);
    assert!(other.value.xml.contains(" SEQ Figure \\* ARABIC "));
    // The caption takes `images.align`, as the picture does.
    let align = serde_json::json!({ "align": "center" });
    let centred = captioned(&blocks, "en", "", align, dir.path()).value.xml;
    assert!(centred.contains(r#"<w:pStyle w:val="Caption"/><w:jc w:val="center"/>"#));
}
