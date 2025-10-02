use std::path::Path;

use anyhow::anyhow;
use config::{Config, File};
use serde::Deserialize;
use tower_lsp::lsp_types::ClientCapabilities;

#[derive(Debug, Deserialize, Clone)]
pub struct Settings {
    pub file_extension_default: String,
    pub short_form_enabled: bool,
    pub semantic_tokens: bool,
    pub preview_knotable_from: i8,
    pub preview_knotable_to: i8,
    pub preview_file_from: u8,
    pub preview_file_to: u8,
}

impl Settings {
    pub fn new(root_dir: &Path, capabilities: &ClientCapabilities) -> anyhow::Result<Settings> {
        let settings_home_dir = shellexpand::tilde("~/.config/foorest/settings");
        let settings_work_dir = format!(
            "{}/.config/foorest/settings",
            root_dir.to_str().ok_or(anyhow!(""))?
        );

        let settings = Config::builder()
            .add_source(File::with_name(&settings_home_dir).required(false))
            .add_source(File::with_name(&settings_work_dir).required(false))
            .set_default("file_extension_default", "test")?
            .set_default("short_form_enabled", true)?
            .set_default("semantic_tokens", true)?
            .set_override_option(
                "semantic_tokens",
                capabilities.text_document.as_ref().and_then(|it| {
                    match it.semantic_tokens.is_none() {
                        true => Some(false),
                        false => None,
                    }
                }),
            )?
            .set_default("preview_knotable_from", -5)?
            .set_default("preview_knotable_to", 5)?
            .set_default("preview_file_from", 0)?
            .set_default("preview_file_to", 10)?
            .build()?;

        let settings: Settings = settings.try_deserialize()?;
        Ok(settings)
    }
}
