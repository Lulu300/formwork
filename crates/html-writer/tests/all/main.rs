//! The crate's integration tests, built as one test binary.

mod page;
mod slots;
mod themes;

/// Panics where `html` nests what HTML5 forbids: a link in a link, or a figure in a
/// paragraph or a span.
fn assert_valid_nesting(html: &str) {
    let tags = regex::Regex::new(r"<(/?)(a|p|span|figure)[\s>]").unwrap();
    let (mut links, mut phrasing) = (0usize, 0usize);
    for tag in tags.captures_iter(html) {
        let closing = &tag[1] == "/";
        match (&tag[2], closing) {
            ("a", false) => {
                assert_eq!(links, 0, "a link in a link: {html}");
                links += 1;
            }
            ("a", true) => links -= 1,
            ("p" | "span", false) => phrasing += 1,
            ("p" | "span", true) => phrasing -= 1,
            ("figure", false) => assert_eq!(phrasing, 0, "a figure in a p or span: {html}"),
            _ => {}
        }
    }
}
