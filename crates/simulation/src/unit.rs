use crate::{Id, UnitRace, UnitStats};

pub struct Unit {
    pub name: String,
    pub class: UnitClass,
    pub race: Id<UnitRace>,
    pub level: u8,
    pub experience: u8,
    pub current_health: u8,
    pub stats: UnitStats,
}

pub enum UnitClass {
    Normie,
    Monster,
}
