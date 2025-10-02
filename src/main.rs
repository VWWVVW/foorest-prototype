use std::{
    collections::HashSet,
    ops::{Deref, DerefMut},
    path::PathBuf,
    sync::Arc,
};

use rayon::iter::{IntoParallelIterator, IntoParallelRefIterator, ParallelIterator};
use tokio::sync::RwLock;
use tower_lsp::{
    Client, LanguageServer, LspService, Server,
    jsonrpc::{Error, ErrorCode, Result},
    lsp_types::*,
};

mod codeactions;
mod codelens;
mod completion;
mod config;
mod diagnostics;
mod gotodef;
mod hover;
mod inlayhints;
mod macros;
mod references;
mod rename;
mod symbol;
mod tokens;
mod ui;
mod vault;
use crate::{config::Settings, vault::Vault};

#[tokio::main]
async fn main() {
    let stdin = tokio::io::stdin();
    let stdout = tokio::io::stdout();

    let (service, socket) = LspService::new(|client| Backend {
        client,
        vault: Arc::new(None.into()),
        opened_files: Arc::new(HashSet::new().into()),
        settings: Arc::new(None.into()),
    });
    Server::new(stdin, stdout, socket).serve(service).await;
}

struct Backend {
    client: Client,
    vault: Arc<RwLock<Option<Vault>>>,
    opened_files: Arc<RwLock<HashSet<PathBuf>>>,
    settings: Arc<RwLock<Option<Settings>>>,
}

struct TextDocumentItem {
    uri: Url,
    text: String,
}

impl Backend {
    async fn update_vault(&self, params: TextDocumentItem) {
        self.client
            .log_message(MessageType::INFO, "Vault Update Started.")
            .await;

        let Ok(path) = params.uri.to_file_path() else {
            self.client
                .log_message(MessageType::ERROR, "Failed to parse URI path")
                .await;
            return;
        };

        let Ok(settings) = self.bind_settings(|settings| Ok(settings.clone())).await else {
            return;
        };

        let guard = self
            .bind_vault_mut(|vault| {
                let text = &params.text;
                Vault::update(&settings, vault, (&path, text));
                Ok(())
            })
            .await;
        drop(guard);

        self.client
            .log_message(MessageType::INFO, "Vault Update Done.")
            .await;

        match self.publish_diagnostics().await {
            Ok(_) => (),
            Err(e) => {
                self.client
                    .log_message(
                        MessageType::ERROR,
                        format!("Failed calculating diagnostics on vault update: {:?}.", e),
                    )
                    .await
            }
        }

        if settings.semantic_tokens {
            let _ = self.client.semantic_tokens_refresh().await;
        }
    }

    async fn reconstruct_vault(&self) {
        let progress = self
            .client
            .progress(ProgressToken::Number(1), "Constructing Vault...")
            .begin()
            .await;

        let timer = std::time::Instant::now();

        let Ok(settings) = self.bind_settings(|settings| Ok(settings.clone())).await else {
            return;
        };

        {
            let _ = self
                .bind_vault_mut(|vault| {
                    let Ok(new_vault) = Vault::construct(&settings, vault.root_dir()) else {
                        return Err(Error::new(ErrorCode::ServerError(0)));
                    };
                    *vault = new_vault;
                    Ok(())
                })
                .await;
        }

        let elapsed = timer.elapsed();

        progress
            .finish_with_message(format!("Finished in {}ms.", elapsed.as_millis()))
            .await;

        if elapsed.as_millis() > 10 {
            self.client
                .log_message(
                    MessageType::INFO,
                    format!("Vault Construct took {}ms.", elapsed.as_millis()),
                )
                .await;
        }

        match self.publish_diagnostics().await {
            Ok(_) => (),
            Err(e) => {
                self.client
                    .log_message(
                        MessageType::ERROR,
                        format!(
                            "Failed calculating diagnostics on vault construction {:?}.",
                            e
                        ),
                    )
                    .await
            }
        };

        if settings.semantic_tokens {
            let _ = self.client.semantic_tokens_refresh().await;
        }
    }

    async fn publish_diagnostics(&self) -> Result<()> {
        let timer = std::time::Instant::now();

        self.client
            .log_message(MessageType::INFO, "Diagnostics Started")
            .await;

        let uris = self
            .bind_opened_files(|files| {
                Ok(files
                    .into_par_iter()
                    .filter_map(|url| Url::from_file_path(url).ok())
                    .collect::<Vec<_>>())
            })
            .await?;

        let settings = self.bind_settings(|settings| Ok(settings.clone())).await?;

        let diagnostics = self
            .bind_vault(|vault| {
                Ok(uris
                    .par_iter()
                    .filter_map(|uri| {
                        let path = uri.to_file_path().ok()?;
                        diagnostics::diagnostics(vault, &settings, (&path, uri))
                            .map(|diags| (uri.clone(), diags))
                    })
                    .collect::<Vec<_>>())
            })
            .await?;

        for (uri, diags) in diagnostics {
            self.client.publish_diagnostics(uri, diags, None).await;
        }

        let elapsed = timer.elapsed();

        self.client
            .log_message(
                MessageType::INFO,
                format!("Diagnostics Done took {}ms.", elapsed.as_millis()),
            )
            .await;

        Ok(())
    }

