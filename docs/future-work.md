# Future work (outside the accepted stage)

- **q2 BSP demo.** A standalone demo that loads a real BSP, renders through the
  one field, and bots a short walk. The loader now publishes per-face vertex
  ids, so the index contract is ready; this is product work, not an engine gap.
- **Terrain LOD.** The heightfield now shades with central-difference smooth
  normals per cell; the remaining blockiness is the 256×256 heightfield and its
  material bands. A finer/CPU-decimated terrain or a normal map is the next
  step when an outdoor game needs it.
- **Additional limits** live in `docs/accepted-limits.md`.
