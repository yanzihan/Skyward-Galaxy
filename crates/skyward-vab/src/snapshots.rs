//! An update's snapshots, as libsnapshot keeps them on /metadata: the
//! partitions mapped through them, as Android's own recovery does it with
//! libsnapshot. The kernel keeps the snapshots and merges them; snapshots
//! served by snapuserd, as compressed updates make them, are not read here.

use crate::partitions::targets;
use crate::{read_status, state_of, MergePhase, UpdateState, UpdateStatus, OTA_DIR};
use anyhow::{anyhow, bail, ensure, Context, Result};
use prost::Message;
use skyward_block::{devnum, dm, BY_NAME};
use skyward_lp::{Metadata, Partition, ATTR_UPDATED, SECTOR_SIZE};
use std::fs::{self, File, OpenOptions};
use std::io::ErrorKind;
use std::os::fd::AsRawFd;
use std::os::unix::fs::OpenOptionsExt;
use std::path::{Path, PathBuf};

/// Each snapshot's status, by the name of the partition it snapshots.
const SNAPSHOTS: &str = "snapshots";
/// There for an update applied without switching slots, which the slot it
/// was applied from then starts through.
const WITHOUT_SLOT_SWITCH: &str = "snapshot-boot-without-slot-switch";
/// libfiemap's record of where the copy-on-write images lie on the data
/// partition.
const IMAGES: &str = "/metadata/gsi/ota/lp_metadata";
/// The group super keeps an update's copy-on-write partitions in.
const COW_GROUP: &str = "cow";

/// Where one partition's snapshot stands, as libsnapshot names it.
#[derive(Clone, Copy, Debug, PartialEq, Eq, prost::Enumeration)]
#[repr(i32)]
pub enum PartState {
    None = 0,
    /// Made, and written by the update.
    Created = 1,
    Merging = 2,
    MergeCompleted = 3,
}

/// libsnapshot's `SnapshotStatus` from snapshot.proto, every field of it, so
/// that the status written back keeps all it held.
#[derive(Clone, PartialEq, Message)]
pub struct SnapshotStatus {
    #[prost(string, tag = "1")]
    pub name: String,
    #[prost(enumeration = "PartState", tag = "2")]
    pub state: i32,
    /// The partition's size, which its base device has.
    #[prost(uint64, tag = "3")]
    pub device_size: u64,
    #[prost(uint64, tag = "4")]
    pub snapshot_size: u64,
    /// Copy-on-write space in super, and in an image on the data partition.
    #[prost(uint64, tag = "5")]
    pub cow_partition_size: u64,
    #[prost(uint64, tag = "6")]
    pub cow_file_size: u64,
    #[prost(uint64, tag = "7")]
    pub sectors_allocated: u64,
    #[prost(uint64, tag = "8")]
    pub metadata_sectors: u64,
    #[prost(bool, tag = "9")]
    pub using_snapuserd: bool,
    #[prost(uint64, tag = "10")]
    pub old_partition_size: u64,
    #[prost(string, tag = "11")]
    pub compression_algorithm: String,
    #[prost(uint64, tag = "12")]
    pub estimated_cow_size: u64,
    #[prost(bool, tag = "13")]
    pub enable_threading: bool,
    #[prost(bool, tag = "14")]
    pub batched_writes: bool,
    #[prost(uint64, tag = "15")]
    pub estimated_ops_buffer_size: u64,
    #[prost(uint64, tag = "16")]
    pub compression_factor: u64,
    #[prost(uint32, tag = "17")]
    pub read_ahead_size: u32,
    #[prost(uint64, tag = "19")]
    pub verify_block_size: u64,
    #[prost(uint32, tag = "20")]
    pub num_verify_threads: u32,
}

impl SnapshotStatus {
    pub fn part_state(&self) -> Result<PartState> {
        PartState::try_from(self.state).map_err(|e| anyhow!("{} snapshot state: {e}", self.name))
    }

    /// The phase this snapshot merges in: a partition the update shrank
    /// before the others, which may write where it was. Only snapuserd's
    /// snapshots are merged so.
    pub fn phase(&self) -> MergePhase {
        if self.using_snapuserd && self.device_size < self.old_partition_size {
            MergePhase::FirstPhase
        } else {
            MergePhase::SecondPhase
        }
    }
}

