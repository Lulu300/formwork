//! Where the images of a DOCX go when it becomes Markdown (SPEC §9).

use std::collections::HashMap;
use std::path::{Component, Path, PathBuf};

use formwork_core::metadata::ImageEntry;
use image::ImageFormat;

use crate::ImageFile;
use crate::package::sha256_hex;
use crate::write::image::find_file;

/// Decides the Markdown path of each image and which files must be written.
pub(crate) struct ImagePlacer {
    folder: PathBuf,
    assets: PathBuf,
    manifest: Vec<ImageEntry>,
    /// Image part → path written in the Markdown.
    placed: HashMap<String, String>,
    /// Paths claimed by this run, with the hash of their content.
    claimed: HashMap<PathBuf, String>,
    unnamed: u32,
    files: Vec<ImageFile>,
}

impl ImagePlacer {
    /// A placer for the Markdown file at `markdown_path`, with the image manifest of the DOCX.
    pub(crate) fn new(markdown_path: &Path, manifest: Vec<ImageEntry>) -> Self {
        let name = markdown_path
            .file_stem()
            .map_or_else(|| "document".into(), |s| s.to_string_lossy());
        // A bare file name lies in the current folder: the image search walks it, which
        // finds an image whose name differs only by case on any file system (IMG-10).
        let folder = match markdown_path.parent() {
            Some(parent) if !parent.as_os_str().is_empty() => parent,
            _ => Path::new("."),
        };
        Self {
            folder: folder.to_path_buf(),
            assets: PathBuf::from(format!("{name}_assets")),
            manifest,
            placed: HashMap::new(),
            claimed: HashMap::new(),
            unnamed: 0,
            files: Vec::new(),
        }
    }

    /// The path to write in the Markdown for an image part. The same part always gets the same path.
    pub(crate) fn place(&mut self, part: &str, data: &[u8]) -> String {
        if let Some(src) = self.placed.get(part) {
            return src.clone();
        }
        let hash = sha256_hex(data);
        let src = self.unchanged_on_disk(&hash).unwrap_or_else(|| {
            let wanted = self.wanted_path(part, &hash, data);
            self.settle(wanted, &hash, data)
                .components()
                .map(|c| c.as_os_str().to_string_lossy())
                .collect::<Vec<_>>()
                .join("/")
        });
        self.placed.insert(part.to_owned(), src.clone());
        src
    }

    /// The images to write: those not already on disk.
    pub(crate) fn into_files(self) -> Vec<ImageFile> {
        self.files
    }

    /// The original path of an image unchanged since generation, when that file is
    /// still in the Markdown folder. Nothing is written, even when the file on disk
    /// differs from the embedded bytes: those may be a conversion of it (IMG-04).
    fn unchanged_on_disk(&self, hash: &str) -> Option<String> {
        let entry = self.manifest.iter().find(|entry| entry.hash == hash)?;
        inside_path(&entry.path)?;
        find_file(&entry.path, &self.folder).map(|_| entry.path.clone())
    }

    /// The path the image should have before collisions are looked at.
    fn wanted_path(&mut self, part: &str, hash: &str, data: &[u8]) -> PathBuf {
        let original = self
            .manifest
            .iter()
            .find(|entry| entry.hash == hash)
            .and_then(|entry| {
                inside_path(&entry.path).or_else(|| {
                    // Outside the folder only the file name is kept; a URI has none.
                    let name = original_path(&entry.path).file_name()?.to_owned();
                    (!is_uri(&entry.path)).then(|| self.assets.join(name))
                })
            });
        if let Some(original) = original {
            return with_real_extension(original, data);
        }
        self.unnamed += 1;
        let extension = Path::new(part)
            .extension()
            .map_or_else(|| "png".into(), |e| e.to_string_lossy().to_lowercase());
        let name = format!("image-{:03}.{extension}", self.unnamed);
        with_real_extension(self.assets.join(name), data)
    }

    /// Reuses an identical file, or adds `-2`, `-3`… to the name until it is free.
    fn settle(&mut self, wanted: PathBuf, hash: &str, data: &[u8]) -> PathBuf {
        for n in 1.. {
            let candidate = if n == 1 {
                wanted.clone()
            } else {
                suffixed(&wanted, n)
            };
            match self.claimed.get(&candidate) {
                Some(claimed) if claimed == hash => return candidate,
                Some(_) => continue,
                None => {}
            }
            match std::fs::read(self.folder.join(&candidate)) {
                Ok(existing) if existing == data => {
                    self.claimed.insert(candidate.clone(), hash.to_owned());
                    return candidate;
                }
                Ok(_) => continue,
                Err(_) => {
                    self.claimed.insert(candidate.clone(), hash.to_owned());
                    self.files.push(ImageFile {
                        path: candidate.clone(),
                        data: data.to_vec(),
                    });
                    return candidate;
                }
            }
        }
        unreachable!("an unbounded range always yields a free name")
    }
}

/// A manifest path as a file path with `/` separators.
fn original_path(path: &str) -> PathBuf {
    PathBuf::from(path.replace('\\', "/"))
}

/// The manifest path as a path inside the Markdown folder; `None` for a URI
/// (`data:`…), a drive or absolute path, or a path that leaves the folder (`..`).
fn inside_path(path: &str) -> Option<PathBuf> {
    if colon_prefix(path).is_some() {
        return None;
    }
    let path = original_path(path);
    path.components()
        .all(|c| matches!(c, Component::Normal(_) | Component::CurDir))
        .then(|| path.components().collect())
}

/// True for a URI such as `data:image/png;base64,…`: a scheme longer than a drive letter.
fn is_uri(path: &str) -> bool {
    colon_prefix(path).is_some_and(|prefix| prefix.len() > 1)
}

/// What comes before a leading `scheme:` or drive `C:`, if the path starts with one.
fn colon_prefix(path: &str) -> Option<&str> {
    let (prefix, _) = path.split_once(':')?;
    let valid = prefix.starts_with(|c: char| c.is_ascii_alphabetic())
        && prefix
            .chars()
            .all(|c| c.is_ascii_alphanumeric() || "+-.".contains(c));
    valid.then_some(prefix)
}

/// `path` with the extension of the format `data` is in, so converted bytes never
/// keep the original's extension: `photo.webp` holding PNG becomes `photo.png` (IMG-04).
fn with_real_extension(path: PathBuf, data: &[u8]) -> PathBuf {
    // SVG, and formats the image crate does not know, keep their name.
    let Ok(format) = image::guess_format(data) else {
        return path;
    };
    let named = path.extension().and_then(ImageFormat::from_extension);
    match format.extensions_str().first() {
        Some(extension) if named != Some(format) => path.with_extension(extension),
        _ => path,
    }
}

/// `dir/name.ext` → `dir/name-n.ext`.
fn suffixed(path: &Path, n: u32) -> PathBuf {
    let stem = path.file_stem().unwrap_or_default().to_string_lossy();
    let name = match path.extension() {
        Some(ext) => format!("{stem}-{n}.{}", ext.to_string_lossy()),
        None => format!("{stem}-{n}"),
    };
    path.with_file_name(name)
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn img_10_a_bare_file_name_searches_the_current_folder() {
        // An empty folder cannot be walked, so a case mismatch was missed on Linux and a
        // second copy of the image written.
        assert_eq!(
            ImagePlacer::new(Path::new("doc.md"), Vec::new()).folder,
            Path::new(".")
        );
        assert_eq!(
            ImagePlacer::new(Path::new("a/doc.md"), Vec::new()).folder,
            Path::new("a")
        );
    }
}
