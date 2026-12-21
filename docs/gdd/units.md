# Units

## Design goal (decided)
- Each unit should somehow work on its own, but only realizes its true strength with the right item or team composition
- Synergies should come from all of these: within a unit (skills, passives, prep skills), between units, items, and unit rolls (race, traits)

## Prototype scope (decided)
- Must have: classes, skills, races
- Stretch goal: simple traits that change stats
- Further stretch goal: racial skills
- Items are skipped at first, except weapons, which come in early as the minimum needed for basic attacks
- Levels and unlockables come at the very end of the roadmap
- Units keep their starting skills: levels exist, but gaining skills with them comes later

## Data (decided)
- [x] Classes, races and monsters are defined in data files (`assets/data/classes.ron`, `races.ron` and `monsters.ron`), each with a name, a description and base stats
- [x] A unit is either a humanoid, made of a class and a race, or a monster. Monsters have neither a class nor a race
- [x] A humanoid's stats are the sum of its class and race stats. A monster unit takes its monster's stats and name
- [x] Each race has a list of names for its units
- [x] A new unit starts at full health
- Stat values are placeholders: every race stat is 5, every class stat is 0, and the slime has every stat at 1

## Levels (decided)
- [x] After a won battle, every squad unit gains experience equal to the sum of the defeated enemies' threat costs × 5, units that died included (every squad unit takes part in every battle; see core-loop.md for threat)
- [x] Every 100 experience give a level-up; leftover experience carries over to the next level, and several level-ups at once are possible. There is no maximum level and no experience curve for now
- [x] Classes, races and monsters have growth ranges: a minimum and a maximum for every stat
- [x] On each level-up, each stat increases by a random value between the summed minimum and maximum growth of the unit's class and race, rolled with the run's seeded RNG, outside of battles (see combat.md: no RNG in battles). A higher maximum health raises the current health by as much
- [x] Monsters start at level 1. Enemy scaling gives them levels (see core-loop.md); a monster above level 1 gets its growth rolled once per level above 1, with the run's seeded RNG before the battle
- [x] Experience and levels stay with the squad between battles, unlike health and status effects (see core-loop.md)
- [x] The victory screen shows every squad unit with an experience bar that fills up, once per level for several level-ups. On each level-up, a short popup next to the unit shows the stat increases; "Continue" becomes clickable once every bar and popup is done (see combat.md)
- [x] A unit's stat popup and panel in battle and its card in the squad selection show its level and its experience towards the next level
- Skills on level-up and unlockables come later

Placeholder growth ranges:
- Races: 0 to 2 for every stat
- Classes: 0 to 1 for every stat. Together a humanoid gains 0 to 3 per stat and level
- Slime: 0 to 1 for every stat

Timings of the victory screen (picked for now): the bars wait 0.5 seconds, then fill at one level per second; each level-up popup is shown for 1.5 seconds while its bar waits

## Skills and weapons as data (decided)
- [x] Skills and weapons are defined in data files (`assets/data/skills.ron` and `weapons.ron`)
- [x] Each skill has a name, a description, an AP cost, a minimum and maximum range, targeting flags, a target shape and a list of effects (see combat.md)
- [x] Skill effects: `Damage(percent)` deals that percentage of the caster's attack damage; `ApplyStatusEffect(status_effect, duration)` applies a status effect for `duration` turns of the unit hit (`Some(n)`), or without a time limit (`None`). The attacks only have `Damage`
- [x] Status effects are defined in `assets/data/status_effects.ron` (see combat.md)
- [x] Each weapon has a name, a description, base stats, a base attack and the basic attack skill it grants
- [x] A humanoid unit has exactly one weapon: its class's starting weapon, which cannot be changed for now
- [x] A humanoid's stats are the sum of its class, race and weapon stats; its skills are its weapon's basic attack plus its class's starting skills
- [x] A monster has no weapon; it defines its skills and base attack directly
- [x] A unit's stat popup and panel in battle show its weapon with its base attack and its skills with AP cost and range (see combat.md)

| Class | Starting weapon | Extra starting skills |
|---|---|---|
| Archer | Bow | Aim |
| Mage | Staff | Fireball |
| Knight | Sword | none |
| Rogue | Sword | Killer Instinct |

| Weapon | Basic attack |
|---|---|
| Sword | Melee Attack |
| Staff | Melee Attack |
| Bow | Ranged Attack |

Placeholder values:
- Skills: Melee Attack costs 2 AP with range 1 to 1, Ranged Attack 2 AP with range 2 to 4 (both single target, enemies only), Fireball 2 AP with range 2 to 6 (a circle of radius 1 with a falloff of 33, hitting enemies, allies and the caster). Every attack deals 100 % damage
- Aim and Killer Instinct cost 2 AP each, with a range of 0 to 0 on the caster only (`Tile`, `can_target_self` only). Aim applies the Aim status effect without a time limit, Killer Instinct applies the Killer Instinct status effect with a duration of 2 (see combat.md for both status effects)
- Weapons: every weapon has a base attack of 5 and every stat at 0
- The slime has Melee Attack and a base attack of 1

## Skills
Decided:
- [ ] Each class has a variety of skills, which its units learn at random
- [ ] Stronger skills join the pool at higher levels
- [ ] When gaining a skill, the unit might get to choose between two or three options

Idea:
- Additional skills earned through random events on the expedition map (see core-loop.md)

## Races
- [ ] A race changes stats and adds a passive (decided)
- A racial skill might be interesting (further stretch goal)
- Which races there are: TBD, they are simple enough to make up on the spot
- Idea: amphibious races that can handle deep fluids (see maps.md)

## Starter classes (decided)
- [ ] Archer, mage, knight, rogue. Details will be figured out along the way.

| Class | Prep skill | Breaks on |
|---|---|---|
| Archer | Aim: the next attack deals more damage (see combat.md) | moving, taking damage |
| Mage | TBD | TBD |
| Knight | TBD | TBD |
| Rogue | Killer Instinct (a short buff rather than a prep skill: faster and stronger for two turns) | nothing |

## Known
- Units have a speed stat (turn order) and a jump stat (how much height they can traverse)
- Characters can have items equipped, and their sprites show them (see visual-style.md)

## Open (all TBD)
- Base stats and values (the current ones are placeholders)
- Whether classes are fixed or a base for customization
- Passive effects per class
- How many skills a unit starts with
