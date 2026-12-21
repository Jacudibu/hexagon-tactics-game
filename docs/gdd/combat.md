# Combat

## Decided
- Turn-based, on a hex map
- Deep, in the spirit of Final Fantasy Tactics / Fire Emblem
- [x] Every unit in a battle belongs to a team; units of the same team are allies, everyone outside a unit's team is an enemy
- [x] A team has an owner: the player or the AI
- [x] For now there are exactly two teams: the player's team (the squad), owned by the player, and the enemy team (the monsters), owned by the AI
- [x] Every unit has a ring in its team's color under its sprite: the blue of player spawn positions for the player's team, the red of enemy spawn positions for the enemy team
- [x] Units can be hovered and selected, squad units and monsters alike: hovering a unit's sprite or its tile hovers the unit, clicking it selects it, clicking an empty tile or nothing deselects
- [x] A hovered unit's stats are shown in a popup next to the cursor; a selected unit's stats stay in a panel in the lower left corner
- [x] The popup and the panel show a unit's name, its class and race (or that it is a monster), current and max health, its other stats, its weapon with its base attack (a monster's own base attack instead) and its skills with AP cost and range
- [x] In battle, the popup and the panel show the stats as the unit's status effects change them, and list its active status effects with the turns and charges they have left
- [x] Turn order by a timeline based on unit speed: faster units act more often
  - Charge time: every unit has a counter. Each tick, every unit adds its speed to its counter. A unit whose counter is at 100 or above can act; the one with the highest counter acts first. Nobody ticks while a unit can act
  - All values are integers
  - When the turns start, every unit's counter is 100 + its speed
  - Ties are broken by higher speed first, then units of the player's team before units of the enemy team, then placement order (see core-loop.md). There is no randomness
  - All units are in the turn order
  - The upcoming turns can be computed ahead without changing the battle, assuming every unit ends its turn with the AP it has
  - [x] Every unit starts its turn with 4 AP. Unspent AP do not carry over
  - [x] Ending a turn subtracts 100 from the unit's counter, then adds 10 for every unspent AP (placeholder numbers)
  - [x] The turns start once the player has placed every squad unit and pressed "Start battle"
  - [x] The "End turn" button ends the active unit's turn; the active unit's current AP are shown next to it
  - [x] The active unit's tile is highlighted on the map; the camera does not move to it
  - [x] Units of a team owned by the AI take their turns on their own (see the AI below); the player's input is blocked meanwhile
- [x] Only the active unit moves, spending AP (see "To try: action points" below)
  - [x] The active unit is selected automatically when its turn starts
  - [x] The "Move" button next to "End turn" enters move mode; clicking it again or right-clicking leaves it. A right-click only counts if the mouse was not dragged, so camera drags keep working. The unit stays in move mode after moving, and leaves it when its turn ends
  - [x] "Move", "End turn" and the AP display sit together at the bottom center of the screen
  - [x] In move mode, the reachable tiles are highlighted in shades that get darker the more AP reaching them costs: within the steps left, with 2 more AP, with 4 more AP. Hovering a reachable tile shows the path there; clicking it moves the unit
    - [x] The path is shown as a solid line along the ground, from the unit's tile through the centre of every tile on the path, with sharp corners. Where the path climbs or drops, the line goes straight up or down at the shared edge of the two tiles. It ends in an arrowhead on the hovered tile, pointing the way the path enters it
    - [x] Hovering an unreachable tile shows no line. The line disappears when move mode is left and while the unit walks; it can't be clicked, clicks go to the tile under it
  - [x] Entering move mode selects the active unit again. In move mode, clicking does not select other units; hovering them and their popups still work
  - [x] The unit walks along the path at 2 tiles per second, in a straight line from tile to tile, height changes included. Input is blocked while it walks
