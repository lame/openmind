//! What each network takes. Data, so the composer, the check before a post is planned and the agent
//! tools all read the same.
//!
//! The figures come from summaries of the networks' own pages (docs/design/13-open-points.md).
//! Where two pages differ, the smaller one is here.

use schemars::JsonSchema;
use serde::{Deserialize, Serialize};

#[derive(
    Clone, Copy, Debug, PartialEq, Eq, PartialOrd, Ord, Serialize, Deserialize, JsonSchema,
)]
#[serde(rename_all = "snake_case")]
pub enum Network {
    Instagram,
    Facebook,
    GoogleBusiness,
    Tiktok,
    Youtube,
    Threads,
    Pinterest,
    Linkedin,
}

#[derive(Clone, Copy, Debug, PartialEq, Eq, Serialize, Deserialize, JsonSchema)]
#[serde(rename_all = "snake_case")]
pub enum PostKind {
    Text,
    /// One picture.
    Image,
    /// Several pictures or videos in a row.
    Carousel,
    /// A short upright video.
    Reel,
    /// Gone after a day.
    Story,
    Video,
}

/// How a network counts the length of a text.
#[derive(Clone, Copy, Debug, PartialEq, Eq, Serialize, JsonSchema)]
#[serde(rename_all = "snake_case")]
pub enum Counting {
    Characters,
    /// As JavaScript does, so most emoji count as two.
    Utf16,
    Bytes,
    /// Characters, but each emoji by its bytes.
    EmojiAsBytes,
}

#[derive(Clone, Copy, Debug, PartialEq, Eq, Serialize, JsonSchema)]
pub struct TextLimit {
    pub most: u32,
    pub counting: Counting,
}

#[derive(Clone, Copy, Debug, PartialEq, Eq, Serialize, JsonSchema)]
#[serde(rename_all = "snake_case")]
pub enum TitleRule {
    /// The network shows no title.
    None,
    Optional(TextLimit),
    Needed(TextLimit),
}

#[derive(Clone, Copy, Debug, PartialEq, Eq, Serialize, JsonSchema)]
#[serde(rename_all = "snake_case")]
pub enum MediaKinds {
    Pictures,
    Videos,
    Either,
}

#[derive(Clone, Copy, Debug, PartialEq, Eq, Serialize, JsonSchema)]
pub struct MediaRule {
    pub kinds: MediaKinds,
    pub least: u8,
    pub most: u8,
    /// Of each video.
    pub least_seconds: u32,
    pub most_seconds: u32,
}

/// The shape that a network shows pictures and videos in. Widths are for a height of 100.
#[derive(Clone, Copy, Debug, PartialEq, Eq, Serialize, JsonSchema)]
#[serde(tag = "type", rename_all = "snake_case")]
pub enum Frame {
    /// In its own shape. What is taller or wider than this is cut at the edges.
    Feed {
        narrowest: u16,
        /// `None`: however wide it is.
        widest: Option<u16>,
    },
    /// Whole, on a dark screen of this width. The words of the post lie over it.
    Screen { width: u16 },
    /// Whole, with dark bars beside it. The words of the post stand below.
    Player { width: u16 },
}

/// About how a post looks to those who scroll past it. The networks publish little about this and
/// change it often, so nothing is refused because of it.
#[derive(Clone, Copy, Debug, PartialEq, Eq, Serialize, JsonSchema)]
pub struct Look {
    /// The letters of the text that show before one has to tap "more". `None`: all of them.
    pub letters_shown: Option<u16>,
    pub frame: Frame,
}

#[derive(Clone, Copy, Debug, PartialEq, Eq, Serialize, JsonSchema)]
pub struct KindRule {
    pub kind: PostKind,
    pub title: TitleRule,
    /// `None`: the network shows no text beside it.
    pub text: Option<TextLimit>,
    pub media: MediaRule,
    pub look: Look,
}

