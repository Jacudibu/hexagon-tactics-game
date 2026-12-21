use crate::{
    Battle, BattleOutcome, BattleStartError, EXPERIENCE_PER_THREAT, EnemyDefinitions,
    ExperienceGain, GameMap, Random, SeededRandom, StatGrowth, Unit, UnitDefinitions,
    UnitGenerationError, UnitKind, generate_unit, threat_budget,
};
use std::fmt::{Display, Formatter};

/// How many units an offer holds.
pub const OFFER_SIZE: usize = 3;

/// How many units the squad holds once it has been picked at the start of a run.
pub const STARTING_SQUAD_SIZE: usize = 3;

/// One Expedition, from assembling the squad onwards.
///
/// 1. The starting squad is picked from offers, one unit at a time, see [Run::pick]
/// 2. [Run::start_battle] starts a battle with the squad, against enemies generated for a threat budget that
///    grows with every battle, see [Run::threat_budget]
/// 3. After a victory, [Run::reward_victory] gives every squad unit experience for the defeated enemies,
///    which may level it up, and
///    offers units again: the player picks one of them, which joins the squad, or skips the reward, see
///    [Run::skip_reward]. Then the next battle can start.
///
/// A battle works on copies of the squad's units, so whatever happens to them in battle, the squad comes
/// back to the run unchanged: fully healed, without status effects, and alive. Only the experience and
/// levels gained from a victory stay with the squad.
///
/// Every random decision of the run is drawn from its [SeededRandom],
/// so a run started with the same seed plays out the same way.
#[derive(Debug)]
#[cfg_attr(feature = "bevy", derive(bevy_ecs::resource::Resource))]
pub struct Run {
    seed: u64,
    random: SeededRandom,
    squad: Vec<Unit>,
    stage: Stage,
    /// How many battles the run has started.
    battles_started: u32,
}

/// Where a [Run] stands, with what is offered there.
#[derive(Debug, Clone, PartialEq)]
enum Stage {
    StartingSquad { offer: Vec<Unit> },
    ReadyForBattle,
    InBattle,
    Reward { offer: Vec<Unit> },
}

/// Where a [Run] stands.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum RunStage {
    /// The starting squad is being picked, one unit at a time, until it holds [STARTING_SQUAD_SIZE] units.
    StartingSquad,
    /// The squad is ready for the next battle.
    ReadyForBattle,
    /// A battle started from the run is going on.
    InBattle,
    /// A battle was won: the player may pick one offered unit, or skip the reward.
    Reward,
}

impl Run {
    /// Starts a run with an empty squad and a first offer.
    pub fn start(seed: u64, definitions: UnitDefinitions) -> Result<Self, UnitGenerationError> {
        let mut random = SeededRandom::from_seed(seed);
        let offer = generate_offer(&mut random, definitions)?;

        Ok(Self {
            seed,
            random,
            squad: Vec::new(),
            stage: Stage::StartingSquad { offer },
            battles_started: 0,
        })
    }

    #[must_use]
    pub fn seed(&self) -> u64 {
        self.seed
    }

    /// The run's source of randomness, for everything that happens later in the run.
    pub fn random_mut(&mut self) -> &mut SeededRandom {
        &mut self.random
    }

    /// The threat budget of the run's next battle, or of the current one while it is going on: see
    /// [threat_budget].
    #[must_use]
    pub fn threat_budget(&self) -> u32 {
        let index = match self.stage {
            Stage::InBattle => self.battles_started.saturating_sub(1),
            _ => self.battles_started,
        };
        threat_budget(index)
    }

    #[must_use]
    pub fn squad(&self) -> &[Unit] {
        &self.squad
    }

    #[must_use]
    pub fn stage(&self) -> RunStage {
        match self.stage {
            Stage::StartingSquad { .. } => RunStage::StartingSquad,
            Stage::ReadyForBattle => RunStage::ReadyForBattle,
            Stage::InBattle => RunStage::InBattle,
            Stage::Reward { .. } => RunStage::Reward,
        }
    }

    /// The units the player can currently pick from, or `None` if nothing is offered.
    #[must_use]
    pub fn offer(&self) -> Option<&[Unit]> {
        match &self.stage {
            Stage::StartingSquad { offer } | Stage::Reward { offer } => Some(offer),
            Stage::ReadyForBattle | Stage::InBattle => None,
        }
    }

    /// Whether the starting squad has been picked. The squad may grow beyond it through rewards.
    #[must_use]
    pub fn is_starting_squad_complete(&self) -> bool {
        self.squad.len() >= STARTING_SQUAD_SIZE
    }

