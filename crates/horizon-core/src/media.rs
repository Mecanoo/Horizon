use serde::{Deserialize, Serialize};
use std::sync::Mutex;

#[cfg(windows)]
static THUMB_CACHE: Mutex<Option<(String, Option<Vec<u8>>)>> = Mutex::new(None);
#[cfg(not(windows))]
#[allow(dead_code)]
static THUMB_CACHE: Mutex<Option<(String, Option<Vec<u8>>)>> = Mutex::new(None);

#[derive(Debug, Clone, Serialize, Default)]
pub struct MediaState {
    pub has_session: bool,
    pub title: String,
    pub artist: String,
    pub album: String,
    pub is_playing: bool,
    pub position_secs: f64,
    pub duration_secs: f64,
    pub thumbnail_bytes: Option<Vec<u8>>,
}

#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct LyricsResult {
    pub synced_lyrics: Option<String>,
    pub plain_lyrics: Option<String>,
}

#[cfg(windows)]
fn read_smtc_state() -> MediaState {
    use windows::{
        Media::Control::{
            GlobalSystemMediaTransportControlsSessionManager,
            GlobalSystemMediaTransportControlsSessionPlaybackStatus,
        },
        Storage::Streams::DataReader,
    };

    let Ok(op) = GlobalSystemMediaTransportControlsSessionManager::RequestAsync() else {
        return MediaState::default();
    };
    let Ok(manager) = op.get() else {
        return MediaState::default();
    };
    let Ok(session) = manager.GetCurrentSession() else {
        return MediaState::default();
    };

    let Ok(props_op) = session.TryGetMediaPropertiesAsync() else {
        return MediaState::default();
    };
    let Ok(props) = props_op.get() else {
        return MediaState::default();
    };

    let title = props.Title().map(|s| s.to_string()).unwrap_or_default();
    let artist = props.Artist().map(|s| s.to_string()).unwrap_or_default();
    let album = props.AlbumTitle().map(|s| s.to_string()).unwrap_or_default();

    let is_playing = session
        .GetPlaybackInfo()
        .and_then(|info| info.PlaybackStatus())
        .map(|status| status == GlobalSystemMediaTransportControlsSessionPlaybackStatus::Playing)
        .unwrap_or(false);

    let (position_secs, duration_secs) = session
        .GetTimelineProperties()
        .map(|tl| {
            let raw_pos = tl
                .Position()
                .map(|d| d.Duration as f64 / 10_000_000.0)
                .unwrap_or(0.0);
            let end = tl
                .EndTime()
                .map(|d| d.Duration as f64 / 10_000_000.0)
                .unwrap_or(0.0);
            let updated = tl.LastUpdatedTime().map(|dt| dt.UniversalTime).unwrap_or(0);

            let pos = if is_playing && updated > 0 {
                let now_unix_100ns = std::time::SystemTime::now()
                    .duration_since(std::time::UNIX_EPOCH)
                    .map(|d| (d.as_nanos() / 100) as i64)
                    .unwrap_or(0);
                let now_filetime = now_unix_100ns + 116_444_736_000_000_000;
                if now_filetime > updated {
                    let delta = (now_filetime - updated) as f64 / 10_000_000.0;
                    if delta < 3600.0 {
                        let est = raw_pos + delta;
                        if end > 0.0 { est.min(end) } else { est }
                    } else {
                        raw_pos
                    }
                } else {
                    raw_pos
                }
            } else {
                raw_pos
            };

            (pos.max(0.0), end.max(0.0))
        })
        .unwrap_or((0.0, 0.0));

    let cache_key = format!("{}::{}", artist, title);
    let cached_thumb = {
        let guard = THUMB_CACHE.lock().unwrap_or_else(|e| e.into_inner());
        guard
            .as_ref()
            .filter(|(k, _)| k == &cache_key)
            .map(|(_, v)| v.clone())
    };

    let thumbnail_bytes = match cached_thumb {
        Some(val) => val,
        None => {
            let loaded = (|| -> Option<Vec<u8>> {
                let thumb_ref = props.Thumbnail().ok()?;
                let stream = thumb_ref.OpenReadAsync().ok()?.get().ok()?;
                let size = stream.Size().ok()? as u32;
                if size == 0 || size > 5_000_000 {
                    return None;
                }
                let input = stream.GetInputStreamAt(0).ok()?;
                let reader = DataReader::CreateDataReader(&input).ok()?;
                let bytes_loaded = reader.LoadAsync(size).ok()?.get().ok()?;
                let mut buf = vec![0u8; bytes_loaded as usize];
                reader.ReadBytes(&mut buf).ok()?;
                Some(buf)
            })();

            let mut guard = THUMB_CACHE.lock().unwrap_or_else(|e| e.into_inner());
            *guard = Some((cache_key, loaded.clone()));
            loaded
        }
    };

    MediaState {
        has_session: !title.is_empty() || !artist.is_empty(),
        title,
        artist,
        album,
        is_playing,
        position_secs,
        duration_secs,
        thumbnail_bytes,
    }
}

#[cfg(not(windows))]
fn read_smtc_state() -> MediaState {
    MediaState::default()
}

