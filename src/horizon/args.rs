//! The argument types RuClaims registers: the `<user:ruclaims:user>` argument
//! (a UUID or a last known account name).

use mod_api::{CommandArgumentError, CommandArgumentKind, CommandArgumentType, CommandSuggestion, Text};

use super::state;

/// `<user:ruclaims:user>`: an online or known player. Accepts a UUID (plain
/// hex, hyphenated or urn form) or an account name RuClaims has seen; the
/// canonical value is always our hex key.
pub(crate) struct UserArgument;

impl CommandArgumentType for UserArgument {
    fn kind(&self) -> CommandArgumentKind {
        CommandArgumentKind::Word
    }

    fn parse(&self, input: &str) -> Result<String, CommandArgumentError> {
        let input = input.trim();
        let hex = input
            .trim_start_matches("urn:minecraft:")
            .replace('-', "")
            .to_lowercase();
        if hex.len() == 32 && hex.bytes().all(|b| b.is_ascii_hexdigit()) {
            return Ok(hex);
        }
        let found = state::read(|engine| {
            engine
                .db
                .names
                .iter()
                .find(|(_, name)| name.eq_ignore_ascii_case(input))
                .map(|(uuid, _)| uuid.clone())
        });
        found.ok_or_else(|| {
            CommandArgumentError::new(Text::literal(format!(
                "'{}' is not a UUID and no player with that name is known yet",
                input
            )))
        })
    }

    fn suggest(&self, _sender: Option<&mod_api::CommandSender>, prefix: &str) -> Vec<CommandSuggestion> {
        let typed = prefix.trim().to_lowercase();
        if typed.is_empty() {
            return Vec::new();
        }
        let mut out = Vec::new();
        state::read(|engine| {
            for (key, name) in &engine.db.names {
                if name.to_lowercase().starts_with(&typed) {
                    out.push(CommandSuggestion::with_tooltip(name.clone(), format!("user {}", key)));
                }
            }
        });
        out
    }
}
