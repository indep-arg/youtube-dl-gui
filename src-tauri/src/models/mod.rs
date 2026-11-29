pub mod download;
pub mod error;
pub mod parsed;
pub mod payloads;
pub mod progress;
pub mod ytdlp;

pub use download::{DownloadItem, TrackType};
pub use parsed::{
  Chapter, MediaCodec, MediaFormat, MediaTrack, ParsedMedia, ParsedPlaylist, ParsedSingleVideo,
  PlaylistEntry, SubtitleInventory,
};
pub use payloads::{MediaAddPayload, MediaDiagnosticPayload, MediaFatalPayload};
pub use progress::{
  MediaDestination, MediaProgress, MediaProgressComplete, MediaProgressStage, ProgressCategory,
  ProgressEvent, ProgressStage,
};
pub use ytdlp::YtdlpInfo;

/// The current Unix time in milliseconds, or 0 if the clock is before 1970.
pub fn unix_millis() -> u128 {
  std::time::SystemTime::now()
    .duration_since(std::time::UNIX_EPOCH)
    .map(|d| d.as_millis())
    .unwrap_or(0)
}
