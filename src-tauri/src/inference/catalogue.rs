//! Installable model catalogue behind the Models tab's install panel.
//!
//! Every entry maps a model id to weights the engine already knows how to
//! load, plus the numbers a user needs to decide: download size, recommended
//! VRAM and RAM. Installing pulls the weights into the location the matching
//! backend resolves from and then loads the model into the engine, so the very
//! next inference request runs on real weights instead of a stub.

use serde::Serialize;

use crate::error::{GabrielError, Result};
use crate::types::ModelType;

#[cfg(feature = "candle-cuda")]
use super::hub;
#[cfg(feature = "tts-sherpa")]
use super::tts_download;

/// Which engine family an entry belongs to (serialized as the `ModelKind`
/// strings the frontend already uses).
#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize)]
#[serde(rename_all = "lowercase")]
pub enum CatalogueKind {
    Llm,
    Image,
    Tts,
}

impl CatalogueKind {
    pub fn model_type(self) -> ModelType {
        match self {
            Self::Llm => ModelType::Llm,
            Self::Image => ModelType::Image,
            Self::Tts => ModelType::Tts,
        }
    }
}

#[derive(Debug, Clone, Serialize)]
pub struct CatalogueEntry {
    /// Model id the API / UI refers to the model by.
    pub id: &'static str,
    pub name: &'static str,
    pub kind: CatalogueKind,
    /// One line on what the model is good for.
    pub summary: &'static str,
    /// Where the weights come from, shown for transparency.
    pub repo: &'static str,
    /// Approximate download size, in bytes.
    pub download_bytes: u64,
    /// VRAM to reserve for the model (weights plus headroom).
    pub recommended_vram_bytes: u64,
    /// System RAM to have available.
    pub recommended_ram_bytes: u64,
    /// True for the model Gabriel runs by default in this family.
    pub recommended: bool,
}

impl CatalogueEntry {
    pub fn kind_label(&self) -> &'static str {
        match self.kind {
            CatalogueKind::Llm => "llm",
            CatalogueKind::Image => "image",
            CatalogueKind::Tts => "tts",
        }
    }
}

const MB: u64 = 1_000_000;
const GB: u64 = 1_000_000_000;

