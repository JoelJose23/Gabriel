use axum::Json;
use axum::body::Body;
use axum::extract::{Path, State};
use axum::http::StatusCode;
use axum::http::header::CONTENT_TYPE;
use axum::response::Response;
use serde_json::{Value, json};

use crate::core::engine::EngineState;
use crate::core::storage::{
    self, ImageArtifactMeta, StoragePathsDto, StoredSessionBlob, TtsArtifactMeta,
    UpdateStoragePathsRequest,
};
use crate::error::{ApiError, GabrielError};

/// GET /v1/storage/paths
pub async fn get_paths(State(engine): State<EngineState>) -> Json<StoragePathsDto> {
    let cfg = engine.config();
    Json(StoragePathsDto {
        llm_dir: cfg.llm_dir.to_string_lossy().into_owned(),
        image_dir: cfg.image_dir.to_string_lossy().into_owned(),
        tts_dir: cfg.tts_dir.to_string_lossy().into_owned(),
    })
}

/// PUT /v1/storage/paths — hot-updates one or more folder paths, creates them on disk, and persists config.
pub async fn update_paths(
    State(engine): State<EngineState>,
    Json(req): Json<UpdateStoragePathsRequest>,
) -> Result<Json<StoragePathsDto>, ApiError> {
    let updated = engine
        .update_storage_paths(req.llm_dir, req.image_dir, req.tts_dir)
        .map_err(ApiError)?;
    Ok(Json(updated))
}

// ---------------------------------------------------------------------------
// LLM Session Blobs
// ---------------------------------------------------------------------------

/// GET /v1/storage/llm
pub async fn list_llm(
    State(engine): State<EngineState>,
) -> Result<Json<Vec<StoredSessionBlob>>, ApiError> {
    let dir = engine.config().llm_dir;
    let sessions = storage::list_llm_sessions(&dir).await.map_err(ApiError)?;
    Ok(Json(sessions))
}

/// POST /v1/storage/llm
pub async fn save_llm(
    State(engine): State<EngineState>,
    Json(session): Json<StoredSessionBlob>,
) -> Result<Json<Value>, ApiError> {
    let dir = engine.config().llm_dir;
    let path = storage::save_llm_session(&dir, &session)
        .await
        .map_err(ApiError)?;
    Ok(Json(json!({
        "ok": true,
        "id": session.id,
        "file_path": path.to_string_lossy(),
    })))
}

/// DELETE /v1/storage/llm/{id}
pub async fn delete_llm(
    State(engine): State<EngineState>,
    Path(id): Path<String>,
) -> Result<Json<Value>, ApiError> {
    let dir = engine.config().llm_dir;
    storage::delete_llm_session(&dir, &id)
        .await
        .map_err(ApiError)?;
    Ok(Json(json!({ "ok": true, "deleted": id })))
}

// ---------------------------------------------------------------------------
// Image Artifacts
// ---------------------------------------------------------------------------

/// GET /v1/storage/images
pub async fn list_images(
    State(engine): State<EngineState>,
) -> Result<Json<Vec<ImageArtifactMeta>>, ApiError> {
    let dir = engine.config().image_dir;
    let items = storage::list_image_artifacts(&dir)
        .await
        .map_err(ApiError)?;
    Ok(Json(items))
}

/// GET /v1/storage/images/file/{filename}
pub async fn serve_image_file(
    State(engine): State<EngineState>,
    Path(filename): Path<String>,
) -> Result<Response, ApiError> {
    let safe = storage::sanitize_filename(&filename).map_err(ApiError)?;
    let path = engine.config().image_dir.join(safe);
    let bytes = tokio::fs::read(&path)
        .await
        .map_err(|_| ApiError(GabrielError::InvalidRequest("image file not found".into())))?;

    Response::builder()
        .status(StatusCode::OK)
        .header(CONTENT_TYPE, "image/png")
        .body(Body::from(bytes))
        .map_err(|e| ApiError(GabrielError::Internal(e.to_string())))
}

/// DELETE /v1/storage/images/{id}
pub async fn delete_image(
    State(engine): State<EngineState>,
    Path(id): Path<String>,
) -> Result<Json<Value>, ApiError> {
    let dir = engine.config().image_dir;
    storage::delete_image_artifact(&dir, &id)
        .await
        .map_err(ApiError)?;
    Ok(Json(json!({ "ok": true, "deleted": id })))
}

// ---------------------------------------------------------------------------
// TTS Artifacts
// ---------------------------------------------------------------------------

/// GET /v1/storage/tts
pub async fn list_tts(
    State(engine): State<EngineState>,
) -> Result<Json<Vec<TtsArtifactMeta>>, ApiError> {
    let dir = engine.config().tts_dir;
    let items = storage::list_tts_artifacts(&dir).await.map_err(ApiError)?;
    Ok(Json(items))
}

/// GET /v1/storage/tts/file/{filename}
pub async fn serve_tts_file(
    State(engine): State<EngineState>,
    Path(filename): Path<String>,
) -> Result<Response, ApiError> {
    let safe = storage::sanitize_filename(&filename).map_err(ApiError)?;
    let path = engine.config().tts_dir.join(safe);
    let bytes = tokio::fs::read(&path)
        .await
        .map_err(|_| ApiError(GabrielError::InvalidRequest("audio file not found".into())))?;

    Response::builder()
        .status(StatusCode::OK)
        .header(CONTENT_TYPE, "audio/wav")
        .body(Body::from(bytes))
        .map_err(|e| ApiError(GabrielError::Internal(e.to_string())))
}

/// DELETE /v1/storage/tts/{id}
pub async fn delete_tts(
    State(engine): State<EngineState>,
    Path(id): Path<String>,
) -> Result<Json<Value>, ApiError> {
    let dir = engine.config().tts_dir;
    storage::delete_tts_artifact(&dir, &id)
        .await
        .map_err(ApiError)?;
    Ok(Json(json!({ "ok": true, "deleted": id })))
}
