// 프로젝트 데이터 계약 테스트 — 캐릭터 추가·동작 상태 전이(없음→만듦→승인)·
// 정의 슬롯(기준 자세·뷰) 승인·'파일 없음' 판정·다음 칸 찾기·저장·복원·
// 옛(v1) 캐릭터 '기본 승인본 → 설정 v1' 승격 마이그레이션.
// (카드 '캐릭터 데이터 재정의 — 설정(정의)과 동작(파생) 분리' AC #1·#2·#3)
// vitest 는 node 환경(localStorage 없음) — 저장 매체는 건드리지 않고 이 파일의
// 순수 함수(serialize/parse)와 스토어 액션으로 계약을 증명한다.
import { beforeEach, describe, expect, it } from "vitest";
import {
  applyApprove,
  applyConfirmDefinition,
  applyDiscard,
  applyEditDefinition,
  applyMarkGenerated,
  applySetClipFps,
  applySetRequiredClips,
  applySetViewImage,
  approvedFilePath,
  BASE_SHEET,
  CLIP_CATALOG,
  DEFAULT_CHARACTER_SPEC,
  DEFAULT_CLIP_FPS,
  DEFAULT_LOOP,
  DEFAULT_PALETTE,
  DIRECTIONS_SHEET,
  emptyProjectSave,
  isApprovedFileMissing,
  isClipReady,
  mergePersisted,
  needsRemake,
  nextClipFor,
  newCharacter,
  parseProject,
  PROJECT_SAVE_VERSION,
  serializeProject,
  useProjectStore,
  clipSlot,
  WALK_SHEET,
  type Character,
  type Clip,
  type ClipId,
  type ProjectSave,
} from "./projectStore";

const WALK_SHEET_FROM_WALK_HD = { rows: 4, cols: 4, cell: 1024 };
const DIRECTIONS_SHEET_FROM_T4 = { rows: 4, cols: 1, cell: 1024 };

function characterWith(
  clipId: "walk" | "death" | "sit" | "lie" | "sleep" | "skill",
  patch: Partial<Clip>,
): Character {
  const c = newCharacter("기사", "a knight");
  c.clips[clipId] = { ...c.clips[clipId], ...patch };
  return c;
}

/// 정의 슬롯 헬퍼 — 기준 자세(옛 '기본' 승인본)를 갖은 캐릭터.
function characterWithBasePose(basePosePath: string | null): Character {
  const c = newCharacter("기사", "a knight");
  return { ...c, definition: { ...c.definition, basePosePath } };
}

/// 정의 슬롯 헬퍼 — 뷰 목록 전체에 시트 경로(과도기 규약)를 갖은 캐릭터.
function characterWithViews(sheetPath: string | null): Character {
  const c = newCharacter("기사", "a knight");
  return {
    ...c,
    definition: {
      ...c.definition,
      views: c.definition.views.map((v) => ({ ...v, imagePath: sheetPath })),
    },
  };
}

describe("동작 목록 — 기본·방향·걷기·죽기·앉기·눕기·자기·스킬 (AC #3)", () => {
  it("8개 동작이 순서대로 있고 이름이 카드와 같다", () => {
    expect(CLIP_CATALOG.map((c) => c.id)).toEqual([
      "base",
      "directions",
      "walk",
      "death",
      "sit",
      "lie",
      "sleep",
      "skill",
    ]);
    expect(CLIP_CATALOG.map((c) => c.label)).toEqual([
      "기본",
      "방향",
      "걷기",
      "죽기",
      "앉기",
      "눕기",
      "자기",
      "스킬",
    ]);
  });

  it("앞의 셋만 준비됐고 뒤의 다섯은 '준비 중'(ready: false)이다", () => {
    const ready = CLIP_CATALOG.map((c) => c.ready);
    expect(ready).toEqual([
      true,
      true,
      true,
      false,
      false,
      false,
      false,
      false,
    ]);
    expect(isClipReady("base")).toBe(true);
    expect(isClipReady("walk")).toBe(true);
    expect(isClipReady("death")).toBe(false);
    expect(isClipReady("skill")).toBe(false);
  });
});

describe("시트 규격 상수 — 백엔드 수치(t4.rs·t5.rs)와 일치", () => {
  it("걷기 4행×4열·셀 1024 (walk_cnet.rs 걷기 HD — 4096² 시트)", () => {
    expect(WALK_SHEET).toEqual(WALK_SHEET_FROM_WALK_HD);
  });

  it("방향 세로 4행×1열·셀 1024 (t4.rs 1024×4096 HD 시트)", () => {
    expect(DIRECTIONS_SHEET).toEqual(DIRECTIONS_SHEET_FROM_T4);
  });

  it("기본 한 장은 시트가 아니므로 규격 null", () => {
    expect(BASE_SHEET).toBeNull();
  });
});

