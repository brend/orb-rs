// The clock uses animation timestamps (milliseconds), independent of canvas size and game code.
export function createClock(updateHz, drawHz, update, draw) {
  for (const rate of drawHz == null ? [updateHz] : [updateHz, drawHz]) {
    if (!Number.isInteger(rate) || rate < 1 || rate > 1000)
      throw new RangeError("Rates must be whole numbers from 1 to 1000 Hz");
  }
  const step = 1000 / updateHz;
  const drawStep = drawHz == null ? 0 : 1000 / drawHz;
  let previous, nextDraw, accumulated = 0;
  return {
    resume() { previous = undefined; },
    frame(now) {
      if (previous === undefined) {
        previous = now;
        nextDraw = now;
      }
      // Bound catch-up after a visible tab stalls, without changing the fixed delta.
      accumulated += Math.min(Math.max(0, now - previous), 8 * step);
      previous = now;
      while (accumulated + 1e-8 >= step) {
        update(step / 1000);
        accumulated = Math.max(0, accumulated - step);
      }
      if (!drawStep || now + 1e-8 >= nextDraw) {
        draw(accumulated / step);
        if (drawStep) nextDraw += (1 + Math.floor((now + 1e-8 - nextDraw) / drawStep)) * drawStep;
      }
    },
  };
}

export async function startGame(canvas, wasmUrl, { updateHz = 60, drawHz, keys = [] } = {}) {
  const ctx = canvas.getContext("2d");
  if (!ctx) throw new Error("Canvas 2D is unavailable");
  const held = new Set(), pressed = new Set(), captured = new Set(keys);
  const decoder = new TextDecoder();
  let memory;
  const string = (ptr, len) => decoder.decode(new Uint8Array(memory.buffer, ptr, len));
  const color = (ptr, len) => { ctx.fillStyle = string(ptr, len); };
  const imports = {
    key_held: (ptr, len) => held.has(string(ptr, len)),
    key_pressed: (ptr, len) => pressed.has(string(ptr, len)),
    clear(ptr, len) {
      color(ptr, len);
      ctx.fillRect(0, 0, canvas.width, canvas.height);
    },
    rect(x, y, w, h, ptr, len) {
      color(ptr, len);
      ctx.fillRect(x, y, w, h);
    },
    circle(x, y, radius, ptr, len) {
      color(ptr, len);
      ctx.beginPath();
      ctx.arc(x, y, radius, 0, Math.PI * 2);
      ctx.fill();
    },
    text(x, y, size, ptr, len, cp, cl) {
      color(cp, cl);
      ctx.font = "600 " + size + "px ui-monospace, monospace";
      ctx.fillText(string(ptr, len), x, y);
    },
  };
  const response = await fetch(wasmUrl);
  if (!response.ok) throw new Error("Could not load game (" + response.status + ")");
  const { instance } = await WebAssembly.instantiate(await response.arrayBuffer(), { orb: imports });
  const api = instance.exports;
  memory = api.memory;
  const clock = createClock(updateHz, drawHz, seconds => {
    api.orb_update(seconds);
    pressed.clear();
  }, alpha => api.orb_draw(alpha));

  const listeners = new AbortController();
  const options = { signal: listeners.signal };
  function resetKeys() { held.clear(); pressed.clear(); }
  canvas.addEventListener("keydown", event => {
    if (captured.has(event.code)) event.preventDefault();
    if (!event.repeat && !held.has(event.code)) pressed.add(event.code);
    held.add(event.code);
  }, options);
  canvas.addEventListener("keyup", event => {
    if (captured.has(event.code)) event.preventDefault();
    held.delete(event.code);
  }, options);
  canvas.addEventListener("blur", resetKeys, options);
  window.addEventListener("blur", resetKeys, options);
  let frameId;
  function frame(now) {
    if (document.hidden) return;
    clock.frame(now);
    frameId = requestAnimationFrame(frame);
  }
  function visibility() {
    cancelAnimationFrame(frameId);
    resetKeys();
    clock.resume();
    if (!document.hidden) frameId = requestAnimationFrame(frame);
  }
  document.addEventListener("visibilitychange", visibility, options);
  visibility();
  return () => { listeners.abort(); cancelAnimationFrame(frameId); };
}
