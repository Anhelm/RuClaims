//! The claim database: regions, owners, members, markers. Pure data — no host
//! types — so everything is unit-testable without the game.

use std::collections::BTreeMap;

/// Why a mutation was refused; the text goes straight to command feedback.
pub type Refused = String;

/// An inclusive axis-aligned box in one dimension.
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct Region {
    /// The dimension's identifier (`minecraft:overworld`).
    pub dimension: String,
    /// The smallest corner, inclusive.
    pub min: [i32; 3],
    /// The largest corner, inclusive.
    pub max: [i32; 3],
}

impl Region {
    /// The box of `half_x`/`half_y`/`half_z` blocks to each side of `center`
    /// (a half extent of 15 gives a 31-wide span).
    pub fn around(
        dimension: &str,
        center: [i32; 3],
        half_x: i32,
        half_y: i32,
        half_z: i32,
    ) -> Region {
        let half = |value: i32, span: i32| (value - span.max(0), value + span.max(0));
        let (min_x, max_x) = half(center[0], half_x);
        let (min_y, max_y) = half(center[1], half_y);
        let (min_z, max_z) = half(center[2], half_z);
        Region {
            dimension: dimension.to_owned(),
            min: [min_x, min_y, min_z],
            max: [max_x, max_y, max_z],
        }
    }

    /// The span along each axis (max - min + 1).
    pub fn size(&self) -> [i32; 3] {
        [
            self.max[0] - self.min[0] + 1,
            self.max[1] - self.min[1] + 1,
            self.max[2] - self.min[2] + 1,
        ]
    }

    /// Whether the block position lies inside.
    pub fn contains(&self, dimension: &str, pos: [i32; 3]) -> bool {
        self.dimension == dimension
            && (self.min[0]..=self.max[0]).contains(&pos[0])
            && (self.min[1]..=self.max[1]).contains(&pos[1])
            && (self.min[2]..=self.max[2]).contains(&pos[2])
    }

    /// Whether the two regions share any block.
    pub fn overlaps(&self, other: &Region) -> bool {
        self.dimension == other.dimension
            && (0..3).all(|axis| self.min[axis] <= other.max[axis] && other.min[axis] <= self.max[axis])
    }
}

/// One claimed territory.
#[derive(Clone, Debug, PartialEq)]
pub struct Claim {
    /// Short display id (hex).
    pub id: String,
    /// Owners (co-owners); the first is the creator.
    pub owners: Vec<String>,
    /// Members allowed to build.
    pub members: Vec<String>,
    pub region: Region,
    /// The marker block's position; breaking it by an owner deletes the claim.
    pub marker: [i32; 3],
}

impl Claim {
    /// Whether `uuid` is an owner (creator or co-owner).
    pub fn is_owner(&self, uuid: &str) -> bool {
        self.owners.iter().any(|o| o == uuid)
    }

    /// Whether `uuid` is a member.
    pub fn is_member(&self, uuid: &str) -> bool {
        self.members.iter().any(|m| m == uuid)
    }

    /// Whether `uuid` may build here (owner or member).
    pub fn may_build(&self, uuid: &str) -> bool {
        self.is_owner(uuid) || self.is_member(uuid)
    }
}

/// The whole claim state of one server.
#[derive(Clone, Debug, Default, PartialEq)]
pub struct Database {
    pub claims: Vec<Claim>,
    /// Last known account names, for display.
    pub names: BTreeMap<String, String>,
}

/// Whether a name is a valid display name input (members' storage is by UUID).
pub fn valid_name(name: &str) -> bool {
    !name.trim().is_empty() && name.trim().len() <= 16
}

impl Database {
    /// Records a player's name.
    pub fn set_name(&mut self, uuid: &str, name: &str) {
        self.names.insert(uuid.to_owned(), name.to_owned());
    }

    /// A readable name for a UUID (the uuid itself when unknown).
    pub fn name_of(&self, uuid: &str) -> String {
        self.names.get(uuid).cloned().unwrap_or_else(|| uuid.to_owned())
    }