/// What libsnapshot keeps of an update, read and written under its lock on
/// its directory, which is held while this lives.
pub struct Snapshots {
    dir: PathBuf,
    _lock: File,
}

impl Snapshots {
    /// Take libsnapshot's lock, shared to read what it keeps or exclusive
    /// to change it; `None` where no update was ever applied.
    pub fn lock(exclusive: bool) -> Result<Option<Snapshots>> {
        match Snapshots::lock_in(Path::new(OTA_DIR), exclusive) {
            Err(e) if e.downcast_ref::<std::io::Error>().is_some_and(|e| e.kind() == ErrorKind::NotFound) => Ok(None),
            other => other.map(Some),
        }
    }

    fn lock_in(dir: &Path, exclusive: bool) -> Result<Snapshots> {
        let lock = OpenOptions::new().read(true).custom_flags(libc::O_NOFOLLOW).open(dir)?;
        let how = if exclusive { libc::LOCK_EX } else { libc::LOCK_SH };
        loop {
            if unsafe { libc::flock(lock.as_raw_fd(), how) } == 0 {
                break;
            }
            let e = std::io::Error::last_os_error();
            if e.kind() != ErrorKind::Interrupted {
                return Err(e).with_context(|| format!("lock {}", dir.display()));
            }
        }
        Ok(Snapshots { dir: dir.into(), _lock: lock })
    }

    /// The update's whole status.
    pub fn update(&self) -> Result<UpdateStatus> {
        read_status(&self.dir)
    }

    pub fn state(&self) -> Result<UpdateState> {
        state_of(&self.update()?)
    }

    /// The partitions the update has a snapshot of, those of system and
    /// product first, which libsnapshot merges first.
    pub fn list(&self) -> Result<Vec<String>> {
        let dir = self.dir.join(SNAPSHOTS);
        let mut names = Vec::new();
        for entry in fs::read_dir(&dir).with_context(|| format!("read {}", dir.display()))? {
            let entry = entry?;
            if !entry.file_type()?.is_file() {
                continue;
            }
            let name = entry.file_name().into_string().map_err(|n| anyhow!("snapshot {n:?} is not named in text"))?;
            if matches!(name.as_str(), "system" | "product") {
                names.insert(0, name);
            } else {
                names.push(name);
            }
        }
        Ok(names)
    }

    pub fn status(&self, name: &str) -> Result<SnapshotStatus> {
        let path = self.dir.join(SNAPSHOTS).join(name);
        let bytes = fs::read(&path).with_context(|| format!("read {}", path.display()))?;
        let mut status = SnapshotStatus::decode(&bytes[..]).with_context(|| format!("read {}", path.display()))?;
        status.name = name.into();
        Ok(status)
    }

    fn without_slot_switch(&self) -> bool {
        self.dir.join(WITHOUT_SLOT_SWITCH).exists()
    }

    /// Whether the phone reads through the update's snapshots, as
    /// first-stage init decides it: when an update is in flight and waits to
    /// be merged, or is being merged.
    pub fn needed(&self) -> Result<bool> {
        Ok(matches!(self.state()?, UpdateState::Unverified | UpdateState::Merging | UpdateState::MergeFailed))
    }

    /// The snapshot partition `p` reads through, where it has one: made of
    /// it by the update, not flashed over since, and not merged yet.
    pub fn live(&self, p: &Partition) -> Result<Option<SnapshotStatus>> {
        if !self.without_slot_switch() && p.attributes & ATTR_UPDATED == 0 {
            return Ok(None);
        }
        if !self.dir.join(SNAPSHOTS).join(&p.name).exists() {
            return Ok(None);
        }
        let status = self.status(&p.name)?;
        let state = status.part_state()?;
        let cow = status.cow_partition_size + status.cow_file_size;
        if matches!(state, PartState::None | PartState::MergeCompleted) || cow == 0 {
            return Ok(None);
        }
        Ok(Some(status))
    }

}

/// Whether the kernel's target `kind` says when its copy-on-write space
/// runs out: snapshot from 1.15, snapshot-merge from 1.4.
fn reports_overflow(kind: &str) -> Result<bool> {
    let least = if kind == "snapshot-merge" { [1, 4, 0] } else { [1, 15, 0] };
    Ok(dm::target_version(kind)?.is_some_and(|v| v >= least))
}

