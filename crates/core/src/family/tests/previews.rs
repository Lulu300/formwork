//! Tests of the preview images and their records.

use super::*;

#[test]
fn previews_round_trip_and_do_not_change_the_hash() {
    let mut package = family_package();
    let hash = package.hash().unwrap();
    package.previews.insert("fr".into(), previews(6, "word"));
    package
        .previews
        .insert("en".into(), previews(2, "libreoffice"));
    assert_eq!(package.hash().unwrap(), hash);

    let bytes = package.to_bytes().unwrap();
    let mut zip = ZipArchive::new(Cursor::new(bytes.as_slice())).unwrap();
    let names: BTreeSet<String> = zip
        .file_names()
        .map(|name| name.unwrap().into_owned())
        .collect();
    for name in [
        "previews/fr/previews.yaml",
        "previews/fr/1.png",
        "previews/fr/4.png",
        "previews/en/2.png",
    ] {
        assert!(names.contains(name), "{name} missing from {names:?}");
    }
    assert!(!names.contains("previews/fr/5.png"));
    let mut record = String::new();
    zip.by_name("previews/fr/previews.yaml")
        .unwrap()
        .read_to_string(&mut record)
        .unwrap();
    assert!(
        record.contains("pages: 6") && record.contains("engine: word"),
        "{record}"
    );

    let read = FamilyPackage::from_bytes(&bytes).unwrap();
    assert_eq!(read, package);
    assert_eq!(read.hash().unwrap(), hash);
}

#[test]
fn previews_of_a_variant_the_family_lacks_are_not_written() {
    let mut package = family_package();
    package.previews.insert("de".into(), previews(1, "word"));
    let read = FamilyPackage::from_bytes(&package.to_bytes().unwrap()).unwrap();
    assert!(read.previews.is_empty());
}

#[test]
fn prf_05_unreadable_previews_are_left_out_with_a_warning() {
    let fr = |name: &str, data: Vec<u8>| (format!("previews/fr/{name}"), data);
    let cases = [
        (
            "previews.yaml",
            vec![fr("previews.yaml", b"pages: many".to_vec())],
        ),
        (
            "image 2 of 2 is missing",
            vec![fr("previews.yaml", record(2)), fr("1.png", png(1))],
        ),
        (
            "image 1 is not a PNG file",
            vec![
                fr("previews.yaml", record(1)),
                fr("1.png", b"GIF89a".to_vec()),
            ],
        ),
    ];
    for (reason, extra) in cases {
        let package = package_with(extra);
        assert!(
            package.previews.contains_key("en"),
            "the other variant keeps its previews"
        );
        assert!(!package.previews.contains_key("fr"));
        let [warning] = package.warnings.as_slice() else {
            panic!("one warning expected: {:?}", package.warnings);
        };
        assert_eq!(warning.id, "PRF-05");
        assert!(warning.message.contains(reason), "{}", warning.message);
    }
    assert!(package_with(Vec::new()).warnings.is_empty());
}

#[test]
fn at_most_four_preview_images_are_read() {
    let mut extra: Entries = vec![("previews/fr/previews.yaml".into(), record(9))];
    extra.extend((1..=9).map(|n| (format!("previews/fr/{n}.png"), png(n))));
    let package = package_with(extra);
    assert_eq!(package.previews["fr"].images.len(), PREVIEW_PAGES);
    assert_eq!(package.previews["fr"].record.pages, 9);
}
