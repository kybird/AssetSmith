// 스튜디오 결합 로직 계약 테스트 — 승인 전이(다음 동작·기준 한 장 자동 채움)·
// 트리 상태 표시·Unity 내보내기 자르기 계획·규격 요약 (결합 카드 AC#2 등).
// DOM·invoke 없는 순수 함수만 단언한다 — 실제 화면 흐름은 오케스트레이터 캡처.

import { describe, expect, it } from "vitest";
import {
  WALK_SHEET,
  DIRECTIONS_SHEET,
  newCharacter,
  applyApprove,
  applyMarkGenerated,
  applySetClipFps,
  nextClipFor,
} from "../state/projectStore";
import {
  approvalTransition,
  maskIsFresh,
  REGEN_STRENGTHS,
  regenApproveTransition,
  regenDenoise,
  regenPrompt,
  approvedCount,
  base64Bytes,
  BASE_DIMS,
  CLIP_METHOD,
  exportFailedNote,
  exportPlan,
  exportSavedNote,
  exportSummary,
  EXPORT_CELL_SIZES,
  validExportCellSizes,
  defaultExportCell,
  gateVerdictText,
  firstLine,
  formatClock,
  g7VerdictHuman,
  humanBytes,
  initialPlaybackFor,
  kindForClip,
  METHOD_CLIP,
  PROMPT_REQUIRED_MESSAGE,
  promptReady,
  sheetSize,
  t4ProgressText,
  treeClipStatus,
  walkHdProgressText,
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
    const t = approvalTransition(c0, "base", "D:\\승인\\base.png", null);
    expect(t.character.clips.base.status).toBe("approved");
    expect(t.character.clips.base.approvedPath).toBe("D:\\승인\\base.png");
    expect(t.next).not.toBeNull();
    expect(t.next?.clipId).toBe("directions");
    expect(t.next?.referencePath).toBe("D:\\승인\\base.png");
  });

  it("방향 승인 → 다음은 걷기, 기준은 (방향이 아니라) 기본 승인본 경로 — 정정 1건", () => {
    const c1 = charWithGenerated("base", "m.png");
    const t1 = approvalTransition(c1, "base", "base-approved.png", null);
    const c2 = applyMarkGenerated(t1.character, "directions", "d.png", DIRECTIONS_SHEET);
    const t2 = approvalTransition(c2, "directions", "dir-approved.png", DIRECTIONS_SHEET);
    expect(t2.character.clips.directions.status).toBe("approved");
    expect(t2.next?.clipId).toBe("walk");
    expect(t2.next?.referencePath).toBe("base-approved.png");
  });

  it("방향 시트 경로는 어떤 동작의 기준으로도 들어가지 않는다 — t4·t5 는 둘 다 기본 한 장을 받는다", () => {
    const c1 = charWithGenerated("base", "m.png");
    const t1 = approvalTransition(c1, "base", "base-approved.png", null);
    const c2 = applyMarkGenerated(t1.character, "directions", "d.png", DIRECTIONS_SHEET);
    const t2 = approvalTransition(c2, "directions", "dir-approved.png", DIRECTIONS_SHEET);
    // 방향·걷기 · 이후 어떤 전이에서도 기준 경로가 시트 경로(dir-approved)가 아니다.
    expect(t2.next?.referencePath).not.toBe("dir-approved.png");
    const c3 = applyMarkGenerated(t2.character, "walk", "w.png", WALK_SHEET);
    const t3 = approvalTransition(c3, "walk", "w-ok.png", WALK_SHEET);
    if (t3.next) expect(t3.next.referencePath).not.toBe("dir-approved.png");
    expect(t2.next?.referencePath).toBe("base-approved.png");
  });

  it("기본 승인본이 없으면 기준 한 장은 비워 둔다 — canRunSteps 안내가 막는다", () => {
    // 기본 미승인 — 방향을 승인해도 다음은 건너뛰지 않고 기본이며 기준은 빈 값.
    const c = charWithGenerated("directions", "d.png");
    const t = approvalTransition(c, "directions", "dir-approved.png", DIRECTIONS_SHEET);
    expect(t.next?.clipId).toBe("base");
    expect(t.next?.referencePath).toBeNull();
    // 기본 칸이 망가져(승인 상태, 경로 없음) 기준이 없어도 빈 값으로 채운다.
    const broken = charWithGenerated("base", "m.png");
    broken.clips.base = { ...broken.clips.base, status: "approved", approvedPath: null };
    const cd = applyMarkGenerated(broken, "directions", "d.png", DIRECTIONS_SHEET);
    const t2 = approvalTransition(cd, "directions", "dir-ok.png", DIRECTIONS_SHEET);
    expect(t2.next?.clipId).toBe("walk");
    expect(t2.next?.referencePath).toBeNull();
  });

  it("걷기까지 승인하면 다음 동작은 없다(null)", () => {
    const c1 = charWithGenerated("base", "m.png");
    const t1 = approvalTransition(c1, "base", "b.png", null);
    const c2 = applyMarkGenerated(t1.character, "directions", "d.png", DIRECTIONS_SHEET);
    const t2 = approvalTransition(c2, "directions", "d-ok.png", DIRECTIONS_SHEET);
    const c3 = applyMarkGenerated(t2.character, "walk", "w.png", WALK_SHEET);
    const t3 = approvalTransition(c3, "walk", "w-ok.png", WALK_SHEET);
    expect(t3.character.clips.walk.status).toBe("approved");
    expect(t3.next).toBeNull();
  });

  it("없음 상태에서 승인하면 가드에 걸려 기록은 바뀌지 않는다", () => {
    const c = newCharacter("기사", "p");
    const t = approvalTransition(c, "base", "x.png", null);
    expect(t.character).toBe(c); // applyApprove 가드 — 승인 기록 없음
    // 다음 미승인 동작은 여전히 기본 — 승인이 실패해도 '다음에 할 일'은 유효하다.
    expect(t.next).toEqual({ clipId: "base", referencePath: null });
  });

  it("승인 기록 속도·반복은 동작 칸의 값이다 — 미리보기 재생 상태는 승인에 안 들어간다 (정정 3건)", () => {
    // 칸 기본값(8·반복)인 채 승인 — 승인 인자에 재생 상태가 아예 없음이 계약이다.
    const c = charWithGenerated("base", "m.png");
    const t = approvalTransition(c, "base", "b.png", null);
    expect(t.character.clips.base.fps).toBe(8);
    expect(t.character.clips.base.loop).toBe("loop");
    // 사용자가 내보내기 섹션에서 칸 속도를 12로 고친 뒤 승인하면 12가 기록된다.
    const c12 = applySetClipFps(charWithGenerated("base", "m.png"), "base", 12);
    const t12 = approvalTransition(c12, "base", "b.png", null);
    expect(t12.character.clips.base.fps).toBe(12);
    expect(t12.character.clips.base.loop).toBe("loop");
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
    const t = approvalTransition(c, "base", "b.png", null);
    expect(approvedCount(t.character)).toBe(1);
  });
});

