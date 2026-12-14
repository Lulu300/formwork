//! What the ONLYOFFICE engine checks in a document before the export: the fonts installed
//! only as variable fonts, whose bold `x2t` prints as regular (PDF-14).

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
    let families = font_families(&parts);
    if let Ok(list) = fs::read_to_string(font_list) {
        let variable_only = variable_only(&list, &families, is_variable_file);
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

/// Whether face `index` of the font file at `path` is variable: it has an `fvar` table. Only
/// its headers and the table directory of the face are read: a collection (`.ttc`) can
/// weigh 20 MB and more.
fn is_variable_file(path: &str, index: u32) -> bool {
    let Ok(mut file) = File::open(path) else {
        return false;
    };
    let Ok(size) = file.metadata().map(|metadata| metadata.len()) else {
        return false;
    };
    let mut head = Vec::new();
    // Extends `head`, the start of the file, to `len` bytes, or to the end of the file.
    let mut read_to = |head: &mut Vec<u8>, len: usize| {
        let more = len.saturating_sub(head.len()) as u64;
        (&mut file).take(more).read_to_end(head).is_ok()
    };
    let number = |head: &[u8], at: usize, width: usize| {
        let bytes = head.get(at..at + width)?;
        Some(bytes.iter().fold(0usize, |n, &b| n << 8 | usize::from(b)))
    };
    if !read_to(&mut head, 12) {
        return false;
    }
    // A collection lists the offset of each face's table directory after its header.
    let start = if head.starts_with(b"ttcf") {
        let Some(faces) = number(&head, 8, 4) else {
            return false;
        };
        if !read_to(&mut head, 12 + 4 * faces) {
            return false;
        }
        match number(&head, 12 + 4 * index as usize, 4) {
            Some(start) => start,
            None => return false,
        }
    } else {
        0
    };
    let tables = read_to(&mut head, start + 12)
        .then(|| number(&head, start + 4, 2))
        .flatten();
    match tables {
        Some(tables) => {
            read_to(&mut head, start + 12 + 16 * tables) && has_fvar(&head, index, size)
        }
        None => false,
    }
}

/// Whether the table directory of face `index`, in `head`, the start of a font file of
/// `size` bytes, lists an `fvar` table that lies in the file.
fn has_fvar(head: &[u8], index: u32, size: u64) -> bool {
    let tag = ttf_parser::Tag::from_bytes(b"fvar");
    ttf_parser::RawFace::parse(head, index).is_ok_and(|face| {
        (face.table_records)
            .binary_search_by(|record| record.tag.cmp(&tag))
            .is_some_and(|(_, table)| u64::from(table.offset) + u64::from(table.length) <= size)
    })
}

#[cfg(test)]
pub(super) mod tests {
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

    /// Whether the font file `data` is variable, read whole.
    fn is_variable(data: &[u8], index: u32) -> bool {
        has_fvar(data, index, data.len() as u64)
    }

    /// PDF-14: a synthetic font file with an `fvar` table is variable, one without is not.
    #[test]
    fn pdf_14_a_font_file_with_an_fvar_table_is_variable() {
        assert!(is_variable(&sfnt(&[b"fvar", b"head"]), 0));
        assert!(!is_variable(&sfnt(&[b"head"]), 0));
        assert!(!is_variable(b"not a font", 0));
    }

    /// PDF-14: the faces of a collection are told apart from their table directories alone;
    /// a table past the end of the file does not count.
    #[test]
    fn pdf_14_the_face_of_a_collection_is_read_from_its_directory() {
        let dir = tempfile::tempdir().unwrap();
        let (static_face, variable_face) = (sfnt(&[b"head"]), sfnt(&[b"fvar", b"head"]));
        let first = 20;
        let second = first + static_face.len();
        let mut collection = b"ttcf\0\x01\0\0\0\0\0\x02".to_vec();
        for offset in [first, second] {
            collection.extend(u32::try_from(offset).unwrap().to_be_bytes());
        }
        collection.extend(&static_face);
        collection.extend(&variable_face);
        // Table data far past the directories, as in a large collection.
        collection.resize(1 << 20, 0);
        let path = dir.path().join("fonts.ttc");
        std::fs::write(&path, &collection).unwrap();
        let path = path.to_str().unwrap();
        assert!(!is_variable_file(path, 0));
        assert!(is_variable_file(path, 1));
        assert!(!is_variable_file(path, 2), "no third face");
        let mut beyond = sfnt(&[b"fvar"]);
        beyond[12 + 8..12 + 12].copy_from_slice(&64u32.to_be_bytes());
        beyond[12 + 12..12 + 16].copy_from_slice(&1u32.to_be_bytes());
        let single = dir.path().join("beyond.ttf");
        std::fs::write(&single, &beyond).unwrap();
        assert!(!is_variable_file(single.to_str().unwrap(), 0));
        assert!(!is_variable_file("/no/such/font.ttf", 0));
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

    /// Writes a DOCX with `parts` into `dir`, as `a.docx`.
    pub(in crate::onlyoffice) fn docx(dir: &Path, parts: &[(&str, &str)]) -> std::path::PathBuf {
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
