// 스튜디오 결합 로직 계약 테스트 — 승인 전이(다음 동작·기준 한 장 자동 채움)·
// 트리 상태 표시·Unity 내보내기 자르기 계획·규격 요약 (결합 카드 AC#2 등).
// DOM·invoke 없는 순수 함수만 단언한다 — 실제 화면 흐름은 오케스트레이터 캡처.

import { describe, expect, it } from "vitest";
import {
  WALK_SHEET,
  DIRECTIONS_SHEET,
  newCharacter,
  applyMarkGenerated,
} from "../state/projectStore";
import {
  approvalTransition,
  approvedCount,
  base64Bytes,
  BASE_DIMS,
  CLIP_METHOD,
  exportPlan,
  exportSummary,
  firstLine,
  formatClock,
  g7VerdictHuman,
  humanBytes,
  initialPlaybackFor,
  kindForClip,
  METHOD_CLIP,
  sheetSize,
  treeClipStatus,
  TREE_STATUS_LABEL,
  verdictHuman,
} from "./studioLogic";

const charWithGenerated = (clipId: "base" | "directions" | "walk", path: string) => {
  const c = newCharacter("기사", "a chibi knight");
  return applyMarkGenerated(c, clipId, path, null);
};

describe("승인 전이 — 승인 → 트리 ✓ → 다음 동작의 기준 한 장 자동 채움 (AC#2)", () => {
  it("기본 승인 → 다음은 방향, 기준 한 장은 기본 승인본 경로", () => {
    const c0 = charWithGenerated("base", "D:\\작업\\character_master\\a.png");
    const t = approvalTransition(c0, "base", "D:\\승인\\base.png", null, 8, "loop");
    expect(t.character.clips.base.status).toBe("approved");
    expect(t.character.clips.base.approvedPath).toBe("D:\\승인\\base.png");
    expect(t.next).not.toBeNull();
    expect(t.next?.clipId).toBe("directions");
    expect(t.next?.referencePath).toBe("D:\\승인\\base.png");
  });

  it("방향 승인 → 다음은 걷기, 기준은 방향 승인본 경로", () => {
    const c1 = charWithGenerated("base", "m.png");
    const t1 = approvalTransition(c1, "base", "base-approved.png", null, 8, "loop");
    const c2 = applyMarkGenerated(t1.character, "directions", "d.png", DIRECTIONS_SHEET);
    const t2 = approvalTransition(c2, "directions", "dir-approved.png", DIRECTIONS_SHEET, 8, "loop");
    expect(t2.character.clips.directions.status).toBe("approved");
    expect(t2.next?.clipId).toBe("walk");
    expect(t2.next?.referencePath).toBe("dir-approved.png");
  });

  it("걷기까지 승인하면 다음 동작은 없다(null)", () => {
    const c1 = charWithGenerated("base", "m.png");
    const t1 = approvalTransition(c1, "base", "b.png", null, 8, "loop");
    const c2 = applyMarkGenerated(t1.character, "directions", "d.png", DIRECTIONS_SHEET);
    const t2 = approvalTransition(c2, "directions", "d-ok.png", DIRECTIONS_SHEET, 8, "loop");
    const c3 = applyMarkGenerated(t2.character, "walk", "w.png", WALK_SHEET);
    const t3 = approvalTransition(c3, "walk", "w-ok.png", WALK_SHEET, 8, "loop");
    expect(t3.character.clips.walk.status).toBe("approved");
    expect(t3.next).toBeNull();
  });

  it("없음 상태에서 승인하면 가드에 걸려 기록은 바뀌지 않는다", () => {
    const c = newCharacter("기사", "p");
    const t = approvalTransition(c, "base", "x.png", null, 8, "loop");
    expect(t.character).toBe(c); // applyApprove 가드 — 승인 기록 없음
    // 다음 미승인 동작은 여전히 기본 — 승인이 실패해도 '다음에 할 일'은 유효하다.
    expect(t.next).toEqual({ clipId: "base", referencePath: null });
  });

  it("승인 시 넘긴 속도·반복이 동작 칸에 기록된다", () => {
    const c = charWithGenerated("base", "m.png");
    const t = approvalTransition(c, "base", "b.png", null, 12, "pingpong");
    expect(t.character.clips.base.fps).toBe(12);
    expect(t.character.clips.base.loop).toBe("pingpong");
  });
});

describe("트리 상태 표시 — 없음·만듦·승인 ✓·파일 없음", () => {
  const yes = () => true;
  const no = () => false;

  it("없음·만듦·승인", () => {
    expect(treeClipStatus({ status: "none", approvedPath: null }, yes)).toBe("none");
    expect(treeClipStatus({ status: "generated", approvedPath: null }, yes)).toBe("generated");
    expect(treeClipStatus({ status: "approved", approvedPath: "a.png" }, yes)).toBe("approved");
  });

  it("승인인데 파일이 없으면 '파일 없음'이 이긴다 (isApprovedFileMissing 연결)", () => {
    expect(treeClipStatus({ status: "approved", approvedPath: "gone.png" }, no)).toBe("missing");
    expect(treeClipStatus({ status: "approved", approvedPath: null }, no)).toBe("missing");
    expect(treeClipStatus({ status: "generated", approvedPath: null }, no)).toBe("generated");
    expect(TREE_STATUS_LABEL.missing).toBe("파일 없음");
  });

  it("캐릭터 줄의 승인 수", () => {
    let c = charWithGenerated("base", "m.png");
    expect(approvedCount(c)).toBe(0);
    const t = approvalTransition(c, "base", "b.png", null, 8, "loop");
    expect(approvedCount(t.character)).toBe(1);
  });
});

