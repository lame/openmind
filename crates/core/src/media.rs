//! What a post can show: a picture or a clip.

use std::ops::RangeInclusive;

use base64::Engine as _;
use base64::engine::general_purpose::URL_SAFE_NO_PAD;
use sha2::{Digest, Sha256};

use crate::clip::ClipKind;
use crate::picture::PictureKind;

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum MediaKind {
    Picture(PictureKind),
    Clip(ClipKind),
}

impl MediaKind {
    const ALL: [Self; 5] = [
        Self::Picture(PictureKind::Jpeg),
        Self::Picture(PictureKind::Png),
        Self::Picture(PictureKind::Webp),
        Self::Clip(ClipKind::Mp4),
        Self::Clip(ClipKind::Mov),
    ];

    pub fn media_type(self) -> &'static str {
        match self {
            Self::Picture(PictureKind::Jpeg) => "image/jpeg",
            Self::Picture(PictureKind::Png) => "image/png",
            Self::Picture(PictureKind::Webp) => "image/webp",
            Self::Clip(ClipKind::Mp4) => "video/mp4",
            Self::Clip(ClipKind::Mov) => "video/quicktime",
        }
    }

    pub fn from_media_type(text: &str) -> Option<Self> {
        let mut kinds = Self::ALL.into_iter();
        kinds.find(|kind| kind.media_type() == text)
    }
}

/// Two files with the same mark are the same.
pub fn mark(bytes: &[u8]) -> String {
    URL_SAFE_NO_PAD.encode(Sha256::digest(bytes))
}

/// The bytes that a `Range` header asks for, the last one included. `None` when the file of
/// `size` bytes has none of them, or when it asks for more than one piece.
pub fn asked_bytes(header: &str, size: u64) -> Option<RangeInclusive<u64>> {
    let (first, last) = header.strip_prefix("bytes=")?.split_once('-')?;
    let end = size.checked_sub(1)?;
    let number = |text: &str| text.parse::<u64>().ok();
    let asked = match (first, last) {
        ("", last) => size.saturating_sub(number(last)?)..=end,
        (first, "") => number(first)?..=end,
        (first, last) => number(first)?..=number(last)?.min(end),
    };
    (!asked.is_empty() && *asked.start() < size).then_some(asked)
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn every_kind_is_found_again_by_its_name() {
        for kind in MediaKind::ALL {
            assert_eq!(MediaKind::from_media_type(kind.media_type()), Some(kind));
        }
        assert_eq!(MediaKind::from_media_type("text/html"), None);
    }

    #[test]
    fn a_range_is_what_the_file_has_of_it() {
        assert_eq!(asked_bytes("bytes=0-1", 10), Some(0..=1));
        assert_eq!(asked_bytes("bytes=4-", 10), Some(4..=9));
        assert_eq!(asked_bytes("bytes=4-99", 10), Some(4..=9));
        assert_eq!(asked_bytes("bytes=-3", 10), Some(7..=9));
        assert_eq!(asked_bytes("bytes=-99", 10), Some(0..=9));
        for none in [
            "bytes=10-",
            "bytes=5-4",
            "bytes=-0",
            "bytes=0-1,4-5",
            "0-1",
            "bytes=a-",
        ] {
            assert_eq!(asked_bytes(none, 10), None, "{none}");
        }
        assert_eq!(asked_bytes("bytes=0-", 0), None);
    }
}
