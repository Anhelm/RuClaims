//! The shipped defaults: the config file's text.

/// The default `config/ruclaims/config.toml` the game writes when missing.
pub const DEFAULT_CONFIG_TOML: &str = r#"# RuClaims settings. See https://github.com/Anhelm/RuClaims.
# The prefix put in front of every RuClaims feedback line (§ colour codes work).
chat-prefix = "§8[§bRuClaims§8]§r "

# The block the shipped recipe crafts into a claim marker. It must match the
# result id in data/ruclaims/recipe/claim_marker.json inside the mod package —
# change both together. Only a crafted block carries the claim marker.
claim-block = "minecraft:gold_block"

# The claimed region's size in blocks, centred on the placed marker:
# width along x, length along z, height along y (half up, half down).
size-width = 32
size-length = 32
size-height = 32
"#;
