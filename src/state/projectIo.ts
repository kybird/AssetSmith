import { parseProject, PROJECT_SAVE_VERSION, serializeProject, type ProjectSave } from "./projectStore";

// 프로젝트 내보내기·불러오기 — 저장소 이식 ('프로젝트 내보내기·불러오기' 카드).
//
// 배경: 배포판 exe(tauri.localhost)와 개발용(localhost:1420)은 WebView 저장소
// 주소가 달라 localStorage 가 통하지 않는다 — 이 파일이 표준 이식 경로다.
// 프로젝트 데이터(useProjectStore persist 상태 — 캐릭터·규격·종류 항목)를
// JSON 파일 하나로 내보내고, 다른 앱에서 불러온다.
//
// - 불러오기는 parseProject 경유 — 옛(v1) 파일도 승격해 받는다(마이그레이션 재사용).
// - inspectorStore(선택·큰 보기)는 **내보내지 않는다** — 프로젝트 데이터만(카드 지시서).
// - 파일 읽기·쓰기는 웹 File API(Blob 다운로드·<input type=file>) — fs 플러그인이
//   없어도 되고, 경로 형식 문제(도메인별 절대경로)가 아예 없다. 러스트 0변경.

/// 내보내기 파일명 — assetsmith-project-<날짜>.json (카드 지시서).
export function projectFileName(at: number): string {
  const d = new Date(at);
  const p = (v: number) => String(v).padStart(2, "0");
  return `assetsmith-project-${d.getFullYear()}-${p(d.getMonth() + 1)}-${p(d.getDate())}.json`;
}

/// 내보내기 페이로드 — 프로젝트 전체(캐릭터·선택·종류 항목)를 현재 스키마 v2 로.
export function buildProjectFile(
  save: Pick<ProjectSave, "characters" | "selectedCharacterId" | "selectedClipId" | "kindItems">,
): string {
  return serializeProject({
    version: PROJECT_SAVE_VERSION,
    characters: save.characters,
    selectedCharacterId: save.selectedCharacterId,
    selectedClipId: save.selectedClipId,
    kindItems: save.kindItems,
  });
}

/// 내보낸 파일을 화면에 내려놓는다 — 웹 다운로드(Blob → <a download>).
/// DOM 을 만지는 유일한 함수라 단위 시험 밖이다(페이로드·파일명은 위에서 시험).
export function downloadTextFile(filename: string, text: string): void {
  const blob = new Blob([text], { type: "application/json" });
  const url = URL.createObjectURL(blob);
  const a = document.createElement("a");
  a.href = url;
  a.download = filename;
  a.click();
  URL.revokeObjectURL(url);
}

/// 불러오기 결과 — ok 면 parseProject 를 통과한 저장(옛 v1 은 승격 완료),
/// 아니면 사람 말 오류(AC #3).
export type ImportOutcome =
  | { ok: true; save: ProjectSave }
  | { ok: false; error: string };

/// 불러오기 파일 파싱 — 계약:
/// - JSON 이 아니거나 캐릭터 목록이 없거나 저장 버전을 모르면 사람 말 오류
///   ('이 파일은 AssetSmith 프로젝트 파일이 아니다' — AC #3).
/// - v1(옛 통합 Character)·v2 모두 받는다 — parseProject 가 승격·닦기를 한다.
export function parseImportedFile(text: string): ImportOutcome {
  let raw: unknown;
  try {
    raw = JSON.parse(text);
  } catch {
    return {
      ok: false,
      error: "이 파일은 AssetSmith 프로젝트 파일이 아니다 — JSON 을 읽을 수 없다.",
    };
  }
  if (typeof raw !== "object" || raw === null || !Array.isArray((raw as { characters?: unknown }).characters)) {
    return {
      ok: false,
      error: "이 파일은 AssetSmith 프로젝트 파일이 아니다 — 캐릭터 목록이 없다.",
    };
  }
  const version = (raw as { version?: unknown }).version;
  if (version !== 1 && version !== 2) {
    return {
      ok: false,
      error: `이 파일은 AssetSmith 프로젝트 파일이 아니다 — 저장 버전을 알 수 없다(버전 ${
        typeof version === "number" ? version : "없음"
      }).`,
    };
  }
  return { ok: true, save: parseProject(text) };
}

/// 불러온 저장을 스토어에 적용할 모양 — **선택 상태는 초기화**한다(카드 지시서):
/// 파일 속 선택은 불러오는 앱의 맥락과 다를 수 있어 사용자가 다시 고르게 한다.
/// 확정 버전 기록(confirmedVersions)도 세션 상태라 함께 비운다.
export function applyImportedSave(save: ProjectSave): {
  characters: ProjectSave["characters"];
  selectedCharacterId: null;
  selectedClipId: "base";
  kindItems: ProjectSave["kindItems"];
  confirmedVersions: Record<string, never>;
} {
  return {
    characters: save.characters,
    selectedCharacterId: null,
    selectedClipId: "base",
    kindItems: save.kindItems,
    confirmedVersions: {},
  };
}
