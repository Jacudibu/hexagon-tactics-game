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
- [ ] Turn order by a timeline based on unit speed: faster units act more often
- [ ] Actions carry a time penalty that affects when the unit acts next
- [ ] Visible turn order bar
- Buffs are not shown in the turn order bar for now
- [ ] Move, act, then move again is allowed
- No RNG in battles: no hit chances, misses or random crits
- Variety comes from passive effects and prep skills instead (see below)
- [ ] What breaks a prep skill is defined per skill, not by a global rule
- [ ] Tiles have different heights; a jump stat determines how much height a unit can traverse
- [ ] For now, the jump stat also limits dropping down on the unit's own movement
- [ ] Units can be pushed; a fall higher than their jump stat damages them
- [ ] Skills with knockback push units, also into fluids
- [ ] Pushing a unit towards an occupied tile does nothing for now (collision damage or shoving the other unit along remain candidates for later)
- Apart from movement and falling, height has no effect for now
- [ ] Fluids can be crossed up to one tile deep (see maps.md)
- [ ] A tile may only ever be occupied by one unit
- [ ] Units can move through allies, but not through enemies
- [ ] Win condition: kill all enemies (for the foreseeable future)
- [ ] Facing is not a priority, but should be in the final prototype; it is shown by an arrow indicator on the tile (see visual-style.md)
- [ ] For now, facing affects damage: frontal attacks deal -X%, side attacks deal default damage, backstabs deal +X% bonus damage (X: TBD)
- [ ] Opponent: ideally an AI; for a proof of concept it only moves to the closest target and attacks
- [ ] The AI uses the same commands as a player
- [ ] For the AI, "closest" is measured along a proper path and takes attack range into account: the way to a tile it can attack from, not to the target itself

## To try: action points (Divinity-inspired)
Limited to moving and attacking at first, so it stays easy to change.
- AP per turn: TBD
- Cost of moving: TBD
- Cost of a basic attack: TBD
- Cost of a strong attack: TBD
- How spent AP turns into delay on the timeline: TBD

Keep the cost rules in one place so they are easy to swap.

## Prep skills and passives (idea)
Replace luck with choices. Example: an archer uses "Aim: head" first, and the next attack gets a bonus effect. Alternatively, just attack normally twice. For this skill, moving breaks the aim.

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
- What the AI does when it cannot reach any tile to attack from

## Notes
- The turn order bar should ideally preview where a unit lands in the order before an action is confirmed
- Watch that speed does not become the dominant stat
- Without RNG, combat rules are a pure function of state and commands, which suits tests
