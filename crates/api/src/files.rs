//! The bytes of pictures and clips, on their way in and out.

use std::rc::Rc;

use futures_util::stream;
use openmind_app::action::Ask;
use openmind_app::forms::scans;
use openmind_app::imports::files as imports;
use openmind_app::marketing::{clips, email_pictures, feeds, media, small};
use openmind_app::photos;
use openmind_contract::problem::ProblemCode;
use openmind_core::media::{MediaKind, asked_bytes};
use openmind_platform::files::BucketFiles;
use openmind_ports::files::Files;
use openmind_ports::repos::Store;
use openmind_ports::repos::media::FileRow;
use worker::{Headers, Method, Request, Response, Result};

use crate::routes::{longest_body, problem, respond};

/// The bytes never change, but only this person may see them.
const ONLY_THEIRS: &str = "private, max-age=86400, immutable";
/// A computer at the desk is shared, and a removed photo is to be gone soon.
const A_WHILE: &str = "private, max-age=3600, immutable";
/// Short, so a picture that was hidden or removed is soon gone everywhere. The second number is ours.
const FOR_ALL: &str = "public, max-age=600, s-maxage=3600";

/// Whether this address is about bytes, and not about JSON.
pub fn is_about_bytes(path: &str) -> bool {
    path.starts_with(email_pictures::ADDRESS)
        || [
            media::ADDRESS,
            small::ADDRESS,
            photos::ADDRESS,
            photos::MY_ADDRESS,
            scans::ADDRESS,
            scans::MY_ADDRESS,
            feeds::PICTURE_ADDRESS,
            clips::PART_ADDRESS,
            imports::PART_ADDRESS,
            clips::FINISH_ADDRESS,
        ]
        .contains(&path)
}

pub async fn answer(
    store: &dyn Store,
    files: &Rc<BucketFiles>,
    ask: &Ask<'_>,
    mut request: Request,
) -> Result<Response> {
    if request.method() == Method::Get {
        return get(store, files, ask, request).await;
    }
    if request.method() != Method::Post {
        return problem(ProblemCode::NotFound);
    }
    let url = request.url()?;
    let said = |name| {
        let mut pairs = url.query_pairs();
        let found = pairs.find_map(|(key, value)| (key == name).then(|| value.into_owned()));
        found.unwrap_or_default()
    };
    let path = request.path();
    let bytes = request.bytes().await?;
    if bytes.len() > longest_body(&path) {
        return problem(ProblemCode::TooLarge);
    }
    let kept: (&dyn Store, &dyn Files) = (store, &**files);
    let upload_id = said("upload_id");
    respond(match path.as_str() {
        clips::PART_ADDRESS => {
            clips::take_part(kept, ask, (&upload_id, &said("number")), bytes).await
        }
        imports::PART_ADDRESS => {
            let which = (&*said("file_id"), &*said("number"));
            imports::take_part(kept, ask, which, bytes).await
        }
        clips::FINISH_ADDRESS => clips::finish(kept, ask, &upload_id).await,
        small::ADDRESS => small::upload(kept, ask, &said("media_id"), &bytes).await,
        photos::ADDRESS | photos::MY_ADDRESS => {
            let whose = (photos::Side::at(&path), &*said("person_id"));
            photos::upload(kept, ask, whose, &bytes).await
        }
        scans::ADDRESS => {
            let about = scans::Said {
                studio: &said("studio_id"),
                answer: &said("form_answer_id"),
                person: &said("person_id"),
                form: &said("form_id"),
                edition: &said("edition"),
                sizes: &said("sizes"),
            };
            scans::upload(kept, ask, about, &bytes).await
        }
        media::ADDRESS => media::upload(kept, ask, &said("title"), &bytes).await,
        _ => return problem(ProblemCode::NotFound),
    })
}

