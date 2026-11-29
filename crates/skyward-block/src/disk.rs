//! Disks as the kernel lists them: their names and partitions, the nodes
//! ueventd makes for them, and how a filesystem on one is shown.

use crate::mount;
use anyhow::{bail, Context, Result};
use std::fs;
use std::io::ErrorKind;
use std::path::{Component, Path};

/// Where the kernel lists its disks, each a link to the device it is.
pub const SYS_BLOCK: &str = "/sys/block";

/// Where ueventd makes the nodes of disks and partitions.
pub const DEV_BLOCK: &str = "/dev/block";

/// A disk as the kernel lists it.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct Disk {
    /// The disk's name, such as `sdg` or `mmcblk0`.
    pub name: String,
    /// Its partitions by name, each with its size in bytes.
    pub parts: Vec<(String, u64)>,
}

impl Disk {
    /// Whether ueventd has made the nodes of the disk and its partitions,
    /// which come a moment after the kernel lists them.
    pub fn ready(&self) -> bool {
        std::iter::once(&self.name).chain(self.parts.iter().map(|(name, _)| name)).all(|name| Path::new(DEV_BLOCK).join(name).exists())
    }

    /// What to show of the disk, in the order it is tried: its partitions,
    /// the largest first, or the whole disk for one formatted without a
    /// partition table.
    pub fn candidates(&self) -> Vec<&str> {
        if self.parts.is_empty() {
            return vec![&self.name];
        }
        let mut parts: Vec<&(String, u64)> = self.parts.iter().collect();
        parts.sort_by_key(|&(_, size)| std::cmp::Reverse(*size));
        parts.into_iter().map(|(name, _)| name.as_str()).collect()
    }
}

/// The disks under `listed` that hold anything and whose device hangs from
/// a host named `host`, such as `usb` or `mmc`. A disk pulled out while it
/// is looked at is left out.
pub fn disks_in(listed: &Path, host: &str) -> Result<Vec<Disk>> {
    let mut found = Vec::new();
    for entry in fs::read_dir(listed).with_context(|| format!("read {}", listed.display()))? {
        let link = entry.with_context(|| format!("read {}", listed.display()))?.path();
        let Some(device) = present(fs::canonicalize(&link)).with_context(|| format!("follow {}", link.display()))? else { continue };
        if !hangs_from(&device, host) {
            continue;
        }
        // A card reader with no card in it is a disk of no size.
        let Some(size) = sectors(&device)? else { continue };
        if size == 0 {
            continue;
        }
        let Some(inside) = present(fs::read_dir(&device)).with_context(|| format!("read {}", device.display()))? else { continue };
        let mut parts = Vec::new();
        for entry in inside {
            let dir = entry.with_context(|| format!("read {}", device.display()))?.path();
            if !dir.join("partition").is_file() {
                continue;
            }
            let Some(size) = sectors(&dir)? else { continue };
            parts.push((name(&dir)?, size * 512));
        }
        parts.sort();
        found.push(Disk { name: name(&link)?, parts });
    }
    found.sort_by(|a, b| a.name.cmp(&b.name));
    Ok(found)
}

/// Whether a disk's device hangs from a host named `host` and a number,
/// `usb1` or `mmc0` as the kernel names the buses and slots; the phone's
/// own storage hangs from its UFS controller.
fn hangs_from(device: &Path, host: &str) -> bool {
    device.components().any(|part| match part {
        Component::Normal(name) => name
            .to_str()
            .and_then(|n| n.strip_prefix(host))
            .is_some_and(|bus| !bus.is_empty() && bus.bytes().all(|b| b.is_ascii_digit())),
        _ => false,
    })
}

/// The size the kernel gives a disk or partition at `dir`, in 512-byte
/// sectors; none once it is gone.
fn sectors(dir: &Path) -> Result<Option<u64>> {
    let path = dir.join("size");
    let Some(text) = present(fs::read_to_string(&path)).with_context(|| format!("read {}", path.display()))? else { return Ok(None) };
    let sectors = text.trim().parse().with_context(|| format!("{} holds {text:?}", path.display()))?;
    Ok(Some(sectors))
}

fn name(path: &Path) -> Result<String> {
    Ok(path.file_name().with_context(|| format!("{} has no name", path.display()))?.to_string_lossy().into_owned())
}

/// What `r` holds, or nothing for what was gone when it was looked at.
fn present<T>(r: std::io::Result<T>) -> std::io::Result<Option<T>> {
    match r {
        Ok(v) => Ok(Some(v)),
        Err(e) if e.kind() == ErrorKind::NotFound => Ok(None),
        Err(e) => Err(e),
    }
}

/// Show `disk` at `at`, read only or writable: the first of its partitions,
/// or its disk, that holds one of `filesystems`, each with what it is
/// mounted with. Gives the partition and the filesystem shown.
pub fn mount(disk: &Disk, at: &Path, filesystems: &[(&'static str, &'static str)], writable: bool) -> Result<(String, &'static str)> {
    fs::create_dir_all(at).with_context(|| format!("create {}", at.display()))?;
    let mut tried = Vec::new();
    for name in disk.candidates() {
        let device = Path::new(DEV_BLOCK).join(name);
        for &(filesystem, own) in filesystems {
            let options: Vec<String> = [if writable { "rw" } else { "ro" }, "nosuid", "nodev", "noexec", own].map(str::to_string).into();
            match mount::mount(&device, at, filesystem, &options) {
                Ok(()) => return Ok((name.to_string(), filesystem)),
                Err(e) => tried.push(format!("{name} as {filesystem}: {}", e.root_cause())),
            }
        }
    }
    bail!("{} holds no filesystem the kernel reads: {}", disk.name, tried.join("; "))
}
