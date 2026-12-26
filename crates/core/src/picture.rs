//! Reads what a picture is from its bytes, and takes out what it should not tell: where it was
//! taken, when, and with which device. How it is turned stays, or it would lie on its side.

use std::ops::RangeInclusive;

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum PictureKind {
    Jpeg,
    Png,
    Webp,
}

#[derive(Clone, PartialEq, Eq)]
pub struct Picture {
    pub kind: PictureKind,
    /// As a person sees it.
    pub width: u32,
    pub height: u32,
    /// Without what it should not tell.
    pub bytes: Vec<u8>,
}

impl std::fmt::Debug for Picture {
    fn fmt(&self, f: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        write!(f, "Picture({:?} {}x{})", self.kind, self.width, self.height)
    }
}

/// None of the kinds we take, broken, moving, or too many pixels.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct NotAPicture;

/// A side of the picture.
const SIDE: RangeInclusive<u32> = 1..=12_000;

impl Picture {
    pub fn read(bytes: &[u8]) -> Result<Self, NotAPicture> {
        let found = if bytes.starts_with(&[0xff, 0xd8, 0xff]) {
            jpeg(bytes)
        } else if bytes.starts_with(PNG) {
            png(bytes)
        } else {
            webp(bytes)
        };
        found
            .filter(|picture| SIDE.contains(&picture.width) && SIDE.contains(&picture.height))
            .ok_or(NotAPicture)
    }

    /// Whether it can be a smaller copy of a picture of this size, with its sides rounded.
    pub fn has_shape_of(&self, width: u32, height: u32) -> bool {
        let area = |one: u32, other: u32| u64::from(one).saturating_mul(u64::from(other));
        let off = area(width, self.height).abs_diff(area(height, self.width));
        self.width <= width
            && self.height <= height
            && off <= u64::from(width).saturating_add(u64::from(height))
    }
}

/// Bytes that are read from the front.
struct Reader<'a>(&'a [u8]);

impl<'a> Reader<'a> {
    fn take(&mut self, count: usize) -> Option<&'a [u8]> {
        let (taken, rest) = self.0.split_at_checked(count)?;
        self.0 = rest;
        Some(taken)
    }

    fn array<const N: usize>(&mut self) -> Option<[u8; N]> {
        self.take(N)?.try_into().ok()
    }

    fn byte(&mut self) -> Option<u8> {
        self.array().map(|[byte]| byte)
    }
}

/// Tells how the parts of a picture end, so a length can be read either way round.
#[derive(Clone, Copy)]
enum Order {
    BigFirst,
    SmallFirst,
}

impl Order {
    fn two(self, bytes: [u8; 2]) -> u16 {
        match self {
            Self::BigFirst => u16::from_be_bytes(bytes),
            Self::SmallFirst => u16::from_le_bytes(bytes),
        }
    }

    fn four(self, bytes: [u8; 4]) -> u32 {
        match self {
            Self::BigFirst => u32::from_be_bytes(bytes),
            Self::SmallFirst => u32::from_le_bytes(bytes),
        }
    }
}

const START: [u8; 2] = [0xff, 0xd8];
const END: u8 = 0xd9;
const SCAN: u8 = 0xda;
const EXIF: u8 = 0xe1;

/// JFIF, the colour profile, Adobe's colour order, and everything the image itself is made of.
fn stays(marker: u8) -> bool {
    matches!(marker, 0xe0 | 0xe2 | 0xee | 0xc0..=0xdf)
}

/// The frame header, which has the size. The three left out share its range and are tables.
fn is_frame(marker: u8) -> bool {
    matches!(marker, 0xc0..=0xcf) && !matches!(marker, 0xc4 | 0xc8 | 0xcc)
}

/// What stays of a JPEG, and what it says of itself.
struct Kept {
    bytes: Vec<u8>,
    size: Option<(u16, u16)>,
    turn: u8,
}

