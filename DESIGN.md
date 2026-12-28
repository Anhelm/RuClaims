# RuClaims — design

Territory claims (приваты) for **Horizon** (MC Java 26.4.1 in Rust): players claim
areas by placing a **crafted claim block**; only the owner, co-owners and added
members can build there. Fourth mod of the Ru* family; permissions come from the
Horizon permission service (RuPerms-compatible), persistence through the mod's
checked file roots, zero registry dependencies.

## Platform pins (same build as the other Ru* mods)

| Item | Value |
|---|---|
| API contract | `api = "0.2"` |
| Game pin | `horizon = "32847fd831fbc510add5a2596e3350a8df2d0790"` |
| Mixins pin | `mixins = "4b21053b491513f3991272cca1898e39889de06c"` |
| Mod id | `ruclaims` |
| Crate dep | `horizon-mod-api = { path = ".horizon/sdk/api/crates/horizon-mod-api" }` |

## How claiming works

**The claim block only exists crafted.** The mod ships a recipe
(`data/ruclaims/recipe/claim_marker.json`) that crafts the configured block
(default `minecraft:gold_block`) **with a marker component**:

```json
{ "result": { "id": "minecraft:gold_block", "count": 1,
              "components": { "minecraft:custom_data": { "ruclaims_claim": 1 } } } }
```

A vanilla gold block placed by hand does nothing — only a stack carrying the
`minecraft:custom_data → ruclaims_claim` tag starts a claim. Detection reads the
player's main-hand stack (`selected_slot` + `inventory_slots`) inside the
cancellable `entity_place` hook and inspects `Components::as_nbt()`, so the
"crafted only" rule cannot be bypassed by a creative-placed plain block.

**Region:** the config's `width × length × height` (default 32×32×32) is a box
around the placed block: `width`/`length` extend half to each side along x/z,
`height` extends half up and half down (odd sizes floor).

**Placement decisions** (`entity_place`, server, before the block is written):

| Situation | Action |
|---|---|
| Marker stack, region overlaps an existing claim | **cancel**, "this place is already claimed" |
| Marker stack, the player is at the claims limit | **cancel**, "claims limit N" |
| Marker stack, everything free | allow, create the claim (the block stays as the marker) |
| Plain block inside a foreign claim (placer not owner/co-owner/member) | **cancel**, "claimed by X" |
| Plain block inside own/member claim or unclaimed | allow |

**Protection** (`break_block`, server, cancellable; the acting player comes from
`host.players().acting_player()`):

* breaking a claim's **marker** — owner/co-owner only; owner break deletes the
  claim (the block breaks, the claim is gone, saved at once);
* breaking any block inside a foreign claim — **cancel**;
* placing inside a foreign claim — cancel (see above).

Feedback to refused actions is throttled (2 s per player) to avoid spam.

**v1 scope:** break/place protection. Explosions, pistons, buckets, mob griefing
and containers are v2 work (documented in the README).

## Commands — root `/rucl` (alias `/claims`)

The target claim is the one containing the sender's position. Only
owner/co-owner can manage it.

| Command | Usage | Node (Boolean) | Default |
|---|---|---|---|
| `/rucl info` | show the claim here: owners, members, size | `ruclaims.info` | level 0 |
| `/rucl list [player]` | your (or another's) claims | `ruclaims.list` | level 0 |
| `/rucl add <player>` | allow building | `ruclaims.add` | level 3 |
| `/rucl remove <player>` | revoke building | `ruclaims.remove` | level 3 |
| `/rucl owner <player>` | promote to co-owner | `ruclaims.owner` | level 3 |
| `/rucl delete` | delete the claim here (owner/co-owner) | `ruclaims.delete` | level 3 |

**Limit node (Integer):** `ruclaims.claims-limit`, declared with default
`Value(Integer(5))`. With RuPerms an admin sets it per player
(`/rup user <u> permission set ruclaims.claims-limit 10`).

`<player>` is the shared `rueessentials`-style user argument: a UUID or a last
known name; the mod keeps a name cache for display.

## Storage (world mod data, `ruclaims/database.json`, version 1)

```json
{
  "version": 1,
  "claims": [
    {"id": "1a2b3c", "owners": ["<uuid-hex>"], "members": ["<uuid-hex>"],
     "dimension": "minecraft:overworld",
     "min": [10, -16, 10], "max": [41, 15, 41],
     "marker": [25, 0, 25]}
  ],
  "names": {"<uuid-hex>": "Steve"}
}
```

Write-through on every mutation. Names are recorded on `player_logged_in` and
command arguments, so `/rucl info` shows readable names.

Config (`config/ruclaims/config.toml`): `chat-prefix`, `claim-block`
(must match the shipped recipe's result id — both default `minecraft:gold_block`),
`size-width`, `size-length`, `size-height`.

## Crate layout

```text
src/lib.rs        — mod entry (Hooks impl at crate root)
src/core/         — pure engine: model (Region, Claim, membership, overlap),
                    commands table, json/toml_lite
src/horizon/      — glue: state, args (user argument), hooks (entity_place,
                    break_block, commands, config, gather_nodes), feedback
data/ruclaims/recipe/claim_marker.json — the shipped recipe
```

## Test plan (unit, no game)

Region math (half-extents, contains, overlap across dimensions), claim CRUD +
limits, membership add/remove/promote, marker bookkeeping (delete on marker
break), the command table, JSON round-trip, config parsing.
