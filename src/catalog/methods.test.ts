// 방법 카탈로그 무결성 — 설계 §5 시험: 모든 항목이 존재하는 명령을 가리키고
// 요약·잘하는 것·한계가 비어 있지 않다. T4Direction1024(실험 변형)는
// user_facing 규칙에 따라 카탈로그에 없다.
import { describe, expect, it } from "vitest";
import { WALK_SHEET } from "../state/projectStore";
import {
  KNOWN_COMMANDS,
  METHODS,
  methodsForScreen,
} from "./methods";
// 화면 소스(읽기 전용 — appCss.test.ts 의 ?raw 패턴) — 카탈로그 command 가
// 화면이 실제로 부르는 명령인지 정적 문자열 대조한다. 근거: 2026-12-13 카드
// '걷기 방법 카드 설명 갱신' — 걷기 카드가 옛 t5 경로를 안내했으나 화면은
// walk_generate_hd_sheet 를 invoke 한다.
import studioSrc from "../studio/CharacterStudio.tsx?raw";

const invokedInStudio = new Set(
  [...studioSrc.matchAll(/\binvoke\s*(?:<[^()'"]*>)?\(\s*"([a-z_0-9]+)"/g)].map(
    (m) => m[1],
  ),
);

describe("방법 카탈로그 무결성", () => {
  it("모든 항목이 존재하는 백엔드 명령을 가리킨다", () => {
    for (const m of METHODS) {
      const base = m.command.match(/^([a-z_]+)\(/)?.[1] ?? m.command;
      expect(KNOWN_COMMANDS).toContain(base);
    }
  });

  it("요약·방법·잘하는 것·한계·필요한 것이 비어 있지 않다", () => {
    for (const m of METHODS) {
      expect(m.summary.trim(), `${m.id} summary`).not.toBe("");
      expect(m.how.trim(), `${m.id} how`).not.toBe("");
      expect(m.goodFor.length, `${m.id} goodFor`).toBeGreaterThan(0);
      expect(m.limits.length, `${m.id} limits`).toBeGreaterThan(0);
      expect(m.needs.trim(), `${m.id} needs`).not.toBe("");
    }
  });

  it("한계 항목에 근거 표기(Case·주석 번호)가 포함된 방법이 있다", () => {
    // 근거 주석은 빌드 후 사라지므로, 한계 문구가 기록된 사실(Case 번호·계약)을
    // 참조하는 항목이 최소 1개 존재하는 것으로 구조 검증한다.
    const withBasis = METHODS.filter((m) =>
      m.limits.some((l) => l.includes("Case") || l.includes("loud") || l.includes("16 또는 32")),
    );
    expect(withBasis.length).toBeGreaterThan(0);
  });

  it("모든 화면이 방법을 1개 이상 가진다", () => {
    for (const screen of ["icons", "character", "tiles", "textures", "vfx"] as const) {
      expect(methodsForScreen(screen).length, screen).toBeGreaterThan(0);
    }
  });

  it("캐릭터 단계는 ①②③ 순서로 정렬되어 있다", () => {
    const steps = methodsForScreen("character").map((m) => m.step);
    expect(steps).toEqual(["① 기본 한 장", "② 방향", "③ 걷기"]);
  });

  it("걷기 카드는 고해상도 경로 계약을 고정한다 (walk_generate_hd_sheet)", () => {
    const walk = METHODS.find((m) => m.id === "character-walk");
    expect(walk?.command).toBe("walk_generate_hd_sheet");
    // 카드 기본 해상도 == 화면 invoke 가 실제 보내는 셀 크기(WALK_SHEET.cell)
    expect(walk?.defaultDims).toEqual({
      width: WALK_SHEET.cell,
      height: WALK_SHEET.cell,
    });
    expect(walk?.summary).not.toContain("참고용");
  });

  it("캐릭터 카드의 command 는 화면이 실제로 부르는 명령과 같다", () => {
    for (const m of methodsForScreen("character")) {
      const base = m.command.match(/^([a-z_]+)\(/)?.[1] ?? m.command;
      expect(invokedInStudio, `${m.id} → ${base}`).toContain(base);
    }
    // 옛 4방향 참고용 경로는 화면이 부르지 않는다 — 백엔드 폴백 소유
    // (CharacterStudio.tsx 주석 "프론트는 걷기 HD 본대만 안다").
    expect(invokedInStudio.has("t5_generate_walksheet")).toBe(false);
  });

  it("실험 변형(t4_direction_1024)은 카탈로그에 없다 (user_facing 규칙)", () => {
    expect(METHODS.some((m) => m.command.includes("1024"))).toBe(false);
  });
});
