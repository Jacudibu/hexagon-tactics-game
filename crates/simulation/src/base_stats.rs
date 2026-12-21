use crate::UnitStats;
use serde::{Deserialize, Serialize};

/// Standalone stats and modifiers for items, classes, status effects and other things.
/// Will be tallied up into [crate::UnitStats].
#[derive(Debug, Copy, Clone, Default, PartialEq, Eq, Serialize, Deserialize)]
pub struct BaseStats {
    pub health: i32,
    pub mana: i32,
    pub movement: i8,
    pub jump: i8,
    pub strength: i32,
    pub speed: i32,
}

impl std::ops::AddAssign for BaseStats {
    fn add_assign(&mut self, rhs: Self) {
        self.health += rhs.health;
        self.mana += rhs.mana;
        self.movement += rhs.movement;
        self.jump += rhs.jump;
        self.strength += rhs.strength;
        self.speed += rhs.speed;
    }
}

impl std::ops::Add for BaseStats {
    type Output = Self;

    fn add(mut self, rhs: Self) -> Self {
        self += rhs;
        self
    }
}

impl From<BaseStats> for UnitStats {
    fn from(val: BaseStats) -> UnitStats {
        UnitStats {
            max_health: BaseStats::clamp_u32(val.health),
            max_mana: BaseStats::clamp_u32(val.mana),
            movement: BaseStats::clamp_u8(val.movement),
            jump: BaseStats::clamp_u8(val.jump),
            strength: BaseStats::clamp_u32(val.strength),
            speed: BaseStats::clamp_u32(val.speed),
        }
    }
}

impl BaseStats {
    fn clamp_u8(value: i8) -> u8 {
        if value < 0 { 0 } else { value as u8 }
    }

    fn clamp_u32(value: i32) -> u32 {
        if value < 0 { 0 } else { value as u32 }
    }
}

#[cfg(feature = "test_helpers")]
pub mod test_helpers {
    use super::BaseStats;

    impl BaseStats {
        /// Create mock UnitStats with sensible defaults.
        /// Use `.with_<attribute>` methods to set specific values for tests.
        pub fn create_mock() -> Self {
            BaseStats {
                health: 10,
                mana: 10,
                movement: 3,
                jump: 4,
                strength: 2,
                speed: 50,
            }
        }

        pub fn with_health(mut self, health: i32) -> Self {
            self.health = health;
            self
        }

        pub fn with_movement(mut self, movement: i8) -> Self {
            self.movement = movement;
            self
        }

        pub fn with_jump(mut self, jump: i8) -> Self {
            self.jump = jump;
            self
        }
    }
}
