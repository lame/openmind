//! The fixed words of an enum in the database, and the reads of them in one list.

macro_rules! words {
    ($name:ident { $($variant:ident = $word:literal),+ $(,)? } ; read) => {
        words! {
            $name { $($variant = $word),+ }
        }

        impl $name {
            pub fn read(word: &str) -> Option<Self> {
                match word {
                    $($word => Some(Self::$variant),)+
                    _ => None,
                }
            }
        }
    };
    ($name:ident { $($variant:ident = $word:literal),+ $(,)? }) => {
        impl $name {
            pub fn as_str(&self) -> &'static str {
                match self {
                    $(Self::$variant => $word,)+
                }
            }
        }
    };
}

macro_rules! kind_words {
    ($name:ident, $release:ident { $($variant:ident $({ $field:ident })? = $word:literal),+ $(,)? }) => {
        impl $name {
            pub fn as_str(&self) -> &'static str {
                match self {
                    $(Self::$variant $({ $field: _ })? => $word,)+
                }
            }

            pub fn read(word: &str, release: Option<$release>) -> Option<Self> {
                match word {
                    $($word => Some(Self::$variant $({ $field: release.clone()? })?),)+
                    _ => None,
                }
            }
        }
    };
}

pub(crate) use kind_words;
pub(crate) use words;
