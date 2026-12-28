//! The command surface, game-agnostic: the `/rucl` table. The target claim is
//! the one containing the sender's position; only owners manage it. The game
//! gates every usage by its permission node before `run` sees it.

use super::model::Database;

/// The named argument values the glue layer resolved for one run.
#[derive(Clone, Debug, Default, PartialEq)]
pub struct Args {
    /// The `<user:ruclaims:user>` argument (UUID key).
    pub user: Option<String>,
    /// The sender's block position and dimension (`None` off a player).
    pub at: Option<(String, [i32; 3])>,
}

/// Whether the command came from a player (their UUID key) or elsewhere.
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct Sender {
    /// The running player's UUID key (empty for non-player sources).
    pub uuid: String,
}

/// What a command did: feedback lines and whether to persist.
#[derive(Debug, Default, PartialEq)]
pub struct Outcome {
    pub lines: Vec<String>,
    pub save: bool,
}

impl Outcome {
    fn say(mut self, line: impl Into<String>) -> Outcome {
        self.lines.push(line.into());
        self
    }

    fn refuse(mut self, line: impl Into<String>) -> Outcome {
        self.lines.push(line.into());
        self
    }

    fn saved(mut self) -> Outcome {
        self.save = true;
        self
    }
}

/// Runs one parsed `/rucl …` line. `names` renders readable player names.
pub fn run(
    db: &mut Database,
    sender: Sender,
    literals: &[String],
    args: &Args,
) -> Outcome {
    let lit = |i: usize| -> Option<&str> { literals.get(i).map(|s| s.as_str()) };
    if lit(0) != Some("rucl") && lit(0) != Some("claims") {
        return Outcome::default().refuse("unknown command");
    }
    let Some(uuid) = (!sender.uuid.is_empty()).then(|| sender.uuid.clone()) else {
        return Outcome::default().refuse("only a player can run this");
    };
    let Some((dimension, at)) = args.at.clone() else {
        return Outcome::default().refuse("only a player in a world can run this");
    };

    match (lit(1), lit(2)) {
        (None | Some("info"), _) => match db.claim_at(&dimension, at) {
            None => Outcome::default().refuse("you are not standing inside a claim"),
            Some(claim) => {
                let index = db
                    .claims
                    .iter()
                    .position(|x| x.id == claim.id)
                    .unwrap_or(0);
                Outcome::default().say(claim_line(db, index))
            }
        },
        (Some("list"), user) => {
            let target = user.map(str::to_owned).or_else(|| args.user.clone()).unwrap_or_else(|| uuid.clone());
            let mine = db.claims_of(&target);
            if lit(2).is_none() && args.user.is_none() {
                if mine.is_empty() {
                    return Outcome::default().refuse("you have no claims yet");
                }
                let mut out = Outcome::default().say(format!("your claims ({}):", mine.len()));
                for claim in mine {
                    let size = claim.region.size();
                    out.lines.push(format!(
                        "  {} at [{} {} {}], {}x{}x{}",
                        claim.id,
                        claim.marker[0],
                        claim.marker[1],
                        claim.marker[2],
                        size[0],
                        size[1],
                        size[2]
                    ));
                }
                return out;
            }
            Outcome::default().say(format!("'{}' claims ({}):", db.name_of(&target), mine.len()))
        }
        (Some("add"), _) => match args.user.as_deref() {
            Some(user) => match db.own_claim_at(&uuid, &dimension, at) {
                Some(index) => match db.member_add(index, user) {
                    Ok(line) => Outcome::default()
                        .say(line.replace(user, &db.name_of(user)))
                        .saved(),
                    Err(e) => Outcome::default().refuse(e.replace(user, &db.name_of(user))),
                },
                None => Outcome::default().refuse("stand inside your own claim to manage it"),
            },
            None => Outcome::default().refuse("usage: /rucl add <player>"),
        },
        (Some("remove"), _) => match args.user.as_deref() {
            Some(user) => match db.own_claim_at(&uuid, &dimension, at) {
                Some(index) => match db.member_remove(index, user) {
                    Ok(line) => Outcome::default()
                        .say(line.replace(user, &db.name_of(user)))
                        .saved(),
                    Err(e) => Outcome::default().refuse(e.replace(user, &db.name_of(user))),
                },
                None => Outcome::default().refuse("stand inside your own claim to manage it"),
            },
            None => Outcome::default().refuse("usage: /rucl remove <player>"),
        },
        (Some("owner"), _) => match args.user.as_deref() {
            Some(user) => match db.own_claim_at(&uuid, &dimension, at) {
                Some(index) => match db.owner_add(index, user) {
                    Ok(line) => Outcome::default()
                        .say(line.replace(user, &db.name_of(user)))
                        .saved(),
                    Err(e) => Outcome::default().refuse(e.replace(user, &db.name_of(user))),
                },
                None => Outcome::default().refuse("stand inside your own claim to manage it"),
            },
            None => Outcome::default().refuse("usage: /rucl owner <player>"),
        },
        (Some("delete"), _) => match db.own_claim_at(&uuid, &dimension, at) {
            Some(index) => {
                let id = db.claims[index].id.clone();
                db.claim_remove(index);
                Outcome::default().say(format!("claim '{}' deleted", id)).saved()
            }
            None => Outcome::default().refuse("stand inside your own claim to delete it"),
        },
        _ => Outcome::default()
            .refuse("usage: /rucl info|list [player]|add <player>|remove <player>|owner <player>|delete"),
    }
}

