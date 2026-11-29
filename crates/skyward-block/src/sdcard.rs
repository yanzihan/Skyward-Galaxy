//! SD cards in the phone's card slot: found among the kernel's disks by
//! the MMC host they hang from, and shown read only for the files on them
//! to be read.

use crate::disk::{self, Disk};
use anyhow::Result;
use std::path::Path;

/// The filesystems an SD card may hold, in the order they are tried, with
/// what each is mounted with to give names as the card keeps them: Samsung
/// kernels read exFAT through sdFAT, whose filesystem is named `sdfat`,
/// and FAT keeps long names in UTF-16, which the kernel otherwise turns
/// into a code page without Chinese.
const FILESYSTEMS: [(&str, &str); 6] =
    [("sdfat", "utf8"), ("exfat", "iocharset=utf8"), ("vfat", "utf8"), ("ntfs3", "iocharset=utf8"), ("ext4", ""), ("f2fs", "")];

/// The cards in the slot that hold anything, by the names of their disks.
/// A card taken out while it is looked at is left out, and a slot with no
/// card in it is a disk of no size.
pub fn cards() -> Result<Vec<Disk>> {
    disk::disks_in(Path::new(disk::SYS_BLOCK), "mmc")
}

/// Show `card` at `at`, writable as the system shows one: the first of its
/// partitions, or its disk, that holds a filesystem the kernel reads. Gives
/// the partition and the filesystem shown.
pub fn mount(card: &Disk, at: &Path) -> Result<(String, &'static str)> {
    disk::mount(card, at, &FILESYSTEMS, true)
}

#[cfg(test)]
mod tests {
    use super::*;
    use std::fs;
    use std::os::unix::fs::symlink;

    /// A disk at `path` under `root`'s devices, with `sectors` and these
    /// partitions, each with its sectors, listed in `root`'s block folder
    /// as the kernel lists its disks.
    fn disk(root: &Path, path: &str, sectors: u64, parts: &[(&str, u64)]) {
        let dir = root.join("devices").join(path);
        fs::create_dir_all(dir.join("queue")).unwrap();
        fs::write(dir.join("size"), format!("{sectors}\n")).unwrap();
        for (k, (part, sectors)) in parts.iter().enumerate() {
            fs::create_dir_all(dir.join(part)).unwrap();
            fs::write(dir.join(part).join("partition"), format!("{}\n", k + 1)).unwrap();
            fs::write(dir.join(part).join("size"), format!("{sectors}\n")).unwrap();
        }
        let name = dir.file_name().unwrap().to_owned();
        fs::create_dir_all(root.join("block")).unwrap();
        symlink(&dir, root.join("block").join(name)).unwrap();
    }

    #[test]
    fn only_disks_on_an_mmc_host_that_hold_something_are_cards() {
        let root = std::env::temp_dir().join(format!("skyward-sdcard-{}", std::process::id()));
        disk(&root, "platform/soc/1d84000.ufshc/host0/target0:0:0/0:0:0:0/block/sda", 61_440_000, &[("sda1", 8)]);
        disk(&root, "platform/soc/a600000.ssusb/a600000.dwc3/xhci-hcd.0.auto/usb1/1-1/1-1:1.0/host1/target1:0:0/1:0:0:0/block/sdg", 60_437_492, &[("sdg1", 60_000_000)]);
        disk(&root, "platform/soc/8804000.sdhci/mmc_host/mmc0/mmc0:59b4/block/mmcblk0", 246_947_840, &[("mmcblk0p1", 246_947_824)]);
        disk(&root, "platform/soc/8804000.sdhci/mmc_host/mmc1/mmc1:0001/block/mmcblk1", 0, &[]);
        let found = disk::disks_in(&root.join("block"), "mmc").unwrap();
        let card = Disk { name: "mmcblk0".into(), parts: vec![("mmcblk0p1".into(), 246_947_824 * 512)] };
        assert_eq!(found, [card], "the phone's storage, a USB drive and an empty slot are left out");
        fs::remove_dir_all(&root).unwrap();
    }
}