/// What happens to an address in the text.
#[derive(Clone, Copy, Debug, PartialEq, Eq, Serialize, JsonSchema)]
#[serde(rename_all = "snake_case")]
pub enum LinkRule {
    Clickable,
    /// Shown, but nobody can tap it. The link belongs in the profile.
    OnlyInProfile,
}

#[derive(Clone, Copy, Debug, PartialEq, Eq, Serialize, JsonSchema)]
pub struct NetworkRules {
    pub kinds: &'static [KindRule],
    pub links: LinkRule,
    pub most_hashtags: Option<u8>,
    pub most_mentions: Option<u8>,
    pub posts_in_24h: Option<u16>,
    /// The studio's own first comment under the post.
    pub first_comment: bool,
    /// The network passes a description of each picture on to screen readers.
    pub alt_text: bool,
}

const NO_MEDIA: MediaRule = pictures(0, 0);
const HOUR: u32 = 3_600;

const fn pictures(least: u8, most: u8) -> MediaRule {
    MediaRule {
        kinds: MediaKinds::Pictures,
        least,
        most,
        least_seconds: 0,
        most_seconds: 0,
    }
}

const fn video(least_seconds: u32, most_seconds: u32) -> MediaRule {
    MediaRule {
        kinds: MediaKinds::Videos,
        least: 1,
        most: 1,
        least_seconds,
        most_seconds,
    }
}

const fn mixed(least: u8, most: u8, least_seconds: u32, most_seconds: u32) -> MediaRule {
    MediaRule {
        kinds: MediaKinds::Either,
        least,
        most,
        least_seconds,
        most_seconds,
    }
}

const fn limit(most: u32, counting: Counting) -> TextLimit {
    TextLimit { most, counting }
}

const fn feed(letters_shown: Option<u16>, narrowest: u16, widest: Option<u16>) -> Look {
    Look {
        letters_shown,
        frame: Frame::Feed { narrowest, widest },
    }
}

/// The whole screen of a phone.
const fn upright(letters_shown: Option<u16>) -> Look {
    Look {
        letters_shown,
        frame: Frame::Screen { width: 56 },
    }
}

const fn rule(kind: PostKind, text: TextLimit, media: MediaRule, look: Look) -> KindRule {
    KindRule {
        kind,
        title: TitleRule::None,
        text: Some(text),
        media,
        look,
    }
}

const fn titled(
    kind: PostKind,
    title: TitleRule,
    text: TextLimit,
    media: MediaRule,
    look: Look,
) -> KindRule {
    KindRule {
        kind,
        title,
        text: Some(text),
        media,
        look,
    }
}

const fn story(media: MediaRule) -> KindRule {
    KindRule {
        kind: PostKind::Story,
        title: TitleRule::None,
        text: None,
        media,
        look: upright(None),
    }
}

/// Instagram and Facebook.
const META_FEED: Look = feed(Some(125), 80, Some(191));
const GOOGLE_FEED: Look = feed(Some(80), 133, Some(133));
const TIKTOK_SCREEN: Look = upright(Some(80));
const THREADS_FEED: Look = feed(None, 80, Some(191));
/// Only the picture and the title. The text comes after a tap.
const PINTEREST_FEED: Look = feed(Some(0), 48, None);
const LINKEDIN_FEED: Look = feed(Some(140), 80, Some(191));

const PLAIN: NetworkRules = NetworkRules {
    kinds: &[],
    links: LinkRule::Clickable,
    most_hashtags: None,
    most_mentions: None,
    posts_in_24h: None,
    first_comment: false,
    alt_text: false,
};

const INSTAGRAM_TEXT: TextLimit = limit(2_200, Counting::Characters);
const INSTAGRAM: NetworkRules = NetworkRules {
    kinds: &[
        rule(PostKind::Image, INSTAGRAM_TEXT, pictures(1, 1), META_FEED),
        rule(
            PostKind::Carousel,
            INSTAGRAM_TEXT,
            mixed(2, 10, 3, 60),
            META_FEED,
        ),
        rule(
            PostKind::Reel,
            INSTAGRAM_TEXT,
            video(3, 900),
            upright(Some(55)),
        ),
        story(mixed(1, 1, 3, 60)),
    ],
    links: LinkRule::OnlyInProfile,
    most_hashtags: Some(30),
    most_mentions: Some(20),
    posts_in_24h: Some(50),
    first_comment: true,
    alt_text: true,
};

