//! An email as a page of HTML, for one that shows pictures. Without pictures an email stays as
//! words, as it always was.

use crate::id::{Id, MediaItem};
use crate::keys::{Purpose, RootKey, same};
use crate::locale::Locale;

/// The most pixels wide that a picture stands in an email.
const WIDEST: u32 = 560;

/// A system font, so that no email program loads one from elsewhere.
const FONT: &str = "-apple-system,BlinkMacSystemFont,'Segoe UI',Roboto,Helvetica,Arial,sans-serif";

/// What the address of a picture in an email carries. The same picture has the same address in
/// every email, so nobody can tell who opened one.
pub fn picture_token(root: &RootKey, media: &Id<MediaItem>) -> String {
    format!("{}.{}", media.as_str(), picture_mark(root, media))
}

fn picture_mark(root: &RootKey, media: &Id<MediaItem>) -> String {
    root.mark_text(Purpose::EmailPicture, media.as_str())
}

/// The picture that an address of ours names, if the address is one we made.
pub fn read_picture_token(root: &RootKey, token: &str) -> Option<Id<MediaItem>> {
    let (id, given) = token.split_once('.')?;
    let id: Id<MediaItem> = id.parse().ok()?;
    same(picture_mark(root, &id).as_bytes(), given.as_bytes()).then_some(id)
}

/// One picture in an email.
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct MailPicture {
    /// Where it is loaded from.
    pub address: String,
    /// What a screen reader says in place of it.
    pub alt: String,
    /// How many pixels wide it is.
    pub width: u32,
}

/// An email as its reader sees it: words with pictures around them, or only words.
#[derive(Clone, Copy, Debug)]
pub struct MailPage<'a> {
    pub language: &'a Locale,
    pub subject: &'a str,
    pub before: &'a str,
    pub words: &'a str,
    pub after: &'a str,
    pub pictures: &'a [MailPicture],
}

impl MailPage<'_> {
    /// The words alone, as they always went out.
    pub fn text(&self) -> String {
        format!("{}{}\n\n{}", self.before, self.words, self.after)
    }

    /// The same with its pictures in a page of HTML. `None` for one without pictures.
    pub fn html(&self) -> Option<String> {
        let (first, rest) = self.pictures.split_first()?;
        let mut body = text_html(self.before, true);
        body.push_str(&picture_html(first));
        body.push_str(&text_html(self.words, false));
        for picture in rest {
            body.push_str(&picture_html(picture));
        }
        body.push_str(&text_html(self.after, true));
        Some(document(self.language, self.subject, &body))
    }
}

fn document(language: &Locale, subject: &str, body: &str) -> String {
    format!(
        "<!DOCTYPE html>\n<html lang=\"{}\">\n<head>\n<meta charset=\"utf-8\">\n\
         <meta name=\"viewport\" content=\"width=device-width, initial-scale=1\">\n\
         <meta name=\"color-scheme\" content=\"light\">\n<title>{}</title>\n</head>\n\
         <body style=\"margin:0;padding:16px;background:#ffffff;color:#111111;\">\n\
         <div style=\"max-width:560px;margin:0 auto;font-family:{FONT};font-size:16px;line-height:1.5;\">\n\
         {body}\n</div>\n</body>\n</html>\n",
        escape(language.as_str()),
        escape(subject),
    )
}

fn picture_html(picture: &MailPicture) -> String {
    let most = picture.width.min(WIDEST);
    format!(
        "<img src=\"{}\" alt=\"{}\" width=\"{most}\" \
         style=\"display:block;margin:0 0 16px;width:100%;max-width:{most}px;height:auto;border:0\">",
        escape(&picture.address),
        escape(&picture.alt),
    )
}

fn text_html(text: &str, labelled: bool) -> String {
    let mut out = String::new();
    let mut lines: Vec<&str> = Vec::new();
    for line in text.split('\n') {
        if line.is_empty() {
            flush(&mut lines, labelled, &mut out);
        } else if line == "--" {
            flush(&mut lines, labelled, &mut out);
            out.push_str("<hr>");
        } else {
            lines.push(line);
        }
    }
    flush(&mut lines, labelled, &mut out);
    out
}

