fn find_bytes(haystack: &[u8], needle: &[u8]) -> Option<usize> {
    if needle.is_empty() || haystack.len() < needle.len() {
        return None;
    }
    haystack
        .windows(needle.len())
        .position(|window| window == needle)
}

pub(super) struct FormPart {
    pub name: String,
    pub filename: Option<String>,
    pub content_type: String,
    pub bytes: Vec<u8>,
}

fn filename_after(after: &str) -> Result<Option<String>, String> {
    if after.is_empty() {
        return Ok(None);
    }
    let rest = after
        .strip_prefix("; filename=\"")
        .ok_or("bad disposition tail")?;
    let (own_file, tail) = rest.split_once('"').ok_or("bad filename")?;
    if !tail.is_empty() {
        return Err("bad disposition tail".to_owned());
    }
    Ok(Some(own_file.to_owned()))
}

fn parse_headers(bytes: &[u8]) -> Result<(String, Option<String>, String), String> {
    let text = std::str::from_utf8(bytes).map_err(|_| "headers are not text")?;
    let mut name: Option<String> = None;
    let mut filename: Option<String> = None;
    let mut content_type: Option<String> = None;
    for line in text.split("\r\n") {
        if let Some(value) = line.strip_prefix("Content-Disposition: form-data; name=\"") {
            let (own_name, after) = value.split_once('"').ok_or("bad disposition")?;
            name = Some(own_name.to_owned());
            filename = filename_after(after)?;
        } else if let Some(value) = line.strip_prefix("Content-Type: ") {
            if content_type.is_some() {
                return Err("two content types".to_owned());
            }
            content_type = Some(value.to_owned());
        } else {
            return Err(format!("unknown header: {line}"));
        }
    }
    Ok((
        name.ok_or("no name")?,
        filename,
        content_type.ok_or("no content type")?,
    ))
}

pub(super) fn parse_multipart(content_type: &str, body: &[u8]) -> Result<Vec<FormPart>, String> {
    let boundary = content_type
        .strip_prefix("multipart/form-data; boundary=")
        .ok_or("not multipart")?;
    if boundary.is_empty() || boundary.contains([' ', '"']) {
        return Err("bad boundary".to_owned());
    }
    let first = format!("--{boundary}\r\n");
    let mut rest = body.strip_prefix(first.as_bytes()).ok_or("no first part")?;
    let separator = format!("\r\n--{boundary}");
    let mut parts = Vec::new();
    loop {
        let headers_end = find_bytes(rest, b"\r\n\r\n").ok_or("no header end")?;
        let header_bytes = rest.get(..headers_end).ok_or("headers")?;
        let after_headers = rest.get(headers_end.saturating_add(4)..).ok_or("body")?;
        let (name, filename, part_type) = parse_headers(header_bytes)?;
        let boundary_at = find_bytes(after_headers, separator.as_bytes()).ok_or("no end")?;
        let bytes = after_headers.get(..boundary_at).ok_or("part")?.to_vec();
        parts.push(FormPart {
            name,
            filename,
            content_type: part_type,
            bytes,
        });
        let after = after_headers
            .get(boundary_at.saturating_add(separator.len())..)
            .ok_or("tail")?;
        if after == b"--\r\n" {
            return Ok(parts);
        }
        rest = after.strip_prefix(b"\r\n").ok_or("bad separator")?;
    }
}
