// Each sprite is drawn on a 12-unit grid. Stick to hard edges and give
// hazards a distinct silhouette as well as a contrasting colour.
const ink = {
  w: "#ffffff", b: "#99cafa", t: "#5effdb", d: "#126878",
  r: "#ff677c", p: "#ffa39c", m: "#ac365d", y: "#ffdf69", o: "#f59a3c",
  v: "#e394ff", a: "#a75aff", g: "#bcff73", c: "#53cdff", k: "#030919",
};

const sprites = {
  "@": [
    "     tttt  ",
    "    ttd    ",
    "   wwwww   ",
    "  wwwwwwb  ",
    "  wkkkkkb  ",
    "  bkttktb  ",
    "  bbbbbbb  ",
    "tttttttt   ",
    " ddbwwwbd  ",
    "  tbbdbbt  ",
    "   bb bb   ",
  ],
  e: [
    " r       r ",
    " rr     rr ",
    "rprrrrrrprr",
    "mrrrrrrrrrm",
    " rkkrrrkkr ",
    " rkwkkkwkr ",
    " mrkkkkkrm ",
    "  rrppprr  ",
    "  mrrrrrm  ",
    "  rr   rr  ",
  ],
  "!": ["  www  ","  www  ","  www  ","  yyy  ","  yyy  ","   y   ","       ","  yyy  ","  yyy  "],
  "♀": [
    "      yyyy ",
    "     yywwyy",
    "     yw  yy",
    "     yy  yy",
    "    yyyyyy ",
    "   yyyooo  ",
    "  yyy      ",
    " yyyyy     ",
    "yyy oy     ",
    " yy        ",
    "  yy       ",
  ],
  "+": ["  yyyyyy  "," yyooooyy "," yooyyooy "," yooyyooy "," yoykkyoy "," yoykkyoy "," yooyyooy "," yooyyooy "," yyyyyyyy "],
  "'": ["  yyyyyy  "," yy    yy "," y      y "," y      y "," y      y "," y      y "," y      y "," y      y "],
  ">": ["ttttttttt","tt     tt","tt  t  tt","tt  tt  t","  wwwwwtt","tt  tt  t","tt  t  tt","tt     tt","ttttttttt"],
  "░": ["   vvvv   ","  vaaavv  "," vv   aav "," va vv av "," v va ava "," av  a vv "," va vv av "," va   avv ","  vaaavv  ","   vvvv   "],
  "Ω": ["    cc","   cc ","  cw  "," cwwcc","   wc ","  cc  "," cc   "],
  "▒": ["    g    "," g     g ","   g     ","  ggg gg ","ggg ggggg"," ggg ggg "],
  i: ["   y   ","  yw   "," oywyo ","oywwwyo"," oyyyo ","  ooo  ","   o   ","  bbb  "],
  "◘": ["yyyyyyyy","y      y","y  yy  y","y yyyy y","y  yy  y","y      y","yyyyyyyy"],
  "=": ["bbbbbbbb"," b    b ","bbbbbbbb"],
};

function sprite(ctx, rows) {
  rows.forEach((row, y) => {
    for (let x = 0; x < row.length; x++) {
      if (row[x] === " ") continue;
      ctx.fillStyle = ink[row[x]];
      ctx.fillRect(x - row.length / 2, y - rows.length / 2, 1.05, 1.05);
    }
  });
}

function tile(ctx, {glyph, visible, strike}, seed) {
  ctx.globalAlpha = visible ? 1 : .45;
  if (glyph === "#") {
    // A broad cap over two courses of stone.
    ctx.fillStyle = "#244565";
    ctx.fillRect(-5.8, -5.8, 11.6, 11.6);
    ctx.fillStyle = seed % 3 ? "#43719b" : "#5084aa";
    ctx.fillRect(-5.8, -5.8, 11.6, 7.5);
    ctx.fillStyle = "#93d6ff";
    ctx.fillRect(-5.8, -5.8, 11.6, 1);
    ctx.fillStyle = "#172941";
    ctx.fillRect(seed % 2 ? -2 : 2, 1.6, .8, 4);
    ctx.fillStyle = "#629cc5";
    ctx.fillRect(-4, -3, 2, .8);
  } else {
    ctx.fillStyle = strike ? "#611e39" : (seed % 2 ? "#102338" : "#102035");
    ctx.fillRect(-5.9, -5.9, 11.8, 11.8);
    if (glyph === ".") {
      ctx.fillStyle = "#5481a1";
      ctx.fillRect(-.65, -.65, 1.3, 1.3);
    }
    if (sprites[glyph]) sprite(ctx, sprites[glyph]);
  }
  if (strike) {
    ctx.strokeStyle = ink.r;
    ctx.lineWidth = 1;
    ctx.strokeRect(-5.5, -5.5, 11, 11);
    if (glyph === ".") {
      ctx.beginPath();
      ctx.moveTo(-3, -3); ctx.lineTo(3, 3);
      ctx.moveTo(3, -3); ctx.lineTo(-3, 3);
      ctx.stroke();
    }
  }
}

export function draw(canvas, frame, wide) {
  const width = canvas.width = canvas.clientWidth;
  const height = canvas.height = canvas.clientHeight;
  const ctx = canvas.getContext("2d");
  const rows = wide ? 15 : 9;
  const columns = wide ? 19 : 11;
  const size = Math.min(width / columns, height / rows);
  for (const cell of frame.tiles) {
    const { x, y } = cell;
    if (Math.abs(x) > columns / 2 || Math.abs(y) > rows / 2) continue;
    ctx.save();
    ctx.translate(width / 2 + x * size, height / 2 + y * size);
    ctx.scale(size / 12, size / 12);
    tile(ctx, cell, frame.position[0] + x + (frame.position[1] + y) * 7);
    ctx.restore();
  }

  // Facing stays readable even if a door or enemy occupies the next cell.
  ctx.translate(width / 2, height / 2);
  ctx.scale(size / 12, size / 12);
  ctx.rotate(Math.atan2(frame.facing[1], frame.facing[0]));
  ctx.fillStyle = ink.t;
  ctx.beginPath();
  ctx.moveTo(5.5, -2.4); ctx.lineTo(8.4, 0); ctx.lineTo(5.5, 2.4);
  ctx.fill();
}

export function hearts(hp, max) {
  return Array.from({length: max}, (_, n) => `<svg class="${hp <= n ? "empty" : ""}" aria-hidden="true" viewBox="0 0 11 10"><path d="M1 1h1V0h2v1h1v1h1V1h1V0h2v1h1v1h1v3h-1v1H9v1H8v1H7v1H6v1H5V9H4V8H3V7H2V6H1V5H0V2h1z"/></svg>`).join("");
}
