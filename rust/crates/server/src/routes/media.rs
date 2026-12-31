//! Sound and video, in the parts that a player asks for. It jumps to a place by asking for what is there, and a long
//! film is never in memory as a whole.

use super::raw::document_policy;
use crate::error::Result;
use axum::{
    body::Body,
    http::{HeaderValue, StatusCode, header},
    response::{IntoResponse, Response},
};
use futures_util::stream::try_unfold;
use std::{io::SeekFrom, ops::Range, path::PathBuf};
use tokio::{
    fs::File,
    io::{AsyncReadExt, AsyncSeekExt},
};

/// So much is read at once.
const PIECE: u64 = 256 * 1024;

pub async fn serve(path: PathBuf, kind: &'static str, asked: Option<&HeaderValue>) -> Result<Response> {
    let mut file = File::open(path).await.map_err(library::LibraryError::from)?;
    let length = file.metadata().await.map_err(library::LibraryError::from)?.len();
    let part = asked.and_then(|asked| asked.to_str().ok()).and_then(|asked| part(asked, length));
    let common = [
        (header::CONTENT_TYPE, kind.to_owned()),
        (header::ACCEPT_RANGES, "bytes".to_owned()),
        (header::CACHE_CONTROL, "no-cache".to_owned()),
        document_policy(),
    ];
    let (status, range) = match part {
        None => (StatusCode::OK, 0..length),
        Some(Some(range)) => (StatusCode::PARTIAL_CONTENT, range),
        Some(None) => {
            let whole = [(header::CONTENT_RANGE, format!("bytes */{length}"))];
            return Ok((StatusCode::RANGE_NOT_SATISFIABLE, whole).into_response());
        }
    };
    file.seek(SeekFrom::Start(range.start)).await.map_err(library::LibraryError::from)?;
    let pieces = try_unfold((file, range.end - range.start), |(mut file, left)| async move {
        let mut piece = Vec::new();
        let read = (&mut file).take(left.min(PIECE)).read_to_end(&mut piece).await? as u64;
        // A file can get shorter while it plays.
        Ok::<_, std::io::Error>((read > 0).then_some((piece, (file, left - read))))
    });
    let size = [(header::CONTENT_LENGTH, (range.end - range.start).to_string())];
    let place = (status == StatusCode::PARTIAL_CONTENT)
        .then(|| [(header::CONTENT_RANGE, format!("bytes {}-{}/{length}", range.start, range.end - 1))]);
    Ok((status, common, size, place, Body::from_stream(pieces)).into_response())
}

/// What `bytes=100-199` asks for. `None` stands for everything, `Some(None)` for a part that is not there.
fn part(asked: &str, length: u64) -> Option<Option<Range<u64>>> {
    let (first, last) = asked.strip_prefix("bytes=")?.trim().split_once('-')?;
    let range = if first.is_empty() {
        length.saturating_sub(last.parse().ok()?)..length
    } else {
        let end = if last.is_empty() { length } else { last.parse::<u64>().ok()?.saturating_add(1).min(length) };
        first.parse().ok()?..end
    };
    Some((range.start < range.end).then_some(range))
}

#[cfg(test)]
mod tests {
    use super::part;

    #[test]
    fn knows_which_part_is_wanted() {
        assert_eq!(part("bytes=0-", 10), Some(Some(0..10)));
        assert_eq!(part("bytes=2-4", 10), Some(Some(2..5)));
        assert_eq!(part("bytes=8-99", 10), Some(Some(8..10)));
        assert_eq!(part("bytes=-3", 10), Some(Some(7..10)));
        assert_eq!((part("bytes=10-", 10), part("bytes=0-", 0)), (Some(None), Some(None)));
        assert_eq!((part("lines=1-2", 10), part("bytes=1-2,4-5", 10)), (None, None));
    }
}