describe("Unity 내보내기 계획 — 시트 규격은 projectStore 상수", () => {
  it("걷기 {rows:4, cols:4, cell:1024} → 16칸, 4상태×4프레임, 행 우선 좌표", () => {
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
    expect(p.cells[5]).toEqual({ sx: 1024, sy: 1024, state: "left", frame: 1 });
    expect(sheetSize(WALK_SHEET)).toEqual({ width: 4096, height: 4096 });
  });

  it("방향 {rows:4, cols:1, cell:1024} → 4칸(세로 4행), 상태별 1프레임", () => {
    const p = exportPlan(DIRECTIONS_SHEET);
    expect(p.cells.length).toBe(4);
    expect(p.instances).toEqual([[0], [1], [2], [3]]);
    expect(p.cells[3]).toEqual({ sx: 0, sy: 3072, state: "back", frame: 0 });
    expect(sheetSize(DIRECTIONS_SHEET)).toEqual({ width: 1024, height: 4096 });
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
    expect(lines.join(" ")).toContain("셀 1024×1024");
    expect(lines.join(" ")).toContain("PPU 1024");
  });

  it("규격 요약은 방향 묶음을 사람 말로 세는다 — '상태'·'프레임 N개 × 상태 M개' 금지 (용어 정리 카드)", () => {
    const walk = exportSummary(WALK_SHEET, 8).join(" ");
    expect(walk).toContain("방향 4장(앞·왼·오른·뒤)");
    expect(walk).toContain("걷기 4장");
    expect(walk).not.toContain("상태");
    const directions = exportSummary(DIRECTIONS_SHEET, 8).join(" ");
    expect(directions).toContain("방향 4장(앞·왼·오른·뒤)");
    expect(directions).not.toContain("프레임");
    expect(directions).not.toContain("상태");
  });

  it("축소를 고르면 요약은 축소 뒤 PPU를 보인다 — 승인 원본 셀과 내보내기 셀을 섞지 않는다", () => {
    const lines = exportSummary(DIRECTIONS_SHEET, 8, 32).join(" ");
    expect(lines).toContain("내보내기 축소 1024→32");
    expect(lines).toContain("PPU 32");
    expect(lines).not.toContain("PPU 1024");
    const hd64 = exportSummary(DIRECTIONS_SHEET, 8, 64).join(" ");
    expect(hd64).toContain("PPU 64");
  });
});