    /// Whether the next battle can start: the starting squad is complete, and no reward is waiting.
    #[must_use]
    pub fn can_start_battle(&self) -> bool {
        self.stage == Stage::ReadyForBattle
    }

    /// Adds the offered unit at `index` to the squad. A pick cannot be undone.
    ///
    /// While the starting squad is picked, the offer is replaced by new units until the squad holds
    /// [STARTING_SQUAD_SIZE] units. A reward is a single pick: nothing more is offered after it.
    ///
    /// Nothing changes if the pick fails.
    pub fn pick(&mut self, index: usize, definitions: UnitDefinitions) -> Result<(), PickError> {
        let offer_len = self.offer().ok_or(PickError::NoOffer)?.len();
        if index >= offer_len {
            return Err(PickError::NotOffered { index });
        }

        let next_stage = match self.stage {
            Stage::StartingSquad { .. } if self.squad.len() + 1 < STARTING_SQUAD_SIZE => {
                Stage::StartingSquad {
                    offer: generate_offer(&mut self.random, definitions)
                        .map_err(PickError::Generation)?,
                }
            }
            _ => Stage::ReadyForBattle,
        };

        let stage = std::mem::replace(&mut self.stage, next_stage);
        if let Stage::StartingSquad { mut offer } | Stage::Reward { mut offer } = stage {
            self.squad.push(offer.swap_remove(index));
        }
        Ok(())
    }

    /// Declines the reward offered after a victory: the squad stays as it is and nothing more is offered.
    ///
    /// Nothing changes if no reward is offered.
    pub fn skip_reward(&mut self) -> Result<(), SkipRewardError> {
        if self.stage() != RunStage::Reward {
            return Err(SkipRewardError);
        }
        self.stage = Stage::ReadyForBattle;
        Ok(())
    }

    /// Starts the next battle on `map` with the squad, drawing the spawn position set and the enemies
    /// from the run's randomness, see [Battle::start]. The enemies are generated for the
    /// [Run::threat_budget]. Every squad unit takes part, at full health and
    /// without status effects, units that died in an earlier battle included.
    ///
    /// Nothing changes if the battle cannot start, except that the run's randomness may have moved on.
    pub fn start_battle(
        &mut self,
        map: &GameMap,
        enemies: EnemyDefinitions,
    ) -> Result<Battle, StartBattleError> {
        if !self.can_start_battle() {
            return Err(StartBattleError::NotReady);
        }

        let battle = Battle::start(
            map,
            &self.squad,
            self.threat_budget(),
            enemies,
            &mut self.random,
        )
        .map_err(StartBattleError::Battle)?;
        self.stage = Stage::InBattle;
        self.battles_started = self.battles_started.saturating_add(1);
        Ok(battle)
    }

    /// Ends the battle the run started in victory. Every squad unit took part in it, see [Run::start_battle],
    /// and gains [EXPERIENCE_PER_THREAT] experience per point of threat of the defeated enemies (see
    /// [Battle::defeated_threat]), units that died included, see [Unit::gain_experience].
    /// A humanoid's stats grow by the sum of its class's and race's [StatGrowth]. Then [OFFER_SIZE] new
    /// random units are offered as a reward, see [Run::pick] and [Run::skip_reward].
    ///
    /// Returns the experience every squad unit gained, in squad order, with its level-ups.
    ///
    /// Nothing changes if the run is not in a battle, `battle` was not won, or the definitions are missing
    /// something.
    pub fn reward_victory(
        &mut self,
        battle: &Battle,
        definitions: UnitDefinitions,
    ) -> Result<Vec<ExperienceGain>, RewardError> {
        if self.stage != Stage::InBattle {
            return Err(RewardError::NotInBattle);
        }
        if battle.outcome() != Some(BattleOutcome::Victory) {
            return Err(RewardError::NotWon);
        }

        let growths = self
            .squad
            .iter()
            .enumerate()
            .map(|(index, unit)| growth(unit, definitions).ok_or(RewardError::NoGrowth { index }))
            .collect::<Result<Vec<_>, _>>()?;

        let experience = battle
            .defeated_threat()
            .saturating_mul(EXPERIENCE_PER_THREAT);
        let mut random = self.random.clone();
        let mut squad = self.squad.clone();
        let gains = squad
            .iter_mut()
            .zip(growths)
            .map(|(unit, growth)| unit.gain_experience(experience, growth, &mut random))
            .collect();
        let offer = generate_offer(&mut random, definitions).map_err(RewardError::Generation)?;

        self.random = random;
        self.squad = squad;
        self.stage = Stage::Reward { offer };
        Ok(gains)
    }
}

