//! What the ONLYOFFICE engine checks in a document before the export: a table of contents,
//! whose page numbers `x2t` leaves as stored (PDF-15), and the fonts installed only as
//! variable fonts, whose bold `x2t` prints as regular (PDF-14).

use std::collections::BTreeSet;
use std::fs::{self, File};
use std::io::Read;
use std::path::Path;
use std::sync::LazyLock;

use formwork_core::{Warning, message};
use regex::Regex;
use serde_json::Value;

/// The warnings for `docx` exported with the font list `font_list`. A document or font list
/// that cannot be read gives none: `x2t` reports a broken document itself.
pub(super) fn warnings(docx: &Path, font_list: &Path) -> Vec<Warning> {
    let Some(parts) = xml_parts(docx) else {
        return Vec::new();
    };
    let mut warnings = Vec::new();
    if parts
        .iter()
        .any(|(name, xml)| name == "word/document.xml" && has_toc(xml))
    {
        warnings.push(Warning::new(message::pdf_15_toc_not_updated()));
    }
    let families = font_families(&parts);
    if let Ok(list) = fs::read_to_string(font_list) {
        let variable_only = variable_only(&list, &families, |path, index| {
            fs::read(path).is_ok_and(|data| is_variable(&data, index))
        });
        for family in variable_only {
            warnings.push(Warning::new(message::pdf_14_variable_font(family)));
        }
    }
    warnings
}

/// The XML parts of the document under `word/`, its theme included, with their names. The
/// font table is left out: it may name fonts the document never uses.
fn xml_parts(docx: &Path) -> Option<Vec<(String, String)>> {
    let mut archive = zip::ZipArchive::new(File::open(docx).ok()?).ok()?;
    let mut parts = Vec::new();
    for index in 0..archive.len() {
        let mut entry = archive.by_index(index).ok()?;
        let name = entry.name().ok()?.into_owned();
        if name.starts_with("word/") && name.ends_with(".xml") && name != "word/fontTable.xml" {
            let mut xml = String::new();
            entry.read_to_string(&mut xml).ok()?;
            parts.push((name, xml));
        }
    }
    Some(parts)
}

