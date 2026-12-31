//! Builds multipart forms with a boundary that no part contains.

use std::borrow::Cow;

use openmind_core::keys::hex;
use openmind_ports::ambient::Entropy;

pub(super) struct Part<'a> {
    pub(super) name: Cow<'a, str>,
    pub(super) filename: Option<Cow<'a, str>>,
    pub(super) content_type: &'static str,
    pub(super) bytes: Cow<'a, [u8]>,
}

pub(super) struct Form {
    pub(super) content_type: String,
    pub(super) bytes: Vec<u8>,
}

fn header(part: &Part<'_>) -> String {
    // Names and paths are safe paths, so they hold no quote or control character.
    let name = part.name.as_ref();
    let disposition = match &part.filename {
        Some(filename) => format!(
            "Content-Disposition: form-data; name=\"{name}\"; filename=\"{}\"\r\n",
            filename.as_ref()
        ),
        None => format!("Content-Disposition: form-data; name=\"{name}\"\r\n"),
    };
    format!("{disposition}Content-Type: {}\r\n\r\n", part.content_type)
}

fn contains(haystack: &[u8], needle: &[u8]) -> bool {
    if needle.is_empty() || haystack.len() < needle.len() {
        return false;
    }
    haystack
        .windows(needle.len())
        .any(|window| window == needle)
}

fn is_free(part: &Part<'_>, boundary: &[u8]) -> bool {
    let has_boundary = |text: &str| contains(text.as_bytes(), boundary);
    let name_is_free =
        !has_boundary(part.name.as_ref()) && !part.filename.as_deref().is_some_and(has_boundary);
    name_is_free && !contains(part.bytes.as_ref(), boundary)
}

fn capacity(boundary: &str, parts: &[Part<'_>], headers: &[String]) -> usize {
    let line = boundary.len().saturating_add(4);
    let end = boundary.len().saturating_add(6);
    parts
        .iter()
        .zip(headers)
        .fold(end, |total, (part, header)| {
            total
                .saturating_add(line)
                .saturating_add(header.len())
                .saturating_add(part.bytes.len())
                .saturating_add(2)
        })
}

fn write(boundary: &str, parts: &[Part<'_>], headers: &[String], capacity: usize) -> Vec<u8> {
    let mut out = Vec::with_capacity(capacity);
    for (part, header) in parts.iter().zip(headers) {
        out.extend_from_slice(b"--");
        out.extend_from_slice(boundary.as_bytes());
        out.extend_from_slice(b"\r\n");
        out.extend_from_slice(header.as_bytes());
        out.extend_from_slice(part.bytes.as_ref());
        out.extend_from_slice(b"\r\n");
    }
    out.extend_from_slice(b"--");
    out.extend_from_slice(boundary.as_bytes());
    out.extend_from_slice(b"--\r\n");
    out
}

pub(super) fn form(entropy: &dyn Entropy, parts: &[Part<'_>]) -> Form {
    let headers: Vec<String> = parts.iter().map(header).collect();
    let mut attempt = 0u32;
    loop {
        let mut random = [0u8; 16];
        entropy.fill(&mut random);
        let boundary = format!("----openmind{}{attempt}", hex(&random));
        let is_free_all = parts.iter().all(|part| is_free(part, boundary.as_bytes()));
        if is_free_all {
            let capacity = capacity(&boundary, parts, &headers);
            let bytes = write(&boundary, parts, &headers, capacity);
            return Form {
                content_type: format!("multipart/form-data; boundary={boundary}"),
                bytes,
            };
        }
        attempt = attempt.saturating_add(1);
    }
}
