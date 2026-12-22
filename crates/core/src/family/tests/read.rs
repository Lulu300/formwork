//! Tests of reading a package in parts: a listing, one variant, previews and hashes.

use super::*;

/// [`THEME_YAML`] with unknown keys on the family, on a variant, in the family theme, in
/// a nested theme record and in a variant theme, and a theme engine option (PRF-09).
fn later_theme_yaml() -> String {
    THEME_YAML
        .replace(
            "default_lang: fr\n",
            "default_lang: fr\nslides: { on: false }\n",
        )
        .replace("depth: 2 }", "depth: 2, title: false }")
        .replace(
            "  numbering: true\n",
            "  numbering: true\n  later: [1, x]\n",
        )
        .replace(
            "    layout: {",
            "    slides: { notes: true }\n    options: { pdf_engine: typst }\n    layout: {",
        )
        .replace("pdf: default }", "pdf: default, future: 1 }")
}

/// What a listing reads of the package `bytes`.
fn listed(bytes: &[u8]) -> Result<Output<ProfileFamily>, Error> {
    FamilyPackage::family_from_reader(Cursor::new(bytes))
}

#[test]
fn family_from_reader_gives_the_family_and_warnings_of_from_bytes() {
    let with_files: Entries = vec![
        ("previews/fr/previews.yaml".into(), b"pages: many".to_vec()),
        ("../logo.svg".into(), b"x".to_vec()),
        ("originals/fr.docx".into(), docx_in("fr-FR")),
        ("notes.txt".into(), b"kept".to_vec()),
    ];
    let packages = [
        theme_zip(&later_theme_yaml()),
        theme_zip(&theme_only_yaml()),
        // The logo and the custom files the theme names are missing: SMP-16.
        zip_of(&[
            ("profile.yaml", THEME_YAML.as_bytes()),
            ("templates/fr.docx", &docx_in("fr-FR")),
            ("templates/en.docx", &docx_in("en-GB")),
        ]),
        zip_of(&[
            ("profile.yaml", FAMILY_YAML.as_bytes()),
            ("templates/fr.docx", &docx_in("fr-FR")),
            ("templates/en.docx", &docx_in("en-GB")),
            ("previews/fr/previews.yaml", b"pages: 1"),
            ("previews/fr/1.png", b"GIF89a"),
        ]),
        format_1_zip(&docx_in("fr-FR")),
        {
            let mut entries: Entries = vec![
                ("profile.yaml".into(), FAMILY_YAML.as_bytes().to_vec()),
                ("templates/fr.docx".into(), docx_in("fr-FR")),
                ("templates/en.docx".into(), docx_in("en-GB")),
            ];
            entries.extend(with_files);
            let borrowed: Vec<(&str, &[u8])> = entries
                .iter()
                .map(|(name, data)| (name.as_str(), data.as_slice()))
                .collect();
            zip_of(&borrowed)
        },
    ];
    for zip in &packages {
        let full = FamilyPackage::from_bytes(zip).unwrap();
        let light = listed(zip).unwrap();
        assert_eq!(light.value, full.family);
        let ids = |warnings: &[Warning]| warnings.iter().map(|w| w.id).collect::<Vec<_>>();
        assert_eq!(ids(&light.warnings), ids(&full.warnings));
        let texts =
            |warnings: &[Warning]| warnings.iter().map(|w| w.text.clone()).collect::<Vec<_>>();
        assert_eq!(texts(&light.warnings), texts(&full.warnings));
    }
    // PRF-01 and PRF-06 fail alike.
    let later = theme_zip(&THEME_YAML.replace("format_version: 2", "format_version: 4"));
    assert!(needs_later_formwork(&listed(&later).unwrap_err()));
    let no_template = zip_of(&[("profile.yaml", FAMILY_YAML.as_bytes())]);
    assert!(listed(&no_template).is_err());
    // PRF-01: a template that is not a zip fails both reads, so `list` skips the package.
    let corrupt = zip_of(&[
        ("profile.yaml", FAMILY_YAML.as_bytes()),
        ("templates/fr.docx", b"not a zip"),
        ("templates/en.docx", &docx_in("en-GB")),
    ]);
    let full = FamilyPackage::from_bytes(&corrupt).unwrap_err().to_string();
    let light = listed(&corrupt).unwrap_err().to_string();
    assert_eq!(light, full);
}

