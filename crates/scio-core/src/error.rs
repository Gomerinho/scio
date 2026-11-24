use thiserror::Error;

#[derive(Debug, Error)]
pub enum CoreError {
    #[error("erreur I/O configuration : {0}")]
    ConfigIo(#[from] std::io::Error),
    #[error("configuration TOML invalide : {0}")]
    ConfigParse(#[from] toml::de::Error),
    #[error("sérialisation TOML impossible : {0}")]
    ConfigSerialize(#[from] toml::ser::Error),
    #[error("transition d'état invalide : {from} -> {to}")]
    InvalidTransition { from: String, to: String },
}