/// How much a squad unit grows with each level: its class's growth plus its race's. `None` if either is
/// not among the definitions, or the unit is a monster, which squads do not hold.
fn growth(unit: &Unit, definitions: UnitDefinitions) -> Option<StatGrowth> {
    match unit.kind {
        UnitKind::Humanoid { class, race, .. } => {
            let class = definitions.classes.get(class)?;
            let race = definitions.races.get(race)?;
            Some(class.growth + race.growth)
        }
        UnitKind::Monster(_) => None,
    }
}

/// Why a unit could not be picked.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum PickError {
    /// Nothing is offered.
    NoOffer,
    /// The offer has no unit at this index.
    NotOffered { index: usize },
    /// The next offer could not be generated.
    Generation(UnitGenerationError),
}

impl Display for PickError {
    fn fmt(&self, f: &mut Formatter<'_>) -> std::fmt::Result {
        match self {
            Self::NoOffer => write!(f, "no units are offered"),
            Self::NotOffered { index } => write!(f, "no unit is offered at index {index}"),
            Self::Generation(error) => write!(f, "the next offer could not be generated: {error}"),
        }
    }
}

impl std::error::Error for PickError {}

/// Why a reward could not be skipped: none is offered.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct SkipRewardError;

impl Display for SkipRewardError {
    fn fmt(&self, f: &mut Formatter<'_>) -> std::fmt::Result {
        write!(f, "no reward is offered")
    }
}

impl std::error::Error for SkipRewardError {}

/// Why the run could not start a battle.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum StartBattleError {
    /// The starting squad is not complete, a reward is waiting, or a battle is going on already.
    NotReady,
    /// The battle itself could not start.
    Battle(BattleStartError),
}

impl Display for StartBattleError {
    fn fmt(&self, f: &mut Formatter<'_>) -> std::fmt::Result {
        match self {
            Self::NotReady => write!(f, "the squad is not ready for a battle"),
            Self::Battle(error) => error.fmt(f),
        }
    }
}

impl std::error::Error for StartBattleError {}

/// Why a victory could not be rewarded.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum RewardError {
    /// The run has not started a battle, or has rewarded it already.
    NotInBattle,
    /// The battle is still going on, or was lost.
    NotWon,
    /// The squad unit at `index` has no known growth: its class or race is not among the definitions.
    NoGrowth { index: usize },
    /// The offer could not be generated.
    Generation(UnitGenerationError),
}

impl Display for RewardError {
    fn fmt(&self, f: &mut Formatter<'_>) -> std::fmt::Result {
        match self {
            Self::NotInBattle => write!(f, "the run is not in a battle"),
            Self::NotWon => write!(f, "the battle was not won"),
            Self::NoGrowth { index } => {
                write!(f, "the growth of squad unit {index} is not defined")
            }
            Self::Generation(error) => write!(f, "the offer could not be generated: {error}"),
        }
    }
}

impl std::error::Error for RewardError {}

/// Generates [OFFER_SIZE] random units.
///
/// Units are independent of each other, so an offer may contain the same class and race twice,
/// and its units may share names with each other or with the squad.
fn generate_offer(
    random: &mut impl Random,
    definitions: UnitDefinitions,
) -> Result<Vec<Unit>, UnitGenerationError> {
    (0..OFFER_SIZE)
        .map(|_| generate_unit(random, definitions))
        .collect()
}

#[cfg(test)]
mod tests {
    use super::{
        OFFER_SIZE, PickError, RewardError, Run, RunStage, STARTING_SQUAD_SIZE, SkipRewardError,
        StartBattleError, generate_offer,
    };
    use crate::encounter::test_fixtures::{SLIME, TestEnemies};
    use crate::random::FixedRandom;
    use crate::unit_generation::test_fixtures::TestDefinitions;
    use crate::{
        ActiveStatusEffect, Battle, BattleOutcome, BattleUnitId, Definitions, EXPERIENCE_PER_LEVEL,
        EXPERIENCE_PER_THREAT, GameMap, Hex, HexagonalMap, Id, Modifiers, SpawnTiles, StatusEffect,
        TeamId, TileData, threat_budget,
    };
    use pretty_assertions::assert_eq;

    fn start(seed: u64, definitions: &TestDefinitions) -> Run {
        Run::start(seed, definitions.as_unit_definitions()).unwrap()
    }

    fn names(run: &Run) -> Vec<String> {
        run.offer()
            .unwrap()
            .iter()
            .map(|unit| unit.name.clone())
            .collect()
    }

