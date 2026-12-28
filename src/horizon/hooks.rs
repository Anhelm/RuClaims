//! The hook handlers the crate root's `Hooks` impl delegates to.

use mod_api::{
    Command, CommandArgumentValue, CommandInvocation, CommandSource, Config, ConfigFile,
    ConfigKind, ConfigLoadingEvent, ConfigReloadingEvent, EntityPlaceEvent, Flow, HostSide,
    NodeDefault, PermissionNode, PermissionValue, PermissionValueType, RegisterConfigsEvent,
    Registrar, RunModCommandEvent, ServerHost, Tag, Text,
};

use super::args::UserArgument;
use super::state::{self, CONFIG_FILE, MARKER_TAG, MOD_ID};
use crate::core::model::{claim_id, Claim, Region};

// ----- registration ---------------------------------------------------------

pub(crate) fn register(r: &mut dyn Registrar, _cx: &mod_api::RegistrationContext) {
    r.register_command_argument("ruclaims:user", UserArgument);
}

pub(crate) fn register_configs(_host: HostSide<'_>, event: &mut RegisterConfigsEvent<'_>) {
    event.configs.push(
        Config::new(MOD_ID, ConfigKind::Common, state::default_config_toml()).file(CONFIG_FILE),
    );
}

pub(crate) fn config_loading(_host: HostSide<'_>, event: &mut ConfigLoadingEvent<'_>) {
    apply_config(event.config);
}

pub(crate) fn config_reloading(_host: HostSide<'_>, event: &mut ConfigReloadingEvent<'_>) {
    apply_config(event.config);
}

fn apply_config(config: &ConfigFile) {
    if config.mod_id != MOD_ID {
        return;
    }
    match crate::core::toml_lite::parse(&config.text) {
        Ok(doc) => {
            state::write(|engine| {
                if let Some(prefix) = doc.str("", "chat-prefix") {
                    engine.prefix = prefix.to_owned();
                }
                if let Some(block) = doc.str("", "claim-block") {
                    engine.claim_block = block.to_owned();
                }
                if let Some(value) = doc.int("", "size-width") {
                    engine.size_width = value.clamp(1, 4096);
                }
                if let Some(value) = doc.int("", "size-length") {
                    engine.size_length = value.clamp(1, 4096);
                }
                if let Some(value) = doc.int("", "size-height") {
                    engine.size_height = value.clamp(1, 4096);
                }
            });
            log("config.toml applied");
        }
        Err(e) => log(format!("config.toml refused, keeping the previous one: {}", e)),
    }
}

// ----- permission service ---------------------------------------------------

/// Every Boolean node the mod declares, with its default op level.
const NODES: &[(&str, u8)] = &[
    ("ruclaims.claim", 0),
    ("ruclaims.info", 0),
    ("ruclaims.list", 0),
    ("ruclaims.add", 3),
    ("ruclaims.remove", 3),
    ("ruclaims.owner", 3),
    ("ruclaims.delete", 3),
];

/// The claims-limit node's name (Integer).
pub(crate) const CLAIMS_LIMIT: &str = "ruclaims.claims-limit";

pub(crate) fn permission_gather_nodes(event: &mut mod_api::PermissionGatherNodesEvent<'_>) {
    for (name, level) in NODES {
        let _ = event.nodes.add(
            PermissionNode::new(*name, PermissionValueType::Boolean),
            NodeDefault::Level(mod_api::PermissionLevel::from_level(*level as i32)),
        );
    }
    let _ = event.nodes.add(
        PermissionNode::new(CLAIMS_LIMIT, PermissionValueType::Integer),
        NodeDefault::Value(PermissionValue::Integer(5)),
    );
}

// ----- lifecycle ------------------------------------------------------------

pub(crate) fn server_started(host: &mut dyn ServerHost, _event: &mut mod_api::ServerStartedEvent) {
    for note in state::load_database(host) {
        log(note);
    }
    if let Some(note) = state::save_database(host) {
        log(note);
    }
}

pub(crate) fn server_stopping(host: &mut dyn ServerHost, _event: &mut mod_api::ServerStoppingEvent) {
    if let Some(note) = state::save_database(host) {
        log(note);
    }
}

pub(crate) fn player_logged_in(
    host: &mut dyn ServerHost,
    event: &mut mod_api::PlayerLoggedInEvent<'_>,
) {
    let key = state::uuid_key(event.player);
    let changed = state::write(|engine| {
        let known = engine.db.names.get(&key).cloned();
        if known.as_deref() == Some(event.name) {
            false
        } else {
            engine.db.set_name(&key, event.name);
            engine.dirty = true;
            true
        }
    });
    if changed {
        if let Some(note) = state::save_database(host) {
            log(note);
        }
    }
}

// ----- protection -----------------------------------------------------------

/// The main-hand stack of a player (the selected hotbar slot).
fn held_stack(host: &dyn ServerHost, player: mod_api::PlayerRef) -> Option<mod_api::ItemStack> {
    let selected = player.selected_slot(host)?;
    player.inventory(host)?.into_iter().nth(selected)
}

