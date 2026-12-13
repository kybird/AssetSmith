// 마스크 자국 유지 전이 계약 테스트 ('눈자리 마스크' 카드).
//
// Case 96 결함: 확정('이 부분으로 확정')과 동시에 자국이 사라졌다. 이 테스트는
// maskFlow 의 유지/소거 계약을 단언한다 — 실제 화면(오버레이 렌더)은
// SheetView.test.tsx·Inspector.test.tsx, 실압(AC #1·#2)은 오케스트레이터가 본다.

import { describe, expect, it } from "vitest";
import type { MaskResult } from "./mask";
import {
  EMPTY_MASK,
  maskAfterApprove,
  maskApplied,
  maskOnSelectionChange,
  maskVisible,
} from "./maskFlow";

const mask: MaskResult = {
  maskPng: "data:image/png;base64,QUJD",
  areaPercent: 4.2,
  width: 832,
  height: 1216,
};

const painted = maskApplied(mask, "D:\\착상\\base_ok.png");

describe("마스크 확정 — 자국을 올리고 기준 경로를 찍는다", () => {
  it("결과와 승인본 경로가 있으면 자국이 올라간다", () => {
    expect(painted).toEqual({ result: mask, forPath: "D:\\착상\\base_ok.png" });
  });

  it("비우고 닫으면(null) 자국이 지워진다 — 전체 지우기·빈 채 닫기", () => {
    expect(maskApplied(null, "D:\\착상\\base_ok.png")).toEqual(EMPTY_MASK);
  });

  it("승인본이 없는 그림에는 자국을 못 올린다", () => {
    expect(maskApplied(mask, null)).toEqual(EMPTY_MASK);
  });
});

describe("자국 유지 — 확정·승인·왕복에서 사라지지 않는다 (AC #1, Case 96)", () => {
  it("재생성 후보 승인 뒤에도 자국은 남는다 — 기준 경로만 새 승인본으로 갱신", () => {
    const after = maskAfterApprove(painted, "D:\\착상\\다시_ok.png");
    expect(after.result).toBe(mask); // 자국 그림은 그대로
    expect(after.forPath).toBe("D:\\착상\\다시_ok.png"); // 기준은 새 승인본
    // 갱신 뒤에도 새 승인본 위에서는 보이고(신선), 실행도 막히지 않는다.
    expect(maskVisible(after, "D:\\착상\\다시_ok.png")).toBe(true);
  });

  it("자국이 없으면 승인이 아무 것도 갱신하지 않는다", () => {
    expect(maskAfterApprove(EMPTY_MASK, "D:\\착상\\다시_ok.png")).toEqual(EMPTY_MASK);
    expect(maskAfterApprove(painted, null)).toEqual(painted);
  });

  it("같은 캐릭터의 칸 왕복(동작 칸·정의 패널)은 자국을 유지한다", () => {
    expect(maskOnSelectionChange(painted, "char-1", "char-1")).toBe(painted);
  });

  it("캐릭터가 바뀌면 자국을 치운다 — 다른 캐릭터의 그림 위에 둘 수 없다", () => {
    expect(maskOnSelectionChange(painted, "char-1", "char-2")).toEqual(EMPTY_MASK);
  });
});

describe("자국 표시 판정 — 자국을 칠했던 바로 그 승인본 위에만 얹는다", () => {
  it("같은 경로일 때만 보인다", () => {
    expect(maskVisible(painted, "D:\\착상\\base_ok.png")).toBe(true);
    expect(maskVisible(painted, "D:\\착상\\다른_그림.png")).toBe(false);
  });

  it("자국·경로가 없으면 보이지 않는다", () => {
    expect(maskVisible(EMPTY_MASK, "D:\\착상\\base_ok.png")).toBe(false);
    expect(maskVisible(painted, null)).toBe(false);
    expect(maskVisible(EMPTY_MASK, null)).toBe(false);
  });
});
