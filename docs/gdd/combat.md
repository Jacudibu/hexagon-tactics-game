# Combat

## Decided
- Turn-based, on a hex map
- Deep, in the spirit of Final Fantasy Tactics / Fire Emblem
- [ ] Turn order by a timeline based on unit speed: faster units act more often
- [ ] Actions carry a time penalty that affects when the unit acts next
- [ ] Visible turn order bar
- [ ] Move, act, then move again is allowed
- No RNG in battles: no hit chances, misses or random crits
- Variety comes from passive effects and prep skills instead (see below)
- [ ] What breaks a prep skill is defined per skill, not by a global rule
- [ ] Tiles have different heights; a jump stat determines how much height a unit can traverse
- [ ] For now, the jump stat also limits dropping down on the unit's own movement
- [ ] Units can be pushed; a fall higher than their jump stat damages them
- Apart from movement and falling, height has no effect for now
- [ ] Water and acid can be crossed up to waist depth; lava blocks movement (see maps.md)
- [ ] A tile may only ever be occupied by one unit
- [ ] Units can move through allies, but not through enemies
- [ ] Win condition: kill all enemies (for the foreseeable future)
- [ ] Facing is not a priority, but should be in the final prototype; it is shown by an arrow indicator on the tile (see visual-style.md)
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

Each prep skill defines its own rules as data:
- How long it lasts
- What breaks it
- What the bonus is

Questions to settle:
- Does the aim show on the turn order bar and to the opponent?
- Does the bonus effect need a counter, so it is not simply better than two attacks?

## Open (all TBD)
- What facing changes in combat (flanking or other effects)
- Fall damage amount
- What pushes units, and whether they can be pushed into fluids
- What happens when a unit is pushed towards an occupied tile: to be decided when adding pushing, possibly differing per push. Candidates: collision damage, shoving the other unit along, staying put (the least interesting)
- Squad size
- What the AI does when it cannot reach any tile to attack from

## Notes
- The bar should ideally preview where a unit lands before an action is confirmed
- Watch that speed does not become the dominant stat
- Without RNG, combat rules are a pure function of state and commands, which suits tests
