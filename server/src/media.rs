//! What a file is, from its extension.

fn extension(name: &str) -> String {
    name.rsplit_once('.')
        .map(|(_, e)| e.to_ascii_lowercase())
        .unwrap_or_default()
}

pub fn mime(name: &str) -> &'static str {
    match extension(name).as_str() {
        "mp4" | "m4v" => "video/mp4",
        "webm" => "video/webm",
        "mkv" => "video/x-matroska",
        "mov" => "video/quicktime",
        "avi" => "video/x-msvideo",
        "ts" | "m2ts" => "video/mp2t",
        "wmv" => "video/x-ms-wmv",
        "m4a" | "m4b" => "audio/mp4",
        "mp3" => "audio/mpeg",
        "aac" => "audio/aac",
        "flac" => "audio/flac",
        "wav" => "audio/wav",
        "opus" | "ogg" => "audio/ogg",
        "jpg" | "jpeg" => "image/jpeg",
        "png" => "image/png",
        "gif" => "image/gif",
        "webp" => "image/webp",
        "avif" => "image/avif",
        "bmp" => "image/bmp",
        _ => "application/octet-stream",
    }
}

/// `video`, `audio` or `image`: what the page can try to show, the same files
/// as its own `fileKind` (`frontend/src/features/downloads/model.ts`). `None` is
/// every other file, which is only saved. An SVG is one of them: it can hold
/// a script, which would run as part of the page.
pub fn kind(name: &str) -> Option<&'static str> {
    let kind = mime(name).split('/').next()?;
    (kind != "application").then_some(kind)
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn only_video_audio_and_pictures_have_a_kind() {
        for (name, expected) in [
            ("a/Film.MKV", Some("video")),
            ("Song.opus", Some("audio")),
            ("1.jpeg", Some("image")),
            ("picture.svg", None),
            ("page.html", None),
            ("README", None),
        ] {
            assert_eq!(kind(name), expected, "{name}");
        }
    }
}