/// Whether the stack carries the crafted marker component.
fn is_marker_stack(stack: &mod_api::ItemStack) -> bool {
    let Some(components) = stack.components() else {
        return false;
    };
    // `Compound` is a BTreeMap keyed by `JavaString`, which the mod API does
    // not re-export; `Tag::get` accepts `&str`, so wrap and look up there.
    let patch_tag = Tag::Compound(components.as_nbt().clone());
    let Some(Tag::Compound(custom)) = patch_tag.get("minecraft:custom_data") else {
        return false;
    };
    let custom_tag = Tag::Compound(custom.clone());
    custom_tag.get(MARKER_TAG).is_some()
}

/// The claim block's dimension and the player's block position.
fn player_place(
    host: &dyn ServerHost,
    player: mod_api::PlayerRef,
) -> Option<(String, [i32; 3])> {
    let dimension = player.dimension(host).map(|d| d.to_string())?;
    let position = player.entity().position(host)?;
    Some((
        dimension,
        [
            position[0].floor() as i32,
            position[1].floor() as i32,
            position[2].floor() as i32,
        ],
    ))
}

pub(crate) fn entity_place(host: &mut dyn ServerHost, event: &mut EntityPlaceEvent) -> Flow {
    let Some(placer) = event.placer else {
        return Flow::Continue;
    };
    // The placer of a player placement is that player's entity handle.
    let Some(player) = host
        .players()
        .server_players()
        .into_iter()
        .find(|p| p.entity() == placer)
    else {
        return Flow::Continue;
    };
    let key = state::uuid_key(player.uuid());
    let now = state::now();
    let pos = [event.pos.x, event.pos.y, event.pos.z];
    let Some((dimension, _at)) = player_place(host, player) else {
        return Flow::Continue;
    };

    let marker = held_stack(host, player)
        .as_ref()
        .map(is_marker_stack)
        .unwrap_or(false);

    if !marker {
        // A plain block: refuse inside a foreign claim.
        let refused = state::read(|engine| {
            engine
                .db
                .claim_at(&dimension, pos)
                .filter(|claim| !claim.may_build(&key))
                .map(|claim| format!("claimed by {}", engine.db.name_of(&claim.owners[0])))
        });
        if let Some(line) = refused {
            if state::may_warn(&key, now) {
                let text = prefixed(host, &line);
                let _ = player.tell(host, text);
            }
            return Flow::Cancel;
        }
        return Flow::Continue;
    }

    // A claim attempt: gated by ruclaims.claim, the claims-limit node and
    // overlap with existing claims.
    let claim_node = PermissionNode::new("ruclaims.claim", PermissionValueType::Boolean);
    match player.permission_bool(host, &claim_node) {
        Ok(true) => {}
        Ok(false) => {
            if state::may_warn(&key, now) {
                let text = prefixed(host, "you may not claim here (ruclaims.claim)");
                let _ = player.tell(host, text);
            }
            return Flow::Cancel;
        }
        Err(_) => {
            if state::may_warn(&key, now) {
                let text = prefixed(host, "the permission service refused the check");
                let _ = player.tell(host, text);
            }
            return Flow::Cancel;
        }
    }

    let (half_x, half_y, half_z) = state::read(|engine| engine.half_extents());
    let region = Region::around(&dimension, pos, half_x, half_y, half_z);
    let overlap = state::read(|engine| {
        engine
            .db
            .claim_overlapping(&region)
            .map(|existing| {
                format!(
                    "this place is already claimed by {}",
                    engine.db.name_of(&existing.owners[0])
                )
            })
    });
    if let Some(line) = overlap {
        if state::may_warn(&key, now) {
            let text = prefixed(host, &line);
            let _ = player.tell(host, text);
        }
        return Flow::Cancel;
    }

    let limit = match host.permission_query(
        &PermissionNode::new(CLAIMS_LIMIT, PermissionValueType::Integer),
        player.uuid(),
        &[],
    ) {
        Ok(PermissionValue::Integer(limit)) => limit.max(0),
        _ => 5,
    };
    let mine = state::read(|engine| engine.db.claims_of(&key).len() as i64);
    if mine >= limit {
        if state::may_warn(&key, now) {
            let text = prefixed(
                host,
                &format!(
                    "you reached your claims limit ({}) — break one of your markers or ask for more",
                    limit
                ),
            );
            let _ = player.tell(host, text);
        }
        return Flow::Cancel;
    }

    let id = claim_id(now, u64::try_from(now.max(0)).unwrap_or(0).rotate_left(17));
    let created = state::write(|engine| {
        engine
            .db
            .claim_add(Claim {
                id: id.clone(),
                owners: vec![key.clone()],
                members: Vec::new(),
                region: region.clone(),
                marker: pos,
            })
            .map(|_| ())
    });
    match created {
        Ok(()) => {
            state::write(|engine| engine.dirty = true);
            if let Some(note) = state::save_database(host) {
                log(note);
            }
            let (sx, sy, sz) = state::read(|engine| {
                let half = engine.half_extents();
                (half.0 * 2 + 1, half.1 * 2 + 1, half.2 * 2 + 1)
            });
            let text = prefixed(
                host,
                &format!("claim '{}' created ({}x{}x{})", id, sx, sy, sz),
            );
            let _ = player.tell(host, text);
            Flow::Continue
        }
        Err(e) => {
            if state::may_warn(&key, now) {
                let text = prefixed(host, &e);
                let _ = player.tell(host, text);
            }
            Flow::Cancel
        }
    }
}

