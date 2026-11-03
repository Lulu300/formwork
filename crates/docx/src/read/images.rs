//! Where the images of a DOCX go when it becomes Markdown (SPEC §9).

use std::collections::HashMap;
use std::path::{Component, Path, PathBuf};

use formwork_core::metadata::ImageEntry;
use sha2::{Digest, Sha256};

use crate::ImageFile;

/// Decides the Markdown path of each image and which files must be written.
pub struct ImagePlacer {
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
    pub fn new(markdown_path: &Path, manifest: Vec<ImageEntry>) -> Self {
        let name = markdown_path
            .file_stem()
            .map_or_else(|| "document".into(), |s| s.to_string_lossy());
        Self {
            folder: markdown_path
                .parent()
                .unwrap_or(Path::new(""))
                .to_path_buf(),
            assets: PathBuf::from(format!("{name}_assets")),
            manifest,
            placed: HashMap::new(),
            claimed: HashMap::new(),
            unnamed: 0,
            files: Vec::new(),
        }
    }

    /// The path to write in the Markdown for an image part. The same part always gets the same path.
    pub fn place(&mut self, part: &str, data: &[u8]) -> String {
        if let Some(src) = self.placed.get(part) {
            return src.clone();
        }
        let hash = hex(&Sha256::digest(data));
        let wanted = self.wanted_path(part, &hash);
        let path = self.settle(wanted, &hash, data);
        let src = path
            .components()
            .map(|c| c.as_os_str().to_string_lossy())
            .collect::<Vec<_>>()
            .join("/");
        self.placed.insert(part.to_owned(), src.clone());
        src
    }

    /// The images to write: those not already on disk.
    pub fn into_files(self) -> Vec<ImageFile> {
        self.files
    }

    /// The path the image should have before collisions are looked at.
    fn wanted_path(&mut self, part: &str, hash: &str) -> PathBuf {
        let original = self
            .manifest
            .iter()
            .find(|entry| entry.hash == hash)
            .map(|entry| PathBuf::from(entry.path.replace('\\', "/")));
        if let Some(original) = original {
            let inside = original
                .components()
                .all(|c| matches!(c, Component::Normal(_) | Component::CurDir));
            if inside {
                return original.components().collect();
            }
            if let Some(file_name) = original.file_name() {
                return self.assets.join(file_name);
            }
        }
        self.unnamed += 1;
        let extension = Path::new(part)
            .extension()
            .map_or_else(|| "png".into(), |e| e.to_string_lossy().to_lowercase());
        self.assets
            .join(format!("image-{:03}.{extension}", self.unnamed))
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

/// `dir/name.ext` → `dir/name-n.ext`.
fn suffixed(path: &Path, n: u32) -> PathBuf {
    let stem = path.file_stem().unwrap_or_default().to_string_lossy();
    let name = match path.extension() {
        Some(ext) => format!("{stem}-{n}.{}", ext.to_string_lossy()),
        None => format!("{stem}-{n}"),
    };
    path.with_file_name(name)
}

fn hex(bytes: &[u8]) -> String {
    bytes.iter().map(|b| format!("{b:02x}")).collect()
}
