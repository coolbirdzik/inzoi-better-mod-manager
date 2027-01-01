//! Read the named directory indexes of Unreal mod containers. Offsets and
//! strings are always bounded by the input. No payloads are extracted or mounted.

use std::{
    fs::File,
    io::{Read, Seek, SeekFrom},
    path::Path,
};

const MAX_INDEX: u64 = 32 * 1024 * 1024;
const MAX_RECORDS: u32 = 200_000;
const MAX_NAME: usize = 4096;
const NONE: u32 = u32::MAX;
type Result<T> = super::Result<T>;

#[derive(Clone, Copy, PartialEq, Eq)]
pub(super) struct Digest {
    modern: bool,
    bytes: [u8; 20],
}

impl Digest {
    pub(super) fn comparable(self, other: Self) -> bool {
        self.modern == other.modern
    }
}

pub(super) struct Entry {
    pub path: String,
    pub digest: Option<Digest>,
}

struct Index<'a>(&'a [u8]);

impl<'a> Index<'a> {
    fn take(&mut self, count: usize) -> Result<&'a [u8]> {
        let (bytes, rest) = self.0.split_at_checked(count).ok_or("Truncated index")?;
        self.0 = rest;
        Ok(bytes)
    }

    fn u32(&mut self) -> Result<u32> {
        Ok(u32::from_le_bytes(self.take(4)?.try_into().unwrap()))
    }

    fn u64(&mut self) -> Result<u64> {
        Ok(u64::from_le_bytes(self.take(8)?.try_into().unwrap()))
    }

    fn count(&mut self, minimum_width: usize) -> Result<usize> {
        let count = self.u32()?;
        if count > MAX_RECORDS || count as usize > self.0.len() / minimum_width {
            return Err("Invalid index record count".into());
        }
        Ok(count as usize)
    }

    fn string(&mut self) -> Result<String> {
        let signed = self.u32()? as i32;
        let len = signed.unsigned_abs() as usize;
        if len > MAX_NAME {
            return Err("Index name exceeds size limit".into());
        }
        if signed < 0 {
            let mut words: Vec<_> = self
                .take(len * 2)?
                .chunks_exact(2)
                .map(|bytes| u16::from_le_bytes(bytes.try_into().unwrap()))
                .collect();
            if words.pop() != Some(0) {
                return Err("Invalid wide index name".into());
            }
            String::from_utf16(&words).map_err(crate::err)
        } else if len == 0 {
            Ok(String::new())
        } else {
            let bytes = self
                .take(len)?
                .strip_suffix(&[0])
                .ok_or("Invalid index name")?;
            String::from_utf8(bytes.to_vec()).map_err(crate::err)
        }
    }
}

fn read_region(file: &mut File, offset: u64, size: u64, end: u64) -> Result<Vec<u8>> {
    if size > MAX_INDEX || offset.checked_add(size).is_none_or(|limit| limit > end) {
        return Err("Index region is outside the container or exceeds the size limit".into());
    }
    file.seek(SeekFrom::Start(offset)).map_err(crate::err)?;
    let mut bytes = vec![0; size as usize];
    file.read_exact(&mut bytes).map_err(crate::err)?;
    Ok(bytes)
}

