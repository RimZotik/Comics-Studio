import { test } from "node:test";
import assert from "node:assert/strict";
import { sources, wheel, nextStep } from "../src/shared/flow.mjs";
test("Чужие скрытые комиксы недоступны даже с обложкой", () => {
  const rows = [
    { id: "a", cover: "a" },
    { id: "b", cover: "b", private: true },
    { id: "c", cover: "c" },
    { id: "d" },
  ];
  assert.deepEqual(sources(rows, "a"), [rows[2]]);
});
test("Первое согласование не запускает отрисовку", () =>
  assert.equal(nextStep("idea", false), "Утвердить идею"));
test("Готовая обложка не заменяется", () =>
  assert.equal(nextStep("plan", true), "Утвердить и рисовать"));
test("Галерея и увеличенный просмотр прокручиваются независимо", () => {
  assert.equal(wheel(0, 100, true, 1), 0);
  assert.equal(wheel(0, 100, false, 1.5), 0);
  assert.equal(wheel(-35, 2, false, 1.5), -1);
  assert.equal(wheel(0, 99, false, 1), 1);
  assert.equal(wheel(1, 1, false, 1), 0);
});
