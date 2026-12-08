use std::path::{Path, PathBuf};

use serde::{Deserialize, Serialize};

use crate::error::{GabrielError, Result};
use crate::types::ipc::unix_now;

#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct StoragePathsDto {
    pub llm_dir: String,
    pub image_dir: String,
    pub tts_dir: String,
}

#[derive(Debug, Clone, Default, Deserialize)]
pub struct UpdateStoragePathsRequest {
    pub llm_dir: Option<String>,
    pub image_dir: Option<String>,
    pub tts_dir: Option<String>,
}

#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct StoredChatMessage {
    pub role: String,
    pub content: String,
}

#[derive(Debug, Clone, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct StoredSessionBlob {
    pub id: String,
    pub title: String,
    pub model: String,
    pub created_at: u64,
    pub updated_at: u64,
    pub messages: Vec<StoredChatMessage>,
}

#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct ImageArtifactMeta {
    pub id: String,
    pub filename: String,
    pub prompt: String,
    pub model: String,
    pub width: u32,
    pub height: u32,
    pub created_at: u64,
    pub file_path: String,
    pub url: String,
}

#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct TtsArtifactMeta {
    pub id: String,
    pub filename: String,
    pub text: String,
    pub voice: String,
    pub model: String,
    pub speed: f32,
    pub created_at: u64,
    pub file_path: String,
    pub url: String,
}

/// Rejects any filename containing path separators or `..` traversal segments.
pub fn sanitize_filename(name: &str) -> Result<&str> {
    let trimmed = name.trim();
    if trimmed.is_empty()
        || trimmed.contains('/')
        || trimmed.contains('\\')
        || trimmed.contains("..")
    {
        return Err(GabrielError::InvalidRequest(
            "invalid artifact filename".into(),
        ));
    }
    Ok(trimmed)
}

/// Write a generated PNG image and its `.meta.json` sidecar to `image_dir`.
pub async fn save_image_artifact(
    image_dir: &Path,
    png_bytes: &[u8],
    prompt: &str,
    model: &str,
    width: u32,
    height: u32,
) -> Result<ImageArtifactMeta> {
    tokio::fs::create_dir_all(image_dir).await?;
    let ts = unix_now();
    let short = &uuid::Uuid::new_v4().simple().to_string()[..8];
    let id = format!("img_{ts}_{short}");
    let filename = format!("{id}.png");

    let img_path = image_dir.join(&filename);
    let meta_path = image_dir.join(format!("{id}.meta.json"));

    let meta = ImageArtifactMeta {
        id: id.clone(),
        filename: filename.clone(),
        prompt: prompt.to_string(),
        model: model.to_string(),
        width,
        height,
        created_at: ts,
        file_path: img_path.to_string_lossy().into_owned(),
        url: format!("/v1/storage/images/file/{filename}"),
    };

    tokio::fs::write(&img_path, png_bytes).await?;
    let raw_meta = serde_json::to_vec_pretty(&meta)
        .map_err(|e| GabrielError::Internal(format!("failed to serialize image metadata: {e}")))?;
    tokio::fs::write(&meta_path, raw_meta).await?;

    Ok(meta)
}

/// List all saved image artifacts in `image_dir`, sorted newest-first.
pub async fn list_image_artifacts(image_dir: &Path) -> Result<Vec<ImageArtifactMeta>> {
    if !image_dir.exists() {
        return Ok(Vec::new());
    }
    let mut entries = tokio::fs::read_dir(image_dir).await?;
    let mut list = Vec::new();

    while let Some(entry) = entries.next_entry().await? {
        let path = entry.path();
        if path
            .file_name()
            .and_then(|n| n.to_str())
            .is_some_and(|n| n.ends_with(".meta.json"))
            && let Ok(raw) = tokio::fs::read_to_string(&path).await
            && let Ok(meta) = serde_json::from_str::<ImageArtifactMeta>(&raw)
        {
            list.push(meta);
        }
    }

    list.sort_by(|a, b| b.created_at.cmp(&a.created_at));
    Ok(list)
}

/// Write a synthesized WAV file and its `.meta.json` sidecar to `tts_dir`.
pub async fn save_tts_artifact(
    tts_dir: &Path,
    wav_bytes: &[u8],
    text: &str,
    voice: &str,
    model: &str,
    speed: f32,
) -> Result<TtsArtifactMeta> {
    tokio::fs::create_dir_all(tts_dir).await?;
    let ts = unix_now();
    let short = &uuid::Uuid::new_v4().simple().to_string()[..8];
    let id = format!("tts_{ts}_{short}");
    let filename = format!("{id}.wav");

    let wav_path = tts_dir.join(&filename);
    let meta_path = tts_dir.join(format!("{id}.meta.json"));

    let meta = TtsArtifactMeta {
        id: id.clone(),
        filename: filename.clone(),
        text: text.to_string(),
        voice: voice.to_string(),
        model: model.to_string(),
        speed,
        created_at: ts,
        file_path: wav_path.to_string_lossy().into_owned(),
        url: format!("/v1/storage/tts/file/{filename}"),
    };

    tokio::fs::write(&wav_path, wav_bytes).await?;
    let raw_meta = serde_json::to_vec_pretty(&meta)
        .map_err(|e| GabrielError::Internal(format!("failed to serialize tts metadata: {e}")))?;
    tokio::fs::write(&meta_path, raw_meta).await?;

    Ok(meta)
}