describe("내보내기 셀 크기 — 정수 축소 전 구간만 (카드 '내보내기 축소 규격')", () => {
  it("목록은 32·64·128·256 — 기본 32은 기존 계약", () => {
    expect(EXPORT_CELL_SIZES).toEqual([32, 64, 128, 256]);
    expect(defaultExportCell(DIRECTIONS_SHEET)).toBe(32);
  });

  it("1024 HD 원본은 전 구간 정수 — 32·64·128·256 전부 유효 (걷기 HD도 셀 1024)", () => {
    expect(validExportCellSizes(DIRECTIONS_SHEET)).toEqual([32, 64, 128, 256]);
    expect(validExportCellSizes(WALK_SHEET)).toEqual([32, 64, 128, 256]);
  });

  it("픽셀 트랙 시트(32)는 자기 크기만 — 축소 없이 기존 계약 그대로", () => {
    const legacy = { rows: 4, cols: 4, cell: 32 };
    expect(validExportCellSizes(legacy)).toEqual([32]);
    expect(defaultExportCell(legacy)).toBe(32);
  });

  it("16 셀 규격은 16이 기본 — 32로 못 나누는 규격을 임의 리사이즈로 부리지 않는다", () => {
    const tiny = { rows: 1, cols: 1, cell: 16 };
    expect(validExportCellSizes(tiny)).toEqual([16]);
    expect(defaultExportCell(tiny)).toBe(16);
    expect(validExportCellSizes(null)).toEqual([]);
    expect(defaultExportCell(null)).toBe(0);
  });

  it("게이트 판정 사람 말 — Named는 판별 불가(결함이 아니다)", () => {
    expect(gateVerdictText("Pass")).toBe("통과");
    expect(gateVerdictText("Warn")).toBe("참고");
    expect(gateVerdictText("Fail")).toBe("미달");
    expect(gateVerdictText({ Named: { reason: "x" } })).toBe("판별 불가");
  });
});

describe("t4 진행 단계 글 — 뒤단 값(스테이지 번호·영문 방향)을 화면에서 사람 말로 (용어 정리 카드 19:21)", () => {
  it("스테이지1 은 기준 한 장, 스테이지2 는 방향 n/4", () => {
    expect(t4ProgressText({ stage: 1, direction: "front", phase: "generating" })).toBe(
      "기준 한 장 그리는 중…",
    );
    expect(t4ProgressText({ stage: 2, direction: "front", phase: "generating" })).toBe(
      "앞면 1/4 — 그리는 중",
    );
    expect(t4ProgressText({ stage: 2, direction: "back", phase: "generating" })).toBe(
      "뒷면 4/4 — 그리는 중",
    );
    expect(t4ProgressText({ stage: 2, direction: "left", phase: "processing" })).toBe(
      "왼쪽 2/4 — 다듬는 중",
    );
  });

  it("방향 없는 뒷단(팔레트·조립)은 하는 일만 말한다", () => {
    expect(t4ProgressText({ stage: 2, direction: "—", phase: "palette" })).toBe("색을 맞추는 중…");
    expect(t4ProgressText({ stage: 2, direction: "—", phase: "assembling" })).toBe(
      "한 장으로 모으는 중…",
    );
  });

  it("알 수 없는 값이 와도 내부 용어를 그대로 노출하지 않는다", () => {
    const out = t4ProgressText({ stage: 9, direction: "diag", phase: "quantize" });
    expect(out).not.toContain("diag");
    expect(out).not.toContain("quantize");
    expect(out).not.toContain("스테이지");
  });
});

