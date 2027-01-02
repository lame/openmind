//! What a post can show: a picture or a clip.

use std::collections::BTreeSet;
use std::ops::RangeInclusive;

use base64::Engine as _;
use base64::engine::general_purpose::URL_SAFE_NO_PAD;
use sha2::{Digest, Sha256};

use crate::clip::ClipKind;
use crate::picture::PictureKind;

/// The largest part that a file can be kept in: one picture, or a part of a clip. A move reads
/// one object whole, so this is the most that it takes at once.
pub const LARGEST_FILE_PART: usize = 10 * 1024 * 1024;

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum MediaKind {
    Picture(PictureKind),
    Clip(ClipKind),
    /// Only as a page of a scanned form.
    Pdf,
}

impl MediaKind {
    const ALL: [Self; 6] = [
        Self::Picture(PictureKind::Jpeg),
        Self::Picture(PictureKind::Png),
        Self::Picture(PictureKind::Webp),
        Self::Clip(ClipKind::Mp4),
        Self::Clip(ClipKind::Mov),
        Self::Pdf,
    ];

    pub fn media_type(self) -> &'static str {
        match self {
            Self::Picture(PictureKind::Jpeg) => "image/jpeg",
            Self::Picture(PictureKind::Png) => "image/png",
            Self::Picture(PictureKind::Webp) => "image/webp",
            Self::Clip(ClipKind::Mp4) => "video/mp4",
            Self::Clip(ClipKind::Mov) => "video/quicktime",
            Self::Pdf => "application/pdf",
        }
    }

    pub fn from_media_type(text: &str) -> Option<Self> {
        let mut kinds = Self::ALL.into_iter();
        kinds.find(|kind| kind.media_type() == text)
    }
}

/// Whether these are the bytes of a whole PDF. What is in it is not looked at, and the browser that
/// shows it gives it no way to our pages.
pub fn is_pdf(bytes: &[u8]) -> bool {
    const END: &[u8] = b"%%EOF";
    let tail = bytes.get(bytes.len().saturating_sub(1024)..);
    let has_end = tail.is_some_and(|tail| tail.windows(END.len()).any(|part| part == END));
    bytes.starts_with(b"%PDF-") && has_end
}

/// The most bytes an email should ask someone to load for one picture.
const MOST_EMAIL_BYTES: u32 = 1_000_000;

/// Whether an email can show this file as it is: a JPEG or PNG of at most a million bytes. Some
/// email programs show no WebP, and nobody should load megabytes.
pub fn fits_email(kind: MediaKind, bytes: u32) -> bool {
    let is_supported = matches!(
        kind,
        MediaKind::Picture(PictureKind::Jpeg | PictureKind::Png)
    );
    is_supported && bytes <= MOST_EMAIL_BYTES
}

const LONGEST_TAG: usize = 40;
const MOST_TAGS: usize = 20;

/// Words to find a picture or clip by: in small letters, each once, in the order of the alphabet.
/// `None` when there are too many, or one is too long or no word. Commas part them on the screen, so
/// none is within one.
pub fn tags<'a>(typed: impl IntoIterator<Item = &'a str>) -> Option<Vec<String>> {
    let tags: BTreeSet<String> = typed
        .into_iter()
        .map(|tag| tag.split_whitespace().collect::<Vec<_>>().join(" "))
        .map(|tag| tag.to_lowercase())
        .collect();
    let fits = |tag: &String| {
        !tag.is_empty()
            && tag.chars().count() <= LONGEST_TAG
            && !tag.contains(|one: char| one == ',' || one.is_control())
    };
    (tags.len() <= MOST_TAGS && tags.iter().all(fits)).then(|| tags.into_iter().collect())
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
    fn tags_are_small_letters_and_each_is_there_once() {
        let read = |typed: &[&str]| tags(typed.iter().copied());
        let found = read(&["Props", " morning   light ", "props", "Ñandú"]);
        assert_eq!(found.unwrap(), ["morning light", "props", "ñandú"]);
        assert_eq!(read(&[]), Some(Vec::new()));
        for wrong in ["", " ", "a,b", "a\u{7}b", &"x".repeat(41)] {
            assert_eq!(read(&[wrong]), None, "{wrong:?}");
        }
        let many: Vec<_> = (0..21).map(|number| number.to_string()).collect();
        let many = many.iter().map(String::as_str);
        assert_eq!(tags(many.clone()), None);
        assert!(tags(many.skip(1)).is_some());
    }

    #[test]
    fn an_email_takes_a_small_jpeg_or_png() {
        for kind in [
            MediaKind::Picture(PictureKind::Jpeg),
            MediaKind::Picture(PictureKind::Png),
        ] {
            assert!(fits_email(kind, 1_000_000));
            assert!(!fits_email(kind, 1_000_001));
        }
        assert!(!fits_email(MediaKind::Picture(PictureKind::Webp), 100));
        assert!(!fits_email(MediaKind::Clip(ClipKind::Mp4), 100));
    }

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