/// List all saved TTS artifacts in `tts_dir`, sorted newest-first.
pub async fn list_tts_artifacts(tts_dir: &Path) -> Result<Vec<TtsArtifactMeta>> {
    if !tts_dir.exists() {
        return Ok(Vec::new());
    }
    let mut entries = tokio::fs::read_dir(tts_dir).await?;
    let mut list = Vec::new();

    while let Some(entry) = entries.next_entry().await? {
        let path = entry.path();
        if path
            .file_name()
            .and_then(|n| n.to_str())
            .is_some_and(|n| n.ends_with(".meta.json"))
            && let Ok(raw) = tokio::fs::read_to_string(&path).await
            && let Ok(meta) = serde_json::from_str::<TtsArtifactMeta>(&raw)
        {
            list.push(meta);
        }
    }

    list.sort_by(|a, b| b.created_at.cmp(&a.created_at));
    Ok(list)
}

/// Save or overwrite an LLM chat session blob in `llm_dir`.
pub async fn save_llm_session(llm_dir: &Path, session: &StoredSessionBlob) -> Result<PathBuf> {
    tokio::fs::create_dir_all(llm_dir).await?;
    let safe_id = sanitize_filename(&session.id)?;
    let file_path = llm_dir.join(format!("{safe_id}.json"));
    let raw = serde_json::to_vec_pretty(session)
        .map_err(|e| GabrielError::Internal(format!("failed to serialize session: {e}")))?;
    tokio::fs::write(&file_path, raw).await?;
    Ok(file_path)
}

/// List all LLM chat session blobs in `llm_dir`, sorted newest-first (`updated_at`).
pub async fn list_llm_sessions(llm_dir: &Path) -> Result<Vec<StoredSessionBlob>> {
    if !llm_dir.exists() {
        return Ok(Vec::new());
    }
    let mut entries = tokio::fs::read_dir(llm_dir).await?;
    let mut sessions = Vec::new();

    while let Some(entry) = entries.next_entry().await? {
        let path = entry.path();
        if path.extension().and_then(|e| e.to_str()) == Some("json")
            && let Ok(raw) = tokio::fs::read_to_string(&path).await
            && let Ok(session) = serde_json::from_str::<StoredSessionBlob>(&raw)
        {
            sessions.push(session);
        }
    }

    sessions.sort_by(|a, b| b.updated_at.cmp(&a.updated_at));
    Ok(sessions)
}

/// Delete a single LLM chat session blob by ID.
pub async fn delete_llm_session(llm_dir: &Path, session_id: &str) -> Result<()> {
    let safe_id = sanitize_filename(session_id)?;
    let file_path = llm_dir.join(format!("{safe_id}.json"));
    if file_path.exists() {
        tokio::fs::remove_file(file_path).await?;
    }
    Ok(())
}

/// Delete an image artifact (.png and .meta.json) by ID or filename.
pub async fn delete_image_artifact(image_dir: &Path, id_or_filename: &str) -> Result<()> {
    let safe = sanitize_filename(id_or_filename)?;
    let stem = safe.strip_suffix(".png").unwrap_or(safe);

    let img_path = image_dir.join(format!("{stem}.png"));
    let meta_path = image_dir.join(format!("{stem}.meta.json"));

    if img_path.exists() {
        tokio::fs::remove_file(img_path).await?;
    }
    if meta_path.exists() {
        tokio::fs::remove_file(meta_path).await?;
    }
    Ok(())
}

/// Delete a TTS artifact (.wav and .meta.json) by ID or filename.
pub async fn delete_tts_artifact(tts_dir: &Path, id_or_filename: &str) -> Result<()> {
    let safe = sanitize_filename(id_or_filename)?;
    let stem = safe.strip_suffix(".wav").unwrap_or(safe);

    let wav_path = tts_dir.join(format!("{stem}.wav"));
    let meta_path = tts_dir.join(format!("{stem}.meta.json"));

    if wav_path.exists() {
        tokio::fs::remove_file(wav_path).await?;
    }
    if meta_path.exists() {
        tokio::fs::remove_file(meta_path).await?;
    }
    Ok(())
}