/// Everything the install panel offers. Sizes are the real repo file sizes;
/// VRAM figures are weights plus generation headroom (measured values are
/// reconciled by the engine once the model is resident).
pub const CATALOGUE: &[CatalogueEntry] = &[
    // ---- text -----------------------------------------------------------
    CatalogueEntry {
        id: "qwen2.5-0.5b-instruct",
        name: "Qwen2.5 0.5B Instruct",
        kind: CatalogueKind::Llm,
        summary: "Tiniest chat model: fastest to install and load, lightest on VRAM.",
        repo: "Qwen/Qwen2.5-0.5B-Instruct-GGUF (Q4_K_M)",
        download_bytes: 490 * MB,
        recommended_vram_bytes: 1_200 * MB,
        recommended_ram_bytes: 2 * GB,
        recommended: false,
    },
    CatalogueEntry {
        id: "qwen2.5-1.5b-instruct",
        name: "Qwen2.5 1.5B Instruct",
        kind: CatalogueKind::Llm,
        summary: "Good balance of speed and answer quality for everyday chat.",
        repo: "Qwen/Qwen2.5-1.5B-Instruct-GGUF (Q4_K_M)",
        download_bytes: 1_120 * MB,
        recommended_vram_bytes: 2_000 * MB,
        recommended_ram_bytes: 3 * GB,
        recommended: false,
    },
    CatalogueEntry {
        id: "qwen2.5-3b-instruct",
        name: "Qwen2.5 3B Instruct",
        kind: CatalogueKind::Llm,
        summary: "Gabriel's default chat model: noticeably better reasoning, still fast.",
        repo: "Qwen/Qwen2.5-3B-Instruct-GGUF (Q4_K_M)",
        download_bytes: 2_100 * MB,
        recommended_vram_bytes: 2_800 * MB,
        recommended_ram_bytes: 5 * GB,
        recommended: true,
    },
    CatalogueEntry {
        id: "qwen2.5-7b-instruct",
        name: "Qwen2.5 7B Instruct",
        kind: CatalogueKind::Llm,
        summary: "Strongest text model here; wants a roomy GPU. Q3_K_M (largest single-file quant).",
        repo: "Qwen/Qwen2.5-7B-Instruct-GGUF (Q3_K_M)",
        download_bytes: 3_810 * MB,
        recommended_vram_bytes: 5_000 * MB,
        recommended_ram_bytes: 8 * GB,
        recommended: false,
    },
    // ---- image ----------------------------------------------------------
    CatalogueEntry {
        id: "dreamshaper-8-lcm",
        name: "DreamShaper 8 LCM",
        kind: CatalogueKind::Image,
        summary: "Default image model: SD 1.5, LCM-distilled for 4-8 step generation.",
        repo: "Lykon/dreamshaper-8-lcm (fp16 on load)",
        download_bytes: 4_300 * MB,
        recommended_vram_bytes: 2_400 * MB,
        recommended_ram_bytes: 6 * GB,
        recommended: true,
    },
    CatalogueEntry {
        id: "dreamshaper-8",
        name: "DreamShaper 8",
        kind: CatalogueKind::Image,
        summary: "Higher-detail SD 1.5 checkpoint, run at 20 steps with CFG 7.5.",
        repo: "Lykon/dreamshaper-8 (fp16)",
        download_bytes: 2_100 * MB,
        recommended_vram_bytes: 2_400 * MB,
        recommended_ram_bytes: 6 * GB,
        recommended: false,
    },
    CatalogueEntry {
        id: "stable-diffusion-v1-5",
        name: "Stable Diffusion 1.5",
        kind: CatalogueKind::Image,
        summary: "The original SD 1.5 base checkpoint, 20 steps with CFG 7.5.",
        repo: "stable-diffusion-v1-5/stable-diffusion-v1-5 (fp16)",
        download_bytes: 2_100 * MB,
        recommended_vram_bytes: 2_400 * MB,
        recommended_ram_bytes: 6 * GB,
        recommended: false,
    },
    // ---- voice ----------------------------------------------------------
    CatalogueEntry {
        id: "vits-piper-en_US-lessac-medium",
        name: "Piper Lessac (US English)",
        kind: CatalogueKind::Tts,
        summary: "Default voice. Natural US English narration, runs on CPU only.",
        repo: "csukuangfj/vits-piper-en_US-lessac-medium",
        download_bytes: 81 * MB,
        recommended_vram_bytes: 0,
        recommended_ram_bytes: 1 * GB,
        recommended: true,
    },
    CatalogueEntry {
        id: "vits-piper-en_US-amy-medium",
        name: "Piper Amy (US English)",
        kind: CatalogueKind::Tts,
        summary: "Second US English voice, brighter and a little faster.",
        repo: "csukuangfj/vits-piper-en_US-amy-medium",
        download_bytes: 81 * MB,
        recommended_vram_bytes: 0,
        recommended_ram_bytes: 1 * GB,
        recommended: false,
    },
    CatalogueEntry {
        id: "vits-piper-en_GB-cori-medium",
        name: "Piper Cori (UK English)",
        kind: CatalogueKind::Tts,
        summary: "British English voice, runs on CPU only.",
        repo: "csukuangfj/vits-piper-en_GB-cori-medium",
        download_bytes: 82 * MB,
        recommended_vram_bytes: 0,
        recommended_ram_bytes: 1 * GB,
        recommended: false,
    },
    CatalogueEntry {
        id: "kokoro-multi-lang-v1_1",
        name: "Kokoro v1.1 (EN + Chinese)",
        kind: CatalogueKind::Tts,
        summary: "Multi-speaker, multi-language voice model. Larger download, CPU only.",
        repo: "csukuangfj/kokoro-multi-lang-v1_1",
        download_bytes: 427 * MB,
        recommended_vram_bytes: 0,
        recommended_ram_bytes: 2 * GB,
        recommended: false,
    },
];

/// Resolves an id to a catalogue entry (exact id / repo first, then the
/// longest entry id contained in the request).
pub fn find(model_id: &str) -> Option<&'static CatalogueEntry> {
    let lower = model_id.trim().to_ascii_lowercase();
    CATALOGUE
        .iter()
        .filter(|e| {
            lower == e.id
                || lower == e.repo.to_ascii_lowercase()
                || lower.contains(&e.id.to_ascii_lowercase())
        })
        .max_by_key(|e| e.id.len())
}

/// Catalogue entry plus whether its weights are already on disk.
#[derive(Debug, Clone, Serialize)]
pub struct CatalogueItem {
    pub id: &'static str,
    pub name: &'static str,
    pub kind: CatalogueKind,
    pub summary: &'static str,
    pub repo: &'static str,
    pub download_bytes: u64,
    pub recommended_vram_bytes: u64,
    pub recommended_ram_bytes: u64,
    pub recommended: bool,
    pub installed: bool,
}

impl CatalogueItem {
    fn from_entry(entry: &'static CatalogueEntry) -> Self {
        Self {
            id: entry.id,
            name: entry.name,
            kind: entry.kind,
            summary: entry.summary,
            repo: entry.repo,
            download_bytes: entry.download_bytes,
            recommended_vram_bytes: entry.recommended_vram_bytes,
            recommended_ram_bytes: entry.recommended_ram_bytes,
            recommended: entry.recommended,
            installed: is_installed(entry),
        }
    }
}

/// The whole catalogue with per-entry install status.
pub fn items() -> Vec<CatalogueItem> {
    CATALOGUE.iter().map(CatalogueItem::from_entry).collect()
}