fn flush(lines: &mut Vec<&str>, labelled: bool, out: &mut String) {
    if lines.is_empty() {
        return;
    }
    out.push_str("<p>");
    for (at, line) in lines.drain(..).enumerate() {
        if at > 0 {
            out.push_str("<br>");
        }
        out.push_str(&line_html(line, labelled));
    }
    out.push_str("</p>");
}

fn line_html(line: &str, labelled: bool) -> String {
    if labelled && let Some(html) = labelled_line(line) {
        return html;
    }
    scan_line(line)
}

/// A line of our own that ends with a label and an address, such as the way to stop an email.
fn labelled_line(line: &str) -> Option<String> {
    let (label, rest) = line.rsplit_once(": ")?;
    if label.is_empty() {
        return None;
    }
    let (end, address) = labelled_address(rest)?;
    let trailing = rest.get(end..)?;
    if !trailing.chars().all(is_trailing) {
        return None;
    }
    Some(format!(
        "<a href=\"{}\">{}</a>{}",
        escape(address),
        escape(label),
        escape(trailing)
    ))
}

fn labelled_address(rest: &str) -> Option<(usize, &str)> {
    if !rest.is_empty() && !rest.chars().any(is_end) {
        let scheme = scheme_of(rest)?;
        return (rest.len() > scheme).then_some((rest.len(), rest));
    }
    link_at(rest, 0)
}

fn scan_line(line: &str) -> String {
    let mut out = String::new();
    let mut at = 0;
    while at < line.len() {
        if can_begin(line, at)
            && let Some((end, address)) = link_at(line, at)
        {
            out.push_str("<a href=\"");
            out.push_str(&escape(address));
            out.push_str("\">");
            out.push_str(&escape(address));
            out.push_str("</a>");
            at = end;
        } else if let Some(letter) = line.get(at..).and_then(|rest| rest.chars().next()) {
            push_escaped(&mut out, letter);
            at = at.saturating_add(letter.len_utf8());
        } else {
            break;
        }
    }
    out
}

const SCHEMES: [&str; 2] = ["https://", "http://"];

fn scheme_of(text: &str) -> Option<usize> {
    SCHEMES
        .iter()
        .find_map(|scheme| text.starts_with(scheme).then_some(scheme.len()))
}

/// Where an address that begins at `at` ends, and the address itself without what trails it.
fn link_at(line: &str, at: usize) -> Option<(usize, &str)> {
    let rest = line.get(at..)?;
    let scheme = scheme_of(rest)?;
    let raw_end = rest
        .char_indices()
        .find(|(_, letter)| is_end(*letter))
        .map_or(rest.len(), |(place, _)| place);
    let raw = rest.get(..raw_end)?;
    let raw = without_trailing(raw)?;
    if raw.len() <= scheme {
        return None;
    }
    Some((at.saturating_add(raw.len()), raw))
}

/// Leaves out what follows an address in a sentence. A closing bracket stays while the address
/// opened it.
fn without_trailing(mut raw: &str) -> Option<&str> {
    while let Some(last) = raw.chars().next_back() {
        let own_bracket = last == ')' && raw.matches('(').count() >= raw.matches(')').count();
        if own_bracket || !is_trailing(last) {
            break;
        }
        raw = raw.strip_suffix(last)?;
    }
    Some(raw)
}

fn can_begin(line: &str, at: usize) -> bool {
    line.get(..at)
        .and_then(|before| before.chars().next_back())
        .is_none_or(|letter| !letter.is_alphanumeric())
}

fn is_end(letter: char) -> bool {
    letter.is_whitespace() || matches!(letter, '<' | '>' | '"')
}

fn is_trailing(letter: char) -> bool {
    matches!(letter, '.' | ',' | ';' | ':' | '!' | '?' | ')' | '\'')
}

fn escape(text: &str) -> String {
    let mut out = String::with_capacity(text.len());
    for letter in text.chars() {
        push_escaped(&mut out, letter);
    }
    out
}