impl Kept {
    fn add(&mut self, marker: u8, length: [u8; 2], body: &[u8]) {
        if is_frame(marker) {
            self.size = self.size.or(frame_size(body));
        }
        if marker == EXIF && self.turn == 1 {
            self.turn = turn_of(body).unwrap_or(1);
            if self.turn != 1 {
                self.bytes.extend_from_slice(&only_turn(self.turn));
            }
        }
        if stays(marker) {
            self.bytes.extend_from_slice(&[0xff, marker]);
            self.bytes.extend_from_slice(&length);
            self.bytes.extend_from_slice(body);
        }
    }
}

fn jpeg(bytes: &[u8]) -> Option<Picture> {
    let mut rest = Reader(bytes.get(START.len()..)?);
    let mut kept = Kept {
        bytes: START.to_vec(),
        size: None,
        turn: 1,
    };
    // What follows the end is left out: phones hide a film there, with its own place and time.
    loop {
        let marker = next_marker(&mut rest)?;
        if marker == END {
            break;
        }
        let length = rest.array()?;
        let body = rest.take(usize::from(u16::from_be_bytes(length)).checked_sub(2)?)?;
        kept.add(marker, length, body);
        if marker == SCAN {
            kept.bytes.extend_from_slice(scan(&mut rest)?);
        }
    }
    kept.bytes.extend_from_slice(&[0xff, END]);
    let (width, height) = kept.size?;
    // From the fifth on, it lies on its side.
    let (width, height) = if kept.turn >= 5 {
        (height, width)
    } else {
        (width, height)
    };
    Some(Picture {
        kind: PictureKind::Jpeg,
        width: width.into(),
        height: height.into(),
        bytes: kept.bytes,
    })
}

fn next_marker(rest: &mut Reader<'_>) -> Option<u8> {
    if rest.byte()? != 0xff {
        return None;
    }
    // Any number of 0xff may stand before a marker.
    loop {
        match rest.byte()? {
            0xff => {}
            0 => return None,
            marker => return Some(marker),
        }
    }
}

fn frame_size(body: &[u8]) -> Option<(u16, u16)> {
    let mut body = Reader(body.get(1..)?);
    let height = u16::from_be_bytes(body.array()?);
    let width = u16::from_be_bytes(body.array()?);
    Some((width, height))
}

/// The packed image, up to the next marker. In it, 0xff is followed by 0 or a restart.
fn scan<'a>(rest: &mut Reader<'a>) -> Option<&'a [u8]> {
    let is_end = |pair: &[u8]| matches!(pair, [0xff, next] if !matches!(next, 0 | 0xd0..=0xd7));
    let length = rest.0.windows(2).position(is_end)?;
    rest.take(length)
}

const TURN: u16 = 0x0112;

/// The tag that says how the picture is turned, from 1 to 8.
fn turn_of(exif: &[u8]) -> Option<u8> {
    let tiff = exif.strip_prefix(b"Exif\0\0")?;
    let mut head = Reader(tiff);
    let order = match head.take(4)? {
        b"MM\0*" => Order::BigFirst,
        b"II*\0" => Order::SmallFirst,
        _ => return None,
    };
    let start = usize::try_from(order.four(head.array()?)).ok()?;
    let mut list = Reader(tiff.get(start..)?);
    let count = order.two(list.array()?);
    for _ in 0..count {
        let tag = order.two(list.array()?);
        let _kind_and_count = list.take(6)?;
        let value = order.two(list.array()?);
        let _rest_of_value = list.take(2)?;
        if tag == TURN {
            return u8::try_from(value).ok().filter(|turn| *turn <= 8);
        }
    }
    None
}