/// Are this entry's weights already in the local cache / model directory?
pub fn is_installed(entry: &CatalogueEntry) -> bool {
    match entry.kind {
        CatalogueKind::Llm => {
            #[cfg(feature = "candle-cuda")]
            {
                hub::gguf_preset(entry.id)
                    .map(|p| {
                        hub::is_file_cached(p.repo, p.file)
                            && hub::is_file_cached(p.tokenizer_repo, "tokenizer.json")
                    })
                    .unwrap_or(false)
            }
            #[cfg(not(feature = "candle-cuda"))]
            {
                let _ = entry;
                false
            }
        }
        CatalogueKind::Image => {
            #[cfg(feature = "candle-cuda")]
            {
                let Some(preset) = hub::image_preset(entry.id) else {
                    return false;
                };
                // fp16 files when the repo ships them, full precision otherwise.
                cached_any(preset.repo, "unet", &["diffusion_pytorch_model.fp16.safetensors", "diffusion_pytorch_model.safetensors"])
                    && cached_any(preset.repo, "vae", &["diffusion_pytorch_model.fp16.safetensors", "diffusion_pytorch_model.safetensors"])
                    && cached_any(preset.repo, "text_encoder", &["model.fp16.safetensors", "model.safetensors"])
            }
            #[cfg(not(feature = "candle-cuda"))]
            {
                let _ = entry;
                false
            }
        }
        CatalogueKind::Tts => {
            #[cfg(feature = "tts-sherpa")]
            {
                tts_download::is_preset_installed(entry.id)
            }
            #[cfg(not(feature = "tts-sherpa"))]
            {
                let _ = entry;
                false
            }
        }
    }
}

#[cfg(feature = "candle-cuda")]
fn cached_any(repo: &str, dir: &str, files: &[&str]) -> bool {
    files
        .iter()
        .any(|f| hub::is_file_cached(repo, &format!("{dir}/{f}")))
}

/// Downloads the weights of `entry` into the location its backend resolves.
///
/// Blocking: it performs network and disk work, so callers must run it on a
/// blocking task rather than on the async runtime.
pub fn download_weights(entry: &CatalogueEntry) -> Result<()> {
    tracing::info!(
        model = entry.id,
        repo = entry.repo,
        size_mb = entry.download_bytes / MB,
        "catalogue: downloading model weights"
    );

    match entry.kind {
        CatalogueKind::Llm => {
            #[cfg(feature = "candle-cuda")]
            {
                let preset = hub::gguf_preset(entry.id).ok_or_else(|| {
                    GabrielError::InvalidRequest(format!(
                        "'{}' is not a known text model preset",
                        entry.id
                    ))
                })?;
                hub::pull_file(preset.repo, preset.file)?;
                hub::pull_file(preset.tokenizer_repo, "tokenizer.json")?;
                Ok(())
            }
            #[cfg(not(feature = "candle-cuda"))]
            {
                Err(GabrielError::InvalidRequest(
                    "this build was compiled without candle-cuda: text models cannot be installed"
                        .into(),
                ))
            }
        }
        CatalogueKind::Image => {
            #[cfg(feature = "candle-cuda")]
            {
                hub::dreamshaper_files_for(entry.id)?;
                Ok(())
            }
            #[cfg(not(feature = "candle-cuda"))]
            {
                Err(GabrielError::InvalidRequest(
                    "this build was compiled without candle-cuda: image models cannot be installed"
                        .into(),
                ))
            }
        }
        CatalogueKind::Tts => {
            #[cfg(feature = "tts-sherpa")]
            {
                tts_download::ensure_model_downloaded(entry.id)?.ok_or_else(|| {
                    GabrielError::InvalidRequest(format!(
                        "'{}' is not a known voice preset",
                        entry.id
                    ))
                })?;
                Ok(())
            }
            #[cfg(not(feature = "tts-sherpa"))]
            {
                Err(GabrielError::InvalidRequest(
                    "this build was compiled without tts-sherpa: voice models cannot be installed"
                        .into(),
                ))
            }
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn catalogue_ids_resolve_and_are_unique() {
        let mut seen = std::collections::HashSet::new();
        for entry in CATALOGUE {
            assert!(seen.insert(entry.id), "duplicate catalogue id {}", entry.id);
            assert_eq!(
                find(entry.id).map(|e| e.id),
                Some(entry.id),
                "entry id must resolve to itself"
            );
        }
    }

    #[test]
    fn text_and_image_ids_match_a_weights_preset() {
        #[cfg(feature = "candle-cuda")]
        for entry in CATALOGUE {
            match entry.kind {
                CatalogueKind::Llm => assert!(
                    hub::gguf_preset(entry.id).is_some(),
                    "{} has no GGUF preset",
                    entry.id
                ),
                CatalogueKind::Image => assert!(
                    hub::image_preset(entry.id).is_some(),
                    "{} has no image preset",
                    entry.id
                ),
                CatalogueKind::Tts => {}
            }
        }
    }

    #[test]
    fn tts_ids_match_a_sherpa_preset() {
        #[cfg(feature = "tts-sherpa")]
        for entry in CATALOGUE {
            if entry.kind == CatalogueKind::Tts {
                assert!(
                    tts_download::SHERPA_TTS_PRESETS.iter().any(|p| p.id == entry.id),
                    "{} has no sherpa preset",
                    entry.id
                );
            }
        }
    }
}