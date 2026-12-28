# RuClaims

[English](#english) · [Русский](#русский)

---

## English

Territory claims (land protection) for **Horizon** — the Minecraft: Java Edition
26.4.1 rewrite in Rust ([playhorizon.dev](https://playhorizon.dev/)). Players claim
areas by **placing a crafted claim block**; only the owners and the players they
add can build there. Part of the Ru* family: permissions come from the Horizon
permission service, so it pairs naturally with
[RuPerms](https://github.com/Anhelm/RuPerms).

[![CI](https://github.com/Anhelm/RuClaims/actions/workflows/ci.yml/badge.svg)](https://github.com/Anhelm/RuClaims/actions/workflows/ci.yml)
License: MIT · Mod id: `ruclaims`

### The claim block is crafted only

The mod ships a recipe (`data/ruclaims/recipe/claim_marker.json`) that crafts
`minecraft:gold_block` **with a marker component** (`minecraft:custom_data →
ruclaims_claim`). A vanilla gold block placed by hand does nothing: the marker is
checked on placement through the block item's components, so only a **crafted**
block starts a claim. To use another block, change both the config's
`claim-block` and the recipe's result id.

The recipe (shaped): 8 gold ingots around 1 diamond → 1 claim block.

### Commands — root `/rucl` (alias `/claims`)

The claim being managed is the one you are standing in; owners and co-owners
manage it.

| Command | What it does | Permission node |
|---|---|---|
| `/rucl info` | the claim here: owners, members, size, bounds | `ruclaims.info` |
| `/rucl list [player]` | your (or another player's) claims | `ruclaims.list` |
| `/rucl add <player>` | allow the player to build here | `ruclaims.add` |
| `/rucl remove <player>` | revoke the player's access | `ruclaims.remove` |
| `/rucl owner <player>` | promote the player to co-owner | `ruclaims.owner` |
| `/rucl delete` | delete the claim here | `ruclaims.delete` |

The creator of a claim cannot be removed from it; co-owners can be removed with
`/rucl remove`.

### Permissions

Every command usage is gated by a Boolean node of the Horizon permission service
(the same service RuPerms provides the handler for). Nodes and their defaults:

| Node | Default |
|---|---|
| `ruclaims.claim` (placing a claim block) | operators level 0 — everyone |
| `ruclaims.info`, `ruclaims.list` | everyone |
| `ruclaims.add`, `ruclaims.remove`, `ruclaims.owner`, `ruclaims.delete` | operators level 3 |
| `ruclaims.claims-limit` (Integer node) | `5` |

With RuPerms installed you can set the claims limit per player:

```
/rup user <player> permission set ruclaims.claims-limit 10
```

Without RuPerms the built-in op-level handler answers from the declared defaults.

### Configuration (`config/ruclaims/config.toml`)

```toml
chat-prefix = "§8[§bRuClaims§8]§r "
claim-block = "minecraft:gold_block"   # must match the shipped recipe's result
size-width = 32                        # along x, centred on the marker
size-length = 32                       # along z
size-height = 32                       # along y: half up, half down
```

### Installation

1. Build or download `ruclaims-0.1.0.hmod` and put it into your mods folder.
2. Start the server once: `config/ruclaims/config.toml` is written.
3. Give players the recipe, they craft claim blocks and place them.

The claimed area, owners and members are stored per world in
`<world>/horizon-mod-data/ruclaims/database.json` and saved on every change.

### Scope

v1 protects **block placement and breaking**. Explosions, pistons, buckets, mob
griefing and container access are future work.

### Building from source

```sh
# the launcher supplies the pinned SDK; locally:
node tools/fetch-sdk.js   # downloads the SDK for the pinned build
cargo test
```

The mod pins Horizon `32847fd831fbc510add5a2596e3350a8df2d0790`
(game 26.4.1) and horizon-mixins `4b21053b491513f3991272cca1898e39889de06c`.

---

## Русский

Приваты (защита территории) для **Horizon** — Minecraft: Java Edition 26.4.1,
написанный на Rust ([playhorizon.dev](https://playhorizon.dev/)). Игроки заявляют
права на территорию, **устанавливая скрафченный блок привата**; строить на ней
могут только владельцы и добавленные игроки. Мод из семейства Ru*: пермишены
берутся из сервиса пермишенов Horizon, поэтому идеально работает в паре с
[RuPerms](https://github.com/Anhelm/RuPerms).

### Блок привата — только скрафченный

Мод добавляет рецепт (`data/ruclaims/recipe/claim_marker.json`): он крафтит
`minecraft:gold_block` **с маркер-компонентом** (`minecraft:custom_data →
ruclaims_claim`). Обычный золотой блок, поставленный руками, ничего не приватит:
маркер проверяется по компонентам предмета в руке в момент установки, поэтому
приватит только **скрафченный** блок. Чтобы использовать другой блок, поменяйте
`claim-block` в конфиге и result в рецепте — одновременно.

Рецепт (в форме креста): 8 золотых слитков вокруг 1 алмаза → 1 блок привата.

### Команды — корень `/rucl` (синоним `/claims`)

Управляется приват, в котором вы стоите; управляют владельцы и совладельцы.

| Команда | Что делает | Пермишен |
|---|---|---|
| `/rucl info` | инфо о привате: владельцы, участники, размер, границы | `ruclaims.info` |
| `/rucl list [игрок]` | ваши (или чужие) приваты | `ruclaims.list` |
| `/rucl add <игрок>` | разрешить игроку строить | `ruclaims.add` |
| `/rucl remove <игрок>` | отозвать доступ | `ruclaims.remove` |
| `/rucl owner <игрок>` | сделать совладельцем | `ruclaims.owner` |
| `/rucl delete` | удалить приват | `ruclaims.delete` |

Создателя привата нельзя удалить из него; совладельца можно убрать через
`/rucl remove`.

### Пермишены

Каждое использование команды закрыто Boolean-нодой сервиса пермишенов Horizon
(тот же сервис, обработчик для которого даёт RuPerms). Ноды и их дефолты:

| Нода | Дефолт |
|---|---|
| `ruclaims.claim` (установка блока привата) | все игроки |
| `ruclaims.info`, `ruclaims.list` | все игроки |
| `ruclaims.add`, `ruclaims.remove`, `ruclaims.owner`, `ruclaims.delete` | операторы уровня 3 |
| `ruclaims.claims-limit` (Integer-нода) | `5` |

С установленным RuPerms лимит приватов задаётся на игрока:

```
/rup user <игрок> permission set ruclaims.claims-limit 10
```

Без RuPerms встроенный op-обработчик отвечает по задекларированным дефолтам.

### Конфигурация (`config/ruclaims/config.toml`)

```toml
chat-prefix = "§8[§bRuClaims§8]§r "
claim-block = "minecraft:gold_block"   # должен совпадать с result в рецепте
size-width = 32                        # по x, от центра на маркере
size-length = 32                       # по z
size-height = 32                       # по y: половина вверх, половина вниз
```

### Установка

1. Соберите или скачайте `ruclaims-0.1.0.hmod` и положите в папку модов.
2. Запустите сервер один раз — создастся `config/ruclaims/config.toml`.
3. Выдайте игрокам рецепт — они крафтят блоки привата и ставят их.

Приваты, владельцы и участники хранятся по миру в
`<world>/horizon-mod-data/ruclaims/database.json` и сохраняются при каждом
изменении.

### Границы версии

v1 защищает **установку и ломание блоков**. Взрывы, поршни, вёдра, мобы-грифереры
и доступ к контейнерам — в планах.

### Сборка из исходников

```sh
# лаунчер сам подставляет пиннед SDK; локально:
node tools/fetch-sdk.js   # скачивает SDK под пиннед билд
cargo test
```

Мод пиннится к Horizon `32847fd831fbc510add5a2596e3350a8df2d0790` (игра 26.4.1)
и horizon-mixins `4b21053b491513f3991272cca1898e39889de06c`.
