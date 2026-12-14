// 설정 표 해상도 덮어쓰기 — 고정 방법(걷기) 정리 계약 (2026-12-14 카드
// '설정 표 걷기 해상도 덮어쓰기 행 정리'). 걷기 프레임(셀) 크기는 생성 규격
// WALK_SHEET.cell 로 파이프라인이 고정한다 — 표의 편집 칸은 거짓 조작이므로
// 고정 안내로 대체했고, dimsFor 는 고정 방법의 덮어쓰기를 무시한다.
import { describe, expect, it } from "vitest";
import { METHODS } from "../catalog/methods";
import { dimsFor, isDimsFixed, type GenerationSettings } from "./GenerationSettings";

describe("설정 표 해상도 — 고정 방법(걷기) 행 정리", () => {
  it("걷기만 고정이고 나머지 해상도 있는 방법은 덮어쓸 수 있다", () => {
    const fixed = METHODS.filter((m) => isDimsFixed(m));
    expect(fixed.map((m) => m.id)).toEqual(["character-walk"]);
    for (const m of METHODS) {
      if (m.defaultDims === null || m.id === "character-walk") continue;
      expect(isDimsFixed(m), m.id).toBe(false);
    }
  });

  it("고정 방법은 표시할 기본 해상도(defaultDims)가 반드시 있다 — 행 렌더 전제", () => {
    for (const m of METHODS) {
      if (isDimsFixed(m)) {
        expect(m.defaultDims, `${m.id} 고정 행은 defaultDims 가 필요하다`).not.toBeNull();
      }
    }
  });

  it("dimsFor 는 걷기의 덮어쓰기를 무시한다 — 옛 저장의 무효 값 무력화", () => {
    const settings: GenerationSettings = {
      prompt: "p",
      negative: "n",
      dimsOverride: {
        "character-walk": { width: 4096, height: 4096 },
      },
    };
    const walk = METHODS.find((m) => m.id === "character-walk");
    expect(walk?.defaultDims).not.toBeNull();
    expect(dimsFor(settings, "character-walk", walk?.defaultDims ?? null)).toEqual(
      walk?.defaultDims ?? null,
    );
  });

  it("덮어쓰기 가능 방법(character-still)의 기존 계약은 그대로다", () => {
    const settings: GenerationSettings = {
      prompt: "p",
      negative: "n",
      dimsOverride: { "character-still": { width: 1024, height: 1024 } },
    };
    expect(
      dimsFor(settings, "character-still", { width: 832, height: 1216 }),
    ).toEqual({ width: 1024, height: 1024 });
    expect(dimsFor({ ...settings, dimsOverride: {} }, "character-still", null)).toBeNull();
  });
});
