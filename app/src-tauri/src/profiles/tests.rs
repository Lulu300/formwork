//! Tests of the profile commands.

use super::*;
use crate::profiles::ProfileListCache;

#[test]
fn the_profile_list_is_read_again_only_when_the_folder_changed() {
    let dir = tempfile::tempdir().expect("dir");
    let store = ProfileStore::new(dir.path().to_path_buf());
    let cache = ProfileListCache::default();
    let warnings = |cache: &ProfileListCache| cache.list(&store).expect("list").warnings.len();
    assert_eq!(warnings(&cache), 0);

    // A package that cannot be read raises PRF-01 as soon as the folder shows it.
    fs::write(dir.path().join("bad.formwork-profile"), "not a zip").expect("package");
    assert_eq!(warnings(&cache), 1);
    let signature = FolderSignature::of(dir.path().to_path_buf());
    assert_eq!(signature, FolderSignature::of(dir.path().to_path_buf()));

    // Other files do not count; a changed size does.
    fs::write(dir.path().join("notes.txt"), "x").expect("note");
    assert_eq!(signature, FolderSignature::of(dir.path().to_path_buf()));
    fs::write(dir.path().join("bad.formwork-profile"), "not a zip, longer").expect("package");
    assert_ne!(signature, FolderSignature::of(dir.path().to_path_buf()));
}