#[cfg(windows)]
fn send_smtc_control(action: &str) -> Result<(), String> {
    use windows::Media::Control::GlobalSystemMediaTransportControlsSessionManager;

    let manager = GlobalSystemMediaTransportControlsSessionManager::RequestAsync()
        .map_err(|e| e.to_string())?
        .get()
        .map_err(|e| e.to_string())?;
    let session = manager.GetCurrentSession().map_err(|e| e.to_string())?;

    match action {
        "play_pause" => {
            let _ = session
                .TryTogglePlayPauseAsync()
                .map_err(|e| e.to_string())?
                .get();
        }
        "next" => {
            let _ = session
                .TrySkipNextAsync()
                .map_err(|e| e.to_string())?
                .get();
        }
        "previous" => {
            let _ = session
                .TrySkipPreviousAsync()
                .map_err(|e| e.to_string())?
                .get();
        }
        _ => return Err(format!("Acción desconocida: {}", action)),
    }
    Ok(())
}

#[cfg(not(windows))]
fn send_smtc_control(_action: &str) -> Result<(), String> {
    Ok(())
}

#[cfg(windows)]
fn seek_smtc_position(position_secs: f64) -> Result<(), String> {
    use windows::Media::Control::GlobalSystemMediaTransportControlsSessionManager;

    let manager = GlobalSystemMediaTransportControlsSessionManager::RequestAsync()
        .map_err(|e| e.to_string())?
        .get()
        .map_err(|e| e.to_string())?;
    let session = manager.GetCurrentSession().map_err(|e| e.to_string())?;

    let clamped_secs = position_secs.max(0.0);
    let requested_100ns = (clamped_secs * 10_000_000.0).round() as i64;
    let target_100ns = session
        .GetTimelineProperties()
        .ok()
        .map(|tl| {
            let start = tl.StartTime().map(|d| d.Duration).unwrap_or(0);
            let end = tl.EndTime().map(|d| d.Duration).unwrap_or(0);
            let abs = start.saturating_add(requested_100ns);
            if end > start {
                abs.clamp(start, end)
            } else {
                abs.max(0)
            }
        })
        .unwrap_or_else(|| requested_100ns.max(0));

    let _ = session
        .TryChangePlaybackPositionAsync(target_100ns)
        .map_err(|e| e.to_string())?
        .get();
    Ok(())
}

#[cfg(not(windows))]
fn seek_smtc_position(_position_secs: f64) -> Result<(), String> {
    Ok(())
}

pub fn get_media_state() -> MediaState {
    read_smtc_state()
}

pub fn media_control(action: &str) -> Result<(), String> {
    send_smtc_control(action)
}

pub fn media_seek(position_secs: f64) -> Result<(), String> {
    seek_smtc_position(position_secs)
}

#[derive(Deserialize)]
struct LrcLibResponse {
    #[serde(rename = "syncedLyrics")]
    synced_lyrics: Option<String>,
    #[serde(rename = "plainLyrics")]
    plain_lyrics: Option<String>,
}

pub fn clean_track_title(raw: &str) -> String {
    let mut s = raw.to_string();
    for pat in [
        "(Official",
        "(official",
        "[Official",
        "[official",
        "(Lyrics",
        "[Lyrics",
        "(Audio",
        "[Audio",
        "(Music Video",
        "(Visualizer",
        "(feat.",
        "(ft.",
        "(Remastered",
        " - Topic",
    ] {
        if let Some(idx) = s.find(pat) {
            s.truncate(idx);
        }
    }
    s.trim().to_string()
}

pub async fn fetch_lyrics(artist: &str, title: &str) -> Result<LyricsResult, String> {
    let clean_title = clean_track_title(title);
    let clean_artist = artist.replace(" - Topic", "").trim().to_string();

    let client = reqwest::Client::builder()
        .user_agent("Horizon-Native/0.1")
        .timeout(std::time::Duration::from_secs(8))
        .build()
        .map_err(|e| e.to_string())?;

    if !clean_artist.is_empty() && !clean_title.is_empty()
        && let Ok(r) = client
            .get("https://lrclib.net/api/get")
            .query(&[
                ("artist_name", clean_artist.as_str()),
                ("track_name", clean_title.as_str()),
            ])
            .send()
            .await
        && r.status().is_success()
        && let Ok(data) = r.json::<LrcLibResponse>().await
        && (data.synced_lyrics.is_some() || data.plain_lyrics.is_some())
    {
        return Ok(LyricsResult {
            synced_lyrics: data.synced_lyrics,
            plain_lyrics: data.plain_lyrics,
        });
    }

    let query = format!("{} {}", clean_artist, clean_title).trim().to_string();
    if query.is_empty() {
        return Ok(LyricsResult {
            synced_lyrics: None,
            plain_lyrics: None,
        });
    }

    let resp = client
        .get("https://lrclib.net/api/search")
        .query(&[("q", query.as_str())])
        .send()
        .await
        .map_err(|e| e.to_string())?;

    if !resp.status().is_success() {
        return Ok(LyricsResult {
            synced_lyrics: None,
            plain_lyrics: None,
        });
    }

    let list: Vec<LrcLibResponse> = resp.json().await.unwrap_or_default();
    let best = list
        .iter()
        .find(|item| item.synced_lyrics.is_some())
        .or_else(|| list.first());

    Ok(match best {
        Some(item) => LyricsResult {
            synced_lyrics: item.synced_lyrics.clone(),
            plain_lyrics: item.plain_lyrics.clone(),
        },
        None => LyricsResult {
            synced_lyrics: None,
            plain_lyrics: None,
        },
    })
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn cleans_youtube_and_official_suffixes() {
        assert_eq!(
            clean_track_title("Midnight City (Official Video)"),
            "Midnight City"
        );
        assert_eq!(clean_track_title("Track [Lyrics]"), "Track");
    }
}
