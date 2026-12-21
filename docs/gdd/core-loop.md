# Core loop: the Expedition

The Expedition is the core loop: a Slay the Spire style run with a single squad and combat as an endless decision tree, built on the tactical battles (see combat.md). It feels like a good fit for roguelite metaprogression.

Everything here is an idea unless listed under Decided.

## Priority
- Battles come first, the layers around them after
- None of this needs to be part of the first prototype (January)

## Decided
- [ ] A single squad
- [ ] Every unit in the squad takes part in battle, so squad size will be capped (limit TBD)
- [x] For now, the squad has no size cap: rewards can grow it beyond the starting squad
- [ ] Enemies are chosen by the expedition map node, separately from the battle map
- [x] Battle maps are handmade, with predetermined spawn positions for the player and for enemies, in one or more sets per map
- [x] The player places their units on their spawn positions before the battle
  - A battle uses one random set of the map's spawn positions; enemy spawn positions are not shown
  - The player picks a unit from the list of unplaced units, then clicks a free player spawn position to place it; a placed unit can be selected, and the "Remove" button below its panel takes it back into the list (no keybind for now)
  - The order units were placed in is kept: enemies count as placed before the player's units, and a unit taken back and placed again goes to the back
  - The "Start battle" button shows once a squad unit is placed, and can be pressed once every squad unit is placed; pressing it ends the placement and starts the turns (see combat.md)
- [x] The player can usually see the whole map, and the enemies and where they stand
- [x] For now, every battle is fought on the test map, against enemies generated from a threat budget and encounter templates (see Enemies), placed on random enemy spawn positions
- [x] Each battle draws a new set of spawn positions and new enemies from the run's random numbers
- [x] A battle cannot start if the map has no set of spawn positions, if the picked set has fewer player spawn positions than the squad has units, or if no encounter template fits the threat budget and the set's enemy spawn positions; the error is logged and the game returns to the main menu
- [ ] Enemies are a mix of units built like the player's and their own kinds
- [x] For the prototype: full heal between battles
- [x] Experience and levels gained in a battle stay with the squad (see units.md)
- [x] For now, every status effect ends with the battle
- [x] For now, units that died in battle come back for the next battle
- [x] A run starts by picking the squad from a random pool of units, one pick at a time
- [x] Pool option A: each offer holds 3 units, and the offer is replaced by 3 new units after each pick
- [x] An offered unit has a random class, a random race and a random name from its race's list; every class and race is equally likely
- [x] Offers may repeat a class and race combination, and squad units may share names
- [x] The starting squad holds 3 units; once it is full, nothing more is offered
- [x] Each run has a seed, so the same seed produces the same offers
- [x] After a won battle, the "Continue" button opens the squad selection screen with a reward: an offer of 3 random units, generated like the starting squad's offers
  - The player picks one of them, which joins the squad, or presses "Skip"; either way, nothing more is offered
  - The screen shows the offer and the current squad; "Start battle" is disabled until the reward was picked or skipped, and starts the next battle like the first
  - Escape does nothing on this screen for now

## Enemies (decided)
The setting should be heavily randomized but never unfair: which enemies appear, how many and at which level is decided by a threat budget that grows with the run's progress, filled from handmade encounter templates.

- [x] Every monster has a threat cost: `threat: (base, per_level)` in `monsters.ron`. A monster's cost is `base + per_level × (level − 1)`
- [x] Each battle has a threat budget, which grows with every battle of the run
- [x] Encounter templates are defined in `assets/data/encounters.ron`. Each has a name, a description, a budget range (`min_budget`, `max_budget`, both included; `max_budget: None` means no upper limit), a `max_level_spread` (by how many levels the enemies' levels may differ at most) and a list of enemy entries, each with a monster and a minimum and maximum count
- [x] The generator picks a random template among those whose budget range holds the budget, using the run's RNG. A template whose minimum counts need more enemies than the drawn set has enemy spawn positions, more than the budget at level 1, or no enemy at all is not picked
- [x] Count first: a random number of each of the template's monsters, within its counts, the enemy spawn positions and the budget (at level 1); then the remaining budget is spread as levels, one level at a time to a random enemy, as long as one can take another level within the remaining budget and the level spread. The enemies never exceed the budget, the template's counts and level spread, or the enemy spawn positions
  - A monster whose levels cost nothing stays at level 1
  - With a level spread of 0, every enemy stays at level 1
- Level first (a target level from the budget, then as many enemies as fit) was dropped: count first is the only approach
- [x] Monsters above level 1 get their growth rolled once per level above 1 (see units.md), with the run's RNG, before the battle
- [x] After a won battle, every squad unit gains experience equal to the sum of the defeated enemies' threat costs × 5 (see units.md)
- Later: tags for encounters and enemy entries, spawn roles (front, back), threat levels per expedition node, other rewards from defeated enemies

Placeholder values:
- Threat budget: 10 in the run's first battle, plus 5 for every further battle
- Slime: base 3, per level 2
- One template, "Slime pack": 1 to 5 slimes, level spread at most 2, any budget
- Experience: 5 per point of threat defeated

## The loop
1. Assemble a squad
2. Choose a node on the expedition map
3. Fight on a randomly selected handmade map
4. Win: choose reward(s), return to the expedition map
5. Lose: return to the meta hub, where new things may be unlocked

## Squad
- Pool, option B: all picks from one pool, with unlockable rerolls and bigger pools
- Offered units could differ in starting equipment, skills, race and traits, randomized to a certain degree
- New units might appear less often the more you have
- The squad cap could be raised by meta upgrades

## Expedition map
- A directed graph of nodes
- Each node shows its threat level and reward choices
- Possibly resting or healing nodes
- Random events, which could grant skills (see units.md)
- A first version would be basically linear

## Encounters
- A threat budget per battle decides how strong the enemies are; it grows with progress, later with the expedition node's threat level
- Enemies scale with progress, not with the squad's level, so leveling up stays rewarding
- Handmade encounter templates decide which enemies appear together, so enemy groups can have synergies too
- Tags on encounter templates, so they fit the map and the context
- Tags or roles on the enemies within an encounter (e.g. front, back), matched by tagged spawn positions
- Guard rails so randomness never feels unfair: early budgets only allow beginner encounters, limits on the level spread within a battle

## Rewards
- Extra units, currency, items, meta-currencies
- Rewards follow from the threat defeated, so harder battles pay more
- Expedition nodes can show threat and reward before the player picks one, as a risk and reward choice
- Drop tables per enemy type, rolled after the battle with the run's RNG

## Growth
- Probably both levels and rewards

## Recovery (after the prototype: TBD)
- HP and mana recovery could be a stat
- Camping, possibly with a risk or resource cost
- Resting or healing nodes
- Most status effects end after a battle

## Death
- Undecided, could be a player setting
- Permadeath feels more interesting, maybe avoidable through rare consumables or certain spells

## Map modifiers
- Could hide parts of a map

## Meta hub
- Where new things are unlocked after a loss
- Could be a city the player built

## Ending
- Undecided whether an Expedition can be won; it does not have to end
- Bosses would be cool
- Survivors: a lore reason could allow each person only one expedition, or returning could be impossible while resources still find their way back

## Open (all TBD)
- Squad cap
- Unit resources such as mana, possibly class-specific
- What carries over between Expeditions
- What threat level changes