const FACEBOOK_TEXT: TextLimit = limit(63_206, Counting::Characters);
const FACEBOOK: NetworkRules = NetworkRules {
    kinds: &[
        rule(PostKind::Text, FACEBOOK_TEXT, NO_MEDIA, META_FEED),
        rule(PostKind::Image, FACEBOOK_TEXT, pictures(1, 1), META_FEED),
        rule(
            PostKind::Carousel,
            FACEBOOK_TEXT,
            pictures(2, 10),
            META_FEED,
        ),
        rule(
            PostKind::Reel,
            FACEBOOK_TEXT,
            video(3, 90),
            upright(Some(55)),
        ),
        story(mixed(1, 1, 3, 60)),
        rule(
            PostKind::Video,
            FACEBOOK_TEXT,
            video(1, 4 * HOUR),
            META_FEED,
        ),
    ],
    first_comment: true,
    alt_text: true,
    ..PLAIN
};

const GOOGLE_TEXT: TextLimit = limit(1_500, Counting::Characters);
const GOOGLE_BUSINESS: NetworkRules = NetworkRules {
    kinds: &[
        rule(PostKind::Text, GOOGLE_TEXT, NO_MEDIA, GOOGLE_FEED),
        rule(PostKind::Image, GOOGLE_TEXT, pictures(1, 1), GOOGLE_FEED),
    ],
    ..PLAIN
};

const TIKTOK_TITLE: TitleRule = TitleRule::Optional(limit(90, Counting::Utf16));
const TIKTOK_PHOTOS: TextLimit = limit(4_000, Counting::Utf16);
const TIKTOK: NetworkRules = NetworkRules {
    kinds: &[
        titled(
            PostKind::Image,
            TIKTOK_TITLE,
            TIKTOK_PHOTOS,
            pictures(1, 1),
            TIKTOK_SCREEN,
        ),
        titled(
            PostKind::Carousel,
            TIKTOK_TITLE,
            TIKTOK_PHOTOS,
            pictures(2, 35),
            TIKTOK_SCREEN,
        ),
        rule(
            PostKind::Video,
            limit(2_200, Counting::Utf16),
            video(3, 600),
            TIKTOK_SCREEN,
        ),
    ],
    links: LinkRule::OnlyInProfile,
    posts_in_24h: Some(15),
    ..PLAIN
};

const YOUTUBE_TITLE: TitleRule = TitleRule::Needed(limit(100, Counting::Characters));
const YOUTUBE_TEXT: TextLimit = limit(5_000, Counting::Bytes);
const YOUTUBE: NetworkRules = NetworkRules {
    kinds: &[
        titled(
            PostKind::Reel,
            YOUTUBE_TITLE,
            YOUTUBE_TEXT,
            video(1, 180),
            upright(Some(0)),
        ),
        titled(
            PostKind::Video,
            YOUTUBE_TITLE,
            YOUTUBE_TEXT,
            video(1, 12 * HOUR),
            Look {
                letters_shown: Some(0),
                frame: Frame::Player { width: 178 },
            },
        ),
    ],
    first_comment: true,
    ..PLAIN
};

const THREADS_TEXT: TextLimit = limit(500, Counting::EmojiAsBytes);
const THREADS: NetworkRules = NetworkRules {
    kinds: &[
        rule(PostKind::Text, THREADS_TEXT, NO_MEDIA, THREADS_FEED),
        rule(PostKind::Image, THREADS_TEXT, pictures(1, 1), THREADS_FEED),
        rule(
            PostKind::Carousel,
            THREADS_TEXT,
            mixed(2, 20, 1, 300),
            THREADS_FEED,
        ),
        rule(PostKind::Video, THREADS_TEXT, video(1, 300), THREADS_FEED),
    ],
    posts_in_24h: Some(250),
    first_comment: true,
    alt_text: true,
    ..PLAIN
};