/// Remove device-mapper device `name`, where there is one.
fn remove_if_mapped(name: &str) -> Result<()> {
    if dm::status(name)?.is_some() {
        dm::remove(name)?;
    }
    Ok(())
}

/// Map the copy-on-write image `name` where libfiemap records it lies on
/// the data partition.
fn map_image(name: &str) -> Result<PathBuf> {
    let md = skyward_lp::read_image(Path::new(IMAGES))?;
    let devices = md.block_devices.iter().map(|d| devnum(Path::new(BY_NAME).join(&d.partition_name))).collect::<Result<Vec<_>>>()?;
    let image = md.partition(name).with_context(|| format!("{IMAGES} records no {name}"))?;
    dm::create(name, &targets(image, &devices), false)
}

/// Whether device-mapper device `name` is a kernel snapshot.
pub fn is_snapshot(name: &str) -> Result<bool> {
    if dm::status(name)?.is_none() {
        return Ok(false);
    }
    let lines = dm::table_status(name)?;
    let [line] = lines.as_slice() else { return Ok(false) };
    Ok(matches!(line.kind.as_str(), "snapshot" | "snapshot-merge"))
}

/// Undo [`map_snapshot`] where it was done: take away partition `name`'s
/// snapshot, its copy-on-write devices and its base, those that are there.
pub fn unmap_snapshot(name: &str) -> Result<()> {
    for dev in [name.to_string(), format!("{name}-cow"), format!("{name}-cow-img"), format!("{name}-base"), format!("{name}-src")] {
        remove_if_mapped(&dev)?;
    }
    Ok(())
}

