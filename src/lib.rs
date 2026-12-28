//! RuClaims — territory claims for Horizon.
//!
//! The crate root holds the mod entry (`#[mod_api::horizon_mod] impl Hooks`),
//! which the launcher's generated loader module finds. All handler bodies
//! live in [`horizon::hooks`]; the testable engine in [`core`].

#![deny(unsafe_code)]

pub mod core;
pub mod horizon;

use mod_api::{Hooks, RegistrationContext, Registrar, ServerHost};

/// The RuClaims mod. All state lives in a process-wide engine (see
/// [`horizon::state`]), so the entry type itself stays `Default`-empty.
#[derive(Default)]
pub struct RuClaimsMod;

#[mod_api::horizon_mod]
impl Hooks for RuClaimsMod {
    fn register(&self, r: &mut dyn Registrar, cx: &RegistrationContext) {
        horizon::hooks::register(r, cx);
    }

    fn register_configs(&self, host: mod_api::HostSide<'_>, event: &mut mod_api::RegisterConfigsEvent<'_>) {
        horizon::hooks::register_configs(host, event);
    }

    fn config_loading(&self, host: mod_api::HostSide<'_>, event: &mut mod_api::ConfigLoadingEvent<'_>) {
        horizon::hooks::config_loading(host, event);
    }

    fn config_reloading(&self, host: mod_api::HostSide<'_>, event: &mut mod_api::ConfigReloadingEvent<'_>) {
        horizon::hooks::config_reloading(host, event);
    }

    fn permission_gather_nodes(&self, event: &mut mod_api::PermissionGatherNodesEvent<'_>) {
        horizon::hooks::permission_gather_nodes(event);
    }

    fn server_started(&self, host: &mut dyn ServerHost, event: &mut mod_api::ServerStartedEvent) {
        horizon::hooks::server_started(host, event);
    }

    fn server_stopping(&self, host: &mut dyn ServerHost, event: &mut mod_api::ServerStoppingEvent) {
        horizon::hooks::server_stopping(host, event);
    }

    fn player_logged_in(&self, host: &mut dyn ServerHost, event: &mut mod_api::PlayerLoggedInEvent<'_>) {
        horizon::hooks::player_logged_in(host, event);
    }

    fn entity_place(&self, host: &mut dyn ServerHost, event: &mut mod_api::EntityPlaceEvent) -> mod_api::Flow {
        horizon::hooks::entity_place(host, event)
    }

    fn break_block(&self, host: &mut dyn ServerHost, event: &mut mod_api::BreakBlockEvent) -> mod_api::Flow {
        horizon::hooks::break_block(host, event)
    }

    fn register_node_commands(
        &self,
        host: &mut dyn ServerHost,
        event: &mut mod_api::RegisterNodeCommandsEvent<'_>,
    ) {
        horizon::hooks::register_node_commands(host, event);
    }

    fn run_mod_command(&self, host: &mut dyn ServerHost, event: &mut mod_api::RunModCommandEvent<'_>) -> mod_api::Flow {
        horizon::hooks::run_mod_command(host, event)
    }
}