describe("캐릭터 추가·삭제·이름·프롬프트 (스토어 액션)", () => {
  beforeEach(() => {
    useProjectStore.setState({
      characters: [],
      selectedCharacterId: null,
      selectedClipId: "base",
    });
  });

  it("추가하면 6개 동작 칸이 모두 '없음'이고 새 캐릭터가 선택된다", () => {
    const id = useProjectStore.getState().addCharacter("기사", "a knight");
    const st = useProjectStore.getState();
    expect(st.characters).toHaveLength(1);
    expect(st.characters[0].name).toBe("기사");
    // 옛 prompt 자리 — 설명문은 정의(definition.description)에 있다.
    expect(st.characters[0].definition.description).toBe("a knight");
    expect(Object.keys(st.characters[0].clips).sort()).toEqual(
      ["death", "lie", "sit", "skill", "sleep", "walk"],
    );
    for (const clip of Object.values(st.characters[0].clips)) {
      expect(clip.status).toBe("none");
    }
    expect(st.selectedCharacterId).toBe(id);
  });

  it("새 타입의 clips 에는 base·directions 키가 없다 — 정의로 흡수됐다 (AC #1)", () => {
    const c = newCharacter("기사", "a knight");
    // 컴파일 증거 — clips 는 Record<ClipId, Clip>(walk..skill)이라 base·directions
    // 접근은 tsc --noEmit 이 잡는다. @ts-expect-error 로 그 오류를 증명한다.
    // @ts-expect-error — base 는 정의(definition.basePosePath)로 흡수됐다(이 카드).
    expect(c.clips.base).toBeUndefined();
    // @ts-expect-error — directions 도 정의(definition.views)로 흡수됐다(이 카드).
    expect(c.clips.directions).toBeUndefined();
    expect(Object.keys(c.clips)).not.toContain("base");
    expect(Object.keys(c.clips)).not.toContain("directions");
  });

  it("새 캐릭터의 정의는 설정 v1 — 뷰 슬롯·빈 팔레트·설명문·기본 규격·빈 필요 동작 목록", () => {
    const c = newCharacter("기사", "a knight");
    expect(c.definition.version).toBe(1);
    expect(c.definition.basePosePath).toBeNull();
    expect(c.definition.views.map((v) => v.view)).toEqual([
      "front",
      "left",
      "right",
      "back",
    ]);
    expect(c.definition.views.every((v) => v.imagePath === null)).toBe(true);
    expect(c.definition.palette).toEqual([]);
    expect(c.definition.description).toBe("a knight");
    expect(c.definition.spec).toEqual(DEFAULT_CHARACTER_SPEC);
    expect(c.definition.requiredClips).toEqual([]);
  });

  it("과도기 읽기 보기 — clipSlot 은 base·directions 를 정의에서 풀어 준다", () => {
    const empty = newCharacter("기사", "");
    expect(clipSlot(empty, "base")).toBeNull();
    expect(clipSlot(empty, "directions")).toBeNull();
    expect(clipSlot(empty, "walk")).toEqual(empty.clips.walk);
    const withBase = characterWithBasePose("D:\\base_ok.png");
    expect(clipSlot(withBase, "base")).toEqual({
      status: "approved",
      generatedPath: null,
      approvedPath: "D:\\base_ok.png",
      sheet: null,
      fps: DEFAULT_CLIP_FPS,
      loop: DEFAULT_LOOP,
    });
    const withViews = characterWithViews("D:\\dir_sheet.png");
    expect(clipSlot(withViews, "directions")?.approvedPath).toBe("D:\\dir_sheet.png");
    expect(clipSlot(withViews, "directions")?.sheet).toEqual(DIRECTIONS_SHEET);
  });

  it("추가하면 새 캐릭터의 '기본' 동작이 선택된다 — 앞 캐릭터의 동작 선택을 물려받지 않는다", () => {
    useProjectStore.getState().addCharacter("기사", "");
    useProjectStore.getState().selectClip("walk");
    const b = useProjectStore.getState().addCharacter("궁수", "");
    const st = useProjectStore.getState();
    expect(st.selectedCharacterId).toBe(b);
    expect(st.selectedClipId).toBe("base");
  });

  it("이름·설명문을 바꾼다 — 설명문은 정의(definition.description)에 기록된다", () => {
    const id = useProjectStore.getState().addCharacter("기사", "a knight");
    useProjectStore.getState().renameCharacter(id, "검사");
    useProjectStore.getState().setCharacterPrompt(id, "a swordswoman");
    const c = useProjectStore.getState().characters[0];
    expect(c.name).toBe("검사");
    expect(c.definition.description).toBe("a swordswoman");
  });

  it("삭제하면 목록에서 사라지고, 선택된 캐릭터를 지우면 선택이 풀린다", () => {
    useProjectStore.getState().addCharacter("기사", "");
    const b = useProjectStore.getState().addCharacter("궁수", ""); // 추가 시 b가 선택됨
    expect(useProjectStore.getState().selectedCharacterId).toBe(b);
    useProjectStore.getState().removeCharacter(b);
    const st = useProjectStore.getState();
    expect(st.characters.map((c) => c.name)).toEqual(["기사"]);
    expect(st.selectedCharacterId).toBeNull();
  });

  it("선택되지 않은 캐릭터를 지우면 선택이 유지된다", () => {
    const a = useProjectStore.getState().addCharacter("기사", "");
    const b = useProjectStore.getState().addCharacter("궁수", ""); // b가 선택됨
    useProjectStore.getState().removeCharacter(a);
    const st = useProjectStore.getState();
    expect(st.characters.map((c) => c.name)).toEqual(["궁수"]);
    expect(st.selectedCharacterId).toBe(b);
  });
});

describe("상태 전이 — 없음→만듦→승인, 버리기→없음 (AC #1)", () => {
  it("만듦: 생성 결과 경로·시트 규격을 기록하고 상태가 만듦이 된다", () => {
    const c = newCharacter("기사", "");
    const made = applyMarkGenerated(c, "walk", "D:\\out\\walk_sheet.png", WALK_SHEET);
    const clip = made.clips.walk;
    expect(clip.status).toBe("generated");
    expect(clip.generatedPath).toBe("D:\\out\\walk_sheet.png");
    expect(clip.sheet).toEqual(WALK_SHEET_FROM_WALK_HD);
  });

  it("승인: 승인본 경로·시트 규격·fps·반복을 기록하고 상태가 승인이 된다", () => {
    const c = characterWith("walk", {
      status: "generated",
      generatedPath: "D:\\out\\walk_sheet.png",
      sheet: WALK_SHEET,
    });
    const approved = applyApprove(
      c,
      "walk",
      "D:\\out\\walk_approved.png",
      WALK_SHEET,
      10,
      "pingpong",
    );
    const clip = approved.clips.walk;
    expect(clip.status).toBe("approved");
    expect(clip.approvedPath).toBe("D:\\out\\walk_approved.png");
    expect(clip.sheet).toEqual(WALK_SHEET_FROM_WALK_HD);
    expect(clip.fps).toBe(10);
    expect(clip.loop).toBe("pingpong");
  });

  it("버리기: 만듦·승인 모두 없음으로 내려가고 경로·규격이 지워진다", () => {
    const approved = characterWith("walk", {
      status: "approved",
      generatedPath: "g.png",
      approvedPath: "a.png",
      sheet: WALK_SHEET,
      fps: 10,
      loop: "once",
    });
    const discarded = applyDiscard(approved, "walk");
    expect(discarded.clips.walk).toEqual({
      status: "none",
      generatedPath: null,
      approvedPath: null,
      sheet: null,
      fps: DEFAULT_CLIP_FPS,
      loop: DEFAULT_LOOP,
    });
  });

  it("되돌림 금지 — 승인된 동작을 만듦으로 되돌리지 않는다(버리기로만)", () => {
    const approved = characterWith("walk", {
      status: "approved",
      generatedPath: "g.png",
      approvedPath: "a.png",
    });
    const same = applyMarkGenerated(approved, "walk", "new.png", null);
    expect(same).toBe(approved); // 아무 것도 바뀌지 않는다
    expect(same.clips.walk.status).toBe("approved");
    expect(same.clips.walk.approvedPath).toBe("a.png");
  });

  it("승인본 파일이 없으면(파일 없음) 다시 만들 수 있다 — 보호할 승인본이 없기 때문 (정정 4건)", () => {
    const approved = characterWith("walk", {
      status: "approved",
      generatedPath: "g.png",
      approvedPath: "gone.png",
      sheet: WALK_SHEET,
    });
    const regenerated = applyMarkGenerated(approved, "walk", "new.png", WALK_SHEET, () => false);
    expect(regenerated.clips.walk.status).toBe("generated");
    expect(regenerated.clips.walk.generatedPath).toBe("new.png");
    // 옛 승인 경로는 흔적을 남기지 않는다 — 다음 승인이 새 경로로 쓴다.
    expect(regenerated.clips.walk.approvedPath).toBeNull();
    // 되돌아온 상태는 다시 승인할 수 있는(만듦) 상태다 — applyApprove 가드 통과.
    const reapproved = applyApprove(regenerated, "walk", "new-ok.png", WALK_SHEET, 8, "loop");
    expect(reapproved.clips.walk.status).toBe("approved");
    expect(reapproved.clips.walk.approvedPath).toBe("new-ok.png");
  });

  it("승인본 파일이 있으면 여전히 잠겨 있다 — 잠금은 있던 승인본을 지킬 때만 작동한다", () => {
    const approved = characterWith("walk", {
      status: "approved",
      generatedPath: "g.png",
      approvedPath: "alive.png",
    });
    const locked = applyMarkGenerated(approved, "walk", "new.png", null, () => true);
    expect(locked).toBe(approved);
    // 술어를 안 넘기면(기존 호출부) 보수적으로 잠근다 — 기존 계약 유지.
    const lockedDefault = applyMarkGenerated(approved, "walk", "new.png", null);
    expect(lockedDefault).toBe(approved);
  });

  it("없음에서 바로 승인 금지 — 전이는 없음→만듦→승인 한 길이다 (동작 칸)", () => {
    const c = newCharacter("기사", "");
    const same = applyApprove(c, "walk", "a.png", null, 8, "loop");
    expect(same).toBe(c);
    expect(same.clips.walk.status).toBe("none");
  });

  it("'준비 중' 동작(뒤의 다섯)에는 만듦·승인 기록이 생기지 않는다", () => {
    const c = newCharacter("기사", "");
    for (const id of ["death", "sit", "lie", "sleep", "skill"] as const) {
      const made = applyMarkGenerated(c, id, "x.png", null);
      const approved = applyApprove(made, id, "y.png", null, 8, "loop");
      expect(approved).toBe(c);
      expect(approved.clips[id].status).toBe("none");
    }
  });
});