/// Whether a root word belongs to this mod's command family.
pub fn is_ours(root: &str) -> bool {
    matches!(root, "rucl" | "claims")
}

/// One claim's summary line with readable names.
fn claim_line(db: &Database, index: usize) -> String {
    let claim = &db.claims[index];
    let owners: Vec<String> = claim.owners.iter().map(|o| db.name_of(o)).collect();
    let members: Vec<String> = claim.members.iter().map(|m| db.name_of(m)).collect();
    let size = claim.region.size();
    format!(
        "claim {} ({}x{}x{}): owners {}, members {}; {}",
        claim.id,
        size[0],
        size[1],
        size[2],
        owners.join(", "),
        if members.is_empty() { "—".to_owned() } else { members.join(", ") },
        format_region(&claim.region),
    )
}

/// A region as `dimension [min..max]`.
fn format_region(region: &super::model::Region) -> String {
    format!(
        "{} [{} {} {} .. {} {} {}]",
        region.dimension,
        region.min[0],
        region.min[1],
        region.min[2],
        region.max[0],
        region.max[1],
        region.max[2]
    )
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::core::model::{Claim, Region};

    fn sender(uuid: &str) -> Sender {
        Sender { uuid: uuid.to_owned() }
    }

    fn args(
        at: Option<(&'static str, [i32; 3])>,
        user: Option<&str>,
    ) -> Args {
        Args {
            user: user.map(str::to_owned),
            at: at.map(|(dimension, pos)| (dimension.to_owned(), pos)),
        }
    }

    fn inside(dimension: &'static str) -> Args {
        args(Some((dimension, [0, 0, 0])), None)
    }

    fn run_line(db: &mut Database, sender: Sender, line: &str, a: &Args) -> Outcome {
        let literals: Vec<String> = line.split_whitespace().map(String::from).collect();
        run(db, sender, &literals, a)
    }

    fn seed() -> Database {
        let mut db = Database::default();
        db.claim_add(Claim {
            id: "aaa".to_owned(),
            owners: vec!["u1".to_owned()],
            members: vec![],
            region: Region::around("minecraft:overworld", [0, 0, 0], 15, 15, 15),
            marker: [0, 0, 0],
        })
        .unwrap();
        db.set_name("u1", "Steve");
        db.set_name("u2", "Alex");
        db
    }

    #[test]
    fn info_shows_the_claim_here() {
        let mut db = seed();
        let out = run_line(&mut db, sender("u1"), "rucl", &inside("minecraft:overworld"));
        assert!(out.lines.iter().any(|l| l.contains("aaa")));
        assert!(out.lines.iter().any(|l| l.contains("Steve")));
        let out = run_line(
            &mut db,
            sender("u9"),
            "rucl info",
            &args(Some(("minecraft:the_nether", [0, 0, 0])), None),
        );
        assert!(out.lines.iter().any(|l| l.contains("not standing")));
    }

    #[test]
    fn add_remove_owner_round_trip() {
        let mut db = seed();
        let a = args(Some(("minecraft:overworld", [0, 0, 0])), Some("u2"));
        let out = run_line(&mut db, sender("u1"), "rucl add", &a);
        assert!(out.save);
        assert!(db.claims[0].may_build("u2"));
        let out = run_line(&mut db, sender("u1"), "rucl owner", &a);
        assert!(out.lines.iter().any(|l| l.contains("co-owner")));
        assert!(db.claims[0].is_owner("u2"));
        let out = run_line(&mut db, sender("u1"), "rucl remove", &a);
        assert!(out.save);
        assert!(!db.claims[0].may_build("u2"));
    }

    #[test]
    fn only_owners_manage() {
        let mut db = seed();
        let a = args(Some(("minecraft:overworld", [0, 0, 0])), Some("u3"));
        let out = run_line(&mut db, sender("u2"), "rucl add", &a);
        assert!(out.lines.iter().any(|l| l.contains("stand inside your own claim")));
        assert!(!out.save);
        let out = run_line(&mut db, sender("u1"), "rucl add", &a);
        assert!(out.save);
    }

    #[test]
    fn delete_removes_the_claim() {
        let mut db = seed();
        let out = run_line(&mut db, sender("u1"), "rucl delete", &inside("minecraft:overworld"));
        assert!(out.save);
        assert!(db.claims.is_empty());
        let out = run_line(&mut db, sender("u1"), "rucl delete", &inside("minecraft:overworld"));
        assert!(out.lines.iter().any(|l| l.contains("stand inside your own claim")));
    }

    #[test]
    fn player_only_guards() {
        let mut db = seed();
        let out = run_line(&mut db, sender(""), "rucl info", &args(None, None));
        assert!(out.lines.iter().any(|l| l.contains("only a player")));
        let out = run_line(&mut db, sender("u1"), "rucl info", &args(None, None));
        assert!(out.lines.iter().any(|l| l.contains("in a world")));
    }
}