async fn get(
    store: &dyn Store,
    files: &Rc<BucketFiles>,
    ask: &Ask<'_>,
    request: Request,
) -> Result<Response> {
    let url = request.url()?;
    let said = |name| {
        let mut pairs = url.query_pairs();
        let found = pairs.find_map(|(key, value)| (key == name).then(|| value.into_owned()));
        found.unwrap_or_default()
    };
    let path = request.path();
    if [scans::ADDRESS, scans::MY_ADDRESS].contains(&&*path) {
        let (studio, answer) = (said("studio_id"), said("form_answer_id"));
        let which = (&*path, &*studio, &*answer, &*said("page_id"));
        return match scans::show((store, &**files), ask, which).await {
            Ok((kind, bytes)) => scan(kind, bytes),
            Err(failed) => respond(Err(failed)),
        };
    }
    let found = if let Some(token) = path.strip_prefix(email_pictures::ADDRESS) {
        email_pictures::find(store, ask, token)
    } else {
        match path.as_str() {
            media::ADDRESS => media::find_file(store, ask, &said("media_id")),
            small::ADDRESS => small::find_file(store, ask, &said("media_id")),
            photos::ADDRESS | photos::MY_ADDRESS => {
                let side = photos::Side::at(&path);
                let (person, photo) = (said("person_id"), said("photo_id"));
                photos::find_file(store, ask, (side, &person, &photo))
            }
            feeds::PICTURE_ADDRESS => {
                let which = (&*said("feed_id"), &*said("media_id"));
                feeds::find_picture(store, ask, which)
            }
            _ => return problem(ProblemCode::NotFound),
        }
    };
    let is_public = path == feeds::PICTURE_ADDRESS || path.starts_with(email_pictures::ADDRESS);
    let is_photo = [photos::ADDRESS, photos::MY_ADDRESS].contains(&&*path);
    let keep = match (is_public, is_photo) {
        (true, _) => FOR_ALL,
        (false, true) => A_WHILE,
        (false, false) => ONLY_THEIRS,
    };
    match found {
        Ok(file) => show(files, (file, keep), &request).await,
        Err(failed) => respond(Err(failed)),
    }
}

/// A player asks for a clip piece by piece. Whoever saves it asks for the whole.
async fn show(
    files: &Rc<BucketFiles>,
    (file, keep): (FileRow, &str),
    request: &Request,
) -> Result<Response> {
    let size = u64::from(file.bytes);
    let headers = headers_of(&file)?;
    headers.set("Cache-Control", keep)?;
    let Some(asked) = request.headers().get("Range")? else {
        return whole(files, file, headers);
    };
    let Some(asked) = asked_bytes(&asked, size) else {
        headers.set("Content-Range", &format!("bytes */{size}"))?;
        return Ok(Response::empty()?.with_status(416).with_headers(headers));
    };
    let piece = match media::piece(&**files, &file, asked).await {
        Ok(piece) => piece,
        Err(code) => return problem(code),
    };
    let length = u64::try_from(piece.bytes.len()).unwrap_or(0);
    let last = piece.first.saturating_add(length).saturating_sub(1);
    let range = format!("bytes {}-{last}/{size}", piece.first);
    headers.set("Content-Range", &range)?;
    let response = Response::from_bytes(piece.bytes)?;
    Ok(response.with_status(206).with_headers(headers))
}

fn whole(files: &Rc<BucketFiles>, file: FileRow, headers: Headers) -> Result<Response> {
    let files = Rc::clone(files);
    let end = u64::from(file.bytes);
    let pieces = stream::try_unfold(0_u64, move |from| {
        let (files, file) = (Rc::clone(&files), file.clone());
        async move {
            if from >= end {
                return Ok(None);
            }
            let piece = media::piece(&*files, &file, from..=end).await;
            let bytes = piece.map_err(|code| format!("{code:?}"))?.bytes;
            let length = u64::try_from(bytes.len()).unwrap_or(end);
            // An empty part would never end.
            Ok::<_, worker::Error>(Some((bytes, from.saturating_add(length.max(1)))))
        }
    });
    Ok(Response::from_stream(pieces)?.with_headers(headers))
}

/// A page of a form that was signed on paper. It can be about someone's health, so no browser keeps it.
fn scan(kind: MediaKind, bytes: Vec<u8>) -> Result<Response> {
    let headers = safe_headers(kind)?;
    headers.set("Cache-Control", "private, no-store")?;
    if kind == MediaKind::Pdf {
        // Not every browser shows a PDF in a sandbox: Chromium 1243 does, others were not tried. Each
        // has a viewer that keeps it apart from our pages.
        headers.set(
            "Content-Security-Policy",
            "default-src 'none'; style-src 'unsafe-inline'",
        )?;
        headers.set("Content-Disposition", "inline; filename=\"form.pdf\"")?;
    }
    Ok(Response::from_bytes(bytes)?.with_headers(headers))
}

/// What people brought in is only ever shown as a picture or clip, never run as a page.
fn safe_headers(kind: MediaKind) -> Result<Headers> {
    let headers = Headers::new();
    headers.set("Content-Type", kind.media_type())?;
    headers.set("X-Content-Type-Options", "nosniff")?;
    headers.set("Content-Security-Policy", "default-src 'none'; sandbox")?;
    Ok(headers)
}

fn headers_of(file: &FileRow) -> Result<Headers> {
    let headers = safe_headers(file.kind)?;
    headers.set("Accept-Ranges", "bytes")?;
    Ok(headers)
}
