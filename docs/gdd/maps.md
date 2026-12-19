# Maps

## Decided
- Battle maps are handmade
- [x] Battle maps have predetermined spawn positions for the player and for enemies; which enemies appear is not part of the map (see core-loop.md)
- [x] A map holds any number of sets of spawn positions, so battles on the same map can differ; within a set, a tile is a spawn position for either the player or enemies, never both
- [x] For now, any tile may be a spawn position
- [ ] Units can move through fluids that are one tile deep; anything deeper blocks movement (can't breathe underwater, and swimming on a battlefield is unappealing)
- [ ] A unit on a tile it could not enter, e.g. after being pushed into deep fluid, can still move out of it
- [x] For now, the map editor does not allow fluids deeper than one tile
- [ ] Fluids never block movement because of their kind; walking through them is discouraged by status effects instead
- [ ] Acid applies a poisoned status effect to units walking through it
- [ ] Lava applies a status effect to units walking through it (which one: TBD)
- [x] Tiles have different heights
- [x] Map loading
- [x] A map editor with tools to paint, raise and lower tiles, set fluid and mark spawn positions

## Ideas
- Workshop support and custom maps
- Amphibious races or similar that can handle deep fluids
