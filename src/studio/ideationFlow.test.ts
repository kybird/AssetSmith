// 착상·시트 흐름 계약 테스트 ('착상·시트 흐름' 카드) — 칸→슬롯 주소, 방향 뷰 게이트,
// 착상→기준 자세 확정→방향 시트 승인의 상태 전이 사슬. 생성 invoke(t3·t4)은
// 컨테이너 소유라 여기선 상태만 증명한다 — 실압(AC #1·#2)은 오케스트레이터가 본다.

import { describe, expect, it } from "vitest";
import { newCharacter } from "../state/projectStore";
import { isIncubating } from "./sheetLogic";
import {
  confirmBasePoseTransition,
  confirmDirectionsTransition,
  directionsReady,
  sheetCellSlot,
  viewFilled,
} from "./ideationFlow";

describe("칸 → 만들기 슬롯 주소 — 칸의 조작은 기존 만들기 흐름을 그 슬롯으로 재사용한다", () => {
  it("기준 자세 칸은 base 슬롯, 방향 뷰 칸 네 개는 모두 directions 슬롯이다", () => {
    expect(sheetCellSlot("basePose")).toBe("base");
    expect(sheetCellSlot("front")).toBe("directions");
    expect(sheetCellSlot("left")).toBe("directions");
    expect(sheetCellSlot("right")).toBe("directions");
    expect(sheetCellSlot("back")).toBe("directions");
  });
});

describe("방향 뷰 생성 게이트 — 기준 자세가 확정돼야 방향 시트를 만든다", () => {
  it("기준 자세가 없으면 막고 이유를 말한다", () => {
    const g = directionsReady(null);
    expect(g.ok).toBe(false);
    expect(g.reason).toContain("기준 자세");
    expect(directionsReady("").ok).toBe(false);
    expect(directionsReady("   ").ok).toBe(false);
  });

  it("기준 자세가 있으면 통과한다", () => {
    expect(directionsReady("D:\\착상\\base_ok.png").ok).toBe(true);
    expect(directionsReady(" D:\\착상\\base_ok.png ").reason).toBe("");
  });
});

describe("착상 → 확정 → 방향 흐름 상태 전이 — 사슬로 이어진다 (카드 지시서)", () => {
  const onion = newCharacter("오니언", "an onion sprite");

  it("착상 전 캐릭터는 방향 뷰를 만들 수 없다", () => {
    expect(isIncubating(onion)).toBe(true);
    expect(directionsReady(onion.definition.basePosePath).ok).toBe(false);
  });

  it("기준 자세 확정 = 정의 basePosePath 기록 — 시트가 시작되고 방향 게이트가 열린다", () => {
    const confirmed = confirmBasePoseTransition(onion, "D:\\착상\\base_ok.png");
    expect(confirmed.definition.basePosePath).toBe("D:\\착상\\base_ok.png");
    expect(isIncubating(confirmed)).toBe(false);
    expect(directionsReady(confirmed.definition.basePosePath).ok).toBe(true);
  });

  it("방향 시트 승인 = 뷰 4칸 채움 (1번 카드 승격 규약 그대로) — 칸 배치까지", () => {
    const confirmed = confirmBasePoseTransition(onion, "D:\\착상\\base_ok.png");
    const viewsFilledChar = confirmDirectionsTransition(confirmed, "D:\\시트\\dir_sheet.png");
    expect(viewsFilledChar.definition.views).toHaveLength(4);
    for (const v of viewsFilledChar.definition.views) {
      expect(v.imagePath).toBe("D:\\시트\\dir_sheet.png");
    }
    expect(viewFilled(viewsFilledChar, "front")).toBe(true);
    expect(viewFilled(viewsFilledChar, "left")).toBe(true);
    expect(viewFilled(viewsFilledChar, "right")).toBe(true);
    expect(viewFilled(viewsFilledChar, "back")).toBe(true);
  });

  it("확정→확정 교체가 바로 된다 — 이전 기준 자세는 파일로 남고 경로만 바뀐다", () => {
    const first = confirmBasePoseTransition(onion, "D:\\착상\\원본.png");
    const replaced = confirmBasePoseTransition(first, "D:\\착상\\다시.png");
    expect(replaced.definition.basePosePath).toBe("D:\\착상\\다시.png");
    expect(replaced.definition.basePosePath).not.toBe("D:\\착상\\원본.png");
  });
});