describe("정의 슬롯 — 기준 자세·뷰 승인·버리기 (정의/파생 분리)", () => {
  it("기본 승인은 정의의 기준 자세 경로를 기록한다 — clips 는 건드리지 않는다", () => {
    const c = newCharacter("기사", "");
    const approved = applyApprove(c, "base", "D:\\base_ok.png", null, 8, "loop");
    expect(approved.definition.basePosePath).toBe("D:\\base_ok.png");
    expect(approved.clips).toEqual(c.clips);
    // 읽기 보기 — 승인본 경로가 풀린다(과도기 화면 참조).
    expect(approvedFilePath(approved, "base")).toBe("D:\\base_ok.png");
    expect(clipSlot(approved, "base")?.status).toBe("approved");
  });

  it("방향 승인은 뷰 목록에 기록된다 — 과도기 규약: 시트 경로를 네 칸에 임시 적는다", () => {
    const c = newCharacter("기사", "");
    const approved = applyApprove(c, "directions", "D:\\dir_sheet.png", DIRECTIONS_SHEET, 8, "loop");
    expect(approved.definition.views).toHaveLength(4);
    expect(approved.definition.views.every((v) => v.imagePath === "D:\\dir_sheet.png")).toBe(true);
    expect(approvedFilePath(approved, "directions")).toBe("D:\\dir_sheet.png");
  });

  it("정의 슬롯은 가드가 없다 — 승인→승인 교체가 바로 된다(다시 그리기 재승인 경로)", () => {
    const c = characterWithBasePose("D:\\원본.png");
    const replaced = applyApprove(c, "base", "D:\\다시.png", null, 8, "loop");
    expect(replaced.definition.basePosePath).toBe("D:\\다시.png");
    // 다음 칸의 기준 한 장은 곧바로 새 승인본을 본다.
    expect(nextClipFor(replaced)).toEqual({ clipId: "directions", referencePath: "D:\\다시.png" });
    // 빈 슬롯에도 승인이 곧 기록이다(만듦 경유 없음 — 정의 기록의 성질).
    const fresh = newCharacter("기사", "");
    expect(applyApprove(fresh, "base", "D:\\base.png", null, 8, "loop").definition.basePosePath).toBe("D:\\base.png");
  });

  it("정의 슬롯 버리기 — 기준 자세·뷰 경로를 지운다", () => {
    const c = characterWithBasePose("D:\\base_ok.png");
    const cleared = applyDiscard(c, "base");
    expect(cleared.definition.basePosePath).toBeNull();
    expect(approvedFilePath(cleared, "base")).toBeNull();
    const withViews = characterWithViews("D:\\dir_sheet.png");
    const clearedViews = applyDiscard(withViews, "directions");
    expect(clearedViews.definition.views.every((v) => v.imagePath === null)).toBe(true);
  });

  it("만듦(applyMarkGenerated)은 정의 슬롯에 기록을 남기지 않는다 — 과도기", () => {
    const c = newCharacter("기사", "");
    expect(applyMarkGenerated(c, "base", "D:\\draft.png", null)).toBe(c);
    expect(applyMarkGenerated(c, "directions", "D:\\draft.png", DIRECTIONS_SHEET)).toBe(c);
  });

  it("동작 속도 기록은 정의 슬롯에 없다 — 무시한다 (과도기)", () => {
    const c = characterWithBasePose("D:\\base_ok.png");
    expect(applySetClipFps(c, "base", 12)).toBe(c);
    expect(applySetClipFps(c, "directions", 12)).toBe(c);
  });
});

describe("필요 동작 목록 기록 — 정의(definition.requiredClips)", () => {
  it("목록을 통째로 기록한다 — 순서는 카탈로그 순으로 정규화되고 중복은 한 번만", () => {
    const c = newCharacter("기사", "");
    const set = applySetRequiredClips(c, ["skill", "walk", "skill", "walk"]);
    expect(set.definition.requiredClips).toEqual(["walk", "skill"]);
    expect(set.definition.version).toBe(1); // 버전 승격은 확정 카드 계약 — 여기선 안 올린다
  });

  it("모르는 id 는 버린다 — CLIP_IDS 안의 값만 남는다", () => {
    const c = newCharacter("기사", "");
    const set = applySetRequiredClips(c, ["walk", "없는-동작" as ClipId]);
    expect(set.definition.requiredClips).toEqual(["walk"]);
  });

  it("빈 목록도 옳은 기록이다 — 체크를 모두 해제하면 비운다", () => {
    const c = applySetRequiredClips(newCharacter("기사", ""), ["walk"]);
    const emptied = applySetRequiredClips(c, []);
    expect(emptied.definition.requiredClips).toEqual([]);
  });

  it("스토어 액션 — 없는 캐릭터 id로 누르면 아무 일도 없다", () => {
    useProjectStore.setState({
      characters: [],
      selectedCharacterId: null,
      selectedClipId: "base",
    });
    const id = useProjectStore.getState().addCharacter("기사", "");
    useProjectStore.getState().setRequiredClips(id, ["walk", "sit"]);
    expect(useProjectStore.getState().characters[0].definition.requiredClips).toEqual(["walk", "sit"]);
    useProjectStore.getState().setRequiredClips("없는-id", ["death"]);
    expect(useProjectStore.getState().characters[0].definition.requiredClips).toEqual(["walk", "sit"]);
  });
});

// ── 설정 확정·'다시 만들 필요' ('확정·동작·내보내기' 카드, 설계 §1 ③④) ──────────

describe("설정 확정 — 버전 승격·팔레트 고정 (AC #1)", () => {
  it("첫 확정은 버전을 그대로 v1 로 둔다 — 새 캐릭터의 '설정 v1'이 곧 첫 확정본", () => {
    const c = newCharacter("기사", "a knight");
    const confirmed = applyConfirmDefinition(c);
    expect(confirmed.definition.version).toBe(1);
  });

  it("같은 버전을 다시 확정하면 승격하지 않는다 — 화면 재클릭이 v 를 올리지 않는다", () => {
    const c = newCharacter("기사", "a knight");
    const first = applyConfirmDefinition(c); // v1 확정
    const again = applyConfirmDefinition(first); // confirmedVersion=1, version=1
    expect(again.definition.version).toBe(1);
  });

  it("수정(applyEditDefinition)이 미확정 v+1 을 만들고 확정이 그 번호를 굳힌다 — 버전 **번호** 판정", () => {
    const c = newCharacter("기사", "a knight");
    // 아직 확정한 적 없다(null) — 수정은 번호를 올리지 않는다(v1 편집 중).
    expect(applyEditDefinition(c, null).definition.version).toBe(1);
    // 확정 뒤(v1) 수정 — 미확정 v2.
    const edited = applyEditDefinition(c, 1);
    expect(edited.definition.version).toBe(2);
    // 확정이 그 번호를 굳힌다(v2).
    const confirmed = applyConfirmDefinition(edited);
    expect(confirmed.definition.version).toBe(2);
    // 다시 수정 — v3, 확정 — v3. 같은 규칙이 이어진다.
    const edited3 = applyEditDefinition(confirmed, 2);
    expect(applyConfirmDefinition(edited3).definition.version).toBe(3);
  });

  it("확정은 비었던 팔레트를 고정한다 — 이미 있으면 그대로 둔다 (설계 §1 ③)", () => {
    const empty = newCharacter("기사", "");
    const confirmed = applyConfirmDefinition(empty);
    expect(confirmed.definition.palette).toEqual(DEFAULT_PALETTE);
    expect(confirmed.definition.palette.length).toBeGreaterThan(0);
    const withPalette = {
      ...empty,
      definition: { ...empty.definition, palette: ["#123456"] },
    };
    expect(applyConfirmDefinition(withPalette).definition.palette).toEqual(["#123456"]);
  });
});

