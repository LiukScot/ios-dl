//! What the user chooses for a link: video or audio, quality, format and
//! subtitles. Every choice comes from a fixed list, and this file alone turns
//! it into yt-dlp arguments. gallery-dl and torrents have no choices.

use rusqlite::types::{FromSql, FromSqlError, FromSqlResult, ValueRef};
use rusqlite::{params, Connection, OptionalExtension};
use serde::{Deserialize, Serialize};

/// The languages of the subtitles, as yt-dlp patterns: `en` is also `en-US`.
const SUBTITLE_LANGUAGES: &str = "en.*,it.*";
/// yt-dlp's scale goes from 0, the best, to 10. 2 is about 190 kbit/s for an
/// MP3, more than most sites send, so the conversion loses nothing audible.
const CONVERTED_AUDIO_QUALITY: &str = "2";

#[derive(Debug, Default, Clone, Copy, PartialEq, Serialize, Deserialize)]
#[serde(rename_all = "lowercase")]
pub enum Media {
    #[default]
    Video,
    Audio,
}

/// The most the picture may have, on its shorter side: a vertical video of
/// 1080x1920 is 1080p too.
#[derive(Debug, Default, Clone, Copy, PartialEq, Serialize, Deserialize)]
pub enum Quality {
    #[default]
    #[serde(rename = "best")]
    Best,
    #[serde(rename = "1080p")]
    P1080,
    #[serde(rename = "720p")]
    P720,
    #[serde(rename = "480p")]
    P480,
}

impl Quality {
    fn limit(self) -> Option<u16> {
        match self {
            Quality::Best => None,
            Quality::P1080 => Some(1080),
            Quality::P720 => Some(720),
            Quality::P480 => Some(480),
        }
    }
}

#[derive(Debug, Default, Clone, Copy, PartialEq, Serialize, Deserialize)]
#[serde(rename_all = "lowercase")]
pub enum VideoFormat {
    /// What the site has, unchanged.
    Original,
    /// H.264 and AAC, which every iPhone plays.
    #[default]
    Mp4,
    Mkv,
}

#[derive(Debug, Default, Clone, Copy, PartialEq, Serialize, Deserialize)]
#[serde(rename_all = "lowercase")]
pub enum AudioFormat {
    Original,
    #[default]
    M4a,
    Mp3,
}

/// What goes in the file besides the media. Less of it when a run could not
/// write it: a cover must not cost the video.
#[derive(Debug, Clone, Copy, PartialEq)]
pub enum Tags {
    /// Title, author, date, chapters and the cover.
    All,
    NoCover,
    None,
}

#[derive(Debug, Default, Clone, Copy, PartialEq, Serialize, Deserialize)]
pub struct Choices {
    pub media: Media,
    pub quality: Quality,
    pub video_format: VideoFormat,
    pub audio_format: AudioFormat,
    pub subtitles: bool,
}

impl Choices {
    /// Subtitles go inside a video; a song ignores the choice.
    pub fn wants_subtitles(&self) -> bool {
        self.media == Media::Video && self.subtitles
    }

    /// The yt-dlp arguments of these choices.
    pub fn args(&self, tags: Tags) -> Vec<String> {
        let mut args: Vec<&str> = Vec::new();
        let order = self.order();
        match self.media {
            Media::Audio => {
                // The format is a list of one rule. With a plain `mp3` a run
                // after a pause takes the half-converted MP3 for a finished one.
                let (source, format) = match self.audio_format {
                    AudioFormat::Original => ("ba/b", "best"),
                    AudioFormat::M4a => ("ba[acodec^=mp4a]/ba[acodec^=aac]/ba/b", "m4a/m4a"),
                    AudioFormat::Mp3 => ("ba[acodec^=mp3]/ba/b", "mp3/mp3"),
                };
                args.extend(["--format", source, "--extract-audio"]);
                args.extend(["--audio-format", format]);
                args.extend(["--audio-quality", CONVERTED_AUDIO_QUALITY]);
            }
            Media::Video => {
                // Only the containers that need it are listed: without a list
                // yt-dlp would also turn a song into an MP4, and fail on the
                // old codecs a WebM can hold. The subtitles a file already has
                // change to the kind the new container takes; an MP4 has no
                // place for the fonts an MKV carries.
                let container = match self.video_format {
                    VideoFormat::Original => None,
                    VideoFormat::Mp4 => Some((
                        "mp4",
                        "mkv>mp4/flv>mp4",
                        "VideoRemuxer+ffmpeg_o:-map -0:t -c:s mov_text",
                    )),
                    VideoFormat::Mkv => Some((
                        "mkv",
                        "mp4>mkv/webm>mkv/mov>mkv/m4v>mkv/flv>mkv/avi>mkv",
                        "VideoRemuxer+ffmpeg_o:-c:s srt",
                    )),
                };
                if let Some((merged, remuxed, tracks)) = container {
                    args.extend(["--merge-output-format", merged]);
                    args.extend(["--remux-video", remuxed]);
                    args.extend(["--postprocessor-args", tracks]);
                }
                if let Some(order) = &order {
                    args.extend(["--format-sort", order]);
                }
                if self.wants_subtitles() {
                    args.extend(["--embed-subs", "--sub-langs", SUBTITLE_LANGUAGES]);
                    // Without it one subtitle the site refuses to send stops
                    // the others too. A failed video still ends with an error.
                    args.push("--ignore-errors");
                }
            }
        }
        if tags != Tags::None {
            args.push("--embed-metadata");
        }
        // To hold a cover yt-dlp turns a WebM into an MKV, which is not the
        // original any more.
        let original = self.media == Media::Video && self.video_format == VideoFormat::Original;
        if tags == Tags::All && !original {
            args.push("--embed-thumbnail");
        }
        args.into_iter().map(String::from).collect()
    }

