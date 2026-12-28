// Gridvail uses Unscii-8, a square font. Draw at integer pixel multiples
// so the box-drawing glyphs meet, even on a small additive display.
export function draw(canvas, frame, wide) {
  const width = canvas.width = canvas.clientWidth;
  const height = canvas.height = canvas.clientHeight;
  const ctx = canvas.getContext("2d");
  const columns = wide ? 19 : 11;
  const rows = wide ? 15 : 9;
  const scale = Math.min(width / columns, height / rows);
  const size = Math.max(8, Math.floor(scale / 8) * 8);
  const centerX = Math.round(width / 2);
  const centerY = Math.round(height / 2);
  ctx.font = size + "px Unscii, monospace";
  ctx.textAlign = "center";
  ctx.textBaseline = "middle";

  const [dx, dy] = frame.facing;
  let occupied = false;
  for (const {x, y, glyph, color, strike} of frame.tiles) {
    if (Math.abs(x) > columns / 2 || Math.abs(y) > rows / 2) continue;
    if (x === dx && y === dy) {
      if (glyph === ".") continue;
      occupied = true;
    }
    const cx = centerX + x * size;
    const cy = centerY + y * size;
    ctx.fillStyle = color;
    ctx.fillText(glyph, cx, cy);
    // Strike tint alone can be hard to see over bright surroundings.
    if (strike) {
      ctx.lineWidth = Math.max(2, size / 16);
      ctx.strokeStyle = color;
      ctx.strokeRect(cx - size / 2, cy - size / 2, size, size);
    }
  }

  // Leave the cell ahead readable even when it holds an item or enemy.
  const distance = occupied ? size / 2 : size;
  ctx.font = (occupied ? size / 3 : size * .75) + "px Unscii, monospace";
  ctx.fillStyle = "#fff";
  ctx.fillText(frame.marker, centerX + dx * distance, centerY + dy * distance);
}
