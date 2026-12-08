use axum::extract::State;
use axum::Json;
use serde::{Deserialize, Serialize};

use crate::core::engine::EngineState;
use crate::error::{ApiError, GabrielError};
use crate::inference::catalogue;
use crate::types::{ModelStatus, Residency, unix_now};

#[derive(Debug, Serialize)]
pub struct CatalogueResponse {
    pub object: &'static str,
    pub data: Vec<catalogue::CatalogueItem>,
}

#[derive(Debug, Deserialize)]
pub struct InstallRequest {
    pub model_id: String,
}

/// `GET /v1/models/catalogue` — installable models with the specs needed to
/// run them (download size, recommended VRAM/RAM) and whether they are
/// already on disk.
pub async fn list_catalogue() -> Json<CatalogueResponse> {
    Json(CatalogueResponse {
        object: "list",
        data: catalogue::items(),
    })
}

/// `POST /v1/models/install` — one-click install: download the entry's weights
/// and load it into the engine, so the next inference request runs on it.
pub async fn install_model(
    State(engine): State<EngineState>,
    Json(req): Json<InstallRequest>,
) -> Result<Json<ModelStatus>, ApiError> {
    let entry = catalogue::find(&req.model_id).ok_or_else(|| {
        ApiError(GabrielError::InvalidRequest(format!(
            "'{}' is not in the installable catalogue",
            req.model_id
        )))
    })?;

    engine.events().record(
        "info",
        "catalogue",
        format!(
            "installing {} (~{:.2} GB download)",
            entry.id,
            entry.download_bytes as f64 / 1_000_000_000.0
        ),
    );

    // Weights first: network + disk work, kept off the async runtime.
    tokio::task::spawn_blocking(move || catalogue::download_weights(entry))
        .await
        .map_err(|e| ApiError(GabrielError::Backend(format!("install task failed: {e}"))))?
        .map_err(ApiError)?;

    // Then wire it into the engine, which is what makes inference work.
    let status = match engine
        .load_model(
            entry.id,
            entry.kind.model_type(),
            Some(entry.recommended_vram_bytes),
        )
        .await
    {
        Ok(status) => status,
        // Re-installing an already loaded model is a no-op, not an error.
        Err(GabrielError::AlreadyLoaded(_)) => resident_status(&engine, entry.id).ok_or_else(|| {
            ApiError(GabrielError::ModelNotLoaded(entry.id.to_string()))
        })?,
        Err(e) => return Err(ApiError(e)),
    };

    engine.events().record(
        "info",
        "catalogue",
        format!(
            "installed {} ({} MB VRAM)",
            entry.id,
            status.vram_bytes / 1_000_000
        ),
    );

    Ok(Json(status))
}

fn resident_status(engine: &EngineState, model_id: &str) -> Option<ModelStatus> {
    let info = engine.list_models().into_iter().find(|m| m.id == model_id)?;
    Some(ModelStatus {
        model_id: info.id,
        model_type: info.model_type,
        residency: if info.residency == Residency::Gpu {
            Residency::Gpu
        } else {
            Residency::Cpu
        },
        vram_bytes: info.vram_bytes,
        loaded_at_unix: unix_now(),
    })
}