#[test]
fn one_pass_keeps_the_unknown_keys_of_every_level_and_the_hashes() {
    let zip = theme_zip(&later_theme_yaml());
    let package = FamilyPackage::from_bytes(&zip).unwrap();
    let family = &package.family;
    assert_eq!(
        family.unknown["slides"],
        YamlValue::Map(IndexMap::from([("on".into(), YamlValue::Bool(false))]))
    );
    assert!(family.variants["fr"].unknown.contains_key("slides"));
    let theme = family.theme.as_ref().unwrap();
    assert_eq!(theme.unknown_keys(), ["later", "toc.title"]);
    assert!(
        family.variants["en"]
            .theme
            .as_ref()
            .unwrap()
            .unknown
            .contains_key("future")
    );
    // The mapping `profile show` prints reads back as the same family.
    let Mapping::Family(mapped) = Mapping::from_yaml(&package.yaml().unwrap()).unwrap() else {
        panic!("a family");
    };
    assert_eq!(mapped, package.family);
    let again = FamilyPackage::from_bytes(&package.to_bytes().unwrap()).unwrap();
    assert_eq!(again.family, package.family);
    assert_eq!(again.hash().unwrap(), package.hash().unwrap());
    assert_eq!(again.word_hash().unwrap(), package.word_hash().unwrap());
}

#[test]
fn documents_and_images_are_stored_and_text_is_deflated() {
    let mut package = package_with(Vec::new());
    package
        .theme_files
        .insert("theme/logo.svg".into(), LOGO.repeat(50));
    let bytes = package.to_bytes().unwrap();
    let mut archive = ZipArchive::new(Cursor::new(bytes.as_slice())).unwrap();
    let method =
        |archive: &mut ZipArchive<_>, name: &str| archive.by_name(name).unwrap().compression();
    assert_eq!(
        method(&mut archive, "templates/fr.docx"),
        CompressionMethod::Stored
    );
    assert_eq!(
        method(&mut archive, "previews/en/1.png"),
        CompressionMethod::Stored
    );
    assert_eq!(
        method(&mut archive, "profile.yaml"),
        CompressionMethod::Deflated
    );
    assert_eq!(
        method(&mut archive, "theme/logo.svg"),
        CompressionMethod::Deflated
    );
    let again = FamilyPackage::from_bytes(&bytes).unwrap();
    assert_eq!(again.templates, package.templates);
    assert_eq!(again.previews, package.previews);
}

#[test]
fn single_entries_read_from_a_reader_as_the_package_holds_them() {
    let mut package = package_with(Vec::new());
    package
        .theme_files
        .insert("theme/logo.svg".into(), LOGO.to_vec());
    let bytes = package.to_bytes().unwrap();
    assert_eq!(
        FamilyPackage::read_entry_from_reader(Cursor::new(bytes.as_slice()), "theme/logo.svg")
            .unwrap(),
        Some(LOGO.to_vec())
    );
    assert_eq!(
        FamilyPackage::read_entry_from_reader(Cursor::new(bytes.as_slice()), "missing").unwrap(),
        None
    );
    let theme_files =
        FamilyPackage::theme_files_from_reader(Cursor::new(bytes.as_slice())).unwrap();
    assert_eq!(theme_files.len(), 1);
    assert_eq!(theme_files["theme/logo.svg"], LOGO);
}

/// A reader of package bytes that records the ranges it gives, to tell which entries a
/// read reaches.
struct Recording<'a> {
    inner: Cursor<&'a [u8]>,
    read: Vec<std::ops::Range<u64>>,
}

impl<'a> Recording<'a> {
    fn new(bytes: &'a [u8]) -> Self {
        Self {
            inner: Cursor::new(bytes),
            read: Vec::new(),
        }
    }

    /// How many bytes of `range` were read, counting each read.
    fn bytes_in(&self, range: &std::ops::Range<u64>) -> u64 {
        (self.read.iter())
            .map(|read| {
                read.end
                    .min(range.end)
                    .saturating_sub(read.start.max(range.start))
            })
            .sum()
    }
}

impl Read for Recording<'_> {
    fn read(&mut self, buf: &mut [u8]) -> std::io::Result<usize> {
        let start = self.inner.position();
        let n = self.inner.read(buf)?;
        self.read.push(start..start + n as u64);
        Ok(n)
    }
}

impl Seek for Recording<'_> {
    fn seek(&mut self, pos: std::io::SeekFrom) -> std::io::Result<u64> {
        self.inner.seek(pos)
    }
}

/// Where the bytes of the entry `name` lie in the package `bytes`.
fn data_of(bytes: &[u8], name: &str) -> std::ops::Range<u64> {
    let mut archive = ZipArchive::new(Cursor::new(bytes)).unwrap();
    let entry = archive.by_name(name).unwrap();
    let start = entry.data_start().unwrap();
    start..start + entry.compressed_size()
}