/// An Exif part that says how the picture is turned, and nothing else.
fn only_turn(turn: u8) -> Vec<u8> {
    let mut part = vec![0xff, EXIF, 0, 34];
    part.extend_from_slice(b"Exif\0\0MM\0*");
    part.extend_from_slice(&[0, 0, 0, 8, 0, 1, 1, 0x12, 0, 3, 0, 0, 0, 1]);
    part.extend_from_slice(&[0, turn, 0, 0, 0, 0, 0, 0]);
    part
}

const PNG: &[u8] = b"\x89PNG\r\n\x1a\n";
const PNG_PARTS: [&[u8]; 12] = [
    b"IHDR", b"PLTE", b"IDAT", b"IEND", b"tRNS", b"gAMA", b"cHRM", b"sRGB", b"iCCP", b"cICP",
    b"bKGD", b"pHYs",
];

fn png(bytes: &[u8]) -> Option<Picture> {
    let mut rest = Reader(bytes.strip_prefix(PNG)?);
    let mut out = PNG.to_vec();
    let mut size = None;
    loop {
        let length = rest.array()?;
        let name = rest.take(4)?;
        let body = rest.take(usize::try_from(u32::from_be_bytes(length)).ok()?)?;
        let check = rest.take(4)?;
        if name == b"IHDR" {
            let mut body = Reader(body);
            let width = u32::from_be_bytes(body.array()?);
            size = Some((width, u32::from_be_bytes(body.array()?)));
        }
        if PNG_PARTS.contains(&name) {
            for part in [&length[..], name, body, check] {
                out.extend_from_slice(part);
            }
        }
        if name == b"IEND" {
            break;
        }
    }
    let (width, height) = size?;
    Some(Picture {
        kind: PictureKind::Png,
        width,
        height,
        bytes: out,
    })
}

const WEBP_PARTS: [&[u8]; 5] = [b"VP8 ", b"VP8L", b"VP8X", b"ALPH", b"ICCP"];
/// The marks in the extended header that say: Exif and XMP follow.
const WEBP_TELLS: u8 = 0b0000_1100;

/// The next part: its name and body.
fn webp_part<'a>(rest: &mut Reader<'a>) -> Option<(&'a [u8], &'a [u8])> {
    let name = rest.take(4)?;
    let length = u32::from_le_bytes(rest.array()?);
    let body = rest.take(usize::try_from(length).ok()?)?;
    if body.len() % 2 == 1 {
        // Some programs leave out the last filling byte.
        let _filling = rest.byte();
    }
    Some((name, body))
}

fn add_webp_part(parts: &mut Vec<u8>, name: &[u8], body: &[u8]) -> Option<()> {
    let length = u32::try_from(body.len()).ok()?;
    let mut body = body.to_vec();
    if let (b"VP8X", Some(marks)) = (name, body.first_mut()) {
        *marks &= !WEBP_TELLS;
    }
    if body.len() % 2 == 1 {
        body.push(0);
    }
    for part in [name, &length.to_le_bytes(), &body] {
        parts.extend_from_slice(part);
    }
    Some(())
}

fn webp(bytes: &[u8]) -> Option<Picture> {
    let mut rest = Reader(bytes.strip_prefix(b"RIFF")?);
    let _length = rest.take(4)?;
    let mut rest = Reader(rest.0.strip_prefix(b"WEBP")?);
    let mut parts = Vec::new();
    let mut size = None;
    while !rest.0.is_empty() {
        let (name, body) = webp_part(&mut rest)?;
        if name == b"ANIM" {
            return None;
        }
        if WEBP_PARTS.contains(&name) {
            size = size.or(webp_size(name, body));
            add_webp_part(&mut parts, name, body)?;
        }
    }
    let (width, height) = size?;
    let length = u32::try_from(parts.len()).ok()?.checked_add(4)?;
    let bytes = [&b"RIFF"[..], &length.to_le_bytes(), b"WEBP", &parts].concat();
    Some(Picture {
        kind: PictureKind::Webp,
        width,
        height,
        bytes,
    })
}

