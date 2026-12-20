/// The team a unit in a battle belongs to. Units of the same team are allies, everyone else is an enemy.
///
/// For now there are exactly two teams: the player's squad and the enemies.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash)]
#[cfg_attr(feature = "bevy", derive(bevy_ecs::component::Component))]
pub enum TeamId {
    /// The player's squad.
    Player,
    /// The monsters the squad fights.
    Enemy,
}

/// Who controls the units of a team.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash)]
pub enum TeamOwner {
    Player,
    Ai,
}

impl TeamId {
    /// Who controls the units of this team.
    #[must_use]
    pub const fn owner(self) -> TeamOwner {
        match self {
            Self::Player => TeamOwner::Player,
            Self::Enemy => TeamOwner::Ai,
        }
    }

    /// Whether units of this team and of `other` are allies.
    #[must_use]
    pub fn is_ally_of(self, other: Self) -> bool {
        self == other
    }

    /// Whether units of this team and of `other` are enemies: everyone outside a team is an enemy.
    #[must_use]
    pub fn is_enemy_of(self, other: Self) -> bool {
        !self.is_ally_of(other)
    }
}

#[cfg(test)]
mod tests {
    use super::{TeamId, TeamOwner};

    #[test]
    fn players_team_is_owned_by_the_player() {
        assert_eq!(TeamOwner::Player, TeamId::Player.owner());
    }

    #[test]
    fn enemy_team_is_owned_by_the_ai() {
        assert_eq!(TeamOwner::Ai, TeamId::Enemy.owner());
    }

    #[test]
    fn a_team_is_allied_with_itself() {
        for team in [TeamId::Player, TeamId::Enemy] {
            assert!(team.is_ally_of(team), "{team:?}");
            assert!(!team.is_enemy_of(team), "{team:?}");
        }
    }

    #[test]
    fn different_teams_are_enemies() {
        assert!(TeamId::Player.is_enemy_of(TeamId::Enemy));
        assert!(TeamId::Enemy.is_enemy_of(TeamId::Player));
        assert!(!TeamId::Player.is_ally_of(TeamId::Enemy));
    }
}
