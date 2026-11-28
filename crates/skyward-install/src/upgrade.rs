//! A newer build of Skyward, as its release zips it: the image in the zip,
//! checked to be Skyward for this phone, and the recovery partition it goes
//! into.

use crate::image;
use anyhow::{ensure, Context, Result};
use std::fs::File;
use std::io::{Cursor, Read};
use std::path::Path;

const PARTITION: &str = "recovery";

/// The image the zip at `path` holds, its only entry, read whole.
pub fn unzip(path: &Path) -> Result<Vec<u8>> {
    let file = File::open(path).with_context(|| format!("open {}", path.display()))?;
    let mut zip = zip::ZipArchive::new(file).with_context(|| format!("read {} as a zip", path.display()))?;
    ensure!(zip.len() == 1, "{} holds {} entries, and a release's zip holds its image alone", path.display(), zip.len());
    let mut entry = zip.by_index(0).context("open the image in the zip")?;
    ensure!(entry.name().ends_with(".img"), "the zip holds {}, which is not an image", entry.name());
    let mut image = Vec::with_capacity(entry.size() as usize);
    entry.read_to_end(&mut image).context("unzip the image")?;
    Ok(image)
}

/// Check that `image` is Skyward, packed for the phone `codename` names.
pub fn check(image: &[u8], codename: &str) -> Result<()> {
    let config = image::device_config(&mut Cursor::new(image)).context("look into the image")?.context("the image is not Skyward")?;
    let config = std::str::from_utf8(&config).context("the image's device configuration is not text")?;
    let named = skyward_config::codename(config).context("read the image's device configuration")?;
    ensure!(named == codename, "the image is Skyward for {named}, not for {codename}");
    Ok(())
}

/// Write `image` into the recovery partition, among the links in `dir`, and
/// read it back; `progress` hears the bytes so far, of all.
pub fn write(dir: &Path, image: &[u8], progress: &mut dyn FnMut(u64, u64)) -> Result<()> {
    let device = image::device(dir, PARTITION);
    image::flash(&mut Cursor::new(image), image.len() as u64, std::slice::from_ref(&device), progress)
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::image::samples::{recovery, skyward_for};
    use std::io::Write;

    /// A zip of `entries`, each a name and what it holds.
    fn zipped(entries: &[(&str, &[u8])]) -> tempfile::NamedTempFile {
        let file = tempfile::NamedTempFile::new().unwrap();
        let mut zip = zip::ZipWriter::new(file.reopen().unwrap());
        for (name, data) in entries {
            zip.start_file(*name, zip::write::SimpleFileOptions::default()).unwrap();
            zip.write_all(data).unwrap();
        }
        zip.finish().unwrap();
        file
    }

    #[test]
    fn the_image_in_a_releases_zip_is_taken_whole() {
        let image = skyward_for("p3q");
        let zip = zipped(&[("skyward-v0.1.4-p3q-G9980ZHSGHZB1.img", &image)]);
        assert_eq!(unzip(zip.path()).unwrap(), image);
        let two = zipped(&[("a.img", &image), ("b.img", &image)]);
        assert!(unzip(two.path()).is_err(), "a zip with more than the image");
        let other = zipped(&[("notes.txt", b"not an image")]);
        assert!(unzip(other.path()).is_err());
        let unzipped = tempfile::NamedTempFile::new().unwrap();
        std::fs::write(unzipped.path(), &image).unwrap();
        assert!(unzip(unzipped.path()).is_err(), "an image that is not zipped");
    }

    #[test]
    fn only_skyward_for_this_phone_goes_in() {
        assert!(check(&skyward_for("p3q"), "p3q").is_ok());
        let e = check(&skyward_for("y2q"), "p3q").unwrap_err();
        assert_eq!(e.to_string(), "the image is Skyward for y2q, not for p3q");
        assert_eq!(check(&recovery(false), "p3q").unwrap_err().to_string(), "the image is not Skyward");
        assert!(check(&recovery(true), "p3q").is_err(), "a device configuration that names no phone");
    }

    #[test]
    fn the_build_is_written_and_read_back() {
        let (older, newer) = (recovery(true), skyward_for("p3q"));
        let size = older.len().max(newer.len()) + 4096;
        let dir = tempfile::tempdir().unwrap();
        let mut bytes = older.clone();
        bytes.resize(size, 0);
        std::fs::write(dir.path().join("recovery"), bytes).unwrap();
        let mut told = Vec::new();
        write(dir.path(), &newer, &mut |done, total| told.push((done, total))).unwrap();
        let total = 2 * newer.len() as u64;
        assert_eq!(told.last(), Some(&(total, total)), "written and read back");
        assert_eq!(&std::fs::read(dir.path().join("recovery")).unwrap()[..newer.len()], &newer[..]);
    }
}
