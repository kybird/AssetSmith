// 패널 크기 상태 → 실제 폭·높이 계산 검증 (재작업 ① 자동 시험).
// 상태가 바뀌면 panelSizes 반환값이 그대로 화면 폭·높이 바인딩에 쓰인다.
import { describe, expect, it } from "vitest";
import {
  clampLayout,
  panelSizes,
  LAYOUT_DEFAULTS,
} from "./layout";

describe("panelSizes — 상태 → 화면 폭·높이 (재작업 ①)", () => {
  it("기본값 — 좌 260 · 우 340 · 하단 180", () => {
    expect(panelSizes(LAYOUT_DEFAULTS)).toEqual({
      left: 260,
      right: 340,
      bottom: 180,
    });
  });

  it("상태가 바뀌면 화면 크기가 그 값을 따른다 (드래그 반영)", () => {
    expect(panelSizes({ left: 380, right: 420, bottom: 320 })).toEqual({
      left: 380,
      right: 420,
      bottom: 320,
    });
  });

  it("최소 아래로는 잘라낸다", () => {
    const r = panelSizes({ left: 60, right: 100, bottom: 20 });
    expect(r.left).toBe(180);
    expect(r.right).toBe(240);
    expect(r.bottom).toBe(100);
  });

  it("최대 위로도 잘라낸다", () => {
    const r = panelSizes({ left: 999, right: 800, bottom: 900 });
    expect(r.left).toBe(420);
    expect(r.right).toBe(520);
    expect(r.bottom).toBe(480);
  });

  it("소수는 정수로 반올림한다 (px 바인딩)", () => {
    expect(panelSizes({ left: 260.4, right: 340.6, bottom: 180.5 })).toEqual({
      left: 260,
      right: 341,
      bottom: 181,
    });
  });

  it("clampLayout도 같은 결과 — 두 함수가 한 판정을 공유한다", () => {
    const l = { left: 50, right: 999, bottom: 55 };
    expect(panelSizes(l)).toEqual(clampLayout(l));
  });
});