- [x] The active unit attacks with its skills, spending AP (see "To try: action points" below)
  - [x] Using a skill goes through a command, answered with the target tile and every unit hit, with the damage dealt and whether it died
  - [x] Only the active unit uses skills, only skills it knows, and only with enough AP left; the skill's AP cost is spent. A unit can use skills several times per turn while it has the AP
  - [x] Targeting flags in the skill data decide whom a skill can target: `can_target_enemies`, `can_target_allies` and `can_target_self`. Allies and enemies are decided by team; the caster is only covered by `can_target_self`, not by `can_target_allies` (a single target skill targeting the caster also needs a minimum range of 0). For now, Melee Attack and Ranged Attack only target enemies; Fireball hits enemies, allies and the caster
  - [x] A skill is used on a map tile within its minimum and maximum hex distance of the caster. Height and line of sight do not matter
  - [x] Every skill has a target shape in its data, which decides what it hits:
    - [x] `Tile`: a single target, the living unit on the target tile, which the skill's flags must allow. Empty tiles cannot be targeted
    - [x] `Circle { radius, falloff_percent }`: every living unit within `radius` steps of the target tile that the skill's flags allow; the caster only with `can_target_self`. Any tile in range can be targeted, empty ones included. A radius of 0 logs a warning when the skill data is loaded
    - Further shapes (lines, semi-circles) come later
  - [x] Damage (placeholder formula): (base attack + strength) × the skill's damage percent / 100, where the base attack is the weapon's for humanoids and the monster's own for monsters. There is no defense for now. The damage dealt is not capped at the target's health
  - [x] A circle's damage falls off by `falloff_percent` percentage points for each step between the unit hit and the target tile, subtracted from `damage_percent`: with 100 % and a falloff of 33, a unit one step away takes 67 %, two steps away 34 %. A negative falloff increases the damage towards the edge
  - [x] The damage modifiers of the caster's status effects are added together and applied to that damage: +150 % turns 10 damage into 25. With area attacks, they apply to every unit hit
  - [x] Damage is rounded up, after the damage modifiers, and is always at least 1
  - [x] Corpses take no damage
  - [x] A unit at 0 health dies: it leaves the turn order and stays on its tile as a corpse
  - [x] Units of either team can move through corpses, but cannot end a move on one, as with allies
  - [x] Corpses show the unit's dead sprite, defined next to its living sprite in the class and monster data, and can still be hovered and selected
  - [x] Each skill of the active unit has a button next to "Move", disabled while the unit cannot afford the skill. Clicking one enters its attack mode; clicking it again or right-clicking leaves it. Only one of move mode and the attack modes is active at a time, and the unit stays in attack mode after attacking. Entering an attack mode selects the active unit again, as entering move mode does
  - [x] In attack mode, the tiles within the skill's range are highlighted in a light red; for a single target skill, the tiles with a valid target in a stronger red. Hovering a valid target tile that the unit can afford to use the skill on shows the tiles the skill would cover in the strongest red, also beyond its range. Clicking a valid target tile uses the skill on it
  - [x] While a valid target tile is hovered, every unit the skill would hit gets a red outline, which shows over the selection and hover outlines
  - [x] Dealt damage floats up from every unit hit as a number, which does not block input (placeholder timing: it rises for 1.2 seconds)
- [ ] Actions carry a time penalty that affects when the unit acts next
- [x] Visible turn order bar
  - At the top center of the screen, showing the next 8 turns, starting with the active unit. Fast units can appear more than once
  - Each entry shows the unit's sprite and name, framed in its team's color as on the team rings; the active unit's entry is highlighted
  - Hovering an entry hovers its unit, clicking an entry selects it
- Buffs are not shown in the turn order bar for now
- [x] Move, act, then move again is allowed
- No RNG in battles: no hit chances, misses or random crits
- Variety comes from passive effects and prep skills instead (see below)
- [x] What breaks a prep skill is defined per skill, not by a global rule
- [x] Status effects (see "Status effects" below)
- [x] Tiles have different heights; a jump stat determines how much height a unit can traverse
- [x] For now, the jump stat also limits dropping down on the unit's own movement
- [ ] Units can be pushed; a fall higher than their jump stat damages them
- [ ] Skills with knockback push units, also into fluids
- [ ] Pushing a unit towards an occupied tile does nothing for now (collision damage or shoving the other unit along remain candidates for later)
- Apart from movement and falling, height has no effect for now
- [x] Fluids can be crossed up to one tile deep (see maps.md)
- [x] A tile may only ever be occupied by one unit
- [x] Units can move through allies, but not through enemies
  - Paths are the shortest way there; they never end on an occupied tile
- [x] Win condition: kill all enemies (for the foreseeable future)
- [x] Defeat condition: every unit of the player's team is dead
  - [x] If both happen at once (e.g. an area attack kills the last units of both teams), the battle is lost
  - [x] The outcome is checked after every action that can kill a unit; the battle ends right away, even in the middle of a turn, and the result of the deciding action reports it. Nobody acts afterwards
  - [x] Victory: a "Victory" screen over the battle with a "Continue" button, which leads to the reward (see core-loop.md). The victory is rewarded as soon as the battle ends: between the title and the button, the screen shows the squad's experience bars and level-ups, and "Continue" stays disabled until they are done (see units.md)
  - [x] Defeat: a "Defeat" screen over the battle with a "Main menu" button, which ends the run (the squad is discarded) and returns to the main menu, which stands in for the meta hub for now (see core-loop.md)
  - [x] Once the battle has ended, the map and the battle buttons take no more input; the camera can still be moved