/// Map partition `p` through its snapshot `status`, as the kernel keeps it:
/// the partition's own extents, writable, as its base; its copy-on-write
/// space in super and on the data partition, joined; and the snapshot over
/// both, merging where the update's merge has come to it. `md` is super's
/// metadata, and `devices` super's block devices in the order it lists them.
/// Returns the snapshot's device; what was mapped on the way is taken away
/// again if it does not come up.
pub fn map_snapshot(snaps: &Snapshots, md: &Metadata, devices: &[(u32, u32)], p: &Partition, status: &SnapshotStatus) -> Result<PathBuf> {
    let update = snaps.update()?;
    ensure!(
        !status.using_snapuserd && !update.using_snapuserd,
        "{}'s snapshot is compressed and served by snapuserd, which this recovery does not run",
        p.name
    );
    let sector = SECTOR_SIZE;
    ensure!(status.device_size.is_multiple_of(sector), "{} is {} bytes, not whole sectors", p.name, status.device_size);
    ensure!(
        status.snapshot_size.is_multiple_of(sector) && status.snapshot_size == status.device_size,
        "{}'s snapshot is {} bytes of the partition's {}",
        p.name,
        status.snapshot_size,
        status.device_size
    );
    ensure!(p.bytes() == status.device_size, "{} is {} bytes in super, and {} to its snapshot", p.name, p.bytes(), status.device_size);
    let state = status.part_state()?;
    ensure!(!matches!(state, PartState::None | PartState::MergeCompleted), "{}'s snapshot is {state:?}", p.name);
    let merge = match state_of(&update)? {
        UpdateState::MergeCompleted | UpdateState::MergeNeedsReboot => bail!("{}'s snapshot is merged already", p.name),
        UpdateState::Merging | UpdateState::MergeFailed => status.phase() as i32 == update.merge_phase || state == PartState::Merging,
        _ => state == PartState::Merging,
    };

    let mut made: Vec<String> = Vec::new();
    let mapped = (|| -> Result<PathBuf> {
        let base = format!("{}-base", p.name);
        let base_dev = dm::create(&base, &targets(p, devices), false)?;
        made.push(base);
        let image = format!("{}-cow-img", p.name);
        let image_dev = if status.cow_file_size > 0 {
            let dev = map_image(&image)?;
            made.push(image.clone());
            Some(dev)
        } else {
            None
        };
        let cow_dev = match (status.cow_partition_size, image_dev) {
            (0, Some(dev)) => dev,
            (_, image_dev) => {
                let name = format!("{}-cow", p.name);
                let part = md.partition(&name).with_context(|| format!("super holds no {name}"))?;
                ensure!(md.groups[part.group].name == COW_GROUP, "{name} is not in super's {COW_GROUP} group");
                let mut table = targets(part, devices);
                if let Some(dev) = image_dev {
                    table.push(dm::Target::Linear { sectors: status.cow_file_size / sector, device: devnum(&dev)?, offset: 0 });
                }
                let dev = dm::create(&name, &table, false)?;
                made.push(name);
                dev
            }
        };
        let kind = if merge { "snapshot-merge" } else { "snapshot" };
        let snapshot = dm::Target::Snapshot {
            sectors: status.snapshot_size / sector,
            base: devnum(&base_dev)?,
            cow: devnum(&cow_dev)?,
            merge,
            overflow: reports_overflow(kind)?,
        };
        dm::create(&p.name, &[snapshot], false)
    })();
    if mapped.is_err() {
        for name in made.iter().rev() {
            remove_if_mapped(name)?;
        }
    }
    mapped
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::STATE;

    #[test]
    fn a_partition_the_update_shrank_merges_first_where_snapuserd_merges_it() {
        let status = |using_snapuserd, device_size, old_partition_size| SnapshotStatus {
            using_snapuserd,
            device_size,
            old_partition_size,
            ..SnapshotStatus::default()
        };
        assert_eq!(status(true, 100, 200).phase(), MergePhase::FirstPhase);
        assert_eq!(status(true, 200, 100).phase(), MergePhase::SecondPhase);
        assert_eq!(status(false, 100, 200).phase(), MergePhase::SecondPhase, "the kernel merges all at once");
    }

    fn scratch(test: &str) -> PathBuf {
        let dir = std::env::temp_dir().join(format!("skyward-snapshots-{test}-{}", std::process::id()));
        let _ = fs::remove_dir_all(&dir);
        fs::create_dir_all(dir.join(SNAPSHOTS)).unwrap();
        dir
    }

    fn partition(name: &str, attributes: u32) -> Partition {
        Partition { name: name.into(), attributes, group: 0, extents: vec![skyward_lp::Extent::Zero { sectors: 8 }] }
    }

    #[test]
    fn a_partition_reads_through_a_snapshot_the_update_made_and_has_not_merged() {
        let dir = scratch("live");
        let snaps = Snapshots::lock_in(&dir, true).unwrap();
        let written = SnapshotStatus {
            name: "vendor_a".into(),
            state: PartState::Created as i32,
            device_size: 4096,
            snapshot_size: 4096,
            cow_partition_size: 65_536,
            ..SnapshotStatus::default()
        };
        let write = |status: &SnapshotStatus| fs::write(dir.join(SNAPSHOTS).join(&status.name), status.encode_to_vec()).unwrap();
        write(&written);
        let updated = partition("vendor_a", skyward_lp::ATTR_READONLY | ATTR_UPDATED);
        assert_eq!(snaps.live(&updated).unwrap(), Some(written.clone()));
        assert_eq!(snaps.live(&partition("vendor_a", skyward_lp::ATTR_READONLY)).unwrap(), None, "flashed over since");
        assert_eq!(snaps.live(&partition("odm_a", ATTR_UPDATED)).unwrap(), None, "the update made no snapshot of it");
        write(&SnapshotStatus { state: PartState::MergeCompleted as i32, ..written.clone() });
        assert_eq!(snaps.live(&updated).unwrap(), None, "merged");
        write(&SnapshotStatus { cow_partition_size: 0, ..written });
        assert_eq!(snaps.live(&updated).unwrap(), None, "a snapshot with nowhere to keep its changes is not one");
        fs::remove_dir_all(&dir).unwrap();
    }

    #[test]
    fn the_phone_reads_through_snapshots_where_an_update_waits_or_merges() {
        let dir = scratch("needed");
        let snaps = Snapshots::lock_in(&dir, true).unwrap();
        assert!(!snaps.needed().unwrap(), "no update written");
        let state =
            |s: UpdateState| fs::write(dir.join(STATE), UpdateStatus { state: s as i32, ..UpdateStatus::default() }.encode_to_vec()).unwrap();
        for (s, needed) in [
            (UpdateState::Unverified, true),
            (UpdateState::Merging, true),
            (UpdateState::MergeFailed, true),
            (UpdateState::MergeNeedsReboot, false),
            (UpdateState::MergeCompleted, false),
            (UpdateState::Initiated, false),
        ] {
            state(s);
            assert_eq!(snaps.needed().unwrap(), needed, "{s:?} while an update waits or merges");
        }
        fs::remove_dir_all(&dir).unwrap();
    }
}
