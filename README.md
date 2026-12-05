# Orb

Orb is a Rust ECS and fixed-step scene runtime for browser games. Breakout is its playable example.

## Run Breakout

From the repository root:

```sh
rustup target add wasm32-unknown-unknown
cargo build --release --example breakout --target wasm32-unknown-unknown
python3 -m http.server 8000 --bind 127.0.0.1
```

Open [Breakout](http://127.0.0.1:8000/examples/breakout/). Use the arrow keys to move and Space to serve or restart. Click the board to restore keyboard focus. Clear all 45 bricks before you lose three balls.

## Create a game

Use the [Breakout scene](examples/breakout/game.rs) and its [HTML entry point](examples/breakout/index.html) as a working example.

1. Implement `orb_rs::game::Scene`. Populate the new ECS world in `enter`. Move entities in `update` using the fixed duration in seconds. Return `Some(Box::new(next_scene))` to replace the current scene and world between ticks.
2. Read physical key codes through `Keyboard::held` and `Keyboard::pressed`. A tap between updates survives until the next tick. Several catch-up ticks consume that press once.
3. Draw from the world with `Canvas::clear`, `rect`, `circle`, and `text`. Colors are CSS strings. The draw method receives the fraction of a tick elapsed for games that interpolate between stored positions.
4. Export the initial scene with `orb_rs::browser_game!(YourScene::default())` in a Wasm `cdylib`. Serve its Wasm file, a focusable canvas, and [the browser host](web/orb.js) over HTTP.

```js
import { startGame } from "./orb.js";
const canvas = document.querySelector("canvas");
const stop = await startGame(canvas, "./game.wasm", {
  updateHz: 120,
  drawHz: 30,
  keys: ["ArrowLeft", "ArrowRight", "Space"],
});
canvas.focus();
// Call stop() to detach the host when removing the game.
```

The canvas width and height attributes set the logical drawing area. Give the canvas `tabindex="0"` for keyboard events. The keys option suppresses default browser actions for those keys while the canvas has focus.

The browser controls presentation timing. Omit `drawHz` to draw on every animation frame. A drawing cap leaves the fixed step unchanged. Visible stalls run at most eight catch-up ticks per animation frame. Hiding the tab clears keyboard state and suspends the clock until the tab returns.

## Verify

```sh
cargo test --all-targets
cargo test --doc
node --test web/clock.test.mjs
```
