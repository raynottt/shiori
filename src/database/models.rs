use super::ids::{CollectionId, GameId, ModId, TagId, UtcTimestamp};

#[derive(Clone, Debug, Eq, PartialEq)]
pub struct Game {
    pub id: GameId,
    pub name: String,
    pub slug: String,
    pub description: Option<String>,
    pub created_at: UtcTimestamp,
    pub updated_at: UtcTimestamp,
}

#[derive(Clone, Debug, Eq, PartialEq)]
pub struct GameSummary {
    pub id: GameId,
    pub name: String,
    pub slug: String,
    pub updated_at: UtcTimestamp,
}

#[derive(Clone, Debug, Eq, PartialEq)]
pub struct NewGame {
    pub name: String,
    pub slug: String,
    pub description: Option<String>,
}

#[derive(Clone, Debug, Eq, PartialEq)]
pub struct GameUpdate {
    pub name: String,
    pub slug: String,
    pub description: Option<String>,
}

#[derive(Clone, Debug, Eq, PartialEq)]
pub struct Collection {
    pub id: CollectionId,
    pub game_id: GameId,
    pub name: String,
    pub description: Option<String>,
    pub sort_order: i64,
    pub created_at: UtcTimestamp,
    pub updated_at: UtcTimestamp,
}

#[derive(Clone, Debug, Eq, PartialEq)]
pub struct CollectionSummary {
    pub id: CollectionId,
    pub game_id: GameId,
    pub name: String,
    pub sort_order: i64,
    pub updated_at: UtcTimestamp,
}

#[derive(Clone, Debug, Eq, PartialEq)]
pub struct NewCollection {
    pub game_id: GameId,
    pub name: String,
    pub description: Option<String>,
    pub sort_order: i64,
}

#[derive(Clone, Debug, Eq, PartialEq)]
pub struct CollectionUpdate {
    pub name: String,
    pub description: Option<String>,
    pub sort_order: i64,
}

#[derive(Clone, Debug, Eq, PartialEq)]
pub struct ModRecord {
    pub id: ModId,
    pub game_id: GameId,
    pub name: String,
    pub description: Option<String>,
    pub source_url: Option<String>,
    pub source_name: Option<String>,
    pub version: Option<String>,
    pub author: Option<String>,
    pub created_at: UtcTimestamp,
    pub updated_at: UtcTimestamp,
}

#[derive(Clone, Debug, Eq, PartialEq)]
pub struct ModSummary {
    pub id: ModId,
    pub game_id: GameId,
    pub name: String,
    pub version: Option<String>,
    pub author: Option<String>,
    pub updated_at: UtcTimestamp,
}

#[derive(Clone, Debug, Eq, PartialEq)]
pub struct NewMod {
    pub game_id: GameId,
    pub name: String,
    pub description: Option<String>,
    pub source_url: Option<String>,
    pub source_name: Option<String>,
    pub version: Option<String>,
    pub author: Option<String>,
}

#[derive(Clone, Debug, Eq, PartialEq)]
pub struct ModUpdate {
    pub name: String,
    pub description: Option<String>,
    pub source_url: Option<String>,
    pub source_name: Option<String>,
    pub version: Option<String>,
    pub author: Option<String>,
}

#[derive(Clone, Debug, Eq, PartialEq)]
pub struct CollectionMembership {
    pub collection_id: CollectionId,
    pub mod_id: ModId,
    pub sort_order: i64,
    pub added_at: UtcTimestamp,
}

#[derive(Clone, Debug, Eq, PartialEq)]
pub struct Tag {
    pub id: TagId,
    pub name: String,
    pub normalized: String,
    pub created_at: UtcTimestamp,
}

#[derive(Clone, Debug, Eq, PartialEq)]
pub struct Setting {
    pub key: String,
    pub value_json: String,
    pub updated_at: UtcTimestamp,
}