const PINTEREST_TITLE: TitleRule = TitleRule::Optional(limit(100, Counting::Characters));
const PINTEREST_TEXT: TextLimit = limit(800, Counting::Characters);
const PINTEREST: NetworkRules = NetworkRules {
    kinds: &[
        titled(
            PostKind::Image,
            PINTEREST_TITLE,
            PINTEREST_TEXT,
            pictures(1, 1),
            PINTEREST_FEED,
        ),
        titled(
            PostKind::Carousel,
            PINTEREST_TITLE,
            PINTEREST_TEXT,
            pictures(2, 5),
            PINTEREST_FEED,
        ),
        titled(
            PostKind::Video,
            PINTEREST_TITLE,
            PINTEREST_TEXT,
            video(4, 900),
            PINTEREST_FEED,
        ),
    ],
    alt_text: true,
    ..PLAIN
};

const LINKEDIN_TEXT: TextLimit = limit(3_000, Counting::Characters);
const LINKEDIN: NetworkRules = NetworkRules {
    kinds: &[
        rule(PostKind::Text, LINKEDIN_TEXT, NO_MEDIA, LINKEDIN_FEED),
        rule(
            PostKind::Image,
            LINKEDIN_TEXT,
            pictures(1, 1),
            LINKEDIN_FEED,
        ),
        rule(
            PostKind::Carousel,
            LINKEDIN_TEXT,
            pictures(2, 20),
            LINKEDIN_FEED,
        ),
        rule(
            PostKind::Video,
            LINKEDIN_TEXT,
            video(3, 1_800),
            LINKEDIN_FEED,
        ),
    ],
    first_comment: true,
    alt_text: true,
    ..PLAIN
};

impl Network {
    pub const ALL: [Self; 8] = [
        Self::Instagram,
        Self::Facebook,
        Self::GoogleBusiness,
        Self::Tiktok,
        Self::Youtube,
        Self::Threads,
        Self::Pinterest,
        Self::Linkedin,
    ];

    pub fn rules(self) -> &'static NetworkRules {
        match self {
            Self::Instagram => &INSTAGRAM,
            Self::Facebook => &FACEBOOK,
            Self::GoogleBusiness => &GOOGLE_BUSINESS,
            Self::Tiktok => &TIKTOK,
            Self::Youtube => &YOUTUBE,
            Self::Threads => &THREADS,
            Self::Pinterest => &PINTEREST,
            Self::Linkedin => &LINKEDIN,
        }
    }
}

/// One picture or video of a post, as far as the rules care.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct PostMedia<'a> {
    /// `None` for a picture.
    pub video_seconds: Option<u32>,
    pub alt_text: &'a str,
    pub people: PeopleShown,
}

/// Whether those who can be recognised said yes to being shown.
#[derive(Clone, Copy, Debug, PartialEq, Eq, Serialize, Deserialize, JsonSchema)]
#[serde(rename_all = "snake_case")]
pub enum PeopleShown {
    Nobody,
    Agreed,
    NotAskedYet,
}

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct PostDraft<'a> {
    pub kind: PostKind,
    pub title: &'a str,
    pub text: &'a str,
    pub first_comment: &'a str,
    pub media: &'a [PostMedia<'a>],
}

