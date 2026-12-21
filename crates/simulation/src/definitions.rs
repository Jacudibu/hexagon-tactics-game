use crate::{BaseStats, Id, StatGrowth, Threat};
use hexx::Hex;
use serde::{Deserialize, Serialize};
use std::collections::HashMap;

/// All definitions of one kind, such as every [TileSurfaceData], keyed by their [Id].
///
/// Definitions describe what things do in the game rules. They are read from the data files,
/// which also describe visuals. The visuals are not part of the rules and stay with the client.
#[derive(Debug)]
pub struct Definitions<T> {
    items: HashMap<Id<T>, T>,
}

impl<T> Default for Definitions<T> {
    fn default() -> Self {
        Self {
            items: HashMap::new(),
        }
    }
}

impl<T> Definitions<T> {
    #[must_use]
    pub fn get(&self, id: Id<T>) -> Option<&T> {
        self.items.get(&id)
    }

    pub fn insert(&mut self, id: Id<T>, definition: T) {
        self.items.insert(id, definition);
    }

    pub fn iter(&self) -> impl Iterator<Item = (Id<T>, &T)> {
        self.items.iter().map(|(id, definition)| (*id, definition))
    }
}

impl<T> FromIterator<(Id<T>, T)> for Definitions<T> {
    fn from_iter<I: IntoIterator<Item = (Id<T>, T)>>(iter: I) -> Self {
        Self {
            items: iter.into_iter().collect(),
        }
    }
}

/// The surface of a map tile, such as grass or stone.
#[derive(Debug, PartialEq)]
pub struct TileSurfaceData {
    pub name: String,
    pub description: String,
}

/// A fluid which may cover a map tile, such as water or lava.
#[derive(Debug, PartialEq)]
pub struct FluidData {
    pub name: String,
    pub description: String,
}

/// The race of a humanoid unit.
#[derive(Debug, PartialEq)]
pub struct UnitRace {
    pub name: String,
    pub description: String,
    pub base_stats: BaseStats,
    /// How much units of this race grow with each level, added to their class's growth.
    pub growth: StatGrowth,
    /// Names given to units of this race.
    pub names: Vec<String>,
}

/// The class of a humanoid unit, such as archer or knight.
#[derive(Debug, PartialEq)]
pub struct UnitClass {
    pub name: String,
    pub description: String,
    pub base_stats: BaseStats,
    /// How much units of this class grow with each level, added to their race's growth.
    pub growth: StatGrowth,
    /// The weapon every unit of this class starts with.
    pub starting_weapon: Id<Weapon>,
    /// Skills units of this class start with, in addition to their weapon's basic attack.
    pub starting_skills: Vec<Id<Skill>>,
}

/// A monster, such as a slime. Monsters have neither a class nor a race, and no weapon.
#[derive(Debug, PartialEq)]
pub struct Monster {
    pub name: String,
    pub description: String,
    pub base_stats: BaseStats,
    pub base_attack: u32,
    pub skills: Vec<Id<Skill>>,
    /// How much the monster grows with each level.
    pub growth: StatGrowth,
    /// How much of a battle's threat budget the monster costs, depending on its level.
    pub threat: Threat,
}

/// Something a unit can do in battle, such as an attack.
#[derive(Debug, PartialEq)]
pub struct Skill {
    pub name: String,
    pub description: String,
    pub ap_cost: u8,
    /// The closest distance in tiles at which the skill can target something.
    pub min_range: u8,
    /// The farthest distance in tiles at which the skill can target something.
    pub max_range: u8,
    /// Whether the skill can target units of another team than the caster's.
    pub can_target_enemies: bool,
    /// Whether the skill can target other units of the caster's team. The caster itself is not covered.
    pub can_target_allies: bool,
    /// Whether the skill can target the caster itself. A [TargetShape::Tile] skill targeting the caster
    /// needs a `min_range` of 0, too.
    pub can_target_self: bool,
    /// Which tiles around the target tile the skill covers.
    pub target_shape: TargetShape,
    /// What the skill does to every unit it hits, in this order.
    pub effects: Vec<SkillEffect>,
}

