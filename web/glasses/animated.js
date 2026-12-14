// The game supplies animated glyph positions and its baked light texture.
// Cache coloured glyphs at an integer multiple of Unscii's native 8px grid.
function painter(canvas) {
  const ctx = canvas.getContext("2d", {alpha: false});
  const atlas = document.createElement("canvas");
  atlas.width = atlas.height = 512;
  const ink = atlas.getContext("2d");
  ink.font = "16px Unscii, monospace";
  ink.textAlign = "center";
  ink.textBaseline = "middle";
  const glyphs = new Map();
  const glow = document.createElement("canvas");
  const light = glow.getContext("2d");
  let pixels;

  function paint(scene) {
    const data = scene.sprites();
    const [zoom, tilt, rotation, gx, gy, cols, rows] = data;
    const width = canvas.clientWidth, height = canvas.clientHeight;
    if (canvas.width !== width || canvas.height !== height) {
      canvas.width = width;
      canvas.height = height;
    }
    // At the glasses' 600 × 600 viewport the board is 552 pixels across.
    // Match the regular game's 16 px cell and scale down on smaller screens.
    const unit = Math.min(width * 16 / 552, height / 28);
    const size = unit * zoom;
    const cx = Math.round(width / 2), cy = Math.round(height / 2);
    ctx.fillStyle = "#000";
    ctx.fillRect(0, 0, width, height);
    ctx.imageSmoothingEnabled = tilt !== 0;
    for (let i = 7; i < data.length; i += 5) {
      const x = cx + data[i] * unit, y = cy + data[i + 1] * unit;
      const code = data[i + 2], rgb = data[i + 3];
      const key = code * 0x1000000 + rgb;
      let index = glyphs.get(key);
      if (index === undefined) {
        if (glyphs.size === 1024) {
          glyphs.clear();
          ink.clearRect(0, 0, 512, 512);
        }
        glyphs.set(key, index = glyphs.size);
        ink.fillStyle = "#" + rgb.toString(16).padStart(6, "0");
        ink.fillText(String.fromCodePoint(code), (index % 32) * 16 + 8, (index >> 5) * 16 + 8);
      }
      const sx = (index % 32) * 16, sy = (index >> 5) * 16;
      ctx.globalAlpha = data[i + 4];
      if (tilt) {
        ctx.save();
        ctx.translate(x, y);
        ctx.rotate(tilt);
        ctx.drawImage(atlas, sx, sy, 16, 16, -size/2, -size/2, size, size);
        ctx.restore();
      } else {
        ctx.drawImage(atlas, sx, sy, 16, 16, x - size/2, y - size/2, size, size);
      }
    }
    ctx.globalAlpha = 1;
    const rgba = scene.glow();
    if (rgba) {
      if (!pixels || glow.width !== cols || glow.height !== rows) {
        glow.width = cols;
        glow.height = rows;
        pixels = light.createImageData(cols, rows);
      }
      pixels.data.set(rgba);
      light.putImageData(pixels, 0, 0);
    }
    ctx.save();
    ctx.translate(cx + gx * unit, cy + gy * unit);
    ctx.rotate(rotation);
    ctx.imageSmoothingEnabled = true;
    ctx.globalCompositeOperation = "lighter";
    ctx.drawImage(glow, 0, 0, cols * size, rows * size);
    ctx.restore();
    if (Math.abs(Math.atan2(Math.sin(rotation), Math.cos(rotation))) > .001) {
      compass(ctx, width - 52, height - 52, rotation);
    }
  }
  return paint;
}

// Like the regular game, show directions only while a portal has turned the view.
function compass(ctx, x, y, rotation) {
  ctx.save();
  ctx.fillStyle = "rgba(5,5,5,.8)";
  ctx.strokeStyle = "#666";
  ctx.beginPath();
  ctx.arc(x, y, 36, 0, 2 * Math.PI);
  ctx.fill();
  ctx.stroke();
  ctx.font = "14px monospace";
  ctx.textBaseline = "middle";
  ctx.textAlign = "center";
  for (const letter of "NESW") {
    ctx.fillStyle = letter === "N" ? "#ff4d4d" : "white";
    ctx.fillText(letter, x + 26 * Math.sin(rotation), y - 26 * Math.cos(rotation));
    rotation += Math.PI / 2;
  }
  ctx.restore();
}

// Use the host contract of the WebGL game, but run locally on the board.
// One animation callback at a time, none while idle or in a menu.
export function animate(canvas, Scene, map, intro, host, swipes) {
  const paint = painter(canvas);
  let scene = new Scene(map, host.wide, intro);
  let ready = false, request = 0, last, tail = 0;
  function tick(now) {
    request = 0;
    if (host.paused) return;
    try {
      const elapsed = last == null ? 0 : now - last;
      // A swipe can skip the title. Only restart before the first playable
      // frame, never during an in-game map change or defeat sequence.
      if (intro && host.moves.length) {
        scene.free();
        scene = new Scene(map, host.wide, false);
        intro = false;
      }
      if (!(ready && host.moves.length) && elapsed > 0 && elapsed < 30) {
        request = requestAnimationFrame(tick);
        return;
      }
      last = now;
      if (ready && host.moves.length) {
        host.step = host.moves.shift();
        scene.input(...swipes[host.step]);
        ready = false;
      }
      const flags = scene.advance(elapsed, host.wide);
      if (!ready && (flags & 1)) {
        ready = true;
        intro = false;
        host.status(JSON.parse(scene.status()));
      }
      paint(scene);
      if (flags & 2) tail = 350;
      else tail -= elapsed;
      if (tail > 0 || host.moves.length) request = requestAnimationFrame(tick);
      else last = undefined;
    } catch (error) { host.failed(error); }
  }

  host.wake = () => {
    if (host.paused) {
      cancelAnimationFrame(request);
      request = 0;
      last = undefined;
    } else {
      tail = 350;
      if (!request) request = requestAnimationFrame(tick);
    }
  };
  host.wake();
  return () => {
    cancelAnimationFrame(request);
    scene.free();
  };
}
