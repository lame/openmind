//! Reads what a video is from the index inside it, and takes out of the index what it should not
//! tell: where it was filmed, when, and with which device.
//!
//! An MP4 or MOV file is a row of boxes, and a box can hold more boxes. The index (`moov`) is one
//! of them. Nothing here moves a byte: what goes is blanked where it is, because the index names
//! the places of the images by their distance from the start of the file.

use std::ops::{Range, RangeInclusive};

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum ClipKind {
    Mp4,
    /// What an iPhone makes.
    Mov,
}

impl ClipKind {
    /// From the first box of the file.
    pub fn read(first: &[u8]) -> Option<Self> {
        match (first.get(4..8)?, first.get(8..12)?) {
            (b"ftyp", b"qt  ") => Some(Self::Mov),
            (b"ftyp", _) => Some(Self::Mp4),
            _ => None,
        }
    }
}

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct Clip {
    /// As a person sees it.
    pub width: u32,
    pub height: u32,
    pub millis: u64,
}

/// No video we take, broken, or with a track that may tell where it was filmed.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct NotAClip;

/// A side of the image.
const SIDE: RangeInclusive<u32> = 1..=8_192;

/// How much of a box says its name and size.
pub const HEAD: usize = 16;

type Name = [u8; 4];

/// The start of a box.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct Head {
    pub name: Name,
    /// How long this start is.
    pub head: u64,
    /// Of the whole box, this start included.
    pub size: u64,
}

impl Head {
    /// `left` is how much of the file is left from here on.
    pub fn read(bytes: &[u8], left: u64) -> Option<Self> {
        let name = array(bytes, 4)?;
        let (head, size) = match u32_at(bytes, 0)? {
            0 => (8, left),
            1 => (16, u64::from_be_bytes(array(bytes, 8)?)),
            size => (8, u64::from(size)),
        };
        (size >= head && size <= left).then_some(Self { name, head, size })
    }

    /// Beside the index, only these can tell about the place or the device.
    pub fn is_talk(&self) -> bool {
        [*b"uuid", *b"meta", *b"udta"].contains(&self.name)
    }

    /// Makes `whole`, which begins with this start, a box that every player passes over.
    pub fn blank(&self, whole: &mut [u8]) {
        let head = usize::try_from(self.head).unwrap_or(usize::MAX);
        if let Some(body) = whole.get_mut(head..) {
            body.fill(0);
        }
        if let Some(name) = whole.get_mut(4..8) {
            name.copy_from_slice(b"free");
        }
    }
}

fn array<const N: usize>(bytes: &[u8], from: usize) -> Option<[u8; N]> {
    bytes.get(from..)?.first_chunk().copied()
}

fn u32_at(bytes: &[u8], from: usize) -> Option<u32> {
    array(bytes, from).map(u32::from_be_bytes)
}

/// Where a box is in the index.
#[derive(Clone, Debug)]
struct Place {
    name: Name,
    whole: Range<usize>,
    body: Range<usize>,
}

/// The boxes inside `body`.
fn inside(bytes: &[u8], body: &Range<usize>) -> Option<Vec<Place>> {
    let mut places = Vec::new();
    let mut from = body.start;
    while from < body.end {
        let rest = bytes.get(from..body.end)?;
        // Apple may end a list with four zero bytes.
        if rest == [0; 4] {
            break;
        }
        let head = Head::read(rest, u64::try_from(rest.len()).ok()?)?;
        let end = from.checked_add(usize::try_from(head.size).ok()?)?;
        places.push(Place {
            name: head.name,
            whole: from..end,
            body: from.checked_add(usize::try_from(head.head).ok()?)?..end,
        });
        from = end;
    }
    Some(places)
}

fn find(places: &[Place], name: Name) -> Option<&Place> {
    places.iter().find(|place| place.name == name)
}

/// Makes it a box that every player passes over.
fn blank(bytes: &mut [u8], place: &Place) -> Option<()> {
    bytes.get_mut(place.body.clone())?.fill(0);
    let name = place.whole.start.checked_add(4)?;
    let name = bytes.get_mut(name..name.checked_add(4)?)?;
    name.copy_from_slice(b"free");
    Some(())
}

/// Blanks when it was made and changed, which these boxes begin with.
fn forget_time(bytes: &mut [u8], place: &Place) -> Option<()> {
    let body = bytes.get_mut(place.body.clone())?;
    let times = if *body.first()? == 0 { 4..12 } else { 4..20 };
    body.get_mut(times)?.fill(0);
    Some(())
}

impl Clip {
    /// `index` is the whole `moov` box. What it should not tell is gone from it afterwards.
    pub fn read(index: &mut [u8]) -> Result<Self, NotAClip> {
        read(index)
            .filter(|clip| SIDE.contains(&clip.width) && SIDE.contains(&clip.height))
            .filter(|clip| clip.millis > 0)
            .ok_or(NotAClip)
    }

    /// Whole seconds, and a begun one counts.
    pub fn seconds(&self) -> u32 {
        u32::try_from(self.millis.div_ceil(1_000)).unwrap_or(u32::MAX)
    }
}

