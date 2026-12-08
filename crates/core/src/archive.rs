//! Bounded reads of zip entries, so that a crafted archive (a profile package, a `.docx`
//! file) cannot fill the memory: a small entry may unpack to gigabytes (PRF-07).

use std::io::{self, Read};

use crate::Error;

/// One megabyte, as Formwork states its size limits.
pub const MEGABYTE: u64 = 1024 * 1024;

/// Most bytes of one part of a `.docx` file, unpacked. Word opens no file past 512 MB,
/// and no real part comes near this: a picture in a template is a few megabytes, a long
/// document body tens of megabytes.
pub const MAX_DOCX_PART_BYTES: u64 = 256 * MEGABYTE;

/// Most bytes of all the parts of a `.docx` file together, unpacked: twice the 512 MB of
/// the largest file Word opens, so that a real document never reaches it.
pub const MAX_DOCX_BYTES: u64 = 1024 * MEGABYTE;

/// The bytes of a zip `entry` that declares `size` bytes, or `None` when it holds more
/// than `limit`. The size is checked before reading and while reading, so an entry that
/// declares a small size but unpacks to a huge one stops at the limit.
pub fn read_limited(entry: impl Read, size: u64, limit: u64) -> io::Result<Option<Vec<u8>>> {
    if size > limit {
        return Ok(None);
    }
    // Nothing is reserved ahead: a crafted size must not reserve memory either.
    let mut data = Vec::new();
    entry.take(limit + 1).read_to_end(&mut data)?;
    Ok((data.len() as u64 <= limit).then_some(data))
}

/// The error of a `.docx` part `name` past `limit` bytes unpacked.
pub fn docx_part_too_large(name: &str, limit: u64) -> Error {
    Error::Docx(format!(
        "{name} is larger than {} MB unpacked",
        limit / MEGABYTE
    ))
}

#[cfg(test)]
mod tests {
    use std::io::Cursor;

    use zip::ZipArchive;

    use super::*;
    use crate::profile::tests::zip_of;

    #[test]
    fn an_entry_within_the_limit_is_read_whole() {
        let data = read_limited(&b"abc"[..], 3, 3).unwrap();
        assert_eq!(data.as_deref(), Some(&b"abc"[..]));
    }

    #[test]
    fn a_declared_size_past_the_limit_is_not_read() {
        assert_eq!(read_limited(io::repeat(0), 11, 10).unwrap(), None);
    }

    /// A deflated run of zeros that declares no size stops at the limit while reading.
    #[test]
    fn an_entry_that_unpacks_past_its_declared_size_stops_at_the_limit() {
        let zip = zip_of(&[("bomb.xml", &[0; 64 * 1024])]);
        assert!(zip.len() < 1024, "the zeros are deflated");
        let mut archive = ZipArchive::new(Cursor::new(zip)).unwrap();
        let entry = archive.by_name("bomb.xml").unwrap();
        assert_eq!(read_limited(entry, 0, 1024).unwrap(), None);
        // Exactly `limit` bytes still fit, whatever the declared size.
        let full = vec![0; 1024];
        assert_eq!(read_limited(&full[..], 0, 1024).unwrap(), Some(full));
    }
}
