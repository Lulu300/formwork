//! The PDF checks of `common::check` catch a table of contents with wrong page numbers.

use crate::common;

use common::check::check_pages;

fn pages(texts: &[&str]) -> Vec<String> {
    texts.iter().map(|text| text.to_string()).collect()
}

#[test]
fn entries_must_point_to_a_page_that_shows_their_heading() {
    let right = pages(&[
        "Cover",
        "Table of Contents\n1.\nAlpha\n.....\n3\n2.\nBravo\n.....\n4",
        "1. Alpha",
        "2. Bravo",
    ]);
    assert_eq!(check_pages(&right, true), Ok(2));

    let wrong = pages(&[
        "Cover",
        "Table of Contents\nAlpha\n.....\n4\nBravo\n.....\n4",
        "1. Alpha",
        "2. Bravo",
    ]);
    let error = check_pages(&wrong, true).unwrap_err();
    assert!(error.contains("\"Alpha\" points to page 4"), "{error}");
}

#[test]
fn entries_pointing_to_the_toc_page_fail_although_it_shows_every_title() {
    let toc_page = pages(&["Cover", "Table of Contents\nAlpha\n.....\n2", "Alpha"]);
    let error = check_pages(&toc_page, true).unwrap_err();
    assert!(error.contains("points to page 2"), "{error}");
}

#[test]
fn entries_without_page_numbers_fail() {
    let empty = pages(&["Table of Contents\n1.\n.....\nAlpha\n.....\n", "Alpha"]);
    let error = check_pages(&empty, false).unwrap_err();
    assert!(error.contains("has no page number"), "{error}");

    let no_toc = pages(&["Body only"]);
    assert_eq!(check_pages(&no_toc, false), Ok(0));
    assert!(check_pages(&no_toc, true).is_err());
}

#[test]
fn a_leader_broken_over_several_lines_still_reads_its_page_number() {
    // The text of a TOC exported by Word on macOS.
    let word = pages(&[
        "Cover",
        "Table of Contents \n \n1.\n \nAlpha \n \n.......\n.......\n....\n \n3\n \n2.\n \nBravo\n \n.......\n.......\n..\n \n4\n",
        "1. Alpha",
        "2. Bravo",
    ]);
    assert_eq!(check_pages(&word, true), Ok(2));
}