describe("'다시 만들 필요' — 승인본의 설정 버전(madeForVersion) 판정 (AC #1)", () => {
  it("승인 시점의 설정 버전이 기록된다 — madeForVersion", () => {
    const c = newCharacter("기사", "");
    const made = applyMarkGenerated(c, "walk", "g.png", WALK_SHEET);
    const approved = applyApprove(made, "walk", "a.png", WALK_SHEET, 8, "loop");
    expect(approved.clips.walk.madeForVersion).toBe(1); // 지금 정의는 v1
  });

  it("버전이 다르면 다시 만들어야 한다 — 같으면 아니다 (버전 번호 판정)", () => {
    const approved: Clip = {
      status: "approved",
      generatedPath: null,
      approvedPath: "a.png",
      sheet: null,
      fps: 8,
      loop: "loop",
      madeForVersion: 1,
    };
    expect(needsRemake(approved, 1)).toBe(false);
    expect(needsRemake(approved, 2)).toBe(true); // 설정 v2 확정 — 옛 승인본
  });

  it("빈 칸은 '다시'가 아니라 '처음'이다 — madeForVersion 없는 옛 칸은 옛 확정본으로 본다", () => {
    const none: Clip = { status: "none", generatedPath: null, approvedPath: null, sheet: null, fps: 8, loop: "loop" };
    expect(needsRemake(none, 2)).toBe(false);
    const legacy: Clip = { ...none, status: "approved", approvedPath: "a.png" }; // 필드 없음(마이그레이션분)
    expect(needsRemake(legacy, 2)).toBe(false);
  });

  it("승격 시나리오 — v1 확정·승인 → 설정 수정(v2)·확정 → 옛 승인본에 다시 만들 필요", () => {
    const c = newCharacter("기사", "a knight");
    const made = applyMarkGenerated(c, "walk", "g.png", WALK_SHEET);
    const v1 = applyApprove(made, "walk", "walk_v1.png", WALK_SHEET, 8, "loop");
    expect(needsRemake(v1.clips.walk, 1)).toBe(false);
    // 설명문 수정(applyEditDefinition — 미확정 v2) → 확정이 v2 를 굳힌다.
    const edited = applyEditDefinition(
      {
        ...v1,
        definition: { ...v1.definition, description: "a knight with a crimson cape" },
      },
      1,
    );
    const v2 = applyConfirmDefinition(edited);
    expect(v2.definition.version).toBe(2);
    expect(needsRemake(v2.clips.walk, v2.definition.version)).toBe(true); // 옛 승인본
  });

  it("저장·복원 왕복으로 madeForVersion 이 보존된다", () => {
    const c = newCharacter("기사", "");
    const approved = applyApprove(
      applyMarkGenerated(c, "walk", "g.png", WALK_SHEET),
      "walk",
      "a.png",
      WALK_SHEET,
      8,
      "loop",
    );
    const save: ProjectSave = {
      version: PROJECT_SAVE_VERSION,
      characters: [approved],
      selectedCharacterId: approved.id,
      selectedClipId: "walk",
      kindItems: [],
    };
    const restored = parseProject(serializeProject(save));
    expect(restored.characters[0].clips.walk.madeForVersion).toBe(1);
  });
});

describe("설정 확정 — 스토어 액션(confirmDefinition)", () => {
  beforeEach(() => {
    useProjectStore.setState({
      characters: [],
      selectedCharacterId: null,
      selectedClipId: "base",
    });
  });

  it("확정하면 팔레트가 고정되고, 같은 버전 재확정은 v 를 올리지 않는다", () => {
    const id = useProjectStore.getState().addCharacter("기사", "a knight");
    useProjectStore.getState().confirmDefinition(id);
    const st1 = useProjectStore.getState();
    expect(st1.characters[0].definition.palette.length).toBeGreaterThan(0);
    expect(st1.confirmedVersions[id]).toBe(1);
    // 재확정(설정 변경 없음) — 승격 없음.
    useProjectStore.getState().confirmDefinition(id);
    expect(useProjectStore.getState().characters[0].definition.version).toBe(1);
  });

  it("첫 확정 전 편집은 v 를 올리지 않는다 — '설정 v1'이 곧 첫 확정본", () => {
    const id = useProjectStore.getState().addCharacter("기사", "");
    useProjectStore.getState().setCharacterPrompt(id, "a knight");
    useProjectStore.getState().setRequiredClips(id, ["walk"]);
    const st = useProjectStore.getState();
    expect(st.characters[0].definition.version).toBe(1);
    expect(st.characters[0].definition.description).toBe("a knight");
    expect(st.characters[0].definition.requiredClips).toEqual(["walk"]);
  });

  it("설명문을 고치고(v2 미확정) 다시 확정하면 v2 가 굳고 confirmedVersions 도 따라간다", () => {
    const id = useProjectStore.getState().addCharacter("기사", "a knight");
    useProjectStore.getState().confirmDefinition(id); // v1 확정
    useProjectStore.getState().setCharacterPrompt(id, "a knight in crimson armor");
    // 수정만으로 v2(미확정) — 트리에 '다시 만들 필요' 판정의 근거.
    expect(useProjectStore.getState().characters[0].definition.version).toBe(2);
    useProjectStore.getState().confirmDefinition(id);
    const st = useProjectStore.getState();
    expect(st.characters[0].definition.version).toBe(2);
    expect(st.characters[0].definition.description).toBe("a knight in crimson armor");
    expect(st.confirmedVersions[id]).toBe(2);
  });

  it("없는 캐릭터 id로 확정을 눌러도 아무 일도 없다", () => {
    useProjectStore.getState().addCharacter("기사", "");
    useProjectStore.getState().confirmDefinition("없는-id");
    expect(useProjectStore.getState().characters[0].definition.version).toBe(1);
    expect(useProjectStore.getState().characters[0].definition.palette).toEqual([]);
  });
});