    #[test]
    fn same_seed_produces_same_offers() {
        let definitions = TestDefinitions::varied();
        let mut first = start(1234, &definitions);
        let mut second = start(1234, &definitions);

        for _ in 0..STARTING_SQUAD_SIZE - 1 {
            assert_eq!(first.offer(), second.offer());
            first.pick(0, definitions.as_unit_definitions()).unwrap();
            second.pick(0, definitions.as_unit_definitions()).unwrap();
        }
        assert_eq!(first.offer(), second.offer());
    }

    #[test]
    fn different_seeds_produce_different_offers() {
        let definitions = TestDefinitions::varied();

        // Not guaranteed for every pair of seeds, but for these.
        let first = start(1, &definitions);
        let second = start(2, &definitions);

        assert_ne!(first.offer(), second.offer());
    }

    #[test]
    fn run_keeps_its_seed() {
        let definitions = TestDefinitions::varied();

        assert_eq!(99, start(99, &definitions).seed());
    }

    #[test]
    fn run_starts_with_empty_squad_and_full_offer() {
        let definitions = TestDefinitions::varied();
        let run = start(5, &definitions);

        assert!(run.squad().is_empty());
        assert_eq!(OFFER_SIZE, run.offer().unwrap().len());
    }

    #[test]
    fn picking_a_unit_adds_it_to_the_squad_and_creates_a_new_offer() {
        let definitions = TestDefinitions::varied();
        let mut run = start(5, &definitions);
        let picked = run.offer().unwrap()[1].clone();
        let old_offer = run.offer().unwrap().to_vec();

        run.pick(1, definitions.as_unit_definitions()).unwrap();

        assert_eq!(vec![picked], run.squad());
        assert_eq!(OFFER_SIZE, run.offer().unwrap().len());
        assert_ne!(old_offer, run.offer().unwrap());
    }

    #[test]
    fn no_offer_is_made_once_the_squad_is_full() {
        let definitions = TestDefinitions::varied();
        let mut run = start(5, &definitions);

        for _ in 0..STARTING_SQUAD_SIZE {
            run.pick(0, definitions.as_unit_definitions()).unwrap();
        }

        assert!(run.is_starting_squad_complete());
        assert!(run.can_start_battle());
        assert_eq!(RunStage::ReadyForBattle, run.stage());
        assert_eq!(STARTING_SQUAD_SIZE, run.squad().len());
        assert_eq!(None, run.offer());
    }

    #[test]
    fn picking_from_a_full_squad_is_rejected() {
        let definitions = TestDefinitions::varied();
        let mut run = start(5, &definitions);
        for _ in 0..STARTING_SQUAD_SIZE {
            run.pick(0, definitions.as_unit_definitions()).unwrap();
        }

        let result = run.pick(0, definitions.as_unit_definitions());

        assert_eq!(Err(PickError::NoOffer), result);
        assert_eq!(STARTING_SQUAD_SIZE, run.squad().len());
    }

    #[test]
    fn picking_outside_the_offer_changes_nothing() {
        let definitions = TestDefinitions::varied();
        let mut run = start(5, &definitions);
        let offer = names(&run);

        let result = run.pick(OFFER_SIZE, definitions.as_unit_definitions());

        assert_eq!(Err(PickError::NotOffered { index: OFFER_SIZE }), result);
        assert!(run.squad().is_empty());
        assert_eq!(offer, names(&run));
    }

    #[test]
    fn offer_may_contain_the_same_class_race_and_name_twice() {
        let definitions = TestDefinitions::varied();
        let mut random = FixedRandom::new([0; 3 * OFFER_SIZE]);

        let offer = generate_offer(&mut random, definitions.as_unit_definitions()).unwrap();

        assert_eq!(offer[0], offer[1]);
        assert_eq!(offer[1], offer[2]);
    }

    /// A run whose starting squad has been picked.
    fn ready_run(seed: u64, definitions: &TestDefinitions) -> Run {
        let mut run = start(seed, definitions);
        for _ in 0..STARTING_SQUAD_SIZE {
            run.pick(0, definitions.as_unit_definitions()).unwrap();
        }
        run
    }

    fn row(y: i32, xs: std::ops::RangeInclusive<i32>) -> Vec<Hex> {
        xs.map(|x| Hex::new(x, y)).collect()
    }

    /// A flat map with two sets of spawn positions, each with room for six squad units and the most enemies.
    fn map() -> GameMap {
        GameMap {
            radius: 4,
            tiles: HexagonalMap::new(Hex::ZERO, 4, |_| TileData {
                height: 1,
                surface: Id::from_name("Grass"),
                fluid: None,
            }),
            spawn_positions: vec![
                SpawnTiles::new(row(2, -2..=3), row(-2, 0..=4)).unwrap(),
                SpawnTiles::new(row(-1, -3..=2), row(1, -4..=0)).unwrap(),
            ],
        }
    }

