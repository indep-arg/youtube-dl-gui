use crate::models::TrackType;
use crate::models::download::{
  AudioFormat, AudioPostprocessPreset, FormatOptions, PartialDownloadOverride, TranscodePolicy,
  VideoContainer, VideoPostprocessMode, VideoPostprocessPreset,
};
use crate::state::config_models::{AudioOutputSettings, OutputSettings, VideoOutputSettings};
use shlex::split as shell_split;

pub fn build_output_args(
  format_options: &FormatOptions,
  output_settings: &OutputSettings,
  partial_download: Option<&PartialDownloadOverride>,
) -> Result<Vec<String>, String> {
  let mut args = vec!["--output-na-placeholder".into(), "".into()];
  let mut video_postprocessor_args = None;

  match format_options.track_type {
    TrackType::Audio => push_audio_output_args(&mut args, format_options, output_settings),
    TrackType::Video | TrackType::Both => {
      let plan = resolve_video_postprocess_plan(&output_settings.video)?;
      push_video_output_args(&mut args, &plan, output_settings);
      video_postprocessor_args = plan.postprocessor_args;
    }
  }

  if let Some(postprocessor_args) = video_postprocessor_args {
    args.push("--postprocessor-args".into());
    args.push(postprocessor_args);
  }

  args.extend(build_audio_ffmpeg_postprocess_args(&output_settings.audio)?);
  push_common_output_flags(&mut args, output_settings, partial_download);

  Ok(args)
}

fn push_audio_output_args(
  args: &mut Vec<String>,
  format_options: &FormatOptions,
  output_settings: &OutputSettings,
) {
  let format = output_settings.audio.format;
  if output_settings.audio.policy == TranscodePolicy::AllowReencode {
    args.push("--audio-format".into());
    args.push(audio_format_arg(format).into());

    if format.supports_audio_quality_selection() {
      args.push("--audio-quality".into());
      args.push(match format_options.abr {
        Some(abr) => format!("{abr}k"),
        None => "0".into(),
      });
    }
  }

  if output_settings.add_thumbnail && format.supports_embedded_thumbnail() {
    args.push("--embed-thumbnail".into());
  }
}

fn push_video_output_args(
  args: &mut Vec<String>,
  plan: &VideoPostprocessPlan,
  output_settings: &OutputSettings,
) {
  match plan.operation {
    VideoPostprocessOperation::None => {}
    VideoPostprocessOperation::Remux => {
      let container = plan.container.expect("remux plan should have a container");
      args.push("--merge-output-format".into());
      args.push(container.into());
      args.push("--remux-video".into());
      args.push(container.into());
    }
    VideoPostprocessOperation::Reencode => {
      let container = plan
        .container
        .expect("reencode plan should have a container");
      args.push("--recode-video".into());
      args.push(container.into());
    }
  }

  if output_settings.add_thumbnail {
    args.push("--embed-thumbnail".into());
  }
}

fn push_common_output_flags(
  args: &mut Vec<String>,
  output_settings: &OutputSettings,
  partial_download: Option<&PartialDownloadOverride>,
) {
  for (enabled, flag) in [
    (output_settings.add_metadata, "--add-metadata"),
    (output_settings.save_thumbnail, "--write-thumbnail"),
    (output_settings.restrict_filenames, "--restrict-filenames"),
    (output_settings.write_info_json, "--write-info-json"),
    (output_settings.write_description, "--write-description"),
    (output_settings.split_chapters, "--split-chapters"),
  ] {
    if enabled {
      args.push(flag.into());
    }
  }

  if let Some(value) = build_download_sections_arg(partial_download) {
    args.push("--download-sections".into());
    args.push(value);
  }

  if partial_download.is_some_and(|value| value.section.is_some()) {
    args.push("--no-embed-chapters".into());
    if output_settings.precise_cuts {
      args.push("--force-keyframes-at-cuts".into());
    }
  }
}

/// Extra arguments for a live stream; nothing for other videos.
pub fn build_live_args(is_live: bool, output_settings: &OutputSettings) -> Vec<String> {
  if !is_live {
    return Vec::new();
  }
  // A scheduled stream: wait until it starts, checking again at most every ten
  // minutes (yt-dlp waits until the announced time when it knows it). It does
  // nothing for a stream that is already on.
  let mut args = vec!["--wait-for-video".into(), "30-600".into()];
  if output_settings.live_from_start {
    args.push("--live-from-start".into());
  }
  args
}