fn read(index: &mut [u8]) -> Option<Clip> {
    let whole = inside(index, &(0..index.len()))?;
    let [moov] = whole.as_slice() else {
        return None;
    };
    let parts = inside(index, &moov.body)?;
    let millis = length(index.get(find(&parts, *b"mvhd")?.body.clone())?)?;
    let mut size = None;
    for part in &parts {
        match &part.name {
            b"mvhd" => forget_time(index, part)?,
            b"trak" => track(index, part, &mut size)?,
            // Which tracks can grow. Only a file in fragments has it, and those have no length.
            b"mvex" => return None,
            _ => blank(index, part)?,
        }
    }
    let (width, height) = size?;
    Some(Clip {
        width,
        height,
        millis,
    })
}

fn length(header: &[u8]) -> Option<u64> {
    let (scale, units) = if *header.first()? == 0 {
        (u32_at(header, 12)?, u64::from(u32_at(header, 16)?))
    } else {
        (u32_at(header, 20)?, u64::from_be_bytes(array(header, 24)?))
    };
    units.checked_mul(1_000)?.checked_div(u64::from(scale))
}

/// Cleans a track. One with an image says how large that is.
fn track(index: &mut [u8], track: &Place, image: &mut Option<(u32, u32)>) -> Option<()> {
    let parts = inside(index, &track.body)?;
    let media = inside(index, &find(&parts, *b"mdia")?.body)?;
    let kind = kind(index, &media)?;
    if !matches!(&kind, b"vide" | b"soun") {
        let silent = tells_no_place(kind, index.get(track.body.clone())?);
        return silent.then(|| blank(index, track))?;
    }
    let header = find(&parts, *b"tkhd")?;
    if kind == *b"vide" {
        *image = Some(size(index.get(header.body.clone())?)?);
    }
    forget_time(index, header)?;
    forget_time(index, find(&media, *b"mdhd")?)?;
    forget_talk(index, &parts)?;
    forget_talk(index, &media)
}

fn kind(index: &[u8], media: &[Place]) -> Option<Name> {
    array(index.get(find(media, *b"hdlr")?.body.clone())?, 8)
}

fn forget_talk(index: &mut [u8], parts: &[Place]) -> Option<()> {
    // The last one names tracks that may be gone.
    let talk = [*b"udta", *b"meta", *b"uuid", *b"tref"];
    let mut found = parts.iter().filter(|part| talk.contains(&part.name));
    found.try_for_each(|part| blank(index, part))
}

/// A track that is neither image nor sound is cut out of the index, but what it says stays among
/// the images. So only those are taken that surely say nothing about the place: a clock, and what
/// an iPhone notes about faces and how it was held. Action cameras and drones write their path.
fn tells_no_place(kind: Name, track: &[u8]) -> bool {
    let says = |word: &[u8]| track.windows(word.len()).any(|part| part == word);
    match &kind {
        b"tmcd" => true,
        b"meta" => says(b"mebx") && !says(b"location"),
        _ => false,
    }
}

/// The end of the header of a track: how it is turned, then its width and height.
fn size(header: &[u8]) -> Option<(u32, u32)> {
    let (_, end) = header.split_at_checked(header.len().checked_sub(44)?)?;
    let whole = |from| u32_at(end, from)?.checked_shr(16);
    let (width, height) = (whole(36)?, whole(40)?);
    let is_turned = u32_at(end, 0)? == 0 && u32_at(end, 16)? == 0;
    Some(if is_turned {
        (height, width)
    } else {
        (width, height)
    })
}

#[cfg(test)]
mod tests {
    use super::*;

    const PLACE: &[u8] = b"+48.8584+002.2945/";
    /// Seconds since 1904, as a phone writes them.
    const TIME: u32 = 0xe1d2_c3b4;

    fn a_box(name: Name, parts: &[&[u8]]) -> Vec<u8> {
        let body = parts.concat();
        let size = u32::try_from(body.len().saturating_add(8)).unwrap();
        [&size.to_be_bytes()[..], &name, &body].concat()
    }

    fn numbers(numbers: &[u32]) -> Vec<u8> {
        numbers.iter().flat_map(|one| one.to_be_bytes()).collect()
    }

    const UPRIGHT: [u32; 9] = [0x1_0000, 0, 0, 0, 0x1_0000, 0, 0, 0, 0x4000_0000];
    const TURNED: [u32; 9] = [0, 0x1_0000, 0, 0xffff_0000, 0, 0, 0, 0, 0x4000_0000];

    fn a_track(kind: Name, turn: &[u32; 9], notes: &[u8]) -> Vec<u8> {
        let header = [0, TIME, TIME, 1, 0, 3_500, 0, 0, 0, 0];
        let side = [1_920 << 16, 1_080 << 16];
        let header = [&header[..], turn, &side].concat();
        let media = [
            a_box(*b"mdhd", &[&numbers(&[0, TIME, TIME, 1_000, 3_500, 0])]),
            a_box(*b"hdlr", &[&[0; 8], &kind, &[0; 12]]),
            a_box(*b"minf", &[notes]),
        ];
        let parts = [
            a_box(*b"tkhd", &[&numbers(&header)]),
            a_box(*b"mdia", &[&media.concat()]),
            a_box(*b"udta", &[PLACE]),
        ];
        a_box(*b"trak", &[&parts.concat()])
    }