pub(super) fn pak(path: &Path) -> Result<Vec<Entry>> {
    let mut file = File::open(path).map_err(crate::err)?;
    let length = file.metadata().map_err(crate::err)?.len();
    // V10/V11 have a 221-byte footer including five compression method names.
    let footer_start = length
        .checked_sub(221)
        .ok_or("Unsupported or truncated PAK footer")?;
    let footer = read_region(&mut file, footer_start, 221, length)?;
    let mut index_info = Index(&footer[17..]);
    if index_info.u32()? != 0x5a6f12e1 || !matches!(index_info.u32()?, 10 | 11) {
        return Err("Unsupported PAK version (expected directory index version 10 or 11)".into());
    }
    if footer[16] != 0 {
        return Err("Encrypted PAK index".into());
    }
    let offset = index_info.u64()?;
    let size = index_info.u64()?;
    let primary = read_region(&mut file, offset, size, footer_start)?;
    let mut index = Index(&primary);
    let mount = index.string()?;
    let entries = index.u32()?;
    index.take(8)?; // Path hash seed.
    if index.u32()? != 0 {
        index.take(36)?; // Path hash index descriptor.
    }
    if index.u32()? == 0 {
        return if entries == 0 {
            Ok(vec![])
        } else {
            Err("PAK has no named directory index".into())
        };
    }
    let offset = index.u64()?;
    let size = index.u64()?;
    let directory = read_region(&mut file, offset, size, footer_start)?;
    let mut index = Index(&directory);
    let mut result = Vec::new();
    let mut total = 0;
    for _ in 0..index.count(8)? {
        let folder = index.string()?;
        let count = index.count(8)?;
        total += count;
        if total > MAX_RECORDS as usize {
            return Err("PAK directory exceeds the record limit".into());
        }
        for _ in 0..count {
            let name = index.string()?;
            if index.u32()? != i32::MIN as u32 && asset_suffix(&name).is_some() {
                result.push(Entry {
                    path: join(&join(&mount, &folder)?, &name)?,
                    digest: None,
                });
            }
        }
    }
    Ok(result)
}

pub(super) fn iostore(path: &Path) -> Result<Vec<Entry>> {
    let mut file = File::open(path).map_err(crate::err)?;
    let length = file.metadata().map_err(crate::err)?.len();
    let header = read_region(&mut file, 0, 144, length)?;
    let number = |offset| {
        u64::from(u32::from_le_bytes(
            header[offset..offset + 4].try_into().unwrap(),
        ))
    };
    let version = header[16];
    if &header[..16] != b"-==--==--==--==-" || !matches!(version, 3..=8) || number(20) != 144 {
        return Err("Unsupported IoStore TOC header".into());
    }
    let flags = header[80];
    if flags & 2 != 0 {
        return Err("Encrypted IoStore index".into());
    }
    let size = number(48);
    let chunks = number(24);
    if chunks > u64::from(MAX_RECORDS) || flags & 8 == 0 || size == 0 {
        return Err("IoStore has no supported named directory index".into());
    }
    let blocks = number(28);
    let seeds = if version >= 4 { number(84) } else { 0 };
    let overflow = if version >= 5 { number(96) } else { 0 };
    let block_width = number(32);
    let method_count = number(36);
    let method_width = number(40);
    let mut offset = 144 + chunks * 22 + (seeds + overflow) * 4;
    offset = offset
        .checked_add(blocks * block_width)
        .and_then(|start| start.checked_add(method_count * method_width))
        .ok_or("Invalid IoStore directory offset")?;
    if flags & 4 != 0 {
        let signature = read_region(&mut file, offset, 4, length)?;
        offset += 4 + 2 * u64::from(Index(&signature).u32()?) + blocks * 20;
    }
    let directory = read_region(&mut file, offset, size, length)?;
    let modern = version >= 8;
    let meta_width = if modern { 24 } else { 33 };
    let metadata = read_region(&mut file, offset + size, chunks * meta_width, length)?;
    let digest = |entry: u32| -> Result<Option<Digest>> {
        if u64::from(entry) >= chunks {
            return Err("Invalid IoStore directory chunk reference".into());
        }
        let start = entry as usize * meta_width as usize;
        let bytes = metadata[start..start + 20].try_into().unwrap();
        Ok((bytes != [0; 20]).then_some(Digest { modern, bytes }))
    };
    let mut index = Index(&directory);
    let mount = index.string()?;
    let dirs = (0..index.count(16)?)
        .map(|_| Ok([index.u32()?, index.u32()?, index.u32()?, index.u32()?]))
        .collect::<Result<Vec<_>>>()?;
    let files = (0..index.count(12)?)
        .map(|_| Ok([index.u32()?, index.u32()?, index.u32()?]))
        .collect::<Result<Vec<_>>>()?;
    let names = (0..index.count(4)?)
        .map(|_| index.string())
        .collect::<Result<Vec<_>>>()?;
    let name = |id: u32| {
        names
            .get(id as usize)
            .map(String::as_str)
            .ok_or("Invalid IoStore directory name")
    };
    let mut pending = Vec::new();
    if !dirs.is_empty() {
        pending.push((0, mount));
    }
    let mut visited_dirs = vec![false; dirs.len()];
    let mut visited_files = vec![false; files.len()];
    let mut result = Vec::new();
    while let Some((dir, parent)) = pending.pop() {
        visit(&mut visited_dirs, dir)?;
        let [dir_name, child, sibling, mut file] = dirs[dir as usize];
        let folder = if dir_name == NONE {
            parent.clone()
        } else {
            join(&parent, name(dir_name)?)?
        };
        if sibling != NONE {
            pending.push((sibling, parent));
        }
        if child != NONE {
            pending.push((child, folder.clone()));
        }
        while file != NONE {
            visit(&mut visited_files, file)?;
            let [file_name, next, entry] = files[file as usize];
            let leaf = name(file_name)?;
            if asset_suffix(leaf).is_some() {
                result.push(Entry {
                    path: join(&folder, leaf)?,
                    digest: digest(entry)?,
                });
            }
            file = next;
        }
    }
    Ok(result)
}