    /// Which of the site's videos to prefer, the first difference decides.
    /// The limit is a preference too: `res:1080` takes the largest up to
    /// 1080p, and the smallest above it when the site has nothing lower.
    fn order(&self) -> Option<String> {
        let limit = self.quality.limit().map(|height| format!("res:{height}"));
        match (self.video_format, limit) {
            // The order of yt-dlp's own `mp4` preset.
            (VideoFormat::Mp4, None) => {
                Some("vcodec:h264,lang,quality,res,fps,hdr:12,acodec:aac".into())
            }
            // `quality` is the site's own rank and grows with the size, so
            // the limit has to come before it.
            (VideoFormat::Mp4, Some(limit)) => Some(format!(
                "vcodec:h264,lang,{limit},quality,fps,hdr:12,acodec:aac"
            )),
            (_, Some(limit)) => Some(format!("lang,{limit}")),
            (_, None) => None,
        }
    }
}

impl FromSql for Choices {
    fn column_result(value: ValueRef<'_>) -> FromSqlResult<Self> {
        serde_json::from_str(value.as_str()?).map_err(|error| FromSqlError::Other(error.into()))
    }
}

/// What the user chose for the last link, which the next one starts from.
pub fn last(conn: &Connection) -> rusqlite::Result<Choices> {
    let stored = conn
        .query_row("SELECT choices FROM last_choices", [], |row| row.get(0))
        .optional()?;
    Ok(stored.unwrap_or_default())
}

/// Stores the choices of a download and keeps them for the next link.
pub fn set(conn: &Connection, id: &str, choices: &Choices) -> rusqlite::Result<()> {
    let choices = serde_json::to_string(choices)
        .map_err(|error| rusqlite::Error::ToSqlConversionFailure(error.into()))?;
    conn.execute(
        "UPDATE downloads SET choices = ?2 WHERE id = ?1",
        params![id, choices],
    )?;
    conn.execute(
        "INSERT INTO last_choices (id, choices) VALUES (1, ?1)
         ON CONFLICT (id) DO UPDATE SET choices = excluded.choices",
        [choices],
    )?;
    Ok(())
}

#[cfg(test)]
mod tests {
    use super::*;

    fn args(change: impl FnOnce(&mut Choices)) -> String {
        let mut choices = Choices::default();
        change(&mut choices);
        choices.args(Tags::None).join(" ")
    }

    #[test]
    fn a_video_for_the_iphone_prefers_h264_before_size() {
        assert_eq!(
            args(|_| ()),
            "--merge-output-format mp4 --remux-video mkv>mp4/flv>mp4 --postprocessor-args VideoRemuxer+ffmpeg_o:-map -0:t -c:s mov_text --format-sort vcodec:h264,lang,quality,res,fps,hdr:12,acodec:aac"
        );
        let limited = args(|c| c.quality = Quality::P720);
        assert!(limited.contains("vcodec:h264,lang,res:720,quality"));
    }

    #[test]
    fn the_original_video_is_left_as_the_site_has_it() {
        assert_eq!(args(|c| c.video_format = VideoFormat::Original), "");
        let limited = args(|c| {
            c.video_format = VideoFormat::Original;
            c.quality = Quality::P480;
        });
        assert_eq!(limited, "--format-sort lang,res:480");
    }

    #[test]
    fn audio_ignores_the_choices_of_a_video() {
        let audio = |format| {
            args(|c| {
                *c = Choices {
                    media: Media::Audio,
                    audio_format: format,
                    quality: Quality::P480,
                    subtitles: true,
                    ..*c
                }
            })
        };
        assert_eq!(
            audio(AudioFormat::Original),
            "--format ba/b --extract-audio --audio-format best --audio-quality 2"
        );
        // Not a plain `m4a`: see the comment in `args`.
        assert!(audio(AudioFormat::M4a).contains("--audio-format m4a/m4a "));
        assert!(audio(AudioFormat::Mp3).contains("--audio-format mp3/mp3 "));
    }

    #[test]
    fn subtitles_go_inside_the_video() {
        assert!(args(|c| c.subtitles = true)
            .ends_with("--embed-subs --sub-langs en.*,it.* --ignore-errors"));
    }

    #[test]
    fn a_cover_goes_in_every_file_but_an_original_video() {
        let tags = |tags, media, video_format| {
            let choices = Choices {
                media,
                video_format,
                ..Default::default()
            };
            let args = choices.args(tags);
            let has = |name: &str| args.iter().any(|arg| arg == name);
            (has("--embed-metadata"), has("--embed-thumbnail"))
        };
        use {Media::*, VideoFormat::*};
        assert_eq!(tags(Tags::All, Video, Mp4), (true, true));
        assert_eq!(tags(Tags::All, Video, Original), (true, false));
        assert_eq!(tags(Tags::All, Audio, Original), (true, true));
        assert_eq!(tags(Tags::NoCover, Video, Mp4), (true, false));
        assert_eq!(tags(Tags::None, Video, Mp4), (false, false));
    }

    #[test]
    fn only_listed_choices_are_read() {
        let read = |quality: &str| {
            serde_json::from_str::<Choices>(&format!(
                r#"{{"media":"audio","quality":"{quality}","video_format":"mkv","audio_format":"mp3","subtitles":true}}"#
            ))
        };
        let choices = read("1080p").expect("choices");
        assert_eq!(
            (choices.quality, choices.video_format),
            (Quality::P1080, VideoFormat::Mkv)
        );
        assert!(read("--exec=rm").is_err());
    }
}