describe("동작 속도 기록 — setClipFps (정정 3건)", () => {
  it("정수 fps 를 동작 칸에 기록한다 — 승인 여부와 무관하게 고칠 수 있다", () => {
    const c = newCharacter("기사", "p");
    const c12 = applySetClipFps(c, "walk", 12);
    expect(c12.clips.walk.fps).toBe(12);
    expect(c12.clips.walk.loop).toBe("loop"); // 반복은 그대로 — 속도만 고친다
    // 승인된 칸도 내보내기 섹션에서 고친 값이 기록된다(결과물 속도의 유일한 출처).
    const approved = characterWith("walk", { status: "approved", approvedPath: "a.png" });
    expect(applySetClipFps(approved, "walk", 10).clips.walk.fps).toBe(10);
  });

  it("최소 1 미만·정수 아닌 입력은 현재 값을 유지한다 (클램프가 아니라 무시)", () => {
    const c = newCharacter("기사", "p");
    expect(applySetClipFps(c, "base", 0)).toBe(c);
    expect(applySetClipFps(c, "base", -3)).toBe(c);
    expect(applySetClipFps(c, "base", 2.5)).toBe(c); // 정수가 아니면 무시
    expect(applySetClipFps(c, "base", Number.NaN)).toBe(c);
    // 정상 입력은 소수를 버리고 정수로 기록하지 않는다 — 위 계약과 일관(무시).
  });

  it("스토어 액션 — 없는 캐릭터 id로 누르면 아무 일도 없다", () => {
    useProjectStore.getState().addCharacter("기사", "");
    useProjectStore.getState().setClipFps("없는-id", "walk", 20);
    expect(useProjectStore.getState().characters[0].clips.walk.fps).toBe(DEFAULT_CLIP_FPS);
    const id = useProjectStore.getState().characters[0].id;
    useProjectStore.getState().setClipFps(id, "walk", 20);
    expect(useProjectStore.getState().characters[0].clips.walk.fps).toBe(20);
  });
});

describe("승인 경로 기록 — 스토어 액션 경유 (AC #1)", () => {
  beforeEach(() => {
    useProjectStore.setState({
      characters: [],
      selectedCharacterId: null,
      selectedClipId: "base",
    });
  });

  it("만듦→승인→버리기가 스토어에서 같게 흘러간다 (방향은 정의의 뷰 목록으로)", () => {
    const id = useProjectStore.getState().addCharacter("기사", "");
    useProjectStore.getState().markGenerated(id, "directions", "D:\\out\\dir.png", DIRECTIONS_SHEET);
    expect(approvedFilePath(useProjectStore.getState().characters[0], "directions")).toBeNull();
    useProjectStore.getState().approveClip(id, "directions", "D:\\out\\dir_ok.png", DIRECTIONS_SHEET, 8, "loop");
    const c = useProjectStore.getState().characters[0];
    expect(approvedFilePath(c, "directions")).toBe("D:\\out\\dir_ok.png");
    expect(c.definition.views.every((v) => v.imagePath === "D:\\out\\dir_ok.png")).toBe(true);
    useProjectStore.getState().discardClip(id, "directions");
    expect(approvedFilePath(useProjectStore.getState().characters[0], "directions")).toBeNull();
    expect(
      useProjectStore.getState().characters[0].definition.views.every((v) => v.imagePath === null),
    ).toBe(true);
  });

  it("존재하지 않는 캐릭터 id로 액션을 눌러도 아무 일도 없다", () => {
    useProjectStore.getState().addCharacter("기사", "");
    useProjectStore.getState().approveClip("없는-id", "base", "a.png", null, 8, "loop");
    expect(useProjectStore.getState().characters).toHaveLength(1);
    expect(useProjectStore.getState().characters[0].definition.basePosePath).toBeNull();
  });
});

describe("'파일 없음' 판정 (AC #2)", () => {
  const notExists = () => false;
  const exists = () => true;

  it("승인 상태인데 파일이 없으면 '파일 없음'이다", () => {
    const clip: Clip = {
      status: "approved",
      generatedPath: null,
      approvedPath: "D:\\gone.png",
      sheet: null,
      fps: 8,
      loop: "loop",
    };
    expect(isApprovedFileMissing(clip, notExists)).toBe(true);
    expect(isApprovedFileMissing(clip, exists)).toBe(false);
  });

  it("승인 전(없음·만듦)에는 판정 대상이 아니다", () => {
    const none: Clip = { status: "none", generatedPath: null, approvedPath: null, sheet: null, fps: 8, loop: "loop" };
    const generated: Clip = { ...none, status: "generated", generatedPath: "g.png" };
    expect(isApprovedFileMissing(none, notExists)).toBe(false);
    expect(isApprovedFileMissing(generated, notExists)).toBe(false);
  });

  it("승인 상태인데 경로가 아예 없는 망가진 칸도 '파일 없음'으로 본다", () => {
    const broken: Clip = { status: "approved", generatedPath: null, approvedPath: null, sheet: null, fps: 8, loop: "loop" };
    expect(isApprovedFileMissing(broken, exists)).toBe(true);
  });
});

describe("다음 칸 찾기 — 기준 자세(정의)가 다음 동작의 기준 한 장이 된다", () => {
  it("아무 것도 없으면 첫 칸(기본)이고 기준 한 장도 없다", () => {
    const r = nextClipFor(newCharacter("기사", ""));
    expect(r).toEqual({ clipId: "base", referencePath: null });
  });

  it("기준 자세를 승인하면 다음은 방향이고 기준 한 장은 기준 자세 경로다", () => {
    const c = characterWithBasePose("D:\\base_ok.png");
    expect(nextClipFor(c)).toEqual({
      clipId: "directions",
      referencePath: "D:\\base_ok.png",
    });
  });

  it("기준 자세·방향을 승인하면 다음은 걷기이고 기준은 (방향이 아니라) 기준 자세다 — 정정 1건", () => {
    const c = characterWithBasePose("base.png");
    const withViews = {
      ...c,
      definition: {
        ...c.definition,
        views: c.definition.views.map((v) => ({ ...v, imagePath: "dir.png" })),
      },
    };
    expect(nextClipFor(withViews)).toEqual({ clipId: "walk", referencePath: "base.png" });
  });

  it("방향 시트 경로는 어떤 동작의 기준으로도 들어가지 않는다", () => {
    const c = characterWithBasePose("base.png");
    const withViews = {
      ...c,
      definition: {
        ...c.definition,
        views: c.definition.views.map((v) => ({ ...v, imagePath: "dir-sheet.png" })),
      },
    };
    // 걷기의 기준도, 그 이후의 어떤 기준으로도 방향 시트 경로는 쓰이지 않는다.
    expect(nextClipFor(withViews)?.referencePath).toBe("base.png");
    const walkDone = characterWith("walk", { status: "approved", approvedPath: "walk.png" });
    const all = {
      ...walkDone,
      definition: {
        ...walkDone.definition,
        basePosePath: "base.png",
        views: walkDone.definition.views.map((v) => ({ ...v, imagePath: "dir-sheet.png" })),
      },
    };
    expect(nextClipFor(all)).toBeNull(); // 전부 승인 — 기준을 꺼낼 다음 칸이 없다
  });

  it("기준 자세가 없으면 기준 한 장은 비워 둔다 — canRunSteps 안내가 막는다", () => {
    // 기준 자세 미승인(방향만 승인) — 다음은 순서대로 기본이고, 기준은 빈 값이다.
    const c = characterWithViews("dir.png");
    expect(nextClipFor(c)).toEqual({ clipId: "base", referencePath: null });
  });

  it("기본→방향→걷기 전부 승인하면 다음은 없다(null) — '준비 중'은 절대 안 나온다", () => {
    const c = characterWith("walk", { status: "approved", approvedPath: "walk.png" });
    const all = {
      ...c,
      definition: {
        ...c.definition,
        basePosePath: "base.png",
        views: c.definition.views.map((v) => ({ ...v, imagePath: "dir.png" })),
      },
    };
    expect(nextClipFor(all)).toBeNull();
  });
});