    /// The issue's slime pack: 1 to 5 slimes costing 3, plus 2 per level.
    fn enemies() -> TestEnemies {
        TestEnemies::slime_pack()
    }

    fn enemy_ids(battle: &Battle) -> Vec<BattleUnitId> {
        battle
            .units()
            .filter(|(_, unit)| unit.team == TeamId::Enemy)
            .map(|(id, _)| id)
            .collect()
    }

    /// Kills every enemy and ends the battle in victory.
    fn defeat_enemies(battle: &mut Battle) {
        for id in enemy_ids(battle) {
            battle.unit_mut(id).unit.current_health = 0;
        }
        battle.end(BattleOutcome::Victory);
    }

    /// The experience every squad unit gains from winning `battle`.
    fn experience(battle: &Battle) -> u32 {
        battle.defeated_threat() * EXPERIENCE_PER_THREAT
    }

    /// Starts the run's next battle and wins it right away.
    fn win_battle(run: &mut Run, map: &GameMap) -> Battle {
        let mut battle = run
            .start_battle(map, enemies().as_enemy_definitions())
            .unwrap();
        defeat_enemies(&mut battle);
        battle
    }

    /// A run that has won a battle and is offered a reward.
    fn rewarded_run(seed: u64, definitions: &TestDefinitions) -> Run {
        let mut run = ready_run(seed, definitions);
        let battle = win_battle(&mut run, &map());
        run.reward_victory(&battle, definitions.as_unit_definitions())
            .unwrap();
        run
    }

    fn squad_ids(battle: &Battle) -> Vec<BattleUnitId> {
        battle
            .units()
            .filter(|(_, unit)| unit.team == TeamId::Player)
            .map(|(id, _)| id)
            .collect()
    }

    fn status_effect() -> ActiveStatusEffect {
        let definition = StatusEffect {
            name: "Aim".to_string(),
            description: String::new(),
            modifiers: Modifiers::default(),
            charges: 1,
            consumed_by: Vec::new(),
            broken_by: Vec::new(),
        };
        ActiveStatusEffect::new(Id::from_name("Aim"), &definition, None)
    }

    #[test]
    fn a_battle_cannot_start_before_the_starting_squad_is_complete() {
        let definitions = TestDefinitions::varied();
        let mut run = start(5, &definitions);
        run.pick(0, definitions.as_unit_definitions()).unwrap();

        let result = run.start_battle(&map(), enemies().as_enemy_definitions());

        assert_eq!(Some(StartBattleError::NotReady), result.err());
        assert_eq!(RunStage::StartingSquad, run.stage());
    }

    #[test]
    fn starting_a_battle_puts_the_whole_squad_in_it() {
        let definitions = TestDefinitions::varied();
        let mut run = ready_run(5, &definitions);

        let battle = run
            .start_battle(&map(), enemies().as_enemy_definitions())
            .unwrap();

        let units: Vec<_> = battle
            .unplaced_squad_units()
            .map(|(_, unit)| unit.unit.clone())
            .collect();
        assert_eq!(run.squad(), units);
        assert_eq!(RunStage::InBattle, run.stage());
    }

    #[test]
    fn after_a_victory_the_run_offers_new_units() {
        let definitions = TestDefinitions::varied();

        let run = rewarded_run(5, &definitions);

        assert_eq!(RunStage::Reward, run.stage());
        assert_eq!(OFFER_SIZE, run.offer().unwrap().len());
        assert!(!run.can_start_battle());
    }

    #[test]
    fn a_battle_that_is_not_won_is_not_rewarded() {
        let definitions = TestDefinitions::varied();
        let mut run = ready_run(5, &definitions);
        let mut battle = run
            .start_battle(&map(), enemies().as_enemy_definitions())
            .unwrap();

        let ongoing = run.reward_victory(&battle, definitions.as_unit_definitions());
        battle.end(BattleOutcome::Defeat);
        let lost = run.reward_victory(&battle, definitions.as_unit_definitions());

        assert_eq!(Err(RewardError::NotWon), ongoing);
        assert_eq!(Err(RewardError::NotWon), lost);
        assert_eq!(RunStage::InBattle, run.stage());
        assert_eq!(None, run.offer());
    }

    #[test]
    fn a_victory_is_rewarded_once() {
        let definitions = TestDefinitions::varied();
        let mut run = ready_run(5, &definitions);
        let battle = win_battle(&mut run, &map());
        run.reward_victory(&battle, definitions.as_unit_definitions())
            .unwrap();
        run.skip_reward().unwrap();

        let result = run.reward_victory(&battle, definitions.as_unit_definitions());

        assert_eq!(Err(RewardError::NotInBattle), result);
        assert_eq!(None, run.offer());
    }

