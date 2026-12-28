// The stock browser constructor ignores sensorId and reports the phone's
// orientation. Only subscribe once the glasses have installed their wrapper.
export function hasBand() {
  return typeof window.RelativeOrientationSensor === "function" &&
    window.RelativeOrientationSensor.__imuQuatWrapped === true;
}

// World up in the band's local XZ plane. Ignore nearly vertical forearms,
// where gravity cannot distinguish rotation about the forearm (local Y).
export function roll(q, order) {
  if (!q || q.length !== 4) return null;
  const [x, y, z, w] = order === "xyzw" ? q : [q[1], q[2], q[3], q[0]];
  const across = 2 * (x * z - w * y);
  const up = 1 - 2 * (x * x + y * y);
  return Math.hypot(across, up) >= .45 ? Math.atan2(across, up) : null;
}

function distance(a, b) {
  return Math.abs(Math.atan2(Math.sin(a - b), Math.cos(a - b)));
}

// Hold a deliberate twist for the alternate view. This never spends a turn.
export function watchWrist(onZoom, onError) {
  let sensor, timeout, previous, stableSince, neutral;
  let twisted = false;
  function stop() {
    clearTimeout(timeout);
    if (sensor) {
      sensor.onreading = sensor.onerror = null;
      sensor.stop();
      sensor = null;
    }
  }
  function fail() {
    stop();
    onError();
  }
  function watchdog() {
    clearTimeout(timeout);
    timeout = setTimeout(fail, 8000);
  }
  try {
    if (!hasBand()) throw new Error("No wrist sensor");
    const Ctor = window.RelativeOrientationSensor;
    sensor = new Ctor({sensorId: "emg-wrist"});
    const start = performance.now();
    sensor.onreading = () => {
      watchdog();
      const angle = roll(sensor.quaternion, Ctor.__imuQuatOrder);
      const now = performance.now();
      if (now - start < 1200) return;
      if (neutral == null) {
        if (angle == null || previous == null || distance(angle, previous) > .07) stableSince = now;
        previous = angle;
        if (now - stableSince >= 450) neutral = angle;
        return;
      }
      const next = angle != null && distance(angle, neutral) > (twisted ? .34 : .75);
      if (next !== twisted) onZoom(twisted = next);
    };
    sensor.onerror = fail;
    watchdog();
    sensor.start();
  } catch {
    fail();
  }
  return stop;
}
