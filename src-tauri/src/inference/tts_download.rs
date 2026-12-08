//! One-click download support for Sherpa-ONNX TTS presets.
//!
//! Resolves a preset model id to its HuggingFace repo, lists the repo's file
//! tree via the HF API, and pulls every needed file (weights, tokens,
//! `espeak-ng-data/`) into `~/.local/share/gabriel/models/tts/<preset-id>/`.
//! Already-present files with matching sizes are skipped, so interrupted
//! downloads resume cleanly on the next click.

use std::io::{BufWriter, Read, Write};
use std::path::{Path, PathBuf};

use serde::Deserialize;

use crate::error::{GabrielError, Result};

const HF_API_BASE: &str = "https://huggingface.co/api/models";
const HF_RESOLVE_BASE: &str = "https://huggingface.co";
const USER_AGENT: &str = concat!("gabriel/", env!("CARGO_PKG_VERSION"));

/// Shared HTTP client: bounded connect timeout, no overall timeout (weights
/// files can be hundreds of MB on slow links).
fn http() -> ureq::Agent {
    ureq::AgentBuilder::new()
        .timeout_connect(std::time::Duration::from_secs(15))
        .user_agent(USER_AGENT)
        .build()
}

pub struct SherpaTtsPreset {
    /// Id the UI / API refers to the model by.
    pub id: &'static str,
    /// HuggingFace repo hosting the Sherpa-ONNX model folder.
    pub repo: &'static str,
    /// Human-readable label (used in error messages).
    pub label: &'static str,
}

/// Verified Sherpa-ONNX TTS repos (files confirmed present on the hub).
pub const SHERPA_TTS_PRESETS: &[SherpaTtsPreset] = &[
    SherpaTtsPreset {
        id: "vits-piper-en_US-lessac-medium",
        repo: "csukuangfj/vits-piper-en_US-lessac-medium",
        label: "Piper Lessac (US English)",
    },
    SherpaTtsPreset {
        id: "vits-piper-en_US-amy-medium",
        repo: "csukuangfj/vits-piper-en_US-amy-medium",
        label: "Piper Amy (US English)",
    },
    SherpaTtsPreset {
        id: "vits-piper-en_GB-cori-medium",
        repo: "csukuangfj/vits-piper-en_GB-cori-medium",
        label: "Piper Cori (UK English)",
    },
    SherpaTtsPreset {
        id: "kokoro-multi-lang-v1_1",
        repo: "csukuangfj/kokoro-multi-lang-v1_1",
        label: "Kokoro v1.1 (EN + Chinese)",
    },
];

fn find_preset(model_id: &str) -> Option<&'static SherpaTtsPreset> {
    let lower = model_id.to_ascii_lowercase();
    SHERPA_TTS_PRESETS
        .iter()
        .find(|p| p.id.to_ascii_lowercase() == lower || p.repo.to_ascii_lowercase() == lower)
}

/// The preset installed for generic ids such as `sherpa-tts`, `voice` or
/// `tts-1`, i.e. "whatever the default local voice is".
pub const DEFAULT_TTS_PRESET_ID: &str = "vits-piper-en_US-lessac-medium";

/// Ids that mean "the default local voice" rather than a specific model.
const GENERIC_TTS_ALIASES: &[&str] = &[
    "tts",
    "tts-1",
    "tts-1-hd",
    "voice",
    "default",
    "sherpa",
    "sherpa-tts",
    "gabriel-tts",
    "piper",
    "kokoro",
    "tts_kokoro",
];

fn is_generic_alias(model_id: &str) -> bool {
    let lower = model_id.trim().to_ascii_lowercase();
    GENERIC_TTS_ALIASES.contains(&lower.as_str())
}

/// The preset used for generic ids, so a fresh install has a working voice
/// without the user having to pick one first.
pub fn default_preset() -> &'static SherpaTtsPreset {
    SHERPA_TTS_PRESETS
        .iter()
        .find(|p| p.id == DEFAULT_TTS_PRESET_ID)
        .unwrap_or(&SHERPA_TTS_PRESETS[0])
}

/// Is this preset already on disk and complete enough for the sherpa loader?
pub fn is_preset_installed(model_id: &str) -> bool {
    find_preset(model_id)
        .map(|p| is_dir_complete(&preset_dir(p)))
        .unwrap_or(false)
}

/// The target directory for a preset, whether or not it exists yet.
pub fn preset_dir(preset: &SherpaTtsPreset) -> PathBuf {
    dirs::data_local_dir()
        .unwrap_or_else(|| PathBuf::from("."))
        .join("gabriel")
        .join("models")
        .join("tts")
        .join(preset.id)
}

/// Quick check: does this model folder already satisfy the sherpa loader?
fn is_dir_complete(dir: &Path) -> bool {
    if !dir.join("tokens.txt").is_file() {
        return false;
    }
    // any .onnx present?
    std::fs::read_dir(dir).map_or(false, |entries| {
        entries.flatten().any(|e| {
            e.path().extension().and_then(|s| s.to_str()) == Some("onnx")
        })
    })
}