    #[test]
    fn picking_a_reward_adds_exactly_one_unit_to_the_squad() {
        let definitions = TestDefinitions::varied();
        let mut run = rewarded_run(5, &definitions);
        let squad = run.squad().to_vec();
        let picked = run.offer().unwrap()[2].clone();

        run.pick(2, definitions.as_unit_definitions()).unwrap();

        let mut expected = squad;
        expected.push(picked);
        assert_eq!(expected, run.squad());
        assert_eq!(None, run.offer());
        assert!(run.can_start_battle());
    }

    #[test]
    fn skipping_a_reward_adds_no_unit() {
        let definitions = TestDefinitions::varied();
        let mut run = rewarded_run(5, &definitions);
        let squad = run.squad().to_vec();

        run.skip_reward().unwrap();

        assert_eq!(squad, run.squad());
        assert_eq!(None, run.offer());
        assert!(run.can_start_battle());
    }

    #[test]
    fn only_a_reward_can_be_skipped() {
        let definitions = TestDefinitions::varied();
        let mut picking = start(5, &definitions);
        let mut ready = ready_run(5, &definitions);

        assert_eq!(Err(SkipRewardError), picking.skip_reward());
        assert_eq!(Err(SkipRewardError), ready.skip_reward());
        assert_eq!(RunStage::StartingSquad, picking.stage());
        assert_eq!(RunStage::ReadyForBattle, ready.stage());
    }

    #[test]
    fn the_squad_has_no_size_cap() {
        let definitions = TestDefinitions::varied();
        let mut run = ready_run(5, &definitions);
        let map = map();

        for _ in 0..3 {
            let battle = win_battle(&mut run, &map);
            run.reward_victory(&battle, definitions.as_unit_definitions())
                .unwrap();
            run.pick(0, definitions.as_unit_definitions()).unwrap();
        }

        assert_eq!(STARTING_SQUAD_SIZE + 3, run.squad().len());
    }

    #[test]
    fn the_next_battle_cannot_start_while_a_reward_is_offered() {
        let definitions = TestDefinitions::varied();
        let mut run = rewarded_run(5, &definitions);

        let result = run.start_battle(&map(), enemies().as_enemy_definitions());

        assert_eq!(Some(StartBattleError::NotReady), result.err());
        assert_eq!(RunStage::Reward, run.stage());
    }

    #[test]
    fn squad_units_are_fully_healed_and_lose_their_status_effects_between_battles() {
        let definitions = TestDefinitions::varied();
        let mut run = ready_run(5, &definitions);
        let map = map();
        let mut battle = run
            .start_battle(&map, enemies().as_enemy_definitions())
            .unwrap();
        for id in squad_ids(&battle) {
            battle.unit_mut(id).unit.current_health = 1;
            battle.apply_status_effect(id, status_effect());
        }
        battle.end(BattleOutcome::Victory);
        run.reward_victory(&battle, definitions.as_unit_definitions())
            .unwrap();
        run.skip_reward().unwrap();

        let next = run
            .start_battle(&map, enemies().as_enemy_definitions())
            .unwrap();

        for (_, unit) in next.unplaced_squad_units() {
            assert_eq!(unit.unit.stats.max_health, unit.unit.current_health);
            assert!(unit.status_effects().is_empty());
        }
    }

    #[test]
    fn units_that_died_come_back_for_the_next_battle() {
        let definitions = TestDefinitions::varied();
        let mut run = ready_run(5, &definitions);
        let map = map();
        let mut battle = run
            .start_battle(&map, enemies().as_enemy_definitions())
            .unwrap();
        let fallen = squad_ids(&battle)[0];
        battle.unit_mut(fallen).unit.current_health = 0;
        battle.end(BattleOutcome::Victory);
        run.reward_victory(&battle, definitions.as_unit_definitions())
            .unwrap();
        run.skip_reward().unwrap();

        let next = run
            .start_battle(&map, enemies().as_enemy_definitions())
            .unwrap();

        assert_eq!(STARTING_SQUAD_SIZE, next.unplaced_squad_units().count());
        assert!(next.unplaced_squad_units().all(|(_, unit)| unit.is_alive()));
    }

