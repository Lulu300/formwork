//! The version of an installed engine, read from its files without starting it, for the
//! app's Settings (SPEC §14).

use std::fs;
use std::path::Path;

use crate::{Engine, libreoffice, onlyoffice};

/// The version of `engine` on this computer, where its files tell it: the app bundle on
/// macOS, the install folder of the libreoffice.org packages on Linux. `None` elsewhere,
/// and when the engine is not installed. ONLYOFFICE names its suite too, with or without
/// a version.
pub(crate) fn of(engine: Engine) -> Option<String> {
    match engine {
        Engine::Word => word(),
        Engine::LibreOffice => libreoffice::find().and_then(|soffice| libreoffice(&soffice)),
        Engine::OnlyOffice => onlyoffice::find().map(|install| onlyoffice::label(&install)),
    }
}

/// The version of the ONLYOFFICE or Euro-Office app whose converter is `x2t`: its app
/// bundle on macOS (`<app>/Contents/Resources/converter/x2t`), `None` elsewhere.
pub(crate) fn onlyoffice(x2t: &Path) -> Option<String> {
    #[cfg(target_os = "macos")]
    return bundle_version(&x2t.parent()?.parent()?.parent()?.join("Info.plist"));
    #[cfg(not(target_os = "macos"))]
    {
        let _ = x2t;
        None
    }
}

fn word() -> Option<String> {
    #[cfg(target_os = "macos")]
    return bundle_version(Path::new(
        "/Applications/Microsoft Word.app/Contents/Info.plist",
    ));
    #[cfg(not(target_os = "macos"))]
    return None;
}

/// The version of the LibreOffice whose program is `soffice`, a link to it included.
pub(crate) fn libreoffice(soffice: &Path) -> Option<String> {
    let soffice = fs::canonicalize(soffice).ok()?;
    // `LibreOffice.app/Contents/MacOS/soffice` on macOS, `<install>/program/soffice` elsewhere.
    let install = soffice.parent()?.parent()?;
    #[cfg(target_os = "macos")]
    if let Some(version) = bundle_version(&install.join("Info.plist")) {
        return Some(version);
    }
    // A wrapper script, such as Homebrew's `soffice`, runs the app of the Applications folder.
    folder_version(install).or_else(libreoffice_app)
}

/// The version of the LibreOffice app in the Applications folder of macOS.
fn libreoffice_app() -> Option<String> {
    #[cfg(target_os = "macos")]
    return bundle_version(Path::new(
        "/Applications/LibreOffice.app/Contents/Info.plist",
    ));
    #[cfg(not(target_os = "macos"))]
    return None;
}

/// The version in the name of a libreoffice.org install folder, e.g. `25.2` for
/// `/opt/libreoffice25.2`.
fn folder_version(install: &Path) -> Option<String> {
    let version = install.file_name()?.to_str()?.strip_prefix("libreoffice")?;
    let readable = !version.is_empty() && version.chars().all(|c| c.is_ascii_digit() || c == '.');
    readable.then(|| version.to_owned())
}

/// `CFBundleShortVersionString` of a macOS app's `Info.plist`, XML or binary.
#[cfg(any(target_os = "macos", test))]
fn bundle_version(info_plist: &Path) -> Option<String> {
    plist::Value::from_file(info_plist)
        .ok()?
        .as_dictionary()?
        .get("CFBundleShortVersionString")?
        .as_string()
        .map(str::to_owned)
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn a_libreoffice_org_folder_names_its_version() {
        assert_eq!(
            folder_version(Path::new("/opt/libreoffice25.2")).as_deref(),
            Some("25.2")
        );
        assert_eq!(folder_version(Path::new("/usr/lib/libreoffice")), None);
        assert_eq!(folder_version(Path::new("/opt/libreoffice-dev")), None);
    }

    #[test]
    fn an_app_bundle_gives_its_short_version_in_xml_and_binary() {
        let dir = tempfile::tempdir().expect("temp dir");
        let mut info = plist::Dictionary::new();
        info.insert("CFBundleName".into(), "Microsoft Word".into());
        info.insert("CFBundleShortVersionString".into(), "16.89".into());
        let info = plist::Value::Dictionary(info);

        let xml = dir.path().join("xml.plist");
        info.to_file_xml(&xml).expect("XML plist");
        assert_eq!(bundle_version(&xml).as_deref(), Some("16.89"));

        let binary = dir.path().join("binary.plist");
        info.to_file_binary(&binary).expect("binary plist");
        assert_eq!(bundle_version(&binary).as_deref(), Some("16.89"));

        assert_eq!(bundle_version(&dir.path().join("missing.plist")), None);
    }

    #[test]
    fn a_libreoffice_org_install_gives_its_version() {
        let dir = tempfile::tempdir().expect("temp dir");
        let install = dir.path().join("opt/libreoffice7.6");
        fs::create_dir_all(install.join("program")).expect("program folder");
        let soffice = install.join("program/soffice");
        fs::write(&soffice, "").expect("soffice");
        assert_eq!(libreoffice(&soffice).as_deref(), Some("7.6"));
        assert_eq!(libreoffice(&dir.path().join("missing/soffice")), None);
    }
}
