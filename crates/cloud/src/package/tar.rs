//! Unzips a package and reads its ustar archive without writing anything to disk first.

use std::collections::{BTreeMap, BTreeSet};
use std::io::Read;

use flate2::read::GzDecoder;

use super::{BrokenPackage, is_safe_path};

const BLOCK: usize = 512;
const CONTENT_LIMIT: usize = 67_108_864;

pub(super) fn unzip(archive: &[u8]) -> Result<Vec<u8>, BrokenPackage> {
    let limit = u64::try_from(CONTENT_LIMIT).map_err(|_| BrokenPackage::TooLarge)?;
    let mut reader = GzDecoder::new(archive).take(limit.saturating_add(1));
    let mut bytes = Vec::new();
    reader
        .read_to_end(&mut bytes)
        .map_err(|_| BrokenPackage::NotGzip)?;
    if bytes.len() > CONTENT_LIMIT {
        return Err(BrokenPackage::TooLarge);
    }
    Ok(bytes)
}

fn block_at(bytes: &[u8], offset: usize) -> Result<&[u8], BrokenPackage> {
    let end = offset.checked_add(BLOCK).ok_or(BrokenPackage::EndedEarly)?;
    bytes.get(offset..end).ok_or(BrokenPackage::EndedEarly)
}

fn is_zero(block: &[u8]) -> bool {
    block.iter().all(|&byte| byte == 0)
}

fn parse_octal(
    header: &[u8],
    offset: usize,
    length: usize,
    what: &'static str,
) -> Result<usize, BrokenPackage> {
    let end = offset
        .checked_add(length)
        .ok_or(BrokenPackage::BadField(what))?;
    let field = header
        .get(offset..end)
        .ok_or(BrokenPackage::BadField(what))?;
    let mut end = field.len();
    while end > 0 {
        let at = end.saturating_sub(1);
        match field.get(at) {
            Some(byte) if *byte == b' ' || *byte == 0 => end = at,
            Some(_) | None => break,
        }
    }
    let digits = field.get(..end).ok_or(BrokenPackage::BadField(what))?;
    if digits.is_empty() {
        return Err(BrokenPackage::BadField(what));
    }
    let mut value = 0usize;
    for &byte in digits {
        if !(b'0'..=b'7').contains(&byte) {
            return Err(BrokenPackage::BadField(what));
        }
        let digit = usize::from(byte.saturating_sub(b'0'));
        value = value
            .checked_mul(8)
            .and_then(|value| value.checked_add(digit))
            .ok_or(BrokenPackage::BadField(what))?;
    }
    Ok(value)
}

fn field_text(header: &[u8], offset: usize, length: usize) -> Result<String, BrokenPackage> {
    let end = offset.checked_add(length).ok_or(BrokenPackage::BadName)?;
    let field = header.get(offset..end).ok_or(BrokenPackage::BadName)?;
    let mut stop = 0usize;
    while let Some(&byte) = field.get(stop) {
        if byte == 0 {
            break;
        }
        stop = stop.checked_add(1).ok_or(BrokenPackage::BadName)?;
    }
    let text = field.get(..stop).ok_or(BrokenPackage::BadName)?;
    std::str::from_utf8(text)
        .map(str::to_owned)
        .map_err(|_| BrokenPackage::BadName)
}

fn checksum(header: &[u8]) -> usize {
    header.iter().enumerate().fold(0usize, |sum, (at, &byte)| {
        let plain = if (148..156).contains(&at) {
            0x20
        } else {
            usize::from(byte)
        };
        sum.saturating_add(plain)
    })
}

fn has_text(header: &[u8], offset: usize, text: &[u8]) -> bool {
    offset
        .checked_add(text.len())
        .and_then(|end| header.get(offset..end))
        .is_some_and(|found| found == text)
}

