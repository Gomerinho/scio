use thiserror::Error;

#[derive(Debug, Error)]
pub enum CoreError {
    #[error("erreur I/O : {0}")]
    ConfigIo(#[from] std::io::Error),
    #[error("configuration TOML invalide : {0}")]
    ConfigParse(#[from] toml::de::Error),
    #[error("sérialisation TOML impossible : {0}")]
    ConfigSerialize(#[from] toml::ser::Error),
    #[error("sérialisation JSON impossible : {0}")]
    Json(#[from] serde_json::Error),
    #[error("requête HTTP échouée ({url}) : {message}")]
    Http { url: String, message: String },
    #[error("données distantes invalides ({source_name}) : {reason}")]
    InvalidPayload {
        source_name: &'static str,
        reason: String,
    },
    #[error("aucun cache disque disponible pour le mode hors-ligne")]
    OfflineCacheUnavailable,
    #[error("transition d'état invalide : {from} -> {to}")]
    InvalidTransition { from: String, to: String },
    #[error("URL locale refusée (loopback requis) : {url}")]
    InvalidLoopbackUrl { url: String },
    #[error("client LoL indisponible : {reason}")]
    LcuUnavailable { reason: String },
    #[error("page de runes invalide : {reason}")]
    InvalidRunePage { reason: String },
    #[error("set d'items invalide : {reason}")]
    InvalidItemSet { reason: String },
    #[error("mémoire locale illisible : {0}")]
    Memory(#[from] rusqlite::Error),
    #[error("mémoire locale d'une version plus récente (v{found}, connue v{known})")]
    MemorySchemaTooNew { found: i64, known: i64 },
    #[error("sorts d'invocateur invalides : {reason}")]
    InvalidSummonerSpells { reason: String },
    #[error("Riot ID invalide « {raw} » : attendu Nom#TAG")]
    InvalidRiotId { raw: String },
    #[error("joueur introuvable : {riot_id}")]
    PlayerNotFound { riot_id: String },
}