fn audio_format_arg(format: AudioFormat) -> &'static str {
  match format {
    AudioFormat::Mp3 => "mp3",
    AudioFormat::M4a => "m4a",
    AudioFormat::Opus => "opus",
    AudioFormat::Aac => "aac",
    // yt-dlp has no "ogg" audio format; "vorbis" produces an .ogg file.
    AudioFormat::Ogg => "vorbis",
    AudioFormat::Flac => "flac",
    AudioFormat::Wav => "wav",
  }
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
enum VideoPostprocessOperation {
  None,
  Remux,
  Reencode,
}

#[derive(Debug)]
struct VideoPostprocessPlan {
  operation: VideoPostprocessOperation,
  container: Option<&'static str>,
  postprocessor_args: Option<String>,
}

fn resolve_video_postprocess_plan(
  video: &VideoOutputSettings,
) -> Result<VideoPostprocessPlan, String> {
  let container = match video.container {
    VideoContainer::Mp4 => "mp4",
    VideoContainer::Mkv => "mkv",
  };
  let base_operation = match video.policy {
    TranscodePolicy::Never => VideoPostprocessOperation::None,
    TranscodePolicy::AllowReencode => VideoPostprocessOperation::Remux,
  };

  let base_plan = || VideoPostprocessPlan {
    operation: base_operation,
    container: match base_operation {
      VideoPostprocessOperation::None => None,
      VideoPostprocessOperation::Remux | VideoPostprocessOperation::Reencode => Some(container),
    },
    postprocessor_args: None,
  };

  match video.postprocess_preset {
    VideoPostprocessPreset::None => Ok(base_plan()),
    VideoPostprocessPreset::Fps30 => {
      ensure_video_reencode_allowed(
        video,
        "The 30 fps preset requires re-encoding. Disable Keep original streams to use it.",
      )?;
      Ok(VideoPostprocessPlan {
        operation: VideoPostprocessOperation::Reencode,
        container: Some(container),
        postprocessor_args: Some("VideoConvertor+ffmpeg:-vf fps=30".into()),
      })
    }
    VideoPostprocessPreset::Mp42 => {
      if !matches!(video.container, VideoContainer::Mp4) {
        return Err("The mp42 preset requires mp4 output.".into());
      }
      Ok(VideoPostprocessPlan {
        operation: VideoPostprocessOperation::Remux,
        container: Some(container),
        postprocessor_args: Some("VideoRemuxer+ffmpeg:-brand mp42".into()),
      })
    }
    VideoPostprocessPreset::Custom => {
      let Some(custom_args) = parse_custom_postprocess_args(&video.postprocess_args)? else {
        return Ok(base_plan());
      };

      match video.custom_postprocess_mode {
        VideoPostprocessMode::Remux => Ok(VideoPostprocessPlan {
          operation: VideoPostprocessOperation::Remux,
          container: Some(container),
          postprocessor_args: Some(format!("VideoRemuxer+ffmpeg:{custom_args}")),
        }),
        VideoPostprocessMode::Reencode => {
          ensure_video_reencode_allowed(
            video,
            "Custom video post-processing in re-encode mode requires re-encoding. Disable Keep original streams to use it.",
          )?;
          Ok(VideoPostprocessPlan {
            operation: VideoPostprocessOperation::Reencode,
            container: Some(container),
            postprocessor_args: Some(format!("VideoConvertor+ffmpeg:{custom_args}")),
          })
        }
      }
    }
  }
}

fn ensure_video_reencode_allowed(video: &VideoOutputSettings, message: &str) -> Result<(), String> {
  if matches!(video.policy, TranscodePolicy::Never) {
    Err(message.to_string())
  } else {
    Ok(())
  }
}

fn build_audio_ffmpeg_postprocess_args(audio: &AudioOutputSettings) -> Result<Vec<String>, String> {
  let mut args = Vec::new();

  if matches!(audio.postprocess_preset, AudioPostprocessPreset::Custom)
    && let Some(custom_args) = parse_custom_postprocess_args(&audio.postprocess_args)?
  {
    args.push("--postprocessor-args".into());
    args.push(format!("ffmpeg:{custom_args}"));
  }

  Ok(args)
}

fn parse_custom_postprocess_args(raw: &str) -> Result<Option<String>, String> {
  let trimmed = raw.trim();
  if trimmed.is_empty() {
    return Ok(None);
  }

  shell_split(trimmed)
    .map(|_| Some(trimmed.to_string()))
    .ok_or_else(|| "Invalid custom ffmpeg arguments. Check your quotes and spacing.".into())
}

fn build_download_sections_arg(
  partial_download: Option<&PartialDownloadOverride>,
) -> Option<String> {
  let section = partial_download?.section.as_ref()?;
  Some(format!("*{}-{}", section.start, section.end))
}