    #[test]
    fn the_next_battle_gets_a_new_spawn_set_and_new_slimes_from_the_runs_random() {
        let definitions = TestDefinitions::varied();
        let mut run = rewarded_run(5, &definitions);
        run.skip_reward().unwrap();
        let map = map();
        let mut expected_random = run.random_mut().clone();
        let expected = Battle::start(
            &map,
            run.squad(),
            threat_budget(1),
            enemies().as_enemy_definitions(),
            &mut expected_random,
        )
        .unwrap();

        let next = run
            .start_battle(&map, enemies().as_enemy_definitions())
            .unwrap();

        assert_eq!(expected, next);
        let slimes = next
            .units()
            .filter(|(_, unit)| unit.team == TeamId::Enemy)
            .count();
        assert!((1..=5).contains(&slimes));
    }

    #[test]
    fn same_seed_produces_same_battles() {
        let definitions = TestDefinitions::varied();
        let map = map();
        let battles = |seed| {
            let mut run = ready_run(seed, &definitions);
            let first = win_battle(&mut run, &map);
            run.reward_victory(&first, definitions.as_unit_definitions())
                .unwrap();
            run.pick(1, definitions.as_unit_definitions()).unwrap();
            let second = run
                .start_battle(&map, enemies().as_enemy_definitions())
                .unwrap();
            (first, second)
        };

        assert_eq!(battles(7), battles(7));
    }

    #[test]
    fn every_squad_unit_gains_experience_after_a_won_battle_dead_units_included() {
        let definitions = TestDefinitions::varied();
        let mut run = ready_run(5, &definitions);
        let mut battle = run
            .start_battle(&map(), enemies().as_enemy_definitions())
            .unwrap();
        let fallen = squad_ids(&battle)[0];
        battle.unit_mut(fallen).unit.current_health = 0;
        defeat_enemies(&mut battle);
        let experience = experience(&battle);

        let gains = run
            .reward_victory(&battle, definitions.as_unit_definitions())
            .unwrap();

        assert_eq!(STARTING_SQUAD_SIZE, gains.len());
        for (gain, unit) in gains.iter().zip(run.squad()) {
            assert_eq!(experience, gain.experience_gained);
            assert_eq!((1, 0), (gain.level_before, gain.experience_before));
            let levels = experience / EXPERIENCE_PER_LEVEL;
            assert_eq!(levels as usize, gain.level_ups.len());
            assert_eq!(1 + levels, unit.level);
            assert_eq!(experience % EXPERIENCE_PER_LEVEL, unit.experience);
        }
    }

    #[test]
    fn experience_and_level_ups_add_up_over_several_victories() {
        let definitions = TestDefinitions::varied();
        let mut run = ready_run(5, &definitions);
        let map = map();
        let mut total = 0;
        let mut level_ups = 0;

        for _ in 0..5 {
            let battle = win_battle(&mut run, &map);
            total += experience(&battle);
            let gains = run
                .reward_victory(&battle, definitions.as_unit_definitions())
                .unwrap();
            level_ups += gains[0].level_ups.len() as u32;
            run.skip_reward().unwrap();
        }

        assert_eq!(total / EXPERIENCE_PER_LEVEL, level_ups);
        assert_eq!(1 + level_ups, run.squad()[0].level);
        assert_eq!(total % EXPERIENCE_PER_LEVEL, run.squad()[0].experience);
    }

    #[test]
    fn level_ups_raise_the_squads_stats_within_the_summed_growth_of_class_and_race() {
        let definitions = TestDefinitions::varied();
        let mut run = ready_run(5, &definitions);
        let map = map();
        let before = run.squad().to_vec();
        let mut total = 0;

        for _ in 0..20 {
            let battle = win_battle(&mut run, &map);
            total += experience(&battle);
            let gains = run
                .reward_victory(&battle, definitions.as_unit_definitions())
                .unwrap();
            run.skip_reward().unwrap();
            for level_up in gains.iter().flat_map(|gain| &gain.level_ups) {
                let increases = level_up.stat_increases;
                // The fixtures' classes grow by 0 to 1 and their races by 0 to 2 per stat.
                for value in [
                    increases.health,
                    increases.mana,
                    increases.movement.into(),
                    increases.jump.into(),
                    increases.strength,
                    increases.speed,
                ] {
                    assert!((0..=3).contains(&value), "{value}");
                }
            }
        }

        for (before, after) in before.iter().zip(run.squad()) {
            let levels = after.level - before.level;
            assert_eq!(total / EXPERIENCE_PER_LEVEL, levels);
            let grew = |before: u32, after: u32| (before..=before + 3 * levels).contains(&after);
            assert!(grew(before.stats.max_health, after.stats.max_health));
            assert!(grew(before.stats.speed, after.stats.speed));
            assert_ne!(before.stats, after.stats);
            assert_eq!(after.stats.max_health, after.current_health);
        }
    }

