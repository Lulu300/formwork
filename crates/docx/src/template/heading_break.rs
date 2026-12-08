//! The page breaks after the headings of chosen levels (`layout.headings.page_break_after`,
//! LAY-12): a page break block after each one, which reading takes out again.

use formwork_core::{Error, Profile, Warning, message};

use super::toc_break::starts_page;
use crate::model::Block;
use crate::package::Package;
use crate::read::Styles;
use crate::write::visit_blocks;

/// Adds a page break after each body heading of a level `profile` breaks after, unless
/// the next block starts a page itself: a page break, a block whose style starts a page
/// (a `page_break_before` heading), or the end of the body. Run once the layout rules are
/// in the styles of `package`. A heading inside a quote, an alert or a list gets none,
/// with a warning: a break there would split its container.
pub(crate) fn add_breaks(
    blocks: &mut Vec<Block>,
    package: &Package,
    profile: &Profile,
) -> Result<Vec<Warning>, Error> {
    let after = profile.layout.rules().page_break_after;
    if !after.contains(&true) {
        return Ok(Vec::new());
    }
    let mut warnings = Vec::new();
    for block in blocks
        .iter()
        .filter(|b| !matches!(b, Block::Heading { .. }))
    {
        visit_blocks(std::slice::from_ref(block), &mut |inner| {
            if let Block::Heading { level, .. } = inner
                && breaks_after(&after, inner)
            {
                warnings.push(Warning::new(message::lay_12_nested(level)));
            }
        });
    }
    let styles = Styles::read(package, profile)?;
    for at in (0..blocks.len()).rev() {
        if breaks_after(&after, &blocks[at])
            && !next_starts_page(blocks.get(at + 1), package, profile, &styles)?
        {
            blocks.insert(at + 1, Block::PageBreak);
        }
    }
    Ok(warnings)
}

/// Removes the page breaks [`add_breaks`] writes, so they do not come back as
/// `<!-- pagebreak -->` (LAY-01). A break it never writes is kept: one at the end of the
/// body, or before a block that starts a page itself.
pub(crate) fn remove_breaks(
    blocks: &mut Vec<Block>,
    package: &Package,
    profile: &Profile,
) -> Result<(), Error> {
    let after = profile.layout.rules().page_break_after;
    if !after.contains(&true) {
        return Ok(());
    }
    let styles = Styles::read(package, profile)?;
    for at in (0..blocks.len().saturating_sub(1)).rev() {
        if breaks_after(&after, &blocks[at])
            && blocks[at + 1] == Block::PageBreak
            && !next_starts_page(blocks.get(at + 2), package, profile, &styles)?
        {
            blocks.remove(at + 1);
        }
    }
    Ok(())
}

/// Whether `block` is a heading of a level in `after`, index 0 being level 1.
fn breaks_after(after: &[bool], block: &Block) -> bool {
    match block {
        Block::Heading { level, .. } => usize::from(*level)
            .checked_sub(1)
            .and_then(|index| after.get(index))
            .is_some_and(|on| *on),
        _ => false,
    }
}

/// Whether the body after a heading starts a new page without a break of its own: it
/// ends (`None`), or its next block is a page break or has a style that starts a page.
fn next_starts_page(
    next: Option<&Block>,
    package: &Package,
    profile: &Profile,
    styles: &Styles,
) -> Result<bool, Error> {
    match next {
        None | Some(Block::PageBreak) => Ok(true),
        Some(next) => starts_page(next, package, profile, styles),
    }
}
