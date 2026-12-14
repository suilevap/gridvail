// Imported by both pages. Only the glasses page supplies a host on the
// same-origin game frame. The ordinary page retains its own UI and input.
const host = window.frameElement?.gridvail;
export function has_display_host() { return !!host; }
export function display_started(maps) { host.started(JSON.parse(maps)); }
export function display_input() { host.step = host.moves.shift() ?? 0; return host.step; }
export function display_wide() { return host.wide; }
export function display_paused() { return host.paused; }
export function display_status(state) { host.status(JSON.parse(state)); }