    fn an_index(tracks: &[Vec<u8>]) -> Vec<u8> {
        let header = a_box(*b"mvhd", &[&numbers(&[0, TIME, TIME, 1_000, 3_500])]);
        let talk = a_box(*b"udta", &[&a_box(*b"\xa9xyz", &[PLACE])]);
        a_box(*b"moov", &[&header, &tracks.concat(), &talk])
    }

    fn holds(bytes: &[u8], part: &[u8]) -> bool {
        bytes.windows(part.len()).any(|window| window == part)
    }

    #[test]
    fn an_index_says_the_size_and_length_and_forgets_place_and_time() {
        let sound = a_track(*b"soun", &UPRIGHT, b"sound");
        let image = a_track(*b"vide", &UPRIGHT, b"image");
        let mut index = an_index(&[sound, image]);
        let length = index.len();
        let clip = Clip::read(&mut index).unwrap();
        assert_eq!(
            (clip.width, clip.height, clip.millis),
            (1_920, 1_080, 3_500)
        );
        assert_eq!(clip.seconds(), 4);
        assert_eq!(index.len(), length);
        assert!(!holds(&index, PLACE) && !holds(&index, &TIME.to_be_bytes()));
        assert!(holds(&index, b"image") && holds(&index, b"sound"));
        // Once more changes nothing.
        let before = index.clone();
        assert_eq!(Clip::read(&mut index), Ok(clip));
        assert_eq!(index, before);
    }

    #[test]
    fn a_clip_filmed_upright_is_higher_than_wide() {
        let mut index = an_index(&[a_track(*b"vide", &TURNED, b"")]);
        let clip = Clip::read(&mut index).unwrap();
        assert_eq!((clip.width, clip.height), (1_080, 1_920));
    }

    #[test]
    fn a_track_that_may_tell_the_place_is_refused_and_others_are_cut() {
        let image = || a_track(*b"vide", &UPRIGHT, b"image");
        let with = |kind, notes| {
            let mut index = an_index(&[image(), a_track(kind, &UPRIGHT, notes)]);
            Clip::read(&mut index).map(|_| index)
        };
        let faces = with(*b"meta", b"mebx detected-face").unwrap();
        assert!(!holds(&faces, b"mebx") && holds(&faces, b"image"));
        assert!(with(*b"tmcd", b"clock").is_ok());
        assert_eq!(with(*b"meta", b"gpmd"), Err(NotAClip));
        assert_eq!(with(*b"meta", b"mebx location.ISO6709"), Err(NotAClip));
        assert_eq!(with(*b"camm", b""), Err(NotAClip));
    }

    #[test]
    fn what_is_broken_or_has_no_image_is_no_clip() {
        let sound = an_index(&[a_track(*b"soun", &UPRIGHT, b"")]);
        assert_eq!(Clip::read(&mut sound.clone()), Err(NotAClip));
        let index = an_index(&[a_track(*b"vide", &UPRIGHT, b"image")]);
        for length in 0..index.len() {
            let mut half = index.get(..length).unwrap().to_vec();
            assert_eq!(Clip::read(&mut half), Err(NotAClip));
        }
        for place in 0..index.len() {
            let mut odd = index.clone();
            *odd.get_mut(place).unwrap() = 0xff;
            let _whatever = Clip::read(&mut odd);
        }
    }

    #[test]
    fn a_box_says_how_long_it_is_in_three_ways() {
        let read = |bytes: &[u8], left| {
            let head = Head::read(bytes, left)?;
            Some((head.head, head.size))
        };
        assert_eq!(read(b"\0\0\0\x10mdat", 100), Some((8, 16)));
        assert_eq!(read(b"\0\0\0\0mdat", 100), Some((8, 100)));
        let long = b"\0\0\0\x01mdat\0\0\0\0\0\0\0\x20";
        assert_eq!(read(long, 100), Some((16, 32)));
        // Longer than the file, or shorter than its own start.
        assert_eq!(read(long, 31), None);
        assert_eq!(read(b"\0\0\0\x07mdat", 100), None);
        assert_eq!(read(b"\0\0\0", 100), None);
    }

    #[test]
    fn the_first_box_says_which_kind_it_is() {
        let kind = |bytes: &[u8]| ClipKind::read(bytes);
        assert_eq!(kind(b"\0\0\0\x14ftypqt  "), Some(ClipKind::Mov));
        assert_eq!(kind(b"\0\0\0\x14ftypisom"), Some(ClipKind::Mp4));
        assert_eq!(kind(b"\0\0\0\x14moovisom"), None);
        assert_eq!(kind(b"\x1aE\xdf\xa3"), None);
    }
}
