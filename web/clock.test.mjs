import assert from "node:assert/strict";
import test from "node:test";
import { createClock } from "./orb.js";

test("tripling the draw rate leaves simulation speed unchanged", () => {
  for (const [cap, expectedDraws] of [[30, 31], [90, 91], [undefined, 121]]) {
    let ticks = 0, draws = 0;
    const clock = createClock(60, cap, seconds => {
      assert.equal(seconds, 1 / 60);
      ticks++;
    }, alpha => {
      assert.ok(alpha >= 0 && alpha < 1);
      draws++;
    });
    for (let frame = 0; frame <= 120; frame++) clock.frame(frame * 1000 / 120);
    assert.equal(ticks, 60);
    assert.equal(draws, expectedDraws);
  }
});

test("resuming preserves the partial step and skips hidden time", () => {
  let ticks = 0;
  const clock = createClock(50, undefined, () => ticks++, () => {});
  clock.frame(0);
  clock.frame(15);
  clock.resume();
  clock.frame(10000);
  assert.equal(ticks, 0);
  clock.frame(10005);
  assert.equal(ticks, 1);
});