fn webp_size(name: &[u8], body: &[u8]) -> Option<(u32, u32)> {
    let mut body = Reader(body);
    match name {
        b"VP8X" => {
            body.take(4)?;
            let mut side = || {
                let [low, middle, high] = body.array()?;
                u32::from_le_bytes([low, middle, high, 0]).checked_add(1)
            };
            Some((side()?, side()?))
        }
        b"VP8L" => {
            body.take(1)?;
            let bits = u32::from_le_bytes(body.array()?);
            let side = |bits: u32| (bits & 0x3fff).checked_add(1);
            Some((side(bits)?, side(bits >> 14)?))
        }
        b"VP8 " => {
            body.take(6)?;
            let mut side = || Some(u32::from(u16::from_le_bytes(body.array()?) & 0x3fff));
            Some((side()?, side()?))
        }
        _ => None,
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    const PLACE: &[u8] = b"48.8N 2.35E";

    fn part(marker: u8, body: &[u8]) -> Vec<u8> {
        let length = u16::try_from(body.len().saturating_add(2)).unwrap();
        [&[0xff, marker], &length.to_be_bytes()[..], body].concat()
    }

    /// A camera's Exif: how it is turned, and where it was taken.
    fn exif(turn: u8) -> Vec<u8> {
        let head = b"Exif\0\0II*\0\x08\0\0\0\x01\0\x12\x01\x03\0\x01\0\0\0";
        part(EXIF, &[&head[..], &[turn, 0, 0, 0], PLACE].concat())
    }

    fn photo(turn: u8) -> Vec<u8> {
        [
            START.to_vec(),
            part(0xe0, b"JFIF\0"),
            exif(turn),
            part(0xfe, PLACE),
            part(0xed, PLACE),
            part(0xc0, &[8, 0, 30, 0, 40, 3]),
            part(0xc4, b"table"),
            part(SCAN, b"head"),
            vec![1, 0xff, 0, 2, 0xff, 0xd0, 3],
            part(SCAN, b"next"),
            vec![4, 0xff, END],
            PLACE.to_vec(),
        ]
        .concat()
    }

    fn holds(bytes: &[u8], part: &[u8]) -> bool {
        bytes.windows(part.len()).any(|window| window == part)
    }

    #[test]
    fn a_smaller_copy_has_the_same_shape_but_for_rounding() {
        let sized = |width, height| Picture {
            kind: PictureKind::Jpeg,
            width,
            height,
            bytes: Vec::new(),
        };
        for ((width, height), of, fits) in [
            ((853, 640), (4000, 3000), true),
            ((640, 853), (3000, 4000), true),
            ((1600, 1), (12_000, 1), true),
            ((300, 200), (300, 200), true),
            ((640, 853), (4000, 3000), false),
            ((640, 640), (4000, 3000), false),
            ((8000, 6000), (4000, 3000), false),
        ] {
            let small = sized(width, height);
            assert_eq!(small.has_shape_of(of.0, of.1), fits, "{small:?} of {of:?}");
        }
    }

    #[test]
    fn a_photo_keeps_its_image_and_forgets_its_place() {
        let picture = Picture::read(&photo(1)).unwrap();
        let sizes = (picture.kind, picture.width, picture.height);
        assert_eq!(sizes, (PictureKind::Jpeg, 40, 30));
        assert!(!holds(&picture.bytes, PLACE) && !holds(&picture.bytes, b"Exif"));
        assert!(holds(&picture.bytes, &[1, 0xff, 0, 2, 0xff, 0xd0, 3]));
        assert!(picture.bytes.ends_with(&[4, 0xff, END]));
        assert_eq!(Picture::read(&picture.bytes).unwrap(), picture);
    }

    #[test]
    fn a_turned_photo_stays_turned() {
        let picture = Picture::read(&photo(6)).unwrap();
        assert_eq!((picture.width, picture.height), (30, 40));
        assert!(!holds(&picture.bytes, PLACE));
        assert_eq!(Picture::read(&picture.bytes).unwrap(), picture);
    }

    fn chunk(name: &[u8], body: &[u8]) -> Vec<u8> {
        let length = u32::try_from(body.len()).unwrap();
        [&length.to_be_bytes()[..], name, body, b"crc!"].concat()
    }

    #[test]
    fn a_png_keeps_only_what_draws_it() {
        let size = [0, 0, 0, 40, 0, 0, 0, 30, 8, 6, 0, 0, 0];
        let parts = |told: &[u8]| {
            [
                PNG,
                &chunk(b"IHDR", &size),
                told,
                &chunk(b"IDAT", b"image"),
                &chunk(b"IEND", b""),
            ]
            .concat()
        };
        let told = [chunk(b"tEXt", PLACE), chunk(b"eXIf", PLACE)].concat();
        let picture = Picture::read(&parts(&told)).unwrap();
        assert_eq!((picture.width, picture.height), (40, 30));
        assert_eq!(picture.bytes, parts(b""));
    }

    fn riff(parts: &[(&[u8], &[u8])]) -> Vec<u8> {
        let mut body = b"WEBP".to_vec();
        for (name, part) in parts {
            body.extend_from_slice(name);
            body.extend_from_slice(&u32::try_from(part.len()).unwrap().to_le_bytes());
            body.extend_from_slice(part);
            if part.len() % 2 == 1 {
                body.push(0);
            }
        }
        let length = u32::try_from(body.len()).unwrap();
        [b"RIFF", &length.to_le_bytes()[..], &body].concat()
    }

    #[test]
    fn a_webp_keeps_only_what_draws_it() {
        let head = |marks| [marks, 0, 0, 0, 39, 0, 0, 29, 0, 0];
        let sent = riff(&[
            (b"VP8X", &head(0b0001_1100)),
            (b"VP8L", b"image"),
            (b"EXIF", PLACE),
            (b"XMP ", PLACE),
        ]);
        let picture = Picture::read(&sent).unwrap();
        assert_eq!((picture.width, picture.height), (40, 30));
        let wanted = riff(&[(b"VP8X", &head(0b0001_0000)), (b"VP8L", b"image")]);
        assert_eq!(picture.bytes, wanted);
        let moving = riff(&[(b"VP8X", &head(2)), (b"ANIM", b"123456")]);
        assert_eq!(Picture::read(&moving), Err(NotAPicture));
    }

    #[test]
    fn the_size_of_a_simple_webp_is_in_its_image() {
        let bits = (0x27_u32 | (0x1d << 14)).to_le_bytes();
        let lossless = [&[0x2f][..], &bits].concat();
        let lossy = [0, 0, 0, 0x9d, 1, 0x2a, 40, 0, 30, 0];
        for (name, body) in [(&b"VP8L"[..], &lossless[..]), (b"VP8 ", &lossy)] {
            let picture = Picture::read(&riff(&[(name, body)])).unwrap();
            assert_eq!((picture.width, picture.height), (40, 30));
        }
    }

    #[test]
    fn half_a_picture_is_none_and_nothing_makes_it_fall_over() {
        let page = b"<html><script>alert(1)</script></html>";
        assert_eq!(Picture::read(page), Err(NotAPicture));
        let whole = [
            photo(6),
            riff(&[(b"VP8L", &[0x2f, 39, 64, 7, 0, 0])]),
            [PNG, &chunk(b"IHDR", &[0; 13]), &chunk(b"IEND", b"")].concat(),
        ];
        for bytes in whole {
            for length in 0..bytes.len() {
                let _any = Picture::read(bytes.get(..length).unwrap());
            }
        }
        let cut = photo(1);
        let cut = cut.strip_suffix(PLACE).unwrap();
        let cut = cut.get(..cut.len().saturating_sub(2)).unwrap();
        assert_eq!(Picture::read(cut), Err(NotAPicture));
    }
}