fn push_escaped(out: &mut String, letter: char) {
    match letter {
        '&' => out.push_str("&amp;"),
        '<' => out.push_str("&lt;"),
        '>' => out.push_str("&gt;"),
        '"' => out.push_str("&quot;"),
        '\'' => out.push_str("&#39;"),
        other => out.push(other),
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    fn root(letter: char) -> RootKey {
        RootKey::read(&letter.to_string().repeat(43)).unwrap()
    }

    fn english() -> Locale {
        "en".parse().unwrap()
    }

    fn one_picture() -> [MailPicture; 1] {
        [MailPicture {
            address: "https://example.com/a?x=1&y=2".to_owned(),
            alt: "A room".to_owned(),
            width: 300,
        }]
    }

    #[test]
    fn everything_that_comes_from_people_is_escaped() {
        let language = english();
        let pictures = [MailPicture {
            address: "https://example.com/p?a=1&b=2".to_owned(),
            alt: "<i>Bo's</i> & \"Ana\"".to_owned(),
            width: 100,
        }];
        let page = MailPage {
            language: &language,
            subject: "<b>\"News\" & Co'</b>",
            before: "",
            words: "<b>\"Bo\" & Co'</b>",
            after: "Stop: https://example.com/s?a=1&b=2",
            pictures: &pictures,
        };
        let html = page.html().unwrap();
        assert!(html.contains("<title>&lt;b&gt;&quot;News&quot; &amp; Co&#39;&lt;/b&gt;</title>"));
        assert!(html.contains("&lt;b&gt;&quot;Bo&quot; &amp; Co&#39;&lt;/b&gt;"));
        assert!(html.contains("alt=\"&lt;i&gt;Bo&#39;s&lt;/i&gt; &amp; &quot;Ana&quot;\""));
        assert!(html.contains("src=\"https://example.com/p?a=1&amp;b=2\""));
        assert!(html.contains("<a href=\"https://example.com/s?a=1&amp;b=2\">Stop</a>"));
        assert!(!html.contains("<b>"));
    }

    #[test]
    fn a_link_ends_before_punctuation_and_carries_its_ampersand_once() {
        let language = english();
        let pictures = one_picture();
        let words = "See (https://example.com/a?x=1&y=2).\n\
                     A http:// and xhttps://example.com/c and javascript:alert(1)\n\
                     Also https://example.com/b, dot.";
        let page = MailPage {
            language: &language,
            subject: "s",
            before: "",
            words,
            after: "",
            pictures: &pictures,
        };
        let html = page.html().unwrap();
        let linked = "<a href=\"https://example.com/a?x=1&amp;y=2\">\
                      https://example.com/a?x=1&amp;y=2</a>).";
        assert!(html.contains(linked), "{html}");
        assert!(html.contains("<a href=\"https://example.com/b\">https://example.com/b</a>, dot."));
        assert!(html.contains("A http:// and xhttps://example.com/c "));
        assert!(html.contains("javascript:alert(1)"));
        assert!(!html.contains("href=\"javascript:"));
        assert!(!html.contains("href=\"http://\""));
        assert!(!html.contains("href=\"https://example.com/c\""));
    }

    #[test]
    fn a_labelled_line_is_a_link_only_in_the_parts_we_write() {
        let language = english();
        let pictures = one_picture();
        let page = MailPage {
            language: &language,
            subject: "s",
            before: "Tip: read more: https://example.com/more",
            words: "Stop these emails: https://example.com/stop",
            after: "Stop these emails: https://example.com/end",
            pictures: &pictures,
        };
        let html = page.html().unwrap();
        assert!(html.contains("<a href=\"https://example.com/more\">Tip: read more</a>"));
        assert!(html.contains(
            "<p>Stop these emails: \
             <a href=\"https://example.com/stop\">https://example.com/stop</a></p>"
        ));
        assert!(html.contains("<p><a href=\"https://example.com/end\">Stop these emails</a></p>"));
    }

    #[test]
    fn a_labelled_line_takes_the_whole_rest_as_the_address() {
        let language = english();
        let pictures = one_picture();
        let page = MailPage {
            language: &language,
            subject: "s",
            before: "",
            words: "Words",
            after: "Stop these emails: https://example.com/Studio_(Town)",
            pictures: &pictures,
        };
        let html = page.html().unwrap();
        assert!(
            html.contains("<a href=\"https://example.com/Studio_(Town)\">Stop these emails</a>")
        );
    }

    #[test]
    fn a_link_keeps_the_brackets_that_belong_to_it_and_leaves_the_others_out() {
        let language = english();
        let pictures = one_picture();
        let page = MailPage {
            language: &language,
            subject: "s",
            before: "",
            words: "See https://example.com/Studio_(Town) and (see https://example.com/a).",
            after: "",
            pictures: &pictures,
        };
        let html = page.html().unwrap();
        assert!(html.contains(
            "<a href=\"https://example.com/Studio_(Town)\">https://example.com/Studio_(Town)</a> and "
        ));
        assert!(
            html.contains("(see <a href=\"https://example.com/a\">https://example.com/a</a>).")
        );
    }

    #[test]
    fn pictures_stand_above_and_below_the_words_in_order() {
        let language = english();
        let one = [MailPicture {
            address: "https://example.com/one".to_owned(),
            alt: "One".to_owned(),
            width: 300,
        }];
        let page = MailPage {
            language: &language,
            subject: "s",
            before: "Above",
            words: "Words",
            after: "Below",
            pictures: &one,
        };
        let html = page.html().unwrap();
        let wanted = ["Above", "src=\"https://example.com/one\"", "Words", "Below"];
        let places: Vec<_> = wanted.iter().map(|one| html.find(one).unwrap()).collect();
        assert!(places.windows(2).all(|pair| pair[0] < pair[1]));
        assert!(html.contains("max-width:300px"));
        assert!(html.contains("width=\"300\""));

        let many = [
            MailPicture {
                address: "https://example.com/one".to_owned(),
                alt: "One".to_owned(),
                width: 700,
            },
            MailPicture {
                address: "https://example.com/two".to_owned(),
                alt: "Two".to_owned(),
                width: 200,
            },
            MailPicture {
                address: "https://example.com/three".to_owned(),
                alt: "Three".to_owned(),
                width: 400,
            },
        ];
        let page = MailPage {
            pictures: &many,
            ..page
        };
        let html = page.html().unwrap();
        let wanted = [
            "Above",
            "src=\"https://example.com/one\"",
            "Words",
            "src=\"https://example.com/two\"",
            "src=\"https://example.com/three\"",
            "Below",
        ];
        let places: Vec<_> = wanted.iter().map(|one| html.find(one).unwrap()).collect();
        assert!(places.windows(2).all(|pair| pair[0] < pair[1]));
        assert!(html.contains("max-width:560px"));
        assert!(html.contains("width=\"560\""));
        assert!(!html.contains("700"));
    }

    #[test]
    fn a_page_is_only_made_when_there_are_pictures() {
        let language = english();
        let page = MailPage {
            language: &language,
            subject: "s",
            before: "In English: https://example.com/hello\n\n",
            words: "Hi {name}",
            after: "--\nHarbour",
            pictures: &[],
        };
        assert_eq!(page.html(), None);
        assert_eq!(
            page.text(),
            "In English: https://example.com/hello\n\nHi {name}\n\n--\nHarbour"
        );
    }

    #[test]
    fn a_picture_address_cannot_be_forged_for_another_picture() {
        let one = Id::<MediaItem>::example(1);
        let two = Id::<MediaItem>::example(2);
        let token = picture_token(&root('A'), &one);
        assert_eq!(read_picture_token(&root('A'), &token), Some(one.clone()));
        assert_eq!(picture_token(&root('A'), &one), token);
        let forged = token.replace(one.as_str(), two.as_str());
        assert_eq!(read_picture_token(&root('A'), &forged), None);
        assert_eq!(read_picture_token(&root('E'), &token), None);
        assert_eq!(read_picture_token(&root('A'), one.as_str()), None);
    }
}
