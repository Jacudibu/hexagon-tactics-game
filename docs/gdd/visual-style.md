# Visual style

Status: draft.

## Decided
- 2.5D: characters are 2D sprites in a 3D world, the map is 3D
- [x] The map consists solely of hexagon meshes: one flat hex column per tile
- [x] All columns share a common base level, so higher tiles are taller columns
- [x] Sprites are billboards; they turn around the vertical axis only, so they stay upright on their tiles
- [ ] Facing is not a priority, but should be in the final prototype: six directions matching the hex edges, shown by an arrow indicator on the tile while the sprites stay billboards
- [ ] Sprite sizes for now: 16x32 for characters, 16x16 for items
- [ ] Equipped item sprites are layered on top of the character sprite, e.g. an archer holds its bow sprite
- [ ] Placeholder units are ASCII art: glyphs rendered into a texture and shown on the billboard
- [ ] Terrain and fluids are flat colors for now
- [x] Tile outline is always visible, in battle and in the map editor
- [x] The tile outline is drawn by a shader on the tile meshes (`ExtendedMaterial` on `StandardMaterial`), along the six edges of each top face and the vertical edges of each column
- [x] Outline color: black at 40 % opacity; width: 0.03 m on each face
- [x] On tiles with fluid, the fluid surface gets the outline instead of the tile surface underneath
- [x] Fluids are see-through columns from the tile top up to the fluid surface, with sides only where a neighbor's surface is lower
- [x] Highlights are drawn on top of the outline; the outline may still show faintly through see-through highlights
- [ ] Indicators (movement range, attack range, selection, hover) highlight the whole tile
- [x] A selected unit's sprite gets an orange outline, a hovered unit's a paler orange one; a hovered unit's tile is highlighted too
- [x] The sprite outline is drawn by a shader on the sprites (`ExtendedMaterial` on `StandardMaterial`), one texel thick, unlit, around the sprite's opaque texels; sprite images get a transparent margin of one texel when they are loaded, so the outline fits
- [x] A movement path is a flat, solid, unlit line just above the tile tops (on the fluid surface where there is fluid), a quarter of a hex wide (a quarter of the distance between neighboring tile centres, outline included), ending in an arrowhead. It casts no shadow
  - [x] Line color: light green, sRGB (0.4, 1.0, 0.3), so it stands out from the grass; outline: black, 0.045 m on each side
  - [x] The outline is a second, slightly larger mesh just behind the line
  - [x] The line's texture coordinates run along its length in meters, so a texture can later scroll along it
- [x] A unit's team is shown by a flat, unlit ring on its tile under its sprite, in the team's color (see combat.md); the ring lies on top of tile highlights and is slightly wider than a 16 pixel sprite
- [x] Camera is freely movable and rotatable
- [ ] Camera may be zoomed
- Free camera tilt is left out for now
- Rendering uses the default Bevy renderer
- No texture filtering for now: textures are used as they are (for now only flat colors or tinted placeholder sprites)
- Developer art is fine (see vision.md)

## Proposed
- Final art style: pixel art (a lean, not a commitment)
- Camera projection: probably perspective, to be judged by how it looks and feels

## Open (all TBD)
- How equipped item sprites are positioned on the character
- Terrain types beyond flat colors
- UI style: for now only working buttons, no styling

## Notes
- Tile outline and tile highlight need to stay distinguishable from each other
- The outline width is in meters on the tile, not in screen pixels; a fixed screen width may come later if this does not look good
