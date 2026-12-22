//! Tests of the preview record.

use super::*;

/// A preview reads back from its JSON as it was written, its record included.
#[test]
fn a_preview_reads_back_from_its_json() {
    let preview = Preview {
        lang: "fr".into(),
        record: PreviewRecord {
            pages: 3,
            engine: "libreoffice".into(),
            date: "2026-12-16T10:00:00".into(),
            hash: Some("abc".into()),
        },
        files: vec!["/home/cache/fr/1.png".into()],
    };
    let json = serde_json::to_string(&preview).unwrap();
    assert_eq!(serde_json::from_str::<Preview>(&json).unwrap(), preview);
}
