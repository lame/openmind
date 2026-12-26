//! A file as one row of bytes, though it is kept in parts.

use std::num::NonZeroU32;
use std::ops::Range;

use openmind_contract::problem::ProblemCode;
use openmind_core::id::{Id, StoredFile};
use openmind_ports::files::{FilePart, Files};
use openmind_ports::repos::media::FileRow;
use openmind_ports::service::Written;

#[derive(Clone, Debug)]
pub(super) struct Parts {
    pub file: Id<StoredFile>,
    pub bytes: u32,
    pub part_bytes: NonZeroU32,
}

impl Parts {
    pub fn of(file: &FileRow) -> Self {
        Self {
            file: file.id.clone(),
            bytes: file.bytes,
            part_bytes: file.part_bytes(),
        }
    }

    /// The part that has this byte, and where in it. `None` after the end.
    pub fn place(&self, byte: u64) -> Option<(u32, usize)> {
        let byte = u32::try_from(byte).ok().filter(|byte| *byte < self.bytes)?;
        let number = byte.checked_div(self.part_bytes.get())?;
        let from = byte.checked_rem(self.part_bytes.get())?;
        Some((number, usize::try_from(from).ok()?))
    }

    /// How long this part is. `None` when there is no such part.
    pub fn length(&self, number: u32) -> Option<u32> {
        let left = self
            .bytes
            .checked_sub(number.checked_mul(self.part_bytes.get())?)?;
        (left > 0).then(|| left.min(self.part_bytes.get()))
    }

    fn part(&self, number: u32) -> FilePart {
        FilePart {
            file: self.file.clone(),
            number,
        }
    }

    pub async fn get(&self, files: &dyn Files, number: u32) -> Result<Vec<u8>, ProblemCode> {
        let bytes = files.get(&self.part(number)).await;
        let bytes = bytes.map_err(|_| ProblemCode::ServiceUnavailable)?;
        bytes.ok_or(ProblemCode::ServiceUnavailable)
    }

    pub async fn put(
        &self,
        files: &dyn Files,
        number: u32,
        bytes: Vec<u8>,
    ) -> Result<(), ProblemCode> {
        match files.put(&self.part(number), bytes).await {
            Written::Done(()) => Ok(()),
            Written::Maybe(_) | Written::Not(_) => Err(ProblemCode::ServiceUnavailable),
        }
    }

    /// The pieces that make up `range`: the number of a part, and what of it.
    fn pieces(&self, range: Range<u64>) -> Vec<(u32, Range<usize>)> {
        let mut pieces = Vec::new();
        let mut from = range.start;
        while from < range.end {
            let Some((number, start)) = self.place(from) else {
                break;
            };
            let length = self.length(number).unwrap_or(0);
            let left = u64::from(length).saturating_sub(u64::try_from(start).unwrap_or(0));
            let taken = left.min(range.end.saturating_sub(from));
            let end = start.saturating_add(usize::try_from(taken).unwrap_or(0));
            pieces.push((number, start..end));
            from = from.saturating_add(taken.max(1));
        }
        pieces
    }

    /// Up to the end of the file, if `range` goes past it.
    pub async fn read(&self, files: &dyn Files, range: Range<u64>) -> Result<Vec<u8>, ProblemCode> {
        let mut bytes = Vec::new();
        for (number, piece) in self.pieces(range) {
            let part = self.get(files, number).await?;
            let piece = part.get(piece).ok_or(ProblemCode::ServiceUnavailable)?;
            bytes.extend_from_slice(piece);
        }
        Ok(bytes)
    }

    /// Writes `bytes` over what is at `from`.
    pub async fn write(
        &self,
        files: &dyn Files,
        from: u64,
        bytes: &[u8],
    ) -> Result<(), ProblemCode> {
        let length = u64::try_from(bytes.len()).unwrap_or(u64::MAX);
        let mut rest = bytes;
        for (number, piece) in self.pieces(from..from.saturating_add(length)) {
            let mut part = self.get(files, number).await?;
            let old = part.get_mut(piece).ok_or(ProblemCode::ServiceUnavailable)?;
            let (new, after) = rest.split_at_checked(old.len()).unwrap_or((rest, &[]));
            if old != new {
                old.copy_from_slice(new);
                self.put(files, number, part).await?;
            }
            rest = after;
        }
        Ok(())
    }
}