describe("Unity 내보내기 계획 — 시트 규격은 projectStore 상수", () => {
  it("걷기 {rows:4, cols:4, cell:32} → 16칸, 4상태×4프레임, 행 우선 좌표", () => {
    const p = exportPlan(WALK_SHEET);
    expect(p.cells.length).toBe(16);
    expect(p.states).toEqual(["front", "left", "right", "back"]);
    expect(p.instances).toEqual([
      [0, 1, 2, 3],
      [4, 5, 6, 7],
      [8, 9, 10, 11],
      [12, 13, 14, 15],
    ]);
    expect(p.cells[0]).toEqual({ sx: 0, sy: 0, state: "front", frame: 0 });
    expect(p.cells[5]).toEqual({ sx: 32, sy: 32, state: "left", frame: 1 });
    expect(sheetSize(WALK_SHEET)).toEqual({ width: 128, height: 128 });
  });

  it("방향 {rows:4, cols:1, cell:32} → 4칸(세로 4행), 상태별 1프레임", () => {
    const p = exportPlan(DIRECTIONS_SHEET);
    expect(p.cells.length).toBe(4);
    expect(p.instances).toEqual([[0], [1], [2], [3]]);
    expect(p.cells[3]).toEqual({ sx: 0, sy: 96, state: "back", frame: 0 });
    expect(sheetSize(DIRECTIONS_SHEET)).toEqual({ width: 32, height: 128 });
  });

  it("null 규격(기본 한 장)은 내보내지 않는다", () => {
    expect(exportPlan(null).cells.length).toBe(0);
    expect(exportSummary(null, 8)[0]).toContain("내보내지 않는다");
  });

  it("규격 요약은 실제 적용되는 fps를 보인다 (기본 8 — 백엔드 기본 10을 숨기지 않는다)", () => {
    const lines = exportSummary(WALK_SHEET, 8);
    expect(lines.join(" ")).toContain("fps 8");
    expect(lines.join(" ")).toContain("meta·manifest에 기록된다");
    expect(exportSummary(WALK_SHEET, 12).join(" ")).toContain("fps 12");
    expect(lines.join(" ")).toContain("셀 32×32");
    expect(lines.join(" ")).toContain("PPU 32");
  });
});

describe("재생 시작 상태·연결 표", () => {
  it("동작 칸의 속도·반복을 되살린다", () => {
    const p = initialPlaybackFor({ fps: 10, loop: "once" });
    expect(p.fps).toBe(10);
    expect(p.loop).toBe("once");
    expect(p.playing).toBe(false);
    expect(p.frame).toBe(0);
  });

  it("동작 ↔ 방법 카탈로그 대응 — 좌측 방법 탭과 인스펙터가 같은 선택을 공유한다", () => {
    expect(CLIP_METHOD.base).toBe("character-still");
    expect(CLIP_METHOD.directions).toBe("character-directions");
    expect(CLIP_METHOD.walk).toBe("character-walk");
    for (const [method, clip] of Object.entries(METHOD_CLIP)) {
      expect(CLIP_METHOD[clip as keyof typeof CLIP_METHOD]).toBe(method);
    }
    expect(kindForClip("base")).toBe("character_master");
    expect(kindForClip("walk")).toBe("character_walk");
  });

  it("기본 한 장 기본 해상도 계약 832×1216 (지워진 캐릭터 화면에서 이어받음)", () => {
    expect(BASE_DIMS).toEqual({ width: 832, height: 1216 });
  });
});

describe("표시 유틸", () => {
  it("바이트·시각·첫 줄", () => {
    expect(humanBytes(512)).toBe("512 B");
    expect(humanBytes(2048)).toBe("2.0 KB");
    expect(humanBytes(3 * 1024 * 1024)).toBe("3.0 MB");
    expect(formatClock(new Date(2026, 0, 1, 6, 2, 3).getTime())).toBe("06:02:03");
    expect(firstLine("첫 줄\n둘째 줄")).toBe("첫 줄");
    expect(base64Bytes("AA==")).toBe(1);
    expect(base64Bytes("")).toBe(0);
  });

  it("판정 사람 말 — 영문 상태는 화면에 노출하지 않는다(용어 규칙 §9)", () => {
    expect(verdictHuman("pass")).toBe("사용 가능");
    expect(verdictHuman("best-effort")).toBe("참고용");
    expect(g7VerdictHuman("pass")).toBe("사용 가능");
    expect(g7VerdictHuman("mismatch")).toBe("불일치");
    expect(g7VerdictHuman("warn")).toBe("참고용");
    expect(g7VerdictHuman(null)).toBe("기록 없음");
  });
});