    /// This is an FP reference. Lets say that there is monad around the vault of type Result<Vault>, representing accesing the RwLock arond it in async.
    /// This function will extract the vault result, apply the given function which will return another monad (which I am asuming to be another result).
    /// The function then returns this monad.
    ///
    /// I think this is a nice pattern; convienient and pretty simple api; cool stuff, if I say so myself!
    ///
    /// TODO: Hopefully rust async closures will be more convienient to use eventually and this can accept an async closure; this would enable better logging.
    /// in the call back functions. (though to get around this, the callback could return a Result of a writer style monad, which could be logged async outside of the callback)
    async fn bind_vault<T>(&self, callback: impl FnOnce(&Vault) -> Result<T>) -> Result<T> {
        match self.vault.read().await.deref() {
            Some(v) => callback(v),
            _ => Err(Error::new(ErrorCode::ServerError(0))),
        }
    }

    async fn bind_vault_mut<T>(&self, callback: impl Fn(&mut Vault) -> Result<T>) -> Result<T> {
        match self.vault.try_write() {
            Ok(_) => {
                self.client
                    .log_message(MessageType::INFO, "VAULT lock is good.")
                    .await
            }
            Err(e) => {
                self.client
                    .log_message(
                        MessageType::ERROR,
                        format!("Failed to get VAULT lock for write: {:?}.", e),
                    )
                    .await
            }
        }

        let mut guard = self.vault.write().await;
        let Some(ref mut vault) = *guard else {
            return Err(Error::new(ErrorCode::ServerError(0)));
        };

        callback(vault)
    }

    async fn bind_settings<T>(&self, callback: impl FnOnce(&Settings) -> Result<T>) -> Result<T> {
        match self.settings.read().await.deref() {
            Some(s) => callback(s),
            _ => Err(Error::new(ErrorCode::ServerError(1))),
        }
    }

    async fn bind_opened_files<T>(
        &self,
        callback: impl Fn(&HashSet<PathBuf>) -> Result<T>,
    ) -> Result<T> {
        let opened_files = self.opened_files.read().await;
        callback(opened_files.deref())
    }

    async fn bind_opened_files_mut<T>(
        &self,
        callback: impl Fn(&mut HashSet<PathBuf>) -> Result<T>,
    ) -> Result<T> {
        match self.opened_files.try_write() {
            Err(e) => {
                self.client
                    .log_message(
                        MessageType::ERROR,
                        format!("Failed to get FILES lock for write: {:?}.", e),
                    )
                    .await
            }
            _ => {
                self.client
                    .log_message(MessageType::INFO, "FILES lock is ready to write.")
                    .await
            }
        }

        let mut opened_files = self.opened_files.write().await;
        callback(opened_files.deref_mut())
    }
}