describe("걷기 HD 진행 단계 글 — walk-hd-progress 를 사람 말로 (카드 '걷기 프레임 고해상도')", () => {
  it("뼈대·프레임 단계는 16칸 중 몇 번째인지 보인다 — detail 의 # 뒤 칸 번호(0부터)", () => {
    expect(walkHdProgressText({ stage: "skeleton", detail: "front#0", phase: "extracting" })).toBe(
      "걷기 원본 뼈대 추출 1/16 — 뼈대 찾는 중",
    );
    expect(walkHdProgressText({ stage: "generate", detail: "left#5", phase: "generating" })).toBe(
      "프레임 6/16 — 그리는 중",
    );
    expect(walkHdProgressText({ stage: "skeleton", detail: "back#15", phase: "matting" })).toBe(
      "걷기 원본 뼈대 추출 16/16 — 배경 정리 중",
    );
  });

  it("칸 번호가 없는 단계는 하는 일만 말한다 — 소스(t5 폴백)·조립", () => {
    expect(
      walkHdProgressText({ stage: "source", detail: "t5-4walk", phase: "generating" }),
    ).toContain("걷기 원본(4walk 폴백) 만드는 중");
    expect(walkHdProgressText({ stage: "assemble", detail: "—", phase: "sheet" })).toContain(
      "한 장으로 모으는 중",
    );
    expect(walkHdProgressText({ stage: "qa", detail: "—", phase: "gait" })).toContain("걸음 검사 중");
  });

  it("알 수 없는 값이 와도 내부 용어를 그대로 노출하지 않는다", () => {
    const out = walkHdProgressText({ stage: "diag", detail: "weird", phase: "quantize" });
    expect(out).not.toContain("diag");
    expect(out).not.toContain("quantize");
  });
});

