# Units

## Design goal (decided)
- Each unit should somehow work on its own, but only realizes its true strength with the right item or team composition
- Synergies should come from all of these: within a unit (skills, passives, prep skills), between units, items, and unit rolls (race, traits)

## Prototype scope (decided)
- Must have: classes, skills, races
- Stretch goal: simple traits that change stats
- Further stretch goal: racial skills
- Items are skipped at first
- Levels and unlockables come at the very end of the roadmap
- Until levels exist, units keep their starting skills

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
| Archer | Aim: head, next attack gets a bonus effect | moving |
| Mage | TBD | TBD |
| Knight | TBD | TBD |
| Rogue | TBD | TBD |

## Known
- Units have a speed stat (turn order) and a jump stat (how much height they can traverse)
- Characters can have items equipped, and their sprites show them (see visual-style.md)

## Open (all TBD)
- Base stats and values
- Whether classes are fixed or a base for customization
- Passive effects per class
- How levels are gained
- How many skills a unit starts with
