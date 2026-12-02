use scio_core::data::types::PatchDatabase;
use scio_core::meta::MetaService;
use scio_core::meta::health::{HealthStatus, ProviderHealth};
use scio_core::meta::types::{MetaBuildData, MetaQuery};
use tauri::State;
use tracing::warn;

use crate::AppController;

pub async fn resolve_logged(
    service: &MetaService,
    query: &MetaQuery,
    db: Option<&PatchDatabase>,
) -> MetaBuildData {
    let before = service.provider_health();
    let resolved = service.resolve_meta(query, db).await;
    for health in service.provider_health() {
        let was_broken = before
            .iter()
            .any(|old| old.provider == health.provider && old.status == HealthStatus::Broken);
        if health.status == HealthStatus::Broken && !was_broken {
            warn!(provider = %health.provider, detail = %health.detail, "format de la source méta modifié");
        }
    }
    resolved
}

#[tauri::command]
#[must_use]
pub fn get_meta_health(controller: State<'_, AppController>) -> Vec<ProviderHealth> {
    controller.meta_service.provider_health()
}
