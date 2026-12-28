// The illustration stays still. Only a sparse layer of terminal characters
// drifts, on a low-resolution canvas, until the player enters the dungeon.
function embers(canvas) {
  const ctx = canvas.getContext("2d");
  const glyphs = [".", ".", "+", "'", "*", ":", "·"];
  const sparks = Array.from({ length: 110 }, () => ({
    x: Math.random(), y: Math.random(), speed: 3 + Math.random() * 8,
    glyph: glyphs[Math.floor(Math.random() * glyphs.length)],
  }));
  const still = matchMedia("(prefers-reduced-motion: reduce)");
  if (still.matches) return;
  let previous = -100;
  function draw(now) {
    if (!canvas.isConnected) return;
    if (now - previous >= 60) {
      previous = now;
      const w = canvas.clientWidth, h = canvas.clientHeight;
      if (canvas.width !== w || canvas.height !== h) {
        canvas.width = w;
        canvas.height = h;
      }
      ctx.clearRect(0, 0, w, h);
      const t = now / 1000;
      ctx.font = "bold 14px monospace";
      for (const {x, y, speed, glyph} of sparks) {
        const row = (y * h - t * speed % h + h) % h;
        const col = x * w + 12 * Math.sin(t * .5 + y * 100);
        ctx.globalAlpha = (.55 + .35 * Math.sin(t * 1.4 + x * 57)) * (x < .44 ? .48 : 1);
        ctx.fillStyle = speed > 8 ? "#ffad75" : "#ff4a30";
        ctx.fillText(glyph, Math.round(col), Math.round(row));
      }
    }
    if (!still.matches) requestAnimationFrame(draw);
  }
  draw(0);
}

export function menu(play) {
  const title = document.getElementById("title");
  const buttons = [...title.querySelectorAll("nav button")];
  const fullscreen = document.getElementById("fullscreen");
  const options = document.getElementById("options");
  title.hidden = false;
  embers(document.getElementById("embers"));

  function select(button) {
    for (const item of buttons) item.classList.toggle("current", item === button);
  }
  for (const button of buttons) {
    button.onpointerenter = button.onfocus = () => select(button);
    if (button.hasAttribute("aria-controls")) {
      const panel = document.getElementById(button.getAttribute("aria-controls"));
      button.onclick = () => panel.showModal();
      panel.querySelector(".back").onclick = () => panel.close();
    }
  }
  select(buttons[0]);

  fullscreen.hidden = !document.fullscreenEnabled;
  fullscreen.onclick = async () => {
    if (document.fullscreenElement) await document.exitFullscreen();
    else await document.documentElement.requestFullscreen();
    fullscreen.ariaLabel = document.fullscreenElement ? "Exit fullscreen" : "Enter fullscreen";
  };

  function navigate(event) {
    if (event.ctrlKey || event.metaKey || event.altKey || title.querySelector("dialog[open]")) return;
    const selected = buttons.findIndex(button => button.classList.contains("current"));
    switch (event.key.toLowerCase()) {
      case "w": case "arrowup":
        buttons[(selected + buttons.length - 1) % buttons.length].focus();
        break;
      case "s": case "arrowdown":
        buttons[(selected + 1) % buttons.length].focus();
        break;
      case "enter": case " ":
        if (event.target === fullscreen) return;
        if (!event.repeat) buttons[selected].click();
        break;
      case "f":
        if (!event.repeat && !fullscreen.hidden) fullscreen.click();
        break;
      default: return;
    }
    event.preventDefault();
  }
  document.addEventListener("keydown", navigate);
  document.getElementById("play").onclick = () => {
    document.removeEventListener("keydown", navigate);
    // Use the normal launch URL so a configured game can be bookmarked.
    const params = new URLSearchParams();
    for (const select of options.querySelectorAll("select")) {
      if (select.selectedIndex !== 0) params.set(select.name, select.value.toLowerCase());
    }
    if (params.size) history.replaceState(null, "", "?" + params);
    play();
  };
}