/// Whether the body `xml` holds a `TOC` field, simple or complex.
fn has_toc(xml: &str) -> bool {
    static TOC: LazyLock<Regex> = LazyLock::new(|| {
        Regex::new(r#"(?:<w:instrText\b[^>]*>|\bw:instr=")\s*TOC\b"#).expect("valid regex")
    });
    TOC.is_match(xml)
}

/// The font families the parts name for Latin text: `w:rFonts` `w:ascii` and `w:hAnsi`, and
/// the theme's major and minor Latin fonts, which the styles use by default.
fn font_families(parts: &[(String, String)]) -> BTreeSet<String> {
    static RUN_FONTS: LazyLock<Regex> =
        LazyLock::new(|| Regex::new(r"<w:rFonts\b[^>]*>").expect("valid regex"));
    static LATIN: LazyLock<Regex> =
        LazyLock::new(|| Regex::new(r#"\bw:(?:ascii|hAnsi)="([^"]*)""#).expect("valid regex"));
    static THEME: LazyLock<Regex> = LazyLock::new(|| {
        Regex::new(r#"<a:latin\b[^>]*\btypeface="([^"]*)""#).expect("valid regex")
    });
    let mut families = BTreeSet::new();
    for (_, xml) in parts {
        let run_fonts = RUN_FONTS
            .find_iter(xml)
            .flat_map(|tag| LATIN.captures_iter(tag.as_str()));
        for name in run_fonts.chain(THEME.captures_iter(xml)) {
            let family = unescape(&name[1]);
            if !family.trim().is_empty() {
                families.insert(family);
            }
        }
    }
    families
}

/// `text` with the five XML entities replaced.
fn unescape(text: &str) -> String {
    text.replace("&lt;", "<")
        .replace("&gt;", ">")
        .replace("&quot;", "\"")
        .replace("&apos;", "'")
        .replace("&amp;", "&")
}

/// The families of `families` that the font list `list` (`AllFonts.js`) has only as a
/// variable font: their regular face (else their first one) is variable, as `variable`
/// says of a font file and face index, and they have no static bold face. A family the
/// list does not have is left out: `x2t` replaces it with another font.
fn variable_only(
    list: &str,
    families: &BTreeSet<String>,
    variable: impl Fn(&str, u32) -> bool,
) -> Vec<String> {
    let (Some(files), Some(infos)) = (
        section(list, "__fonts_files"),
        section(list, "__fonts_infos"),
    ) else {
        return Vec::new();
    };
    // Each info is [name, regular, its face index, italic, …, bold, …, bold italic, …];
    // a missing face is -1.
    let face = |info: &[Value], slot: usize| {
        let file = info.get(1 + 2 * slot)?.as_u64()?;
        let index = info.get(2 + 2 * slot)?.as_u64()?;
        let path = files.get(usize::try_from(file).ok()?)?.as_str()?;
        Some((path, u32::try_from(index).ok()?))
    };
    let mut found = Vec::new();
    for info in infos.iter().filter_map(Value::as_array) {
        let Some(name) = info.first().and_then(Value::as_str) else {
            continue;
        };
        let Some(family) = families.iter().find(|f| f.eq_ignore_ascii_case(name)) else {
            continue;
        };
        let Some(main) = (0..4).find_map(|slot| face(info, slot)) else {
            continue;
        };
        let bold_is_static = face(info, 2).is_some_and(|(path, index)| !variable(path, index));
        if !bold_is_static && variable(main.0, main.1) && !found.contains(family) {
            found.push(family.clone());
        }
    }
    found
}

/// The JSON value assigned to `window["<name>"]` in a font list.
fn section(list: &str, name: &str) -> Option<Vec<Value>> {
    let marker = format!("window[\"{name}\"] = ");
    let value = &list[list.find(&marker)? + marker.len()..];
    let end = value.find("];")?;
    serde_json::from_str(&value[..=end]).ok()
}

/// Whether face `index` of the font file `data` is a variable font (it has an `fvar`
/// table). A file that cannot be read counts as static.
fn is_variable(data: &[u8], index: u32) -> bool {
    ttf_parser::RawFace::parse(data, index)
        .is_ok_and(|face| face.table(ttf_parser::Tag::from_bytes(b"fvar")).is_some())
}

#[cfg(test)]
mod tests {
    use std::io::Write;

    use super::*;

    /// A font list with Inter as one variable file, Arial with static faces, and Dual with a
    /// variable regular face but a static bold one.
    const LIST: &str = r#"window["__all_fonts_js_version__"] = 2;

window["__fonts_files"] = [
"/f/Inter-VariableFont_opsz,wght.ttf",
"/f/Arial.ttf",
"/f/Arial Bold.ttf",
"/f/Dual-Variable.ttf",
"/f/Dual-Bold.ttf"
];

window["__fonts_infos"] = [
["Arial",1,0,-1,-1,2,0,-1,-1],
["Dual",3,0,-1,-1,4,0,-1,-1],
["Inter",0,0,-1,-1,-1,-1,-1,-1]
];

window["__fonts_ranges"] = [
0,31,77
];
"#;

    fn families(names: &[&str]) -> BTreeSet<String> {
        names.iter().map(|name| name.to_string()).collect()
    }

    fn variable_file(path: &str, _: u32) -> bool {
        path.contains("Variable")
    }

    /// PDF-14: a family the document uses that the list has only as a variable font.
    #[test]
    fn pdf_14_a_family_installed_only_as_a_variable_font_is_named() {
        let all = families(&["Arial", "Dual", "inter", "Missing"]);
        assert_eq!(variable_only(LIST, &all, variable_file), ["inter"]);
        assert!(variable_only(LIST, &families(&["Arial"]), variable_file).is_empty());
        assert!(variable_only("not a font list", &all, variable_file).is_empty());
    }

    /// PDF-14: a synthetic font file with an `fvar` table is variable, one without is not.
    #[test]
    fn pdf_14_a_font_file_with_an_fvar_table_is_variable() {
        assert!(is_variable(&sfnt(&[b"fvar", b"head"]), 0));
        assert!(!is_variable(&sfnt(&[b"head"]), 0));
        assert!(!is_variable(b"not a font", 0));
    }

    /// A TrueType font file with empty tables named `tags`: only its table directory.
    fn sfnt(tags: &[&[u8; 4]]) -> Vec<u8> {
        let count = u16::try_from(tags.len()).unwrap();
        let mut data = vec![0, 1, 0, 0];
        data.extend(count.to_be_bytes());
        data.extend([0; 6]);
        for tag in tags {
            data.extend(*tag);
            data.extend([0; 4]);
            data.extend(0u32.to_be_bytes());
            data.extend(0u32.to_be_bytes());
        }
        data
    }

    /// Writes a DOCX with `parts` into `dir`.
    fn docx(dir: &Path, parts: &[(&str, &str)]) -> std::path::PathBuf {
        let path = dir.join("a.docx");
        let mut zip = zip::ZipWriter::new(File::create(&path).unwrap());
        for (name, content) in parts {
            zip.start_file(*name, zip::write::SimpleFileOptions::default())
                .unwrap();
            zip.write_all(content.as_bytes()).unwrap();
        }
        zip.finish().unwrap();
        path
    }

    const BODY_WITH_TOC: &str = r#"<w:document><w:body><w:p><w:r><w:fldChar w:fldCharType="begin"/></w:r><w:r><w:instrText xml:space="preserve"> TOC \o "1-3" \h \z \u </w:instrText></w:r></w:p></w:body></w:document>"#;

    /// PDF-15: a document with a table of contents warns; one without does not.
    #[test]
    fn pdf_15_a_document_with_a_toc_warns() {
        let dir = tempfile::tempdir().unwrap();
        let list = dir.path().join("AllFonts.js");
        fs::write(&list, LIST).unwrap();
        let with = docx(dir.path(), &[("word/document.xml", BODY_WITH_TOC)]);
        let keys: Vec<_> = warnings(&with, &list)
            .into_iter()
            .map(|warning| warning.text.key())
            .collect();
        assert_eq!(keys, ["PDF-15.toc-not-updated"]);

        let without = docx(
            dir.path(),
            &[("word/document.xml", "<w:document><w:body/></w:document>")],
        );
        assert!(warnings(&without, &list).is_empty());
        assert!(warnings(&dir.path().join("missing.docx"), &list).is_empty());
        assert!(has_toc(
            r#"<w:fldSimple w:instr=" TOC \o &quot;1-3&quot;">"#
        ));
        assert!(!has_toc("<w:instrText> PAGEREF _Toc1 \\h </w:instrText>"));
    }

    #[test]
    fn the_fonts_are_those_of_runs_styles_and_theme_not_the_font_table() {
        let dir = tempfile::tempdir().unwrap();
        let path = docx(
            dir.path(),
            &[
                (
                    "word/styles.xml",
                    r#"<w:rFonts w:ascii="Inter" w:hAnsi="Inter" w:cs="Mangal"/>"#,
                ),
                (
                    "word/document.xml",
                    r#"<w:rFonts w:hAnsi="A &amp; B"/><w:t>w:ascii="Not"</w:t>"#,
                ),
                (
                    "word/theme/theme1.xml",
                    r#"<a:majorFont><a:latin typeface="Aptos Display"/><a:ea typeface=""/></a:majorFont><a:minorFont><a:latin typeface=""/></a:minorFont>"#,
                ),
                ("word/fontTable.xml", r#"<w:rFonts w:ascii="Unused"/>"#),
                ("customXml/item1.xml", r#"<w:rFonts w:ascii="Other"/>"#),
            ],
        );
        let parts = xml_parts(&path).unwrap();
        assert_eq!(
            font_families(&parts),
            families(&["A & B", "Aptos Display", "Inter"])
        );
    }
}