#[tower_lsp::async_trait]
impl LanguageServer for Backend {
    async fn initialize(&self, params: InitializeParams) -> Result<InitializeResult> {
        let mut file = std::fs::OpenOptions::new()
            .append(true)
            .open(r"E:\Codes\log.cfg")
            .unwrap();
        std::io::Write::write_all(
            &mut file,
            format!("\n\n\n--- {:?} ---\n", std::time::SystemTime::now()).as_bytes(),
        )
        .unwrap();

        let root_dir = match params.root_uri {
            Some(uri) => uri
                .to_file_path()
                .or(Err(Error::new(ErrorCode::InvalidParams)))?,
            None => std::env::current_dir().or(Err(Error::new(ErrorCode::InvalidParams)))?,
        };

        let read_settings = match Settings::new(&root_dir, &params.capabilities) {
            Ok(settings) => settings,
            Err(e) => {
                self.client
                    .log_message(
                        MessageType::ERROR,
                        format!("Failed to read settings {:?}", e),
                    )
                    .await;
                return Err(Error::new(ErrorCode::ServerError(1)));
            }
        };

        let vault = match Vault::construct(&read_settings, &root_dir) {
            Ok(v) => v,
            Err(_) => return Err(Error::new(ErrorCode::ServerError(0))),
        };

        std::io::Write::write_all(&mut file, format!("\n- vault:\n{:#?}\n", &vault).as_bytes())
            .unwrap();

        let mut value = self.vault.write().await;
        *value = Some(vault);

        let mut settings = self.settings.write().await;
        *settings = Some(read_settings);

        let file_op_reg = FileOperationRegistrationOptions {
            filters: std::iter::once(FileOperationFilter {
                pattern: FileOperationPattern {
                    options: None,
                    glob: "**/*.test".into(), // DNF: Just for test.
                    matches: None,
                },
                ..Default::default()
            })
            .collect(),
        };

        Ok(InitializeResult {
            server_info: None,
            capabilities: ServerCapabilities {
                workspace: Some(WorkspaceServerCapabilities {
                    file_operations: Some(WorkspaceFileOperationsServerCapabilities {
                        did_create: Some(file_op_reg.clone()),
                        did_rename: Some(file_op_reg.clone()),
                        did_delete: Some(file_op_reg.clone()),
                        ..Default::default()
                    }),
                    ..Default::default()
                }),
                text_document_sync: Some(TextDocumentSyncCapability::Kind(
                    TextDocumentSyncKind::FULL,
                )),
                semantic_tokens_provider: Some(
                    SemanticTokensServerCapabilities::SemanticTokensOptions(
                        SemanticTokensOptions {
                            full: Some(SemanticTokensFullOptions::Bool(true)),
                            range: Some(false),
                            legend: SemanticTokensLegend {
                                token_types: vec![
                                    SemanticTokenType::DECORATOR,
                                    SemanticTokenType::COMMENT,
                                ],
                                token_modifiers: vec![
                                    SemanticTokenModifier::DECLARATION,
                                    SemanticTokenModifier::DEPRECATED,
                                ],
                            },
                            ..Default::default()
                        },
                    ),
                ),
                code_lens_provider: Some(CodeLensOptions {
                    resolve_provider: None,
                }),
                inlay_hint_provider: Some(OneOf::Left(true)),
                references_provider: Some(OneOf::Left(true)),
                hover_provider: Some(HoverProviderCapability::Simple(true)),
                definition_provider: Some(OneOf::Left(true)),
                rename_provider: Some(OneOf::Left(true)),
                code_action_provider: Some(CodeActionProviderCapability::Simple(true)),
                completion_provider: Some(CompletionOptions {
                    resolve_provider: Some(false),
                    trigger_characters: Some(vec![r"[".into(), r"(".into()]),
                    work_done_progress_options: Default::default(),
                    all_commit_characters: None,
                    completion_item: None,
                }),
                document_symbol_provider: Some(OneOf::Left(true)),
                ..Default::default()
            },
        })
    }

    async fn initialized(&self, _: InitializedParams) {
        let settings = self
            .bind_settings(|settings| Ok(settings.clone()))
            .await
            .unwrap();
        self.client
            .log_message(MessageType::INFO, format!("Settings: {:?}.", settings))
            .await;

        let Ok(root_path) = self.bind_vault(|vault| Ok(vault.root_dir().clone())).await else {
            return;
        };

        if Url::from_directory_path(root_path).is_err() {
            return;
        }

        let value = serde_json::to_value(DidChangeWatchedFilesRegistrationOptions {
            watchers: vec![FileSystemWatcher {
                glob_pattern: GlobPattern::String(format!(
                    "**/*.{}",
                    settings.file_extension_default
                )),
                kind: None,
            }],
        })
        .unwrap();

        let registration = Registration {
            id: "myserver-fileWatcher".to_string(),
            method: "workspace/didChangeWatchedFiles".to_string(),
            register_options: Some(value),
        };

        self.client
            .register_capability(vec![registration])
            .await
            .unwrap();
    }

    async fn shutdown(&self) -> Result<()> {
        // TODO: Remove all code lenses.
        std::process::exit(0);
    }

    async fn did_open(&self, params: DidOpenTextDocumentParams) {
        {
            let _ = self
                .bind_opened_files_mut(|files| {
                    let path = params_path!(params)?;
                    files.insert(path);
                    Ok(files.clone())
                })
                .await;

            self.client
                .log_message(MessageType::INFO, "File added")
                .await;

            self.update_vault(TextDocumentItem {
                uri: params.text_document.uri,
                text: params.text_document.text,
            })
            .await; // NOTE: Necessary since some may start the LS without saving a changed file.
        } // NOTE: Drop the lock.

        match self.publish_diagnostics().await {
            Ok(_) => (),
            Err(e) => {
                self.client
                    .log_message(
                        MessageType::ERROR,
                        format!("Failed calculating diagnostics on file open: {:?}.", e),
                    )
                    .await
            }
        }
    }

    async fn did_change(&self, mut params: DidChangeTextDocumentParams) {
        self.update_vault(TextDocumentItem {
            uri: params.text_document.uri,
            text: params.content_changes.remove(0).text,
        })
        .await
    }

