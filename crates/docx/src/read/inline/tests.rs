//! Tests of the nesting of formatted runs.

use super::nesting::{FORMATS, nest, push_leaf, wrap};
use super::*;
use crate::model::push_inline;

/// [`nest`] as it was: the atoms split around each outer span and nested again.
fn nest_by_splits(mut atoms: Vec<Atom>) -> Vec<Inline> {
    let mut best: Option<(usize, usize, usize)> = None;
    for (index, (bit, _)) in FORMATS.iter().enumerate() {
        if let Some((start, len)) = longest_span(&atoms, *bit)
            && best.is_none_or(|(_, best_len, _)| len > best_len)
        {
            best = Some((start, len, index));
        }
    }
    let Some((start, len, index)) = best else {
        let mut out = Vec::new();
        for atom in atoms {
            push_leaf(&mut out, atom.leaf);
        }
        return out;
    };
    let (bit, make) = FORMATS[index];
    let after = atoms.split_off(start + len);
    let mut span = atoms.split_off(start);
    for atom in &mut span {
        atom.fmt &= !bit;
    }
    let mut out = nest_by_splits(atoms);
    for inline in wrap(make, nest_by_splits(span))
        .into_iter()
        .chain(nest_by_splits(after))
    {
        push_inline(&mut out, inline);
    }
    out
}

/// The first longest run of consecutive atoms that have the format.
fn longest_span(atoms: &[Atom], bit: u8) -> Option<(usize, usize)> {
    let mut best: Option<(usize, usize)> = None;
    let mut start = None;
    for (index, atom) in atoms.iter().enumerate().chain([(
        atoms.len(),
        &Atom {
            fmt: 0,
            leaf: Leaf::PageBreak,
        },
    )]) {
        match (atom.fmt & bit != 0, start) {
            (true, None) => start = Some(index),
            (false, Some(from)) => {
                if best.is_none_or(|(_, len)| index - from > len) {
                    best = Some((from, index - from));
                }
                start = None;
            }
            _ => {}
        }
    }
    best
}

#[test]
fn inl_01_nesting_from_indexed_runs_is_nesting_by_splits() {
    let mut seed: u64 = 5;
    let mut next = |below: usize| {
        seed = seed
            .wrapping_mul(6364136223846793005)
            .wrapping_add(1442695040888963407);
        (seed >> 33) as usize % below
    };
    for _ in 0..3000 {
        let atoms: Vec<Atom> = (0..next(14))
            .map(|_| {
                let leaf = match next(6) {
                    0 => Leaf::Code("c".into()),
                    1 => Leaf::Inline(Inline::Math("m".into())),
                    2 => Leaf::Text(" ".into()),
                    3 => Leaf::Inline(Inline::LineBreak),
                    _ => Leaf::Text(["a", "b ", " c"][next(3)].into()),
                };
                // Mostly two formats, so that runs meet and cross.
                let fmt = match next(4) {
                    0 => next(64) as u8,
                    _ => [0, ITALIC, BOLD, ITALIC | BOLD][next(4)],
                };
                Atom { fmt, leaf }
            })
            .collect();
        assert_eq!(nest(atoms.clone()), nest_by_splits(atoms));
    }
}

#[test]
fn inl_01_many_formatted_runs_nest_in_linear_time() {
    crate::linear_time::assert_linear(20_000, |count| {
        let atoms: Vec<Atom> = (0..count)
            .map(|i| Atom {
                fmt: [BOLD, 0, ITALIC, 0, BOLD | ITALIC, 0][i % 6],
                leaf: Leaf::Text(format!("w{i} ")),
            })
            .collect();
        nest(atoms);
    });
}