/// A template in `lang` grown by bytes that do not compress, as pictures grow one.
fn large_docx(lang: &str, seed: u64) -> Vec<u8> {
    let mut state = seed | 1;
    let noise: Vec<u8> = (0..512 * 1024)
        .map(|_| {
            state ^= state << 13;
            state ^= state >> 7;
            state ^= state << 17;
            state as u8
        })
        .collect();
    let styles = format!(
        r#"<w:styles><w:docDefaults><w:rPrDefault><w:rPr><w:lang w:val="{lang}"/></w:rPr></w:rPrDefault></w:docDefaults></w:styles>"#
    );
    zip_of(&[
        ("word/document.xml", b"<w:document/>"),
        ("word/media/image1.bin", &noise),
        ("word/styles.xml", styles.as_bytes()),
    ])
}

/// The theme package of [`later_theme_yaml`], with keys of a later Formwork (PRF-06), as
/// Formwork writes it: large stored templates, previews of both languages, an original
/// each, a file this version does not know, and one with an unsafe path (PRF-07).
fn rich_package() -> Vec<u8> {
    let mut package = FamilyPackage::from_bytes(&theme_zip(&later_theme_yaml())).unwrap();
    for (n, lang) in [(1, "fr"), (2, "en")] {
        let template = format!("templates/{lang}.docx");
        package
            .templates
            .insert(template.clone(), large_docx(lang, n));
        let original = original_path(lang, &template);
        package.family.variants[lang].original = Some(original.clone());
        package
            .unknown_files
            .insert(original, large_docx(lang, n + 2));
        package
            .previews
            .insert(lang.into(), previews(n as usize + 1, "word"));
    }
    package
        .unknown_files
        .insert("notes.bin".into(), large_docx("de", 5));
    let mut writer = ZipWriter::new_append(Cursor::new(package.to_bytes().unwrap())).unwrap();
    writer
        .start_file("../x", SimpleFileOptions::default())
        .unwrap();
    writer.write_all(b"x").unwrap();
    writer.finish().unwrap().into_inner()
}

/// The entries of [`rich_package`] that only a whole load reads: the originals and the
/// file this version does not know.
const NEVER_READ: [&str; 3] = ["originals/fr.docx", "originals/en.docx", "notes.bin"];

#[test]
fn a_listing_reads_the_templates_from_their_zip_directories_alone() {
    let bytes = rich_package();
    let full = FamilyPackage::from_bytes(&bytes).unwrap();
    let mut reader = Recording::new(&bytes);
    let listed = FamilyPackage::family_from_reader(&mut reader).unwrap();
    assert_eq!(listed.value, full.family);
    assert_eq!(listed.warnings, full.warnings);
    let ids: BTreeSet<_> = full.warnings.iter().map(|w| w.id).collect();
    assert!(ids.is_superset(&["PRF-07", "SMP-04"].into()), "{ids:?}");
    for template in ["templates/fr.docx", "templates/en.docx"] {
        let data = data_of(&bytes, template);
        let read = reader.bytes_in(&data);
        assert!(
            read > 0 && read < (data.end - data.start) / 20,
            "{template}: {read}"
        );
    }
    for name in NEVER_READ {
        assert_eq!(reader.bytes_in(&data_of(&bytes, name)), 0, "{name}");
    }
    for image in ["previews/fr/1.png", "previews/en/2.png"] {
        let read = reader.bytes_in(&data_of(&bytes, image));
        assert!(read <= PNG_SIGNATURE.len() as u64, "{image}: {read}");
    }
}

#[test]
fn a_stored_template_that_is_not_a_zip_fails_a_listing_as_a_load() {
    let docx = docx_in("fr-FR");
    for broken in [b"not a zip".to_vec(), docx[..docx.len() / 2].to_vec()] {
        let mut package = family_package();
        package.templates.insert("templates/fr.docx".into(), broken);
        let bytes = package.to_bytes().unwrap();
        let full = FamilyPackage::from_bytes(&bytes).unwrap_err().to_string();
        let light = listed(&bytes).unwrap_err().to_string();
        assert_eq!(light, full);
        assert!(full.contains("is not a .docx or .dotx file"), "{full}");
    }
    // Damaged bytes inside a stored template: its CRC-32 tells only a whole read.
    let mut bytes = family_package().to_bytes().unwrap();
    let data = data_of(&bytes, "templates/fr.docx");
    bytes[(data.start + 40) as usize] ^= 0xff;
    assert!(listed(&bytes).is_ok());
    assert!(FamilyPackage::from_bytes(&bytes).is_err());
}