    async fn did_change_watched_files(&self, _params: DidChangeWatchedFilesParams) {
        self.reconstruct_vault().await
    }

    async fn did_close(&self, params: DidCloseTextDocumentParams) {
        let removed_file = self
            .bind_opened_files_mut(|files| {
                let path = params_path!(params)?;
                Ok(files.take(&path))
            })
            .await;

        if let Ok(Some(file)) = removed_file {
            self.client
                .log_message(MessageType::LOG, format!("Removed file {:?}.", file))
                .await;
        }
    }

    async fn semantic_tokens_full(
        &self,
        params: SemanticTokensParams,
    ) -> Result<Option<SemanticTokensResult>> {
        let settings = self.bind_settings(|settings| Ok(settings.clone())).await?;
        let timer = std::time::Instant::now();

        let path = params_path!(params)?;
        let result = self
            .bind_vault(|vault| {
                Ok(tokens::semantic_tokens_full(
                    vault, &path, params, &settings,
                ))
            })
            .await;

        let elapsed = timer.elapsed();
        self.client
            .log_message(
                MessageType::INFO,
                format!("Semantic Tokens Done took {}ms", elapsed.as_millis()),
            )
            .await;

        result
    }

    async fn code_lens(&self, params: CodeLensParams) -> Result<Option<Vec<CodeLens>>> {
        let path = params_path!(params)?;
        self.bind_vault(|vault| Ok(codelens::code_lens(vault, &path, &params)))
            .await
    }

    async fn inlay_hint(&self, params: InlayHintParams) -> Result<Option<Vec<InlayHint>>> {
        self.bind_vault(|vault| {
            let path = params_path!(params)?;
            Ok(inlayhints::inlay_hints(vault, &path))
        })
        .await
    }

    async fn references(&self, params: ReferenceParams) -> Result<Option<Vec<Location>>> {
        self.bind_vault(|vault| {
            Ok(references::references(
                vault,
                params.text_document_position.position,
                &params_position_path!(params)?,
            ))
        })
        .await
    }

    async fn hover(&self, params: HoverParams) -> Result<Option<Hover>> {
        let settings = self.bind_settings(|s| Ok(s.clone())).await?;
        self.bind_vault(|vault| {
            let path = params_path!(params.text_document_position_params)?;
            Ok(hover::hover(vault, &params, &path, &settings))
        })
        .await
    }

    async fn goto_definition(
        &self,
        params: GotoDefinitionParams,
    ) -> Result<Option<GotoDefinitionResponse>> {
        self.bind_vault(|vault| {
            let params_pos = params.text_document_position_params;
            let path = params_path!(params_pos)?;
            Ok(gotodef::goto_definition(vault, params_pos.position, &path)
                .map(GotoDefinitionResponse::Array))
        })
        .await
    }

    async fn rename(&self, params: RenameParams) -> Result<Option<WorkspaceEdit>> {
        self.bind_vault(|vault| {
            let path = params_position_path!(params)?;
            Ok(rename::rename(vault, &params, &path))
        })
        .await
    }

    async fn code_action(&self, params: CodeActionParams) -> Result<Option<CodeActionResponse>> {
        let settings = self.bind_settings(|settings| Ok(settings.clone())).await?;

        self.bind_vault(|vault| {
            let path = params_path!(params)?;
            Ok(codeactions::code_actions(vault, &params, &path, &settings))
        })
        .await
    }

    async fn completion(&self, params: CompletionParams) -> Result<Option<CompletionResponse>> {
        self.client
            .log_message(MessageType::INFO, "Completion Started.")
            .await;

        let timer = std::time::Instant::now();

        let path = params_position_path!(params)?;

        let files = self
            .bind_opened_files(|files| Ok(files.clone().into_iter().collect::<Box<[_]>>()))
            .await?;

        let Ok(settings) = self.bind_settings(|settings| Ok(settings.to_owned())).await else {
            return Err(Error::new(ErrorCode::ServerError(2)));
        };

        let result = self
            .bind_vault(|vault| {
                Ok(completion::get_completions(
                    vault, &files, &params, &path, &settings,
                ))
            })
            .await;

        let elapsed = timer.elapsed();

        self.client
            .log_message(
                MessageType::INFO,
                format!("Completion Done took {}ms.", elapsed.as_millis()),
            )
            .await;

        result
    }

    async fn document_symbol(
        &self,
        params: DocumentSymbolParams,
    ) -> Result<Option<DocumentSymbolResponse>> {
        self.bind_vault(|vault| {
            let path = params_path!(params)?;
            Ok(symbol::document_symbol(vault, &params, &path))
        })
        .await
    }
}