describe("빈 프롬프트 판정 — 공백만 있으면 생성을 막는다 (정정 2건)", () => {
  it("trim 뒤 기준 — 빈 문자열·공백만은 막고, 내용이 있으면 통과한다", () => {
    expect(promptReady("")).toBe(false);
    expect(promptReady("   \n\t  ")).toBe(false);
    expect(promptReady("a chibi knight")).toBe(true);
    // 공백이 섞여도 내용이 있으면 통과 — trim 뒤 기준이다.
    expect(promptReady("  knight  ")).toBe(true);
    // 기본·방향·걷기 세 동작 모두 같은 판정을 쓴다(캐릭터 프롬프트는 공유).
    for (const clipId of ["base", "directions", "walk"] as const) {
      expect(CLIP_METHOD[clipId]).toBeTruthy(); // 세 동작 모두 이 판정의 소비자다
    }
    expect(PROMPT_REQUIRED_MESSAGE).toBe("먼저 이 캐릭터를 묘사하는 프롬프트를 쓴다");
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

  it("내보내기 결과 한 줄 — 성공은 저장 폴더·파일 수·크기, 실패는 오류의 첫 줄만(단추 옆에 바로 보인다)", () => {
    expect(exportSavedNote("D:\\out\\기사-걷기\\curated", 3, 28570)).toBe(
      "납품 3종 저장: D:\\out\\기사-걷기\\curated (파일 3개 · 27.9 KB)",
    );
    expect(exportFailedNote(new Error("출력 폴더는 절대 경로여야 한다\n원문 둘째 줄"))).toBe(
      "내보내기 실패: 출력 폴더는 절대 경로여야 한다",
    );
    expect(exportFailedNote("문자열 오류")).toBe("내보내기 실패: 문자열 오류");
  });
});

// ── 다시 그리기(부분 재생성) — 부분 프롬프트·바꾸는 정도·마스크 신선도·재승인 ──

describe("다시 그리기 — 부분 프롬프트·바꾸는 정도·마스크 신선도·재승인 전이", () => {
  const charWithApprovedBase = (
    path: string,
    fps = 6,
    loop: "loop" | "once" | "pingpong" = "once",
  ) => {
    const generated = applyMarkGenerated(newCharacter("기사", "a chibi knight"), "base", "m.png", null);
    return applyApprove(generated, "base", path, null, fps, loop);
  };

  it("부분 프롬프트 — 빈 칸은 캐릭터 프롬프트를 유지하고, 쓰면 전신 묘사에 부위 문구를 얹는다(실증 방식)", () => {
    expect(regenPrompt("a knight in armor", "")).toBe("a knight in armor");
    expect(regenPrompt("a knight in armor", "  ")).toBe("a knight in armor");
    expect(regenPrompt("a knight in armor", "the cape is crimson red")).toBe(
      "a knight in armor, the cape is crimson red",
    );
    expect(regenPrompt("  ", "cape")).toBe("cape");
    expect(regenPrompt("", "")).toBe("");
  });

  it("바꾸는 정도 3단 — 살짝 0.5·많이 0.75·완전히 1.0 (실증 문서 §3 의 3단)", () => {
    expect(REGEN_STRENGTHS.map((s) => s.label)).toEqual(["살짝", "많이", "완전히"]);
    expect(REGEN_STRENGTHS.map((s) => s.denoise)).toEqual([0.5, 0.75, 1.0]);
    expect(regenDenoise("slight")).toBe(0.5);
    expect(regenDenoise("much")).toBe(0.75);
    expect(regenDenoise("full")).toBe(1.0);
  });

  it("마스크 신선도 — 마스크를 올린 승인본 경로가 지금 승인본과 같을 때만 신선하다", () => {
    expect(maskIsFresh("D:\작업\a.png", "D:\작업\a.png")).toBe(true);
    expect(maskIsFresh("D:\작업\a.png", "D:\작업\b.png")).toBe(false);
    expect(maskIsFresh(null, "D:\작업\a.png")).toBe(false);
    expect(maskIsFresh("D:\작업\a.png", null)).toBe(false);
    expect(maskIsFresh(undefined, undefined)).toBe(false);
  });

  it("재승인 전이 (AC#3) — 승인본 위의 다시 그리기 승인은 새 승인본이 되고 속도·반복은 유지된다", () => {
    const c0 = charWithApprovedBase("D:\작업\원본.png", 6, "once");
    const c1 = regenApproveTransition(c0, "D:\작업\다시.png");
    expect(c1.clips.base.status).toBe("approved");
    expect(c1.clips.base.approvedPath).toBe("D:\작업\다시.png");
    // 원본 승인본은 파일로 남는다 — 칸의 경로만 새 승인본으로 바뀐다.
    expect(c1.clips.base.approvedPath).not.toBe("D:\작업\원본.png");
    expect(c1.clips.base.fps).toBe(6);
    expect(c1.clips.base.loop).toBe("once");
    // 다음 동작의 기준 한 장은 곧바로 새 승인본을 본다.
    expect(nextClipFor(c1)).toEqual({ clipId: "directions", referencePath: "D:\작업\다시.png" });
  });

  it("재승인 전이 — 만듦 상태(승인본 파일이 없어 내려간 칸)에서도 새 승인본이 된다", () => {
    const c0 = charWithApprovedBase("D:\작업\원본.png");
    const gen = applyMarkGenerated(c0, "base", "D:\작업\다시만듦.png", null, () => false);
    expect(gen.clips.base.status).toBe("generated");
    const c1 = regenApproveTransition(gen, "D:\작업\재승인.png");
    expect(c1.clips.base.status).toBe("approved");
    expect(c1.clips.base.approvedPath).toBe("D:\작업\재승인.png");
  });
});