describe("저장·복원 — 버전을 찍고, 실패하면 빈 상태 (AC #2)", () => {
  const aSave = (): ProjectSave => {
    const characters = [
      characterWith("walk", {
        status: "approved",
        approvedPath: "D:\\walk_ok.png",
        sheet: WALK_SHEET,
        fps: 10,
        loop: "pingpong",
      }),
    ];
    return {
      version: PROJECT_SAVE_VERSION,
      characters,
      selectedCharacterId: characters[0].id,
      selectedClipId: "walk",
      kindItems: [],
    };
  };

  it("serialize → parse 왕복으로 캐릭터·동작 상태·선택이 보존된다", () => {
    const save = aSave(); // uuid는 호출마다 바뀌므로 한 번 만든 것을 그대로 쓴다
    const restored = parseProject(serializeProject(save));
    expect(restored.characters).toEqual(save.characters);
    expect(restored.selectedCharacterId).toBe(save.selectedCharacterId);
    expect(restored.selectedClipId).toBe("walk");
    expect(approvedFilePath(restored.characters[0], "walk")).toBe("D:\\walk_ok.png");
  });

  it("저장에 버전이 찍힌다 — v2: 정의(설정)/동작(파생) 분리", () => {
    const parsed = JSON.parse(serializeProject(aSave())) as { version: number };
    expect(parsed.version).toBe(PROJECT_SAVE_VERSION);
    expect(PROJECT_SAVE_VERSION).toBe(2);
  });

  it("옛 저장(v1 — 통합 Character)을 '기본 승인본 → 설정 v1'으로 승격해 복원한다 (AC #2)", () => {
    // 살아 있는 옛 캐릭터와 같은 모양: prompt + clips{base·directions·walk·…}.
    const legacySave = {
      version: 1,
      characters: [
        {
          id: "char-legacy-knight",
          name: "기사",
          prompt: "a knight in silver armor",
          clips: {
            base: {
              status: "approved",
              generatedPath: "D:\\기사\\base_gen.png",
              approvedPath: "D:\\기사\\base_ok.png",
              sheet: null,
              fps: 8,
              loop: "loop",
            },
            directions: {
              status: "approved",
              generatedPath: "D:\\기사\\dir_gen.png",
              approvedPath: "D:\\기사\\dir_sheet.png",
              sheet: { rows: 4, cols: 1, cell: 1024 },
              fps: 8,
              loop: "loop",
            },
            walk: {
              status: "approved",
              generatedPath: "D:\\기사\\walk_gen.png",
              approvedPath: "D:\\기사\\walk_ok.png",
              sheet: { rows: 4, cols: 4, cell: 1024 },
              fps: 10,
              loop: "pingpong",
            },
          },
        },
      ],
      selectedCharacterId: "char-legacy-knight",
      selectedClipId: "base",
    };
    const restored = parseProject(JSON.stringify(legacySave));
    expect(restored.characters).toHaveLength(1);
    const c = restored.characters[0];
    // 기본 승인본 → 정의의 기준 자세 (설정 v1 승격).
    expect(c.definition.version).toBe(1);
    expect(c.definition.basePosePath).toBe("D:\\기사\\base_ok.png");
    // 프롬프트 → 설명문(동결 문장).
    expect(c.definition.description).toBe("a knight in silver armor");
    // 방향 시트 → 뷰 목록 (과도기 규약: 시트 경로를 네 칸에 임시 기록).
    expect(c.definition.views.map((v) => v.view)).toEqual(["front", "left", "right", "back"]);
    expect(c.definition.views.every((v) => v.imagePath === "D:\\기사\\dir_sheet.png")).toBe(true);
    // 나머지 정의 필드는 기본값 — 팔레트 비었음·기본 규격·빈 필요 동작 목록.
    expect(c.definition.palette).toEqual([]);
    expect(c.definition.spec).toEqual({ cell: 1024, directionCount: 4, gameSize: null });
    expect(c.definition.requiredClips).toEqual([]);
    // 동작 칸(파생)은 그대로 옮겨진다 — base·directions 키는 없다 (AC #1).
    expect(approvedFilePath(c, "walk")).toBe("D:\\기사\\walk_ok.png");
    expect(c.clips.walk.fps).toBe(10);
    expect(c.clips.walk.loop).toBe("pingpong");
    // clips 의 키는 walk..skill 여섯뿐 — base·directions 는 없다(삽입 순서 = CLIP_IDS).
    expect(Object.keys(c.clips)).toEqual(["walk", "death", "sit", "lie", "sleep", "skill"]);
    // 옛 선택("base")도 과도기 슬롯 주소로 그대로 살린다.
    expect(restored.selectedClipId).toBe("base");
    expect(restored.selectedCharacterId).toBe("char-legacy-knight");
    // 승격 결과로 다음 칸 찾기가 곧바로 동작한다 — 다음은 걷기 없이 '없음'(전부 승인).
    expect(nextClipFor(c)).toBeNull();
  });

  it("옛 캐릭터(승인본 없음)도 승격된다 — 기준 자세는 비고, 뷰·설명문은 채운다", () => {
    const legacySave = {
      version: 1,
      characters: [
        {
          id: "char-legacy-empty",
          name: "오니언",
          prompt: "an onion sprite",
          clips: {
            base: { status: "none", generatedPath: null, approvedPath: null, sheet: null, fps: 8, loop: "loop" },
            directions: { status: "none", generatedPath: null, approvedPath: null, sheet: null, fps: 8, loop: "loop" },
            walk: { status: "none", generatedPath: null, approvedPath: null, sheet: null, fps: 8, loop: "loop" },
          },
        },
      ],
      selectedCharacterId: null,
      selectedClipId: "base",
    };
    const restored = parseProject(JSON.stringify(legacySave));
    const c = restored.characters[0];
    expect(c.definition.version).toBe(1);
    expect(c.definition.basePosePath).toBeNull();
    expect(c.definition.description).toBe("an onion sprite");
    expect(c.definition.views).toHaveLength(4);
    expect(c.definition.views.every((v) => v.imagePath === null)).toBe(true);
    expect(c.clips.walk.status).toBe("none");
  });

  it("깨진 JSON이면 throw 하지 않고 빈 상태로 시작한다", () => {
    expect(parseProject("{{{{깨짐")).toEqual(emptyProjectSave());
    expect(parseProject("").characters).toEqual([]);
  });

  it("모르는 저장 버전은 믿지 않고 빈 상태로 시작한다", () => {
    const json = JSON.stringify({ ...aSave(), version: 999 });
    expect(parseProject(json)).toEqual(emptyProjectSave());
  });

  it("동작 칸이 일부 누락된 옛 저장은 빈 칸('없음')으로 채워 복원한다", () => {
    const saved = aSave();
    const partial = {
      version: PROJECT_SAVE_VERSION,
      characters: [
        {
          id: saved.characters[0].id,
          name: saved.characters[0].name,
          prompt: "a knight",
          clips: { walk: saved.characters[0].clips.walk }, // 나머지 동작 누락
        },
      ],
      selectedCharacterId: saved.characters[0].id,
      selectedClipId: "walk",
    };
    const restored = parseProject(JSON.stringify(partial));
    expect(restored.characters).toHaveLength(1);
    expect(approvedFilePath(restored.characters[0], "walk")).toBe("D:\\walk_ok.png");
    // base·directions 는 clips 키가 아니다 — 정의가 기본값으로 채워진다(승격 경로).
    expect(restored.characters[0].definition.basePosePath).toBeNull();
    expect(restored.characters[0].definition.description).toBe("a knight");
    expect(restored.characters[0].definition.views).toHaveLength(4);
    expect(restored.characters[0].clips.skill.status).toBe("none");
    // 누락됐던 칸은 기본값으로 채워진다 — 있는 칸(walk·fps 10)은 그대로다.
    expect(restored.characters[0].clips.skill.fps).toBe(DEFAULT_CLIP_FPS);
    expect(restored.characters[0].clips.walk.fps).toBe(10);
  });

  it("선택이 저장에 없는 캐릭터를 가리키면 선택만 풀고 내용은 살린다", () => {
    const saved = aSave();
    const json = JSON.stringify({ ...saved, selectedCharacterId: "사라진-id" });
    const restored = parseProject(json);
    expect(restored.selectedCharacterId).toBeNull();
    expect(restored.characters).toHaveLength(1);
  });
});