fn visit(visited: &mut [bool], index: u32) -> Result<()> {
    let value = visited
        .get_mut(index as usize)
        .ok_or("Invalid IoStore directory link")?;
    if std::mem::replace(value, true) {
        return Err("Cyclic IoStore directory index".into());
    }
    Ok(())
}

fn join(dir: &str, leaf: &str) -> Result<String> {
    if dir.len() + leaf.len() >= MAX_NAME {
        return Err("Asset path exceeds the size limit".into());
    }
    Ok(if dir.is_empty() {
        leaf.trim_start_matches('/').to_string()
    } else {
        format!(
            "{}/{}",
            dir.trim_end_matches('/'),
            leaf.trim_start_matches('/')
        )
    })
}

fn asset_suffix(path: &str) -> Option<(&str, &'static str)> {
    let (base, extension) = path.rsplit_once('.')?;
    let suffix = ["uasset", "umap", "uexp", "ubulk", "uptnl"]
        .into_iter()
        .find(|suffix| extension.eq_ignore_ascii_case(suffix))?;
    if suffix == "ubulk" {
        if let Some((prefix, marker)) = base.rsplit_once('.') {
            if marker.eq_ignore_ascii_case("m") {
                return Some((prefix, "m.ubulk"));
            }
        }
    }
    Some((base, suffix))
}

pub(super) struct Package {
    pub target: String,
    pub member: &'static str,
    pub modkit_base: bool,
}

/// Map cooked roots to their runtime namespaces. Preserve unknown mount paths.
pub(super) fn package(path: &str) -> Option<Package> {
    let (base, extension) = asset_suffix(path)?;
    let normalized = base.replace('\\', "/").to_ascii_lowercase();
    let mut parts = normalized
        .split('/')
        .filter(|part| !part.is_empty() && *part != ".")
        .peekable();
    while parts.peek() == Some(&"..") {
        parts.next();
    }
    let parts: Vec<_> = parts.collect();
    if parts.is_empty() || parts.contains(&"..") || normalized.chars().any(char::is_control) {
        return None;
    }
    let modkit_base = parts.starts_with(&["inzoimodkit", "content"]);
    let target = match parts.as_slice() {
        ["blueclient" | "inzoimodkit", "content", rest @ ..] => format!("/game/{}", rest.join("/")),
        ["engine", "content", rest @ ..] => format!("/engine/{}", rest.join("/")),
        ["inzoimodkit", "mods", project, "content", rest @ ..] => {
            format!("/{project}/{}", rest.join("/"))
        }
        ["blueclient" | "engine" | "inzoimodkit", "plugins", rest @ ..] => {
            let content = rest.iter().position(|&part| part == "content");
            match content {
                Some(i) if i > 0 && i + 1 < rest.len() => {
                    format!("/{}/{}", rest[i - 1], rest[i + 1..].join("/"))
                }
                _ => parts.join("/"),
            }
        }
        _ if normalized.starts_with('/') => format!("/{}", parts.join("/")),
        _ => parts.join("/"),
    };
    Some(Package {
        target,
        member: extension,
        modkit_base,
    })
}
