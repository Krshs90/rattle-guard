//! Starts `rattle-guard lsp` for Rattle files in Zed. It downloads nothing.

use zed_extension_api::settings::LspSettings;
use zed_extension_api::{self as zed, Command, LanguageServerId, Result, Worktree};

struct RattleGuard;

impl zed::Extension for RattleGuard {
    fn new() -> Self {
        RattleGuard
    }

    fn language_server_command(
        &mut self,
        server: &LanguageServerId,
        worktree: &Worktree,
    ) -> Result<Command> {
        let settings = LspSettings::for_worktree(server.as_ref(), worktree).ok();
        let chosen = settings.and_then(|s| s.binary).and_then(|b| b.path);
        let command = chosen
            .or_else(|| worktree.which("rattle-guard"))
            .ok_or("Install rattle-guard first, 0.7.0 or later: cargo install rattle-guard")?;
        Ok(Command {
            command,
            args: vec!["lsp".to_string()],
            env: worktree.shell_env(),
        })
    }

    fn language_server_initialization_options(
        &mut self,
        server: &LanguageServerId,
        worktree: &Worktree,
    ) -> Result<Option<zed::serde_json::Value>> {
        let settings = LspSettings::for_worktree(server.as_ref(), worktree)?;
        Ok(settings.initialization_options)
    }
}

zed::register_extension!(RattleGuard);