/// Resolves a model id to a ready-to-load directory, downloading a known
/// preset first when the local copy is missing or incomplete. Returns `None`
/// for unknown ids (caller keeps its existing resolution/fallback behavior).
pub fn ensure_model_downloaded(model_id: &str) -> Result<Option<PathBuf>> {
    let preset = match find_preset(model_id) {
        Some(p) => p,
        // Generic ids (`sherpa-tts`, `voice`, `tts-1`, ...) resolve to the
        // default voice instead of failing with "unknown model".
        None if is_generic_alias(model_id) => default_preset(),
        None => return Ok(None),
    };

    let dir = preset_dir(preset);
    if is_dir_complete(&dir) {
        tracing::info!(preset = %preset.id, dir = %dir.display(), "sherpa-tts: preset already downloaded");
        return Ok(Some(dir));
    }

    tracing::info!(
        preset = %preset.id,
        repo = %preset.repo,
        dir = %dir.display(),
        "sherpa-tts: downloading preset model from HuggingFace"
    );

    std::fs::create_dir_all(&dir).map_err(|e| GabrielError::Io(e))?;

    for entry in list_repo_files(preset.repo)? {
        if skip_file(&entry.path) {
            continue;
        }
        let target = dir.join(&entry.path);
        if entry.size > 0 && target.is_file() {
            if let Ok(meta) = std::fs::metadata(&target) {
                if meta.len() == entry.size {
                    continue;
                }
            }
        }

        tracing::info!(
            preset = %preset.id,
            file = %entry.path,
            size_mb = entry.size / 1_000_000,
            "sherpa-tts: fetching file"
        );
        download_file(preset.repo, &entry.path, &target)?;
    }

    tracing::info!(preset = %preset.id, "sherpa-tts: preset download complete");
    Ok(Some(dir))
}

#[derive(Deserialize)]
struct TreeEntry {
    #[serde(rename = "type")]
    _type: String,
    path: String,
    #[serde(default)]
    size: u64,
}

#[derive(Clone)]
struct RepoFile {
    path: String,
    size: u64,
}

/// Lists the downloadable files of a repo (recursive tree, files only).
fn list_repo_files(repo: &str) -> Result<Vec<RepoFile>> {
    let url = format!("{HF_API_BASE}/{repo}/tree/main?recursive=true");

    let body = http()
        .get(&url)
        .call()
        .and_then(|res| res.into_string().map_err(Into::into))
        .map_err(|e| GabrielError::DownloadFailed {
            repo: repo.to_string(),
            filename: format!("tree listing ({e})"),
        })?;

    let entries: Vec<TreeEntry> =
        serde_json::from_str(&body).map_err(|e| GabrielError::DownloadFailed {
            repo: repo.to_string(),
            filename: format!("tree listing parse ({e})"),
        })?;

    Ok(entries
        .into_iter()
        .filter(|e| e._type == "file")
        .map(|e| RepoFile { path: e.path, size: e.size })
        .collect())
}

/// Only fetch what the sherpa loader actually consumes. Repo helper scripts,
/// cards and git metadata are skipped; `espeak-ng-data/**` (extensionless
/// dictionaries) and `.onnx.json` metadata are kept.
fn skip_file(path: &str) -> bool {
    let file = path.rsplit('/').next().unwrap_or(path);
    file.starts_with('.')
        || file == "MODEL_CARD"
        || path.ends_with(".md")
        || path.ends_with(".py")
        || path.ends_with(".sh")
        || path.ends_with(".tar.bz2")
}

fn download_file(repo: &str, path: &str, target: &Path) -> Result<()> {
    let url = format!("{HF_RESOLVE_BASE}/{repo}/resolve/main/{path}");

    let tmp = target.with_extension("part");
    if let Some(parent) = target.parent() {
        std::fs::create_dir_all(parent).map_err(GabrielError::Io)?;
    }

    let fetch = || -> Result<()> {
        let res = http()
            .get(&url)
            .call()
            .map_err(|e| GabrielError::DownloadFailed {
                repo: repo.to_string(),
                filename: format!("{path} ({e})"),
            })?;

        let file = std::fs::File::create(&tmp).map_err(GabrielError::Io)?;
        let mut writer = BufWriter::new(file);
        std::io::copy(&mut res.into_reader().take(u64::MAX), &mut writer)
            .map_err(|e| GabrielError::DownloadFailed {
                repo: repo.to_string(),
                filename: format!("{path} ({e})"),
            })?;
        writer.flush().map_err(GabrielError::Io)?;
        std::fs::rename(&tmp, target).map_err(GabrielError::Io)?;
        Ok(())
    };

    // Two attempts per file: transient network hiccups shouldn't abort the
    // whole download, but partial files never land in place.
    match fetch() {
        Ok(()) => Ok(()),
        Err(first) => {
            let _ = std::fs::remove_file(&tmp);
            fetch().map_err(|second| {
                let _ = std::fs::remove_file(&tmp);
                tracing::warn!(repo = %repo, file = %path, "sherpa-tts: download failed twice: {second}");
                first
            })
        }
    }
}