#[test]
fn a_variant_is_what_a_load_gives_reading_only_its_own_entries_whole() {
    let bytes = rich_package();
    let full = FamilyPackage::from_bytes(&bytes).unwrap();
    for lang in [Some("fr"), Some("en-GB"), Some("de"), None] {
        let mut reader = Recording::new(&bytes);
        let read = FamilyPackage::variant_from_reader(&mut reader, lang).unwrap();
        // The variant and its hashes, previews, warnings and PRF-03 for `de`.
        assert_eq!(read, full.variant(lang).unwrap(), "{lang:?}");
        let key = read.value.variant.lang.as_str();
        let other = if key == "fr" { "en" } else { "fr" };
        assert_eq!(read.value.variant.theme_files, full.theme_files);
        assert!(read.value.family.unknown.contains_key("slides"));
        for name in NEVER_READ {
            assert_eq!(reader.bytes_in(&data_of(&bytes, name)), 0, "{name}");
        }
        let images = |lang: &str| -> Vec<String> {
            (1..=full.previews[lang].images.len())
                .map(|n| preview_image(lang, n))
                .collect()
        };
        for image in images(other) {
            let read = reader.bytes_in(&data_of(&bytes, &image));
            assert!(read <= PNG_SIGNATURE.len() as u64, "{image}: {read}");
        }
        let own = images(key)
            .into_iter()
            .chain([format!("templates/{key}.docx")]);
        for name in own.chain(full.theme_files.keys().cloned()) {
            let data = data_of(&bytes, &name);
            assert!(reader.bytes_in(&data) >= data.end - data.start, "{name}");
        }
    }
    let read = FamilyPackage::variant_from_reader(Cursor::new(&bytes), Some("de")).unwrap();
    assert_eq!(read.warnings[0].id, "PRF-03");
}

#[test]
fn previews_of_a_language_are_what_a_load_gives_reading_only_them_whole() {
    let bytes = rich_package();
    let full = FamilyPackage::from_bytes(&bytes).unwrap();
    for lang in [Some("fr"), Some("en-GB"), Some("de"), None] {
        let mut reader = Recording::new(&bytes);
        let read = FamilyPackage::previews_from_reader(&mut reader, lang).unwrap();
        assert_eq!(read, full.variant_previews(lang).unwrap(), "{lang:?}");
        assert_eq!(read.value.word_hash, full.word_hash().unwrap());
        let key = read.value.lang.as_str();
        let names = NEVER_READ.iter().map(|name| name.to_string());
        for name in names.chain(full.theme_files.keys().cloned()) {
            assert_eq!(reader.bytes_in(&data_of(&bytes, &name)), 0, "{name}");
        }
        for (lang, previews) in &full.previews {
            for n in 1..=previews.images.len() {
                let image = data_of(&bytes, &preview_image(lang, n));
                let read = reader.bytes_in(&image);
                match lang == key {
                    true => assert!(read >= image.end - image.start, "{lang} {n}"),
                    false => assert!(read <= PNG_SIGNATURE.len() as u64, "{lang} {n}: {read}"),
                }
            }
        }
    }
}

#[test]
fn a_summary_digest_follows_what_its_hash_covers_and_reads_no_payload() {
    let bytes = rich_package();
    let full = FamilyPackage::from_bytes(&bytes).unwrap();
    let mut reader = Recording::new(&bytes);
    let summary = FamilyPackage::summary_from_reader(&mut reader).unwrap();
    assert_eq!(summary.family, full.family);
    assert_eq!(summary.warnings, full.warnings);
    for (lang, previews) in &full.previews {
        assert_eq!(summary.previews[lang].record, previews.record);
    }
    let names = NEVER_READ.iter().map(|name| name.to_string());
    for name in names.chain(full.theme_files.keys().cloned()) {
        assert_eq!(reader.bytes_in(&data_of(&bytes, &name)), 0, "{name}");
    }

    let summary_of = |package: &FamilyPackage| {
        FamilyPackage::summary_from_reader(Cursor::new(package.to_bytes().unwrap())).unwrap()
    };
    let digests = |summary: &PackageSummary| {
        let previews = |lang: &str| summary.previews[lang].digest.clone();
        (summary.digest.clone(), previews("fr"), previews("en"))
    };
    let before = digests(&summary);
    // Saved again: the same digests, `modified` aside.
    let mut saved = full.clone();
    saved.family.modified = Some("2030-01-01T00:00:00Z".into());
    assert_eq!(digests(&summary_of(&saved)), before);
    // New French images: only the French previews change.
    let mut rendered = full.clone();
    rendered
        .previews
        .insert("fr".into(), previews(4, "libreoffice"));
    let after = digests(&summary_of(&rendered));
    assert_eq!((&after.0, &after.2), (&before.0, &before.2));
    assert_ne!(after.1, before.1);
    // A new logo changes the hash, not what the Word pages draw.
    let mut logo = full.clone();
    logo.theme_files
        .insert("theme/logo.svg".into(), b"<svg/>".to_vec());
    let after = digests(&summary_of(&logo));
    assert_ne!(after.0, before.0);
    assert_eq!((&after.1, &after.2), (&before.1, &before.2));
    // A new template changes both.
    let mut template = full.clone();
    template
        .templates
        .insert("templates/en.docx".into(), large_docx("en", 9));
    let after = digests(&summary_of(&template));
    assert!(after.0 != before.0 && after.1 != before.1 && after.2 != before.2);
}