describe("persist merge 재수화 병합 — 옛 localStorage 지문이 merge 를 거쳐 승격된다 (통합)", () => {
  /// 옛 형태(v1) localStorage 지문 — zustand persist 가 실제로 담는 봉투
  /// ({ state, version }) 그대로. merge 는 봉투를 풀어 나온 state 를 받는다.
  /// 위 parseProject 시험과 같은 옛 캐릭터 모양(prompt + clips{base·directions·walk}).
  const legacyFingerprint = JSON.stringify({
    state: {
      characters: [
        {
          id: "char-merge-knight",
          name: "기사",
          prompt: "a knight in silver armor",
          clips: {
            base: {
              status: "approved",
              generatedPath: "D:\\기사\\base_gen.png",
              approvedPath: "D:\\기사\\base_ok.png",
              sheet: null,
              fps: 8,
              loop: "loop",
            },
            directions: {
              status: "approved",
              generatedPath: "D:\\기사\\dir_gen.png",
              approvedPath: "D:\\기사\\dir_sheet.png",
              sheet: { rows: 4, cols: 1, cell: 1024 },
              fps: 8,
              loop: "loop",
            },
            walk: {
              status: "approved",
              generatedPath: "D:\\기사\\walk_gen.png",
              approvedPath: "D:\\기사\\walk_ok.png",
              sheet: { rows: 4, cols: 4, cell: 1024 },
              fps: 10,
              loop: "pingpong",
            },
          },
        },
      ],
      selectedCharacterId: "char-merge-knight",
      selectedClipId: "base",
    },
    version: 1,
  });

  it("옛(v1) 지문이 merge 를 거쳐 '기본 승인본 → 설정 v1'로 승격된다", () => {
    // node 에는 localStorage 가 없다 — 봉투를 직접 풀어 merge 계약
    // (persisted, current)으로 때린다. 스토어의 merge 옵션은 이 함수에 위임한다.
    const envelope = JSON.parse(legacyFingerprint) as { state: unknown };
    const merged = mergePersisted(envelope.state, { selectedClipId: "walk" });
    expect(merged.characters).toHaveLength(1);
    const c = merged.characters[0];
    // 기본 승인본 → 정의의 기준 자세 (설정 v1 승격 — parseProject 와 같은 계약).
    expect(c.definition.version).toBe(1);
    expect(c.definition.basePosePath).toBe("D:\\기사\\base_ok.png");
    expect(c.definition.description).toBe("a knight in silver armor");
    expect(c.definition.views.every((v) => v.imagePath === "D:\\기사\\dir_sheet.png")).toBe(true);
    // 동작 칸(파생)은 여섯 키로 옮겨진다 — base·directions 키는 없다.
    expect(Object.keys(c.clips)).toEqual(["walk", "death", "sit", "lie", "sleep", "skill"]);
    expect(approvedFilePath(c, "walk")).toBe("D:\\기사\\walk_ok.png");
    // 저장된 선택(캐릭터·'base' 칸)은 그대로 산다.
    expect(merged.selectedCharacterId).toBe("char-merge-knight");
    expect(merged.selectedClipId).toBe("base");
  });

  it("저장에 selectedClipId 가 없으면 현재(current) 값을 지킨다 — merge 계약", () => {
    const envelope = JSON.parse(legacyFingerprint) as {
      state: Record<string, unknown>;
    };
    delete envelope.state.selectedClipId;
    const merged = mergePersisted(envelope.state, { selectedClipId: "walk" });
    expect(merged.selectedClipId).toBe("walk");
  });

  it("깨진 지문(characters 문자열·모양이 안 맞는 항목)은 버려서 복원한다", () => {
    const merged = mergePersisted(
      { characters: "깨짐", selectedCharacterId: 42, kindItems: [{}] },
      { selectedClipId: "base" },
    );
    expect(merged.characters).toEqual([]);
    expect(merged.selectedCharacterId).toBeNull();
    expect(merged.kindItems).toEqual([]);
  });
});

describe("종류별 항목 — 아이콘·타일·텍스처·VFX 목록 (종류 패널화 카드)", () => {
  beforeEach(() => {
    useProjectStore.setState({
      characters: [],
      selectedCharacterId: null,
      selectedClipId: "base",
      kindItems: [],
    });
  });

  it("항목을 추가하면 목록 끝에 붙고 id·kind·이름·경로·규격이 기록된다", () => {
    const st = useProjectStore.getState();
    st.addKindItem({
      kind: "tiles",
      name: "잔디 타일",
      note: "타일 32 · 48컷",
      path: "D:\\work\\tileset\\잔디.png",
      spec: { rows: 1, cols: 48, cell: 32 },
      children: [],
    });
    st.addKindItem({
      kind: "textures",
      name: "돌벽 텍스처",
      note: "512² · seed 7",
      path: "D:\\work\\texture\\돌벽.png",
      spec: null,
      children: [],
    });
    const items = useProjectStore.getState().kindItems;
    expect(items).toHaveLength(2);
    expect(items[0].kind).toBe("tiles");
    expect(items[0].name).toBe("잔디 타일");
    expect(items[0].path).toBe("D:\\work\\tileset\\잔디.png");
    expect(items[0].spec).toEqual({ rows: 1, cols: 48, cell: 32 });
    expect(items[0].children).toEqual([]);
    expect(items[1].kind).toBe("textures");
    expect(items[1].spec).toBeNull();
    expect(items[0].id).not.toBe(items[1].id);
    expect(items[0].at).toBeGreaterThan(0);
  });

  it("아이콘 세트는 하위 항목(이름·성공 여부)을 함께 기록한다", () => {
    useProjectStore.getState().addKindItem({
      kind: "icons",
      name: "물약 세트",
      note: "성공 2/3 · 셀 32px",
      path: "D:\\work\\icon\\물약.png",
      spec: { rows: 1, cols: 2, cell: 32 },
      children: [
        { name: "red potion", ok: true },
        { name: "blue potion", ok: true },
        { name: "small sword", ok: false },
      ],
    });
    const item = useProjectStore.getState().kindItems[0];
    expect(item.children).toEqual([
      { name: "red potion", ok: true },
      { name: "blue potion", ok: true },
      { name: "small sword", ok: false },
    ]);
  });

  it("항목을 지우면 해당 항목만 목록에서 빠진다 — 다른 종류는 무사하다", () => {
    const st = useProjectStore.getState();
    const a = st.addKindItem({ kind: "tiles", name: "잔디", note: "", path: null, spec: null, children: [] });
    const b = st.addKindItem({ kind: "vfx", name: "불꽃", note: "", path: null, spec: null, children: [] });
    useProjectStore.getState().removeKindItem(a);
    const items = useProjectStore.getState().kindItems;
    expect(items).toHaveLength(1);
    expect(items[0].id).toBe(b);
    expect(items[0].kind).toBe("vfx");
  });

  it("serialize → parse 왕복으로 종류 항목(규격·하위 항목 포함)이 보존된다", () => {
    useProjectStore.getState().addKindItem({
      kind: "icons",
      name: "물약 세트",
      note: "성공 1/2 · 셀 32px",
      path: "D:\\work\\icon\\물약.png",
      spec: { rows: 1, cols: 1, cell: 32 },
      children: [{ name: "red potion", ok: true }],
    });
    const st = useProjectStore.getState();
    const json = serializeProject({
      version: PROJECT_SAVE_VERSION,
      characters: st.characters,
      selectedCharacterId: st.selectedCharacterId,
      selectedClipId: st.selectedClipId,
      kindItems: st.kindItems,
    });
    const restored = parseProject(json);
    expect(restored.kindItems).toEqual(st.kindItems);
  });

  it("kindItems 가 없는 옛 저장(v1)은 빈 목록으로 복원한다 — 캐릭터는 그대로", () => {
    const save = emptyProjectSave();
    const json = JSON.stringify({
      version: PROJECT_SAVE_VERSION,
      characters: save.characters,
      selectedCharacterId: null,
      selectedClipId: "base",
      // kindItems 일부러 없음 — 종류 패널화 이전 저장
    });
    const restored = parseProject(json);
    expect(restored.kindItems).toEqual([]);
    expect(restored.characters).toEqual([]);
  });

  it("깨진 kindItems(배열 아님·모양이 안 맞는 항목)는 버려서 복원한다", () => {
    const json = JSON.stringify({
      version: PROJECT_SAVE_VERSION,
      characters: [],
      selectedCharacterId: null,
      selectedClipId: "base",
      kindItems: [
        { id: "k1", kind: "tiles", name: "옳은 항목", at: 5, path: null, spec: null, children: [] },
        { kind: "tiles" }, // id 없음 — 버림
        { id: "k3", kind: "모르는-종류", name: "x", at: 5, path: null, spec: null, children: [] }, // kind 버림
        42, // 항목이 아님 — 버림
      ],
    });
    const restored = parseProject(json);
    expect(restored.kindItems).toHaveLength(1);
    expect(restored.kindItems[0].id).toBe("k1");
  });
});

