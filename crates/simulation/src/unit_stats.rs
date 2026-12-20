use serde::{Deserialize, Serialize};

/// Calculated stats for Units, the sum of all the [crate::BaseStats] that affect them.
/// Serves as a cache for the calculation result, as it probably won't change *that* often.
#[derive(Debug, Serialize, Deserialize, Clone, PartialEq)]
pub struct UnitStats {
    /// The maximum health of this unit.
    /// The current amount is tracked on the unit itself and may never be above the maximum.
    pub max_health: u32,

    /// The maximum mana of this unit.
    /// The current amount is tracked on the unit itself and may never be above the maximum.
    pub max_mana: u32,

    /// The number of tiles the unit can travel per move command.
    pub movement: u8,

    /// How high the unit may jump, and how far it may fall without taking damage.
    pub jump: u8,

    /// Raw strength of the character, mostly used for physical damage.
    pub strength: u32,

    /// Mostly determines turn order
    pub speed: u32,
    // ...and other stats later on
}

#[cfg(feature = "test_helpers")]
pub mod test_helpers {
    use crate::unit_stats::UnitStats;

    impl UnitStats {
        /// Create mock UnitStats with sensible defaults.
        /// Use `.with_<attribute>` methods to set specific values for tests.
        pub fn create_mock() -> Self {
            UnitStats {
                max_health: 10,
                max_mana: 10,
                movement: 3,
                jump: 4,
                strength: 2,
                speed: 50,
            }
        }

        pub fn with_health(mut self, health: u32) -> Self {
            self.max_health = health;
            self
        }

        pub fn with_movement(mut self, movement: u8) -> Self {
            self.movement = movement;
            self
        }

        pub fn with_jump(mut self, jump: u8) -> Self {
            self.jump = jump;
            self
        }
    }
}