pub(crate) fn break_block(host: &mut dyn ServerHost, event: &mut mod_api::BreakBlockEvent) -> Flow {
    let Some(player) = host.players().acting_player() else {
        return Flow::Continue;
    };
    let key = state::uuid_key(player.uuid());
    let now = state::now();
    let pos = event.pos;
    let Some((dimension, _at)) = player_place(host, player) else {
        return Flow::Continue;
    };

    let action = state::read(|engine| {
        if let Some(index) = engine.db.claim_by_marker(&dimension, pos) {
            let claim = &engine.db.claims[index];
            return if claim.is_owner(&key) {
                Some((index, true, String::new()))
            } else {
                Some((
                    index,
                    false,
                    format!(
                        "only an owner may break the claim marker (owned by {})",
                        engine.db.name_of(&claim.owners[0])
                    ),
                ))
            };
        }
        engine
            .db
            .claim_at(&dimension, pos)
            .filter(|claim| !claim.may_build(&key))
            .map(|claim| {
                (
                    usize::MAX,
                    false,
                    format!("claimed by {}", engine.db.name_of(&claim.owners[0])),
                )
            })
    });

    match action {
        Some((index, true, _)) => {
            state::write(|engine| {
                engine.db.claim_remove(index);
                engine.dirty = true;
            });
            if let Some(note) = state::save_database(host) {
                log(note);
            }
            let text = prefixed(host, "claim deleted");
            let _ = player.tell(host, text);
            Flow::Continue
        }
        Some((_, false, line)) => {
            if state::may_warn(&key, now) {
                let text = prefixed(host, &line);
                let _ = player.tell(host, text);
            }
            Flow::Cancel
        }
        None => Flow::Continue,
    }
}

// ----- commands -------------------------------------------------------------

pub(crate) fn register_node_commands(
    _host: &mut dyn ServerHost,
    event: &mut mod_api::RegisterNodeCommandsEvent<'_>,
) {
    let usages: [(&str, &str); 6] = [
        ("rucl info", "ruclaims.info"),
        ("rucl list [user:ruclaims:user]", "ruclaims.list"),
        ("rucl add <user:ruclaims:user>", "ruclaims.add"),
        ("rucl remove <user:ruclaims:user>", "ruclaims.remove"),
        ("rucl owner <user:ruclaims:user>", "ruclaims.owner"),
        ("rucl delete", "ruclaims.delete"),
    ];
    for (usage, node_name) in usages {
        let node = PermissionNode::new(node_name, PermissionValueType::Boolean);
        // Every usage is public to its node; the default levels live in the
        // node defaults (info/list to everyone, the rest to operators).
        let command = Command::new(usage).alias("claims");
        event.commands.push(command.with_node(&node));
    }
}

pub(crate) fn run_mod_command(
    host: &mut dyn ServerHost,
    event: &mut RunModCommandEvent<'_>,
) -> Flow {
    let invocation: &CommandInvocation = event.command;
    let literals = invocation.literals.clone();
    if !crate::core::commands::is_ours(literals.first().map(|s| s.as_str()).unwrap_or("")) {
        return Flow::Continue;
    }
    let CommandSource::Player { player, .. } = event.source else {
        return Flow::Continue;
    };
    let key = state::uuid_key(player.uuid());
    let args = crate::core::commands::Args {
        user: invocation.arguments.iter().find_map(|argument| match &argument.value {
            CommandArgumentValue::String(value) | CommandArgumentValue::Custom { value, .. } => {
                Some(value.clone())
            }
            _ => None,
        }),
        at: player_place(host, *player),
    };
    let sender = crate::core::commands::Sender { uuid: key };
    let outcome =
        state::write(|engine| crate::core::commands::run(&mut engine.db, sender, &literals, &args));

    let prefix = state::read(|engine| engine.prefix.clone());
    for line in &outcome.lines {
        let text = Text::literal(format!("{}{}", prefix, line));
        let _ = player.tell(host, text);
    }
    if outcome.save {
        if let Some(note) = state::save_database(host) {
            log(note);
        }
    }
    Flow::Cancel
}

// ----- helpers --------------------------------------------------------------

fn prefixed(host: &dyn ServerHost, line: &str) -> Text {
    let _ = host;
    let prefix = state::read(|engine| engine.prefix.clone());
    Text::literal(format!("{}{}", prefix, line))
}

fn log(line: impl std::fmt::Display) {
    println!("ruclaims: {}", line);
}