/// What keeps a post from going out. `place` counts the media from 1.
#[derive(Clone, Copy, Debug, PartialEq, Eq, Serialize, Deserialize, JsonSchema)]
#[serde(tag = "type", rename_all = "snake_case")]
pub enum PostProblem {
    KindNotPossible,
    /// Neither words nor a picture.
    Empty,
    TitleMissing,
    TitleTooLong {
        most: u32,
        now: u32,
    },
    TitleNotPossible,
    TextTooLong {
        most: u32,
        now: u32,
    },
    TextNotPossible,
    FirstCommentNotPossible,
    TooManyHashtags {
        most: u32,
        now: u32,
    },
    TooManyMentions {
        most: u32,
        now: u32,
    },
    TooFewMedia {
        least: u32,
        now: u32,
    },
    TooManyMedia {
        most: u32,
        now: u32,
    },
    PictureNotPossible {
        place: u32,
    },
    VideoNotPossible {
        place: u32,
    },
    VideoTooShort {
        place: u32,
        least_seconds: u32,
    },
    VideoTooLong {
        place: u32,
        most_seconds: u32,
    },
    AltTextMissing {
        place: u32,
    },
    /// Someone in it has not agreed to be shown.
    PeopleNotAsked {
        place: u32,
    },
}

/// Everything that is wrong with a post for one network. Nothing means that it is ready.
pub fn check_post(draft: &PostDraft<'_>, rules: &NetworkRules) -> Vec<PostProblem> {
    let Some(rule) = rules.kinds.iter().find(|rule| rule.kind == draft.kind) else {
        return vec![PostProblem::KindNotPossible];
    };
    let mut problems = Vec::new();
    if [draft.title, draft.text]
        .iter()
        .all(|text| text.trim().is_empty())
        && draft.media.is_empty()
    {
        problems.push(PostProblem::Empty);
    }
    problems.extend(check_title(draft.title, rule.title));
    problems.extend(check_text(draft.text, rule.text));
    problems.extend(check_tags(draft.text, rules));
    if !draft.first_comment.trim().is_empty() && !rules.first_comment {
        problems.push(PostProblem::FirstCommentNotPossible);
    }
    problems.extend(check_media(draft.media, &rule.media));
    if rules.alt_text {
        problems.extend(missing_alt_text(draft.media));
    }
    problems.extend(not_asked(draft.media));
    problems
}

fn check_title(title: &str, rule: TitleRule) -> Option<PostProblem> {
    let is_there = !title.trim().is_empty();
    let too_long = |limit| {
        over(title, limit).map(|now| PostProblem::TitleTooLong {
            most: limit.most,
            now,
        })
    };
    match rule {
        TitleRule::None => is_there.then_some(PostProblem::TitleNotPossible),
        TitleRule::Optional(limit) => too_long(limit),
        TitleRule::Needed(limit) if is_there => too_long(limit),
        TitleRule::Needed(_) => Some(PostProblem::TitleMissing),
    }
}

fn check_text(text: &str, limit: Option<TextLimit>) -> Option<PostProblem> {
    let Some(limit) = limit else {
        return (!text.trim().is_empty()).then_some(PostProblem::TextNotPossible);
    };
    over(text, limit).map(|now| PostProblem::TextTooLong {
        most: limit.most,
        now,
    })
}

fn check_tags(text: &str, rules: &NetworkRules) -> Vec<PostProblem> {
    let over = |sign, most: Option<u8>| {
        let (now, most) = (tags(text, sign), u32::from(most?));
        (now > most).then_some((most, now))
    };
    let hashtags = over('#', rules.most_hashtags)
        .map(|(most, now)| PostProblem::TooManyHashtags { most, now });
    let mentions = over('@', rules.most_mentions)
        .map(|(most, now)| PostProblem::TooManyMentions { most, now });
    hashtags.into_iter().chain(mentions).collect()
}

/// Words that begin with the sign. One inside a word, as in an email address, is none.
fn tags(text: &str, sign: char) -> u32 {
    let mut found = 0_u32;
    let mut before = ' ';
    let mut letters = text.chars().peekable();
    while let Some(letter) = letters.next() {
        let starts = letter == sign && !before.is_alphanumeric();
        let has_name = letters
            .peek()
            .is_some_and(|next| next.is_alphanumeric() || *next == '_');
        if starts && has_name {
            found = found.saturating_add(1);
        }
        before = letter;
    }
    found
}