impl Skill {
    /// How much of the caster's attack damage the skill deals, in percent: the sum of its
    /// [SkillEffect::Damage] effects, or `None` if it deals no damage.
    #[must_use]
    pub fn damage_percent(&self) -> Option<u16> {
        self.effects
            .iter()
            .filter_map(|effect| match effect {
                SkillEffect::Damage { percent } => Some(*percent),
                SkillEffect::ApplyStatusEffect { .. } => None,
            })
            .reduce(u16::saturating_add)
    }

    /// The status effects the skill applies to every unit it hits, with their durations.
    pub fn applied_status_effects(
        &self,
    ) -> impl Iterator<Item = (Id<StatusEffect>, Option<u8>)> + '_ {
        self.effects.iter().filter_map(|effect| match effect {
            SkillEffect::Damage { .. } => None,
            SkillEffect::ApplyStatusEffect {
                status_effect,
                duration,
            } => Some((*status_effect, *duration)),
        })
    }
}

/// Something a [Skill] does to a unit it hits.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum SkillEffect {
    /// Deals `percent` of the caster's attack damage.
    Damage { percent: u16 },
    /// Applies a status effect for `duration` turns of the unit hit, or for the rest of the battle if
    /// `None`. See [StatusEffect] for how long it lasts otherwise.
    ApplyStatusEffect {
        status_effect: Id<StatusEffect>,
        duration: Option<u8>,
    },
}

/// Changes a unit's stats or damage for a while, such as a prep skill's bonus. Status effects can be
/// positive or negative.
///
/// A status effect has charges. A [Condition] it is consumed by removes one charge, a condition it is
/// broken by removes all of them, and it ends without charges.
#[derive(Debug, Clone, PartialEq)]
pub struct StatusEffect {
    pub name: String,
    pub description: String,
    pub modifiers: Modifiers,
    /// How many charges the status effect starts with.
    pub charges: u8,
    /// What removes one charge.
    pub consumed_by: Vec<Condition>,
    /// What removes all charges.
    pub broken_by: Vec<Condition>,
}

/// How a status effect changes a unit's stats and the damage it deals.
///
/// Flat modifiers are added to the unit's stats first, then percentage modifiers are applied. See the
/// battle's status effects for the rounding.
#[derive(Debug, Clone, Copy, Default, PartialEq, Eq, Serialize, Deserialize)]
#[serde(default)]
pub struct Modifiers {
    /// Added to the unit's stats.
    pub flat: BaseStats,
    /// Applied to the unit's stats, in percent: 20 raises a stat by 20 %.
    pub percent: BaseStats,
    /// Applied to the damage the unit deals, in percent: 150 raises it by 150 %.
    pub damage_percent: i32,
}

/// Something happening to a unit in battle, which can consume or break its status effects.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash, Serialize, Deserialize)]
pub enum Condition {
    /// The unit moves.
    Move,
    /// The unit loses health to a skill.
    TakingDamage,
    /// The unit deals damage with a skill.
    DealingDamage,
}

/// Which tiles a skill covers around the tile it is used on.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize)]
pub enum TargetShape {
    /// Only the target tile, which must hold a unit the skill can target.
    Tile,
    /// Every tile within `radius` steps of the target tile, which may be empty.
    ///
    /// Damage falls off by `falloff_percent` percentage points for each step between a unit hit and the
    /// target tile. A negative falloff increases the damage towards the edge.
    Circle { radius: u8, falloff_percent: i8 },
}

impl TargetShape {
    /// Every tile the shape covers around `center`, whether it is on a map or not: the center first, then
    /// the tiles farther out.
    #[must_use]
    pub fn covered_tiles(self, center: Hex) -> Vec<Hex> {
        let radius = match self {
            Self::Tile => 0,
            Self::Circle { radius, .. } => u32::from(radius),
        };
        let mut tiles: Vec<Hex> = center.range(radius).collect();
        tiles.sort_by_key(|hex| (center.unsigned_distance_to(*hex), hex.x, hex.y));
        tiles
    }
}

/// A weapon wielded by a humanoid unit.
#[derive(Debug, PartialEq)]
pub struct Weapon {
    pub name: String,
    pub description: String,
    pub base_stats: BaseStats,
    pub base_attack: u32,
    /// The basic attack skill wielding this weapon grants.
    pub basic_attack: Id<Skill>,
}