    /// The claim containing the position, if any.
    pub fn claim_at(&self, dimension: &str, pos: [i32; 3]) -> Option<&Claim> {
        self.claims.iter().find(|c| c.region.contains(dimension, pos))
    }

    /// The claim whose marker sits at the position.
    pub fn claim_by_marker(&self, dimension: &str, pos: [i32; 3]) -> Option<usize> {
        self.claims
            .iter()
            .position(|c| c.region.dimension == dimension && c.marker == pos)
    }

    /// The first claim overlapping the region.
    pub fn claim_overlapping(&self, region: &Region) -> Option<&Claim> {
        self.claims.iter().find(|c| c.region.overlaps(region))
    }

    /// Adds a claim; refuses an overlap. Returns the claim's id.
    pub fn claim_add(&mut self, claim: Claim) -> Result<String, Refused> {
        if self.claim_overlapping(&claim.region).is_some() {
            return Err("this place is already claimed".to_owned());
        }
        let id = claim.id.clone();
        self.claims.push(claim);
        Ok(id)
    }

    /// Removes the claim at `index`.
    pub fn claim_remove(&mut self, index: usize) -> Option<Claim> {
        if index >= self.claims.len() {
            return None;
        }
        Some(self.claims.remove(index))
    }

    /// The claims a player owns (creator or co-owner).
    pub fn claims_of(&self, uuid: &str) -> Vec<&Claim> {
        self.claims.iter().filter(|c| c.is_owner(uuid)).collect()
    }

    /// The index of the claim containing `at` whose owner is `uuid`.
    pub fn own_claim_at(&self, uuid: &str, dimension: &str, at: [i32; 3]) -> Option<usize> {
        self.claims
            .iter()
            .position(|c| c.region.contains(dimension, at) && c.is_owner(uuid))
    }

    /// Adds a member to the claim at `index`.
    pub fn member_add(&mut self, index: usize, uuid: &str) -> Result<String, Refused> {
        let claim = self.claims.get_mut(index).ok_or("no such claim")?;
        if claim.is_owner(uuid) {
            return Err(format!("'{}' is already an owner here", uuid));
        }
        if claim.is_member(uuid) {
            return Err(format!("'{}' is already a member here", uuid));
        }
        claim.members.push(uuid.to_owned());
        Ok(format!("'{}' added to the claim", uuid))
    }

    /// Removes a member or a co-owner (never the creator, `owners[0]`).
    pub fn member_remove(&mut self, index: usize, uuid: &str) -> Result<String, Refused> {
        let claim = self.claims.get_mut(index).ok_or("no such claim")?;
        if claim.owners.first().map(|o| o == uuid).unwrap_or(false) {
            return Err("the claim's creator cannot be removed here".to_owned());
        }
        let before = (claim.owners.len(), claim.members.len());
        claim.owners.retain(|o| o != uuid);
        claim.members.retain(|m| m != uuid);
        if (claim.owners.len(), claim.members.len()) == before {
            return Err(format!("'{}' is not in this claim", uuid));
        }
        Ok(format!("'{}' removed from the claim", uuid))
    }

    /// Promotes a player to co-owner (moving them out of members).
    pub fn owner_add(&mut self, index: usize, uuid: &str) -> Result<String, Refused> {
        let claim = self.claims.get_mut(index).ok_or("no such claim")?;
        if claim.is_owner(uuid) {
            return Err(format!("'{}' is already an owner here", uuid));
        }
        claim.members.retain(|m| m != uuid);
        claim.owners.push(uuid.to_owned());
        Ok(format!("'{}' is now a co-owner here", uuid))
    }
}

/// A short claim id from `now` and a counter (hex).
pub fn claim_id(now: i64, counter: u64) -> String {
    format!("{:x}", now.wrapping_mul(31).wrapping_add(counter as i64))
        .chars()
        .take(6)
        .collect()
}