fn check_media(media: &[PostMedia<'_>], rule: &MediaRule) -> Vec<PostProblem> {
    let now = u32::try_from(media.len()).unwrap_or(u32::MAX);
    let (least, most) = (u32::from(rule.least), u32::from(rule.most));
    if now < least {
        return vec![PostProblem::TooFewMedia { least, now }];
    }
    if now > most {
        return vec![PostProblem::TooManyMedia { most, now }];
    }
    (1..)
        .zip(media)
        .filter_map(|(place, one)| check_one(place, one.video_seconds, rule))
        .collect()
}

fn check_one(place: u32, video_seconds: Option<u32>, rule: &MediaRule) -> Option<PostProblem> {
    let MediaRule {
        least_seconds,
        most_seconds,
        ..
    } = *rule;
    match (video_seconds, rule.kinds) {
        (None, MediaKinds::Videos) => Some(PostProblem::PictureNotPossible { place }),
        (Some(_), MediaKinds::Pictures) => Some(PostProblem::VideoNotPossible { place }),
        (Some(seconds), _) if seconds < least_seconds => Some(PostProblem::VideoTooShort {
            place,
            least_seconds,
        }),
        (Some(seconds), _) if seconds > most_seconds => Some(PostProblem::VideoTooLong {
            place,
            most_seconds,
        }),
        (Some(_) | None, _) => None,
    }
}

/// Our own rule: a picture without a description leaves people out.
fn missing_alt_text(media: &[PostMedia<'_>]) -> impl Iterator<Item = PostProblem> {
    (1..)
        .zip(media)
        .filter(|(_, one)| one.video_seconds.is_none() && one.alt_text.trim().is_empty())
        .map(|(place, _)| PostProblem::AltTextMissing { place })
}

/// Our own rule too, on every network.
fn not_asked(media: &[PostMedia<'_>]) -> impl Iterator<Item = PostProblem> {
    (1..)
        .zip(media)
        .filter(|(_, one)| one.people == PeopleShown::NotAskedYet)
        .map(|(place, _)| PostProblem::PeopleNotAsked { place })
}

/// The length, if it is over the limit.
fn over(text: &str, limit: TextLimit) -> Option<u32> {
    Some(limit.counting.length(text)).filter(|now| *now > limit.most)
}

impl Counting {
    pub fn length(self, text: &str) -> u32 {
        let length = match self {
            Self::Characters => text.chars().count(),
            Self::Utf16 => text.encode_utf16().count(),
            Self::Bytes => text.len(),
            Self::EmojiAsBytes => text
                .chars()
                .map(|letter| {
                    if is_emoji(letter) {
                        letter.len_utf8()
                    } else {
                        1
                    }
                })
                .sum(),
        };
        u32::try_from(length).unwrap_or(u32::MAX)
    }
}

/// The blocks that hold emoji, and what joins or colors them.
fn is_emoji(letter: char) -> bool {
    matches!(letter, '\u{1f000}'..='\u{1faff}' | '\u{2600}'..='\u{27bf}' | '\u{2b00}'..='\u{2bff}' | '\u{200d}' | '\u{fe0f}')
}

#[cfg(test)]
mod tests {
    use super::*;

    const PICTURE: PostMedia<'static> = PostMedia {
        video_seconds: None,
        alt_text: "A quiet room with mats",
        people: PeopleShown::Nobody,
    };

    fn clip(seconds: u32) -> PostMedia<'static> {
        PostMedia {
            video_seconds: Some(seconds),
            alt_text: "",
            people: PeopleShown::Agreed,
        }
    }

    fn draft<'a>(kind: PostKind, text: &'a str, media: &'a [PostMedia<'a>]) -> PostDraft<'a> {
        PostDraft {
            kind,
            title: "",
            text,
            first_comment: "",
            media,
        }
    }

    fn check(network: Network, draft: &PostDraft<'_>) -> Vec<PostProblem> {
        check_post(draft, network.rules())
    }

    #[test]
    fn a_text_goes_where_texts_go() {
        let hello = draft(PostKind::Text, "New classes in January", &[]);
        for (network, problems) in [
            (Network::Facebook, vec![]),
            (Network::GoogleBusiness, vec![]),
            (Network::Threads, vec![]),
            (Network::Linkedin, vec![]),
            (Network::Instagram, vec![PostProblem::KindNotPossible]),
            (Network::Youtube, vec![PostProblem::KindNotPossible]),
        ] {
            assert_eq!(check(network, &hello), problems, "{network:?}");
        }
        let empty = draft(PostKind::Text, "  ", &[]);
        assert_eq!(check(Network::Facebook, &empty), [PostProblem::Empty]);
    }

    #[test]
    fn a_text_is_counted_as_the_network_counts() {
        // Two people joined to one picture: 2 emoji and what joins them.
        let pair = "\u{1f469}\u{200d}\u{1f37c}";
        for (counting, length) in [
            (Counting::Characters, 3),
            (Counting::Utf16, 5),
            (Counting::Bytes, 11),
            (Counting::EmojiAsBytes, 11),
        ] {
            assert_eq!(counting.length(pair), length, "{counting:?}");
        }
        assert_eq!(Counting::EmojiAsBytes.length("mañana"), 6);
        assert_eq!(Counting::Bytes.length("mañana"), 7);
        let long = "a".repeat(501);
        assert_eq!(
            check(Network::Threads, &draft(PostKind::Text, &long, &[])),
            [PostProblem::TextTooLong {
                most: 500,
                now: 501
            }]
        );
    }

    #[test]
    fn hashtags_and_names_are_counted_but_an_address_is_no_name() {
        assert_eq!(tags("#yoga, #postnatal and # alone", '#'), 2);
        assert_eq!(tags("write to ana@example.com or @ana", '@'), 1);
        let many = "#a ".repeat(31);
        assert_eq!(
            check(
                Network::Instagram,
                &draft(PostKind::Image, &many, &[PICTURE])
            ),
            [PostProblem::TooManyHashtags { most: 30, now: 31 }]
        );
        assert_eq!(
            check(
                Network::Facebook,
                &draft(PostKind::Image, &many, &[PICTURE])
            ),
            []
        );
    }

    #[test]
    fn nobody_is_shown_who_has_not_agreed() {
        let not_asked = PostMedia {
            people: PeopleShown::NotAskedYet,
            ..PICTURE
        };
        let media = [PICTURE, not_asked];
        let post = draft(PostKind::Carousel, "Hi", &media);
        let wanted = [PostProblem::PeopleNotAsked { place: 2 }];
        assert_eq!(check(Network::Instagram, &post), wanted);
    }

    #[test]
    fn media_must_be_of_the_right_kind_number_and_length() {
        let instagram =
            |kind, media: &[PostMedia<'_>]| check(Network::Instagram, &draft(kind, "Hi", media));
        assert_eq!(
            instagram(PostKind::Image, &[]),
            [PostProblem::TooFewMedia { least: 1, now: 0 }]
        );
        assert_eq!(
            instagram(PostKind::Carousel, &[PICTURE; 11]),
            [PostProblem::TooManyMedia { most: 10, now: 11 }]
        );
        assert_eq!(
            instagram(PostKind::Image, &[clip(10)]),
            [PostProblem::VideoNotPossible { place: 1 }]
        );
        assert_eq!(
            instagram(PostKind::Reel, &[PICTURE]),
            [PostProblem::PictureNotPossible { place: 1 }]
        );
        assert_eq!(
            instagram(PostKind::Carousel, &[PICTURE, clip(2), clip(61)]),
            [
                PostProblem::VideoTooShort {
                    place: 2,
                    least_seconds: 3
                },
                PostProblem::VideoTooLong {
                    place: 3,
                    most_seconds: 60
                },
            ]
        );
        assert_eq!(instagram(PostKind::Reel, &[clip(3)]), []);
    }

    #[test]
    fn a_picture_needs_a_description_where_it_is_passed_on() {
        let bare = [PostMedia {
            alt_text: " ",
            ..PICTURE
        }];
        let post = draft(PostKind::Image, "Hi", &bare);
        assert_eq!(
            check(Network::Instagram, &post),
            [PostProblem::AltTextMissing { place: 1 }]
        );
        assert_eq!(check(Network::GoogleBusiness, &post), []);
    }

    #[test]
    fn a_title_is_needed_welcome_or_impossible() {
        let video = [clip(60)];
        let bare = draft(PostKind::Video, "Breathing", &video);
        let named = PostDraft {
            title: "Five minutes of breathing",
            ..bare
        };
        let long = "t".repeat(101);
        let too_long = PostDraft {
            title: &long,
            ..bare
        };
        assert_eq!(check(Network::Youtube, &bare), [PostProblem::TitleMissing]);
        assert_eq!(check(Network::Youtube, &named), []);
        let over = [PostProblem::TitleTooLong {
            most: 100,
            now: 101,
        }];
        assert_eq!(check(Network::Youtube, &too_long), over);
        assert_eq!(check(Network::Pinterest, &too_long), over);
        assert_eq!(check(Network::Pinterest, &bare), []);
        assert_eq!(
            check(Network::Facebook, &named),
            [PostProblem::TitleNotPossible]
        );
    }

    #[test]
    fn a_story_has_no_words_and_some_networks_no_first_comment() {
        let story = draft(PostKind::Story, "Hi", &[PICTURE]);
        assert_eq!(
            check(Network::Instagram, &story),
            [PostProblem::TextNotPossible]
        );
        let commented = PostDraft {
            first_comment: "#yoga",
            ..draft(PostKind::Image, "Hi", &[PICTURE])
        };
        assert_eq!(check(Network::Instagram, &commented), []);
        assert_eq!(
            check(Network::GoogleBusiness, &commented),
            [PostProblem::FirstCommentNotPossible]
        );
    }

    #[test]
    fn each_network_shows_a_post_in_its_own_way() {
        let look = |network: Network, kind| {
            let mut kinds = network.rules().kinds.iter();
            kinds.find(|rule| rule.kind == kind).map(|rule| rule.look)
        };
        let story = look(Network::Instagram, PostKind::Story);
        assert_eq!(story, Some(upright(None)));
        assert_eq!(look(Network::Facebook, PostKind::Story), story);
        let google = look(Network::GoogleBusiness, PostKind::Image);
        assert_eq!(google, Some(feed(Some(80), 133, Some(133))));
        let film = look(Network::Youtube, PostKind::Video).map(|look| look.frame);
        assert_eq!(film, Some(Frame::Player { width: 178 }));
        let threads = look(Network::Threads, PostKind::Text);
        assert_eq!(threads.map(|look| look.letters_shown), Some(None));
    }

    fn can_be_met(frame: Frame) -> bool {
        match frame {
            Frame::Feed { narrowest, widest } => {
                narrowest > 0 && widest.is_none_or(|widest| narrowest <= widest)
            }
            Frame::Screen { width } | Frame::Player { width } => width > 0,
        }
    }

    #[test]
    fn every_network_has_rules_that_can_be_met() {
        for network in Network::ALL {
            let kinds = network.rules().kinds;
            assert!(!kinds.is_empty(), "{network:?}");
            for rule in kinds {
                let same = kinds.iter().filter(|other| other.kind == rule.kind);
                assert_eq!(same.count(), 1, "{network:?} {:?}", rule.kind);
                assert!(rule.media.least <= rule.media.most);
                assert!(rule.media.least_seconds <= rule.media.most_seconds);
                assert!(can_be_met(rule.look.frame), "{network:?} {:?}", rule.kind);
            }
        }
    }
}
