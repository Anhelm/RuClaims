//! JSON (de)serialization between the in-memory database and the world's
//! `ruclaims/database.json`. Wire format v1; unknown versions refuse.

use super::json::Json;
use super::model::{Claim, Database, Region};

/// The file format version this build writes.
pub const FORMAT_VERSION: i64 = 1;

/// Serializes the database.
pub fn to_json(db: &Database) -> Json {
    let claims = db
        .claims
        .iter()
        .map(|claim| {
            Json::obj([
                ("id", Json::s(claim.id.clone())),
                (
                    "owners",
                    Json::Arr(claim.owners.iter().map(|o| Json::s(o.clone())).collect()),
                ),
                (
                    "members",
                    Json::Arr(claim.members.iter().map(|m| Json::s(m.clone())).collect()),
                ),
                ("dimension", Json::s(claim.region.dimension.clone())),
                ("min", ints(&claim.region.min)),
                ("max", ints(&claim.region.max)),
                ("marker", ints(&claim.marker)),
            ])
        })
        .collect();
    let names = db
        .names
        .iter()
        .map(|(uuid, name)| (uuid.clone(), Json::s(name.clone())))
        .collect();
    Json::obj([
        ("version", Json::i(FORMAT_VERSION)),
        ("claims", Json::Arr(claims)),
        ("names", Json::Obj(names)),
    ])
}

fn ints(values: &[i32; 3]) -> Json {
    Json::Arr(values.iter().map(|v| Json::i(*v as i64)).collect())
}

fn ints_of(value: &Json, key: &str) -> Result<[i32; 3], String> {
    let arr = value
        .get(key)
        .and_then(|v| v.as_arr())
        .ok_or_else(|| format!("claim needs '{}'", key))?;
    let mut out = [0i32; 3];
    for (axis, item) in arr.iter().enumerate().take(3) {
        out[axis] = item.as_int().ok_or("coordinates must be integers")? as i32;
    }
    Ok(out)
}

fn strings(value: &Json, key: &str) -> Result<Vec<String>, String> {
    let arr = value
        .get(key)
        .and_then(|v| v.as_arr())
        .ok_or_else(|| format!("claim needs '{}'", key))?;
    arr.iter()
        .map(|item| {
            item.as_str()
                .map(str::to_owned)
                .ok_or_else(|| "lists must hold strings".to_owned())
        })
        .collect()
}

/// Parses the database JSON.
pub fn from_json(value: &Json) -> Result<Database, String> {
    let version = value
        .get("version")
        .and_then(|v| v.as_int())
        .ok_or("missing 'version'")?;
    if version != FORMAT_VERSION {
        return Err(format!(
            "unsupported format version {} (this build writes {})",
            version, FORMAT_VERSION
        ));
    }
    let mut db = Database::default();
    if let Some(claims) = value.get("claims") {
        for claim in claims.as_arr().ok_or("'claims' must be an array")? {
            let id = claim
                .get("id")
                .and_then(|v| v.as_str())
                .ok_or("claim needs 'id'")?
                .to_owned();
            let dimension = claim
                .get("dimension")
                .and_then(|v| v.as_str())
                .ok_or("claim needs 'dimension'")?
                .to_owned();
            let owners = strings(claim, "owners")?;
            let members = strings(claim, "members")?;
            let min = ints_of(claim, "min")?;
            let max = ints_of(claim, "max")?;
            let marker = ints_of(claim, "marker")?;
            if owners.is_empty() {
                return Err(format!("claim '{}': no owners", id));
            }
            db.claims.push(Claim {
                id,
                owners,
                members,
                region: Region { dimension, min, max },
                marker,
            });
        }
    }
    if let Some(names) = value.get("names") {
        for (uuid, name) in names.as_obj().ok_or("'names' must be an object")? {
            if let Some(name) = name.as_str() {
                db.names.insert(uuid.clone(), name.to_owned());
            }
        }
    }
    Ok(db)
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::core::model::Region;

    #[test]
    fn round_trips_a_database() {
        let mut db = Database::default();
        db.claims.push(Claim {
            id: "aaa".to_owned(),
            owners: vec!["u1".to_owned()],
            members: vec!["u2".to_owned(), "u3".to_owned()],
            region: Region {
                dimension: "minecraft:overworld".to_owned(),
                min: [-15, -15, -15],
                max: [15, 15, 15],
            },
            marker: [0, 0, 0],
        });
        db.set_name("u1", "Steve");
        db.set_name("u2", "Alex");
        let text = to_json(&db).to_string_compact();
        let db2 = from_json(&crate::core::json::parse(&text).unwrap()).unwrap();
        assert_eq!(db, db2);
    }

    #[test]
    fn refuses_unknown_versions_and_ownerless_claims() {
        let bad = crate::core::json::parse("{\"version\": 9}").unwrap();
        assert!(from_json(&bad).is_err());
        let bad = crate::core::json::parse(
            "{\"version\":1,\"claims\":[{\"id\":\"a\",\"owners\":[],\"members\":[],\"dimension\":\"d\",\"min\":[0,0,0],\"max\":[1,1,1],\"marker\":[0,0,0]}]}",
        )
        .unwrap();
        assert!(from_json(&bad).is_err());
    }

    #[test]
    fn empty_document_is_a_fresh_database() {
        let text = "{\"version\":1}";
        let db = from_json(&crate::core::json::parse(text).unwrap()).unwrap();
        assert_eq!(db, Database::default());
    }
}