fn check_header(header: &[u8]) -> Result<(), BrokenPackage> {
    if parse_octal(header, 148, 8, "checksum")? != checksum(header) {
        return Err(BrokenPackage::BadChecksum);
    }
    if !has_text(header, 257, b"ustar\0") {
        return Err(BrokenPackage::NotUstar);
    }
    let kind = header.get(156).copied().ok_or(BrokenPackage::EndedEarly)?;
    if kind != b'0' && kind != 0 {
        return Err(BrokenPackage::NotRegularFile);
    }
    Ok(())
}

fn path_of(header: &[u8]) -> Result<String, BrokenPackage> {
    let name = field_text(header, 0, 100)?;
    let prefix = field_text(header, 345, 155)?;
    if prefix.is_empty() {
        Ok(name)
    } else {
        Ok(format!("{prefix}/{name}"))
    }
}

fn data_of<'a>(
    bytes: &'a [u8],
    header: &[u8],
    offset: usize,
) -> Result<(&'a [u8], usize), BrokenPackage> {
    let size = parse_octal(header, 124, 12, "size")?;
    let start = offset.checked_add(BLOCK).ok_or(BrokenPackage::EndedEarly)?;
    let end = start.checked_add(size).ok_or(BrokenPackage::EndedEarly)?;
    let rounded = size
        .checked_add(BLOCK.saturating_sub(1))
        .and_then(|size| size.checked_div(BLOCK))
        .and_then(|blocks| blocks.checked_mul(BLOCK))
        .ok_or(BrokenPackage::EndedEarly)?;
    let next = start
        .checked_add(rounded)
        .ok_or(BrokenPackage::EndedEarly)?;
    if end > bytes.len() || next > bytes.len() {
        return Err(BrokenPackage::EndedEarly);
    }
    let data = bytes.get(start..end).ok_or(BrokenPackage::EndedEarly)?;
    Ok((data, next))
}

struct Entries<'a> {
    files: BTreeMap<String, &'a [u8]>,
    seen: BTreeSet<String>,
}

fn read_entry<'a>(
    bytes: &'a [u8],
    offset: usize,
    header: &[u8],
    entries: &mut Entries<'a>,
) -> Result<usize, BrokenPackage> {
    check_header(header)?;
    let path = path_of(header)?;
    if !is_safe_path(&path) {
        return Err(BrokenPackage::UnsafePath(path));
    }
    if !entries.seen.insert(path.to_lowercase()) {
        return Err(BrokenPackage::Twice(path));
    }
    let (data, next) = data_of(bytes, header, offset)?;
    entries.files.insert(path, data);
    Ok(next)
}

fn check_end(bytes: &[u8], offset: usize) -> Result<(), BrokenPackage> {
    let second_at = offset.checked_add(BLOCK).ok_or(BrokenPackage::EndedEarly)?;
    if !is_zero(block_at(bytes, second_at)?) {
        return Err(BrokenPackage::BadEnd);
    }
    let after_blocks = BLOCK.checked_mul(2).ok_or(BrokenPackage::EndedEarly)?;
    let after = offset
        .checked_add(after_blocks)
        .ok_or(BrokenPackage::EndedEarly)?;
    let rest = bytes.get(after..).ok_or(BrokenPackage::EndedEarly)?;
    if rest.iter().any(|&byte| byte != 0) {
        return Err(BrokenPackage::AfterEnd);
    }
    Ok(())
}

/// Reads a ustar archive into its files, checking every header and the end marker.
pub(super) fn read(bytes: &[u8]) -> Result<BTreeMap<String, &[u8]>, BrokenPackage> {
    let mut entries = Entries {
        files: BTreeMap::new(),
        seen: BTreeSet::new(),
    };
    let mut offset = 0usize;
    let mut block = block_at(bytes, offset)?;
    while !is_zero(block) {
        offset = read_entry(bytes, offset, block, &mut entries)?;
        block = block_at(bytes, offset)?;
    }
    check_end(bytes, offset)?;
    Ok(entries.files)
}
