//! Bounded, redacted EOS configuration shared by builds and runtime.
use anyhow::{Context, Result, ensure};
use serde::{Deserialize, Serialize};
use std::path::Path;

#[derive(Clone, PartialEq, Eq, Deserialize, Serialize)]
#[serde(deny_unknown_fields)]
pub struct Config {
    #[serde(default)]
    pub(super) developer_auth: Option<DeveloperAuth>,
    pub(super) product_id: String,
    pub(super) sandbox_id: String,
    pub(super) deployment_id: String,
    pub(super) client_id: String,
    pub(super) client_secret: String,
}
#[derive(Clone, PartialEq, Eq, Deserialize, Serialize)]
#[serde(deny_unknown_fields)]
pub(super) struct DeveloperAuth {
    pub(super) address: String,
    pub(super) credential: String,
}
impl Config {
    pub fn validate_for_distribution(&self) -> Result<()> {
        ensure!(
            self.developer_auth.is_none(),
            "Remove developer_auth from the distribution EOS config; players use device identity"
        );
        Ok(())
    }

    pub fn read(path: &Path) -> Result<Self> {
        use std::io::Read;
        let mut bytes = Vec::new();
        std::fs::File::open(path)
            .context("Open EOS config")?
            .take(16_385)
            .read_to_end(&mut bytes)?;
        Self::decode(&bytes)
    }

    pub fn decode(bytes: &[u8]) -> Result<Self> {
        ensure!(bytes.len() <= 16_384, "EOS config exceeds 16 KiB");
        // Never include the document or serde's unknown-field text in diagnostics.
        let config: Self = serde_json::from_slice(bytes).map_err(|_| {
            anyhow::anyhow!("Invalid EOS config JSON; see docs/eos-config.example.json")
        })?;
        for value in [
            &config.product_id,
            &config.sandbox_id,
            &config.deployment_id,
            &config.client_id,
            &config.client_secret,
        ] {
            ensure!(
                !value.is_empty() && value.len() <= 256 && !value.contains('\0'),
                "Missing or invalid EOS config value"
            );
        }
        if let Some(dev) = &config.developer_auth {
            ensure!(
                dev.address
                    .parse::<std::net::SocketAddr>()
                    .is_ok_and(|a| a.ip().is_loopback() && a.port() != 0),
                "Developer Auth Tool address must be a loopback IP and port"
            );
            ensure!(
                !dev.credential.is_empty()
                    && dev.credential.len() <= 128
                    && !dev.credential.contains('\0'),
                "Invalid Developer Auth Tool credential name"
            );
        }
        Ok(config)
    }
}