// ── 단일 방향 승인 — 뷰 1칸만 교체 ('앞 뷰 칸에서 이 뷰만 다시 그리기' 카드) ──────

describe("단일 방향 승인 — 뷰 1칸만 교체 (applySetViewImage)", () => {
  it("해당 뷰의 경로만 바뀌고 나머지 3칸은 그대로다 — 뷰 4칸 중 3칸 불변(카드 지시서)", () => {
    const c = newCharacter("기사", "a knight");
    const withSheet = {
      ...c,
      definition: {
        ...c.definition,
        views: c.definition.views.map((v) => ({ ...v, imagePath: "D:\시트\dir_sheet.png" })),
      },
    };
    const replaced = applySetViewImage(withSheet, "front", "D:\시트\front_new.png");
    // 교체된 칸 — 새 경로(단일 방향 원본 1024²).
    expect(replaced.definition.views.find((v) => v.view === "front")?.imagePath).toBe(
      "D:\시트\front_new.png",
    );
    // 나머지 3칸 — 옛 시트 경로 그대로다(전체 시트를 다 그리지 않았다는 증거).
    expect(replaced.definition.views.find((v) => v.view === "left")?.imagePath).toBe(
      "D:\시트\dir_sheet.png",
    );
    expect(replaced.definition.views.find((v) => v.view === "right")?.imagePath).toBe(
      "D:\시트\dir_sheet.png",
    );
    expect(replaced.definition.views.find((v) => v.view === "back")?.imagePath).toBe(
      "D:\시트\dir_sheet.png",
    );
  });

  it("동작 칸·정의의 다른 필드는 건드리지 않는다 — 승인 경로(approveClip)와 갈라 놓는다", () => {
    const c = applySetRequiredClips(newCharacter("기사", "a knight"), ["walk"]);
    const replaced = applySetViewImage(c, "back", "D:\시트\back.png");
    expect(replaced.clips).toBe(c.clips);
    expect(replaced.definition.requiredClips).toEqual(["walk"]); // 건드리지 않는다
    expect(replaced.definition.basePosePath).toBeNull();
    expect(replaced.definition.version).toBe(c.definition.version); // 승격 없음
  });

  it("스토어 액션 — 없는 캐릭터 id로 누르면 아무 일도 없다", () => {
    useProjectStore.setState({
      characters: [],
      selectedCharacterId: null,
      selectedClipId: "base",
    });
    const id = useProjectStore.getState().addCharacter("기사", "");
    useProjectStore.getState().setViewImage(id, "left", "D:\시트\left.png");
    expect(
      useProjectStore.getState().characters[0].definition.views.find((v) => v.view === "left")
        ?.imagePath,
    ).toBe("D:\시트\left.png");
    useProjectStore.getState().setViewImage("없는-id", "left", "x.png");
    expect(
      useProjectStore.getState().characters[0].definition.views.find((v) => v.view === "left")
        ?.imagePath,
    ).toBe("D:\시트\left.png");
  });
});

// ── 보존 정책 — 생성 무저장·승인 시에만 기록 ('생성 후보 저장 중단' 카드) ──────────

describe("보존 정책 — 만듦은 파일 경로를 기록하지 않는다 (AC #1)", () => {
  it("markGenerated(null) — 상태는 만듦이 되지만 경로는 null(세션 후보)이다", () => {
    const c = newCharacter("기사", "");
    const made = applyMarkGenerated(c, "walk", null, WALK_SHEET);
    expect(made.clips.walk.status).toBe("generated"); // 상태 전이(트리 ◐)는 유지
    expect(made.clips.walk.generatedPath).toBeNull(); // 파일 없음 — 승인 시에만 기록
    expect(made.clips.walk.sheet).toEqual(WALK_SHEET); // 규격 기록은 유지(뷰포트 재생)
  });

  it("만듦(null 경로) 뒤 승인하면 승인본 경로가 기록된다 — 상태 전이는 그대로 통한다", () => {
    const made = applyMarkGenerated(newCharacter("기사", ""), "walk", null, WALK_SHEET);
    const approved = applyApprove(made, "walk", "D:\승인\walk_ok.png", WALK_SHEET, 10, "pingpong");
    expect(approved.clips.walk.status).toBe("approved");
    expect(approved.clips.walk.approvedPath).toBe("D:\승인\walk_ok.png");
    expect(approved.clips.walk.madeForVersion).toBe(1);
  });

  it("경로가 넘어오는 구호(옛 흐름·감사)도 그대로 받는다 — 시그니처 string 호환", () => {
    const made = applyMarkGenerated(newCharacter("기사", ""), "walk", "D:\옛\g.png", WALK_SHEET);
    expect(made.clips.walk.generatedPath).toBe("D:\옛\g.png");
  });

  it("승인본 교체(재생성 만듦)도 null 경로를 기록한다 — approvedPath 는 이미 비워 둔다", () => {
    const approved = characterWith("walk", {
      status: "approved",
      generatedPath: "D:\옛\g.png",
      approvedPath: "D:\옛\a.png",
    });
    // '파일 없음' 예외(정정 4건) — 보호할 승인본이 없어 다시 만들 수 있다.
    const remake = applyMarkGenerated(approved, "walk", null, WALK_SHEET, () => false);
    expect(remake.clips.walk.status).toBe("generated");
    expect(remake.clips.walk.generatedPath).toBeNull();
    expect(remake.clips.walk.approvedPath).toBeNull(); // 옛 승인본 파일은 디스크에 남는다
  });
});
