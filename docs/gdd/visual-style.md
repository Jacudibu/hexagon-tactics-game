# Visual style

Status: draft.

## Decided
- 2.5D: characters are 2D sprites in a 3D world, the map is 3D
- [x] The map consists solely of hexagon meshes: one flat hex column per tile
- [x] All columns share a common base level, so higher tiles are taller columns
- [ ] Sprites are billboards
- [ ] Facing is not a priority, but should be in the final prototype: six directions matching the hex edges, shown by an arrow indicator on the tile while the sprites stay billboards
- [ ] Sprite sizes for now: 16x32 for characters, 16x16 for items
- [ ] Equipped item sprites are layered on top of the character sprite, e.g. an archer holds its bow sprite
- [ ] Placeholder units are ASCII art: glyphs rendered into a texture and shown on the billboard
- [ ] Terrain and fluids are flat colors for now
- [ ] Tile outline is always visible
- [ ] Indicators (movement range, attack range, selection, hover) highlight the whole tile
- [x] Camera is freely movable and rotatable
- [ ] Zoom is wanted
- Free camera tilt is left out for now
- Rendering uses the default Bevy renderer, which also handles occlusion and depth sorting
- Developer art is fine (see vision.md)

## Proposed
- Final art style: pixel art (a lean, not a commitment)
- Camera projection: probably perspective, to be judged by how it looks and feels

## Open (all TBD)
- Texture filtering
- How equipped item sprites are positioned on the character
- Terrain types beyond flat colors
- UI style: for now only working buttons, no styling

## Non-goals for the prototype (TBD)
- To be filled in together

## Notes
- Tile outline and tile highlight need to stay distinguishable from each other
- The outline is wanted via a shader or similar