- [ ] Facing is not a priority, but should be in the final prototype; it is shown by an arrow indicator on the tile (see visual-style.md)
- [ ] For now, facing affects damage: frontal attacks deal -X%, side attacks deal default damage, backstabs deal +X% bonus damage (X: TBD)
- [x] Opponent: ideally an AI; for a proof of concept it only moves to the closest target and attacks
- [x] The AI uses the same commands as a player, one at a time, with the same checks
- [x] For the AI, "closest" is measured along a proper path and takes attack range into account: the way to a tile it can attack from, not to the target itself
  - [x] The AI's attacks are the skills the unit knows that deal damage and can target enemies. An attack tile is a tile from which one of them hits the target. The path follows the movement rules but is not limited by the AP; the tile the unit stands on counts as 0 steps
  - [x] The target is the living player unit with the shortest path to an attack tile. Ties go to the target with the lowest health, then to the one placed first
  - [x] The AI decides anew before every command, so once its target dies, it goes for the next one with the AP it has left
  - [x] Standing on an attack tile, the AI unit does not move. It attacks with the first of its attacks, in the order of its skills, that it can afford and that hits the target from there, and keeps attacking while it has the AP and the target is in range
  - [x] Otherwise, it moves along the shortest path towards the closest attack tile, as far as its AP allow, even if it cannot attack this turn. It never ends a move on an occupied tile, so it stops short of an ally standing in the way
  - [x] It ends its turn when it can do nothing more, and right away when it cannot get to any tile to attack a player unit from
  - [x] Its moves are animated as the player's are; after each attack it pauses for 0.5 seconds, so the player can follow

## Status effects (decided)
- [x] Skills apply status effects, defined as data in `assets/data/status_effects.ron` (see units.md for the skill effect). A status effect changes stats or damage for a while. Status effects can be positive or negative; for now only positive ones are in use
- [x] Each status effect has a name, a description, its modifiers, its charges (1 if not given), consume conditions and break conditions
- [x] Modifiers: flat stats, percentage stats and a damage modifier in percent. Each is optional
- [x] Conditions are listed individually, e.g. `[Move, TakingDamage]`. For now there are:
  - [x] `Move`: the unit moves
  - [x] `TakingDamage`: the unit loses health to a skill
  - [x] `DealingDamage`: the unit deals damage to at least one unit with a skill; once per use of the skill, however many units it hits. A skill hitting nobody deals no damage
- [x] A consume condition removes one charge, a break condition removes all charges. At 0 charges the status effect ends
- [x] A unit has at most one instance of each status effect. Applying it again replaces the existing one, with fresh charges and duration. Status effects do not stack
- [x] Durations count turns of the affected unit: they tick down by 1 at the end of its turn, and at 0 the status effect ends. A duration of 2 therefore covers the turn it is applied in and the next one. Without a duration, a status effect lasts until it runs out of charges or the battle ends
- [x] Stats: the flat modifiers of all status effects are added to the unit's stats first, then their percentage modifiers, added together, are applied. The change a percentage makes is rounded away from zero, so every modifier changes a stat by at least 1. A percentage of a stat of 0 leaves it at 0. Stats do not go below 0
- [x] Changed stats count right away, e.g. a speed change counts toward the turn order as soon as it is applied
- [x] Damage modifiers apply to the damage of skills (see the damage formula above)
- [x] A skill's status effects are applied after its damage, to every unit hit that survives. Using a skill that applies a status effect goes through the same command as attacks; the answer lists the applied status effects
- [x] A skill that only targets the caster also uses its attack mode: the caster's tile is the only valid target, and clicking the unit (or its tile) uses the skill
- [x] Living units with active status effects have a small golden gem floating above their sprite. A glyph per status effect may come later
- Status effects are not shown in the turn order bar for now. The upcoming turns it shows account for status effects running out by their durations, but not for charges being used up

Status effects in use (placeholder values):
- Aim (archer): damage +150 %, 1 charge, consumed by `DealingDamage`, broken by `Move` and `TakingDamage`. The Aim skill applies it without a duration
- Killer Instinct (rogue): speed and strength +20 %, 1 charge, no consume or break conditions. The Killer Instinct skill applies it with a duration of 2

## To try: action points (Divinity-inspired)
Limited to moving and attacking at first, so it stays easy to change.
- AP per turn: 4 (placeholder)
- [x] Cost of moving: 2 AP buy as many steps as the unit's `movement` stat (placeholder). The steps can be spread over several moves in the same turn; leftover steps expire at the end of the turn. A move longer than the steps left buys the missing steps automatically, 2 AP per `movement` steps, as long as AP are left
- [x] Cost of a basic attack: 2 AP (placeholder). Every skill's AP cost is part of its data (see units.md)
- Cost of a strong attack: TBD
- How spent AP turns into delay on the timeline: ending a turn costs 100 charge time, and every unspent AP gives 10 back (placeholders), so spending AP delays the unit's next turn

Keep the cost rules in one place so they are easy to swap.

## Prep skills and passives (idea)
Replace luck with choices (Aim is the first one in use, see "Status effects" above). Example: an archer uses "Aim: head" first, and the next attack gets a bonus effect. Alternatively, just attack normally twice. For this skill, moving breaks the aim.

Balance through AP cost: a unit that has moved will not have enough AP left to use both the aim and the attack. So the aim is effectively a stationary action, unless the player finds a way to give the unit more AP.

Each prep skill defines its own rules as data:
- How long it lasts
- What breaks it
- What the bonus is

Questions to settle:
- Does the aim show to the opponent?

## Open (all TBD)
- Fall damage amount
- Squad size

## Notes
- The turn order bar should ideally preview where a unit lands in the order before an action is confirmed
- Watch that speed does not become the dominant stat
- Without RNG, combat rules are a pure function of state and commands, which suits tests