    #[test]
    fn same_seed_gives_same_stat_increases() {
        let definitions = TestDefinitions::varied();
        let gains = |seed| {
            let mut run = ready_run(seed, &definitions);
            let battle = win_battle(&mut run, &map());
            let gains = run
                .reward_victory(&battle, definitions.as_unit_definitions())
                .unwrap();
            (gains, run.squad().to_vec())
        };

        assert_eq!(gains(11), gains(11));
    }

    #[test]
    fn levels_carry_into_the_next_battle_but_health_and_status_effects_do_not() {
        let definitions = TestDefinitions::varied();
        let mut run = ready_run(5, &definitions);
        let map = map();
        let mut battle = run
            .start_battle(&map, enemies().as_enemy_definitions())
            .unwrap();
        for id in squad_ids(&battle) {
            battle.unit_mut(id).unit.current_health = 0;
            battle.apply_status_effect(id, status_effect());
        }
        defeat_enemies(&mut battle);
        let level = 1 + experience(&battle) / EXPERIENCE_PER_LEVEL;
        run.reward_victory(&battle, definitions.as_unit_definitions())
            .unwrap();
        run.skip_reward().unwrap();

        let next = run
            .start_battle(&map, enemies().as_enemy_definitions())
            .unwrap();

        let units: Vec<_> = next
            .unplaced_squad_units()
            .map(|(_, unit)| unit.unit.clone())
            .collect();
        assert_eq!(run.squad(), units);
        for (_, unit) in next.unplaced_squad_units() {
            assert_eq!(level, unit.unit.level);
            assert_eq!(unit.unit.stats.max_health, unit.unit.current_health);
            assert!(unit.status_effects().is_empty());
        }
    }

    #[test]
    fn a_battle_that_is_not_won_gives_no_experience() {
        let definitions = TestDefinitions::varied();
        let mut run = ready_run(5, &definitions);
        let squad = run.squad().to_vec();
        let mut battle = run
            .start_battle(&map(), enemies().as_enemy_definitions())
            .unwrap();
        battle.end(BattleOutcome::Defeat);

        let _ = run.reward_victory(&battle, definitions.as_unit_definitions());

        assert_eq!(squad, run.squad());
    }

    #[test]
    fn a_squad_unit_without_known_growth_changes_nothing() {
        let definitions = TestDefinitions::varied();
        let mut run = ready_run(5, &definitions);
        let squad = run.squad().to_vec();
        let battle = win_battle(&mut run, &map());
        let mut incomplete = TestDefinitions::varied();
        incomplete.races = Definitions::default();

        let result = run.reward_victory(&battle, incomplete.as_unit_definitions());

        assert_eq!(Err(RewardError::NoGrowth { index: 0 }), result);
        assert_eq!(squad, run.squad());
        assert_eq!(RunStage::InBattle, run.stage());
    }

    #[test]
    fn the_threat_budget_is_10_in_the_first_battle_and_grows_by_5_per_battle() {
        let definitions = TestDefinitions::varied();
        let mut run = ready_run(5, &definitions);
        let map = map();
        let mut budgets = vec![run.threat_budget()];

        for _ in 0..3 {
            let battle = win_battle(&mut run, &map);
            budgets.push(run.threat_budget());
            run.reward_victory(&battle, definitions.as_unit_definitions())
                .unwrap();
            run.skip_reward().unwrap();
            budgets.push(run.threat_budget());
        }

        // Before each battle, and during it.
        assert_eq!(vec![10, 10, 15, 15, 20, 20, 25], budgets);
    }

    #[test]
    fn experience_is_the_sum_of_the_defeated_enemies_costs_times_5() {
        let definitions = TestDefinitions::varied();
        let enemies = enemies();
        let slime = enemies.monsters.get(SLIME).unwrap().threat;

        for seed in 0..20 {
            let mut run = ready_run(seed, &definitions);
            let battle = win_battle(&mut run, &map());
            let costs: u32 = enemy_ids(&battle)
                .into_iter()
                .map(|id| slime.cost(battle.unit(id).unwrap().unit.level))
                .sum();

            let gains = run
                .reward_victory(&battle, definitions.as_unit_definitions())
                .unwrap();

            for gain in gains {
                assert_eq!(costs * 5, gain.experience_gained);
            }
        }
    }

    #[test]
    fn enemies_left_alive_give_no_experience() {
        let definitions = TestDefinitions::varied();
        let mut run = ready_run(5, &definitions);
        let mut battle = run
            .start_battle(&map(), enemies().as_enemy_definitions())
            .unwrap();
        battle.end(BattleOutcome::Victory);

        let gains = run
            .reward_victory(&battle, definitions.as_unit_definitions())
            .unwrap();

        assert!(gains.iter().all(|gain| gain.experience_gained == 0));
    }
}