#[cfg(test)]
mod tests {
    use super::*;

    fn region(dimension: &str, center: [i32; 3]) -> Region {
        Region::around(dimension, center, 15, 15, 15)
    }

    fn claim(id: &str, dimension: &str, center: [i32; 3], owner: &str) -> Claim {
        Claim {
            id: id.to_owned(),
            owners: vec![owner.to_owned()],
            members: vec![],
            region: region(dimension, center),
            marker: center,
        }
    }

    #[test]
    fn regions_contain_and_overlap() {
        let r = region("minecraft:overworld", [25, 0, 25]);
        assert_eq!(r.size(), [31, 31, 31]);
        assert!(r.contains("minecraft:overworld", [25, 0, 25]));
        assert!(r.contains("minecraft:overworld", [10, -15, 40]));
        assert!(!r.contains("minecraft:overworld", [9, 0, 25]));
        assert!(!r.contains("minecraft:the_nether", [25, 0, 25]));
        // Half a world apart: no overlap.
        assert!(!r.overlaps(&region("minecraft:overworld", [100, 0, 100])));
        // Touching edges overlap.
        assert!(r.overlaps(&region("minecraft:overworld", [55, 0, 25])));
        assert!(r.overlaps(&region("minecraft:the_nether", [25, 0, 25])) == false);
    }

    #[test]
    fn claims_add_refuses_overlaps() {
        let mut db = Database::default();
        db.claim_add(claim("aaa", "minecraft:overworld", [0, 0, 0], "u1")).unwrap();
        assert!(db.claim_at("minecraft:overworld", [5, 0, 5]).is_some());
        assert!(db.claim_add(claim("bbb", "minecraft:overworld", [10, 0, 10], "u2")).is_err());
        assert!(db.claim_add(claim("bbb", "minecraft:the_nether", [10, 0, 10], "u2")).is_ok());
        assert_eq!(db.claims.len(), 2);
    }

    #[test]
    fn membership_lifecycle() {
        let mut db = Database::default();
        db.claim_add(claim("aaa", "minecraft:overworld", [0, 0, 0], "u1")).unwrap();
        let index = 0;
        assert!(db.claims[index].may_build("u1"));
        assert!(!db.claims[index].may_build("u2"));
        db.member_add(index, "u2").unwrap();
        assert!(db.claims[index].may_build("u2"));
        assert!(db.member_add(index, "u2").is_err());
        db.owner_add(index, "u2").unwrap();
        assert!(db.claims[index].is_owner("u2"));
        assert!(!db.claims[index].is_member("u2"));
        // The creator cannot be removed.
        assert!(db.member_remove(index, "u1").is_err());
        db.member_remove(index, "u2").unwrap();
        assert!(!db.claims[index].may_build("u2"));
    }

    #[test]
    fn markers_own_and_remove_claims() {
        let mut db = Database::default();
        db.claim_add(claim("aaa", "minecraft:overworld", [0, 0, 0], "u1")).unwrap();
        assert_eq!(db.claim_by_marker("minecraft:overworld", [0, 0, 0]), Some(0));
        assert_eq!(db.claim_by_marker("minecraft:overworld", [1, 0, 0]), None);
        // Only the owner finds their own claim here.
        assert_eq!(db.own_claim_at("u1", "minecraft:overworld", [3, 0, 3]), Some(0));
        assert_eq!(db.own_claim_at("u2", "minecraft:overworld", [3, 0, 3]), None);
        db.claim_remove(0).unwrap();
        assert!(db.claims.is_empty());
    }

    #[test]
    fn names_round_trip() {
        let mut db = Database::default();
        db.set_name("u1", "Steve");
        assert_eq!(db.name_of("u1"), "Steve");
        assert_eq!(db.name_of("u9"), "u9");
    }

    #[test]
    fn ids_are_short() {
        let id = claim_id(1_767_000_000, 7);
        assert!(id.len() <= 6 && !id.is_empty());
    }
}
