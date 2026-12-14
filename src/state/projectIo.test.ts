// 프로젝트 내보내기·불러오기 계약 테스트 ('프로젝트 내보내기·불러오기 — 저장소
// 이식' 카드). 배포판 exe(tauri.localhost)와 개발용(localhost:1420)은 WebView
// 저장소 주소가 달라 localStorage 가 통하지 않는다 — JSON 파일 하나가 표준
// 이식 경로다. DOM(다운로드·파일 입력)은 단위 시험 밖 — 페이로드·파일명·
// 파싱·적용 모양을 여기서 증명한다.

import { describe, expect, it } from "vitest";
import {
  applyConfirmDefinition,
  newCharacter,
  parseProject,
  PROJECT_SAVE_VERSION,
  serializeProject,
} from "./projectStore";
import {
  applyImportedSave,
  buildProjectFile,
  parseImportedFile,
  projectFileName,
} from "./projectIo";

const knight = newCharacter("기사", "a knight in silver armor");

function aSave() {
  return {
    characters: [knight],
    selectedCharacterId: knight.id,
    selectedClipId: "walk" as const,
    kindItems: [],
  };
}

describe("내보내기 — 파일명·페이로드 (AC #1)", () => {
  it("파일명은 assetsmith-project-<YYYY-MM-DD>.json 이다", () => {
    // 2026-12-14 00:00 UTC+9 → 현지 날짜 기준.
    const at = new Date(2026, 11, 14, 9, 30).getTime();
    expect(projectFileName(at)).toBe("assetsmith-project-2026-12-14.json");
  });

  it("페이로드는 프로젝트 전체(캐릭터·선택·종류 항목)에 현재 스키마 버전을 찍는다", () => {
    const json = buildProjectFile(aSave());
    const parsed = JSON.parse(json) as { version: number; characters: unknown[] };
    expect(parsed.version).toBe(PROJECT_SAVE_VERSION);
    expect(parsed.characters).toHaveLength(1);
  });

  it("내보낸 파일은 parseImportedFile 로 그대로 돌아온다 — 왕복", () => {
    const json = buildProjectFile(aSave());
    const out = parseImportedFile(json);
    expect(out.ok).toBe(true);
    if (out.ok) {
      expect(out.save.characters).toEqual(aSave().characters);
      expect(out.save.selectedClipId).toBe("walk");
    }
  });
});

describe("불러오기 — v1(옛 통합 Character)도 승격해 받는다 (AC #2)", () => {
  it("v1 파일은 마이그레이션 경유 — 정의(설정 v1)로 승격되고 clips 에서 base·directions 가 빠진다", () => {
    const v1 = JSON.stringify({
      version: 1,
      characters: [
        {
          id: "char-legacy",
          name: "기사",
          prompt: "a knight in silver armor",
          clips: {
            base: { status: "approved", generatedPath: null, approvedPath: "D:\\기사\\base_ok.png", sheet: null, fps: 8, loop: "loop" },
            directions: { status: "none", generatedPath: null, approvedPath: null, sheet: null, fps: 8, loop: "loop" },
            walk: { status: "none", generatedPath: null, approvedPath: null, sheet: null, fps: 8, loop: "loop" },
          },
        },
      ],
      selectedCharacterId: "char-legacy",
      selectedClipId: "base",
    });
    const out = parseImportedFile(v1);
    expect(out.ok).toBe(true);
    if (!out.ok) return;
    const c = out.save.characters[0];
    expect(c.definition.version).toBe(1); // '기본 승인본 → 설정 v1' 승격
    expect(c.definition.basePosePath).toBe("D:\\기사\\base_ok.png");
    expect(c.definition.description).toBe("a knight in silver armor");
    expect(Object.keys(c.clips)).not.toContain("base");
  });
});

describe("불러오기 — 잘못된 파일은 사람 말 오류를 보인다 (AC #3)", () => {
  it("JSON 이 아니면 '프로젝트 파일이 아니다'로 거절한다", () => {
    const out = parseImportedFile("{{{{ 깨짐");
    expect(out.ok).toBe(false);
    if (!out.ok) expect(out.error).toContain("이 파일은 AssetSmith 프로젝트 파일이 아니다");
  });

  it("캐릭터 목록이 없으면 거절한다", () => {
    const out = parseImportedFile(JSON.stringify({ version: 2, kindItems: [] }));
    expect(out.ok).toBe(false);
    if (!out.ok) expect(out.error).toContain("캐릭터 목록이 없다");
  });

  it("모르는 저장 버전은 거절한다 — 버전 번호를 사람 말에 넣는다", () => {
    const out = parseImportedFile(JSON.stringify({ version: 99, characters: [] }));
    expect(out.ok).toBe(false);
    if (!out.ok) expect(out.error).toContain("버전 99");
  });

  it("빈 파일도 거절한다", () => {
    const out = parseImportedFile("");
    expect(out.ok).toBe(false);
  });
});

describe("적용 — 불러온 저장의 모양 (선택 상태 초기화, 카드 지시서)", () => {
  it("파일 속 선택이 아니라 처음부터 다시 고르게 한다 — selectedCharacterId null·기본 칸·확정 기록 비움", () => {
    const c = newCharacter("기사", "a knight");
    const confirmed = applyConfirmDefinition(c);
    const save = parseProject(
      serializeProject({
        version: PROJECT_SAVE_VERSION,
        characters: [confirmed],
        selectedCharacterId: confirmed.id,
        selectedClipId: "walk",
        kindItems: [],
      }),
    );
    const applied = applyImportedSave(save);
    expect(applied.characters).toHaveLength(1);
    expect(applied.selectedCharacterId).toBeNull();
    expect(applied.selectedClipId).toBe("base");
    expect(applied.confirmedVersions).toEqual({});
    expect(applied.kindItems).toEqual([]);
  });
});
