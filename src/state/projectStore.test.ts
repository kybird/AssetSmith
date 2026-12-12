// 프로젝트 데이터 계약 테스트 — 캐릭터 추가·동작 상태 전이(없음→만듦→승인)·
// 승인 경로 기록·'파일 없음' 판정·다음 동작 찾기·저장·복원 (카드 AC #1·#2·#3).
// vitest 는 node 환경(localStorage 없음) — 저장 매체는 건드리지 않고 이 파일의
// 순수 함수(serialize/parse)와 스토어 액션으로 계약을 증명한다.
import { beforeEach, describe, expect, it } from "vitest";
import {
  applyApprove,
  applyDiscard,
  applyMarkGenerated,
  applySetClipFps,
  approvedFilePath,
  BASE_SHEET,
  CLIP_CATALOG,
  DEFAULT_CLIP_FPS,
  DEFAULT_LOOP,
  DIRECTIONS_SHEET,
  emptyProjectSave,
  isApprovedFileMissing,
  isClipReady,
  nextClipFor,
  newCharacter,
  parseProject,
  PROJECT_SAVE_VERSION,
  serializeProject,
  useProjectStore,
  WALK_SHEET,
  type Character,
  type Clip,
  type ProjectSave,
} from "./projectStore";

const WALK_SHEET_FROM_WALK_HD = { rows: 4, cols: 4, cell: 1024 };
const DIRECTIONS_SHEET_FROM_T4 = { rows: 4, cols: 1, cell: 1024 };

function characterWith(
  clipId: "base" | "directions" | "walk",
  patch: Partial<Clip>,
): Character {
  const c = newCharacter("기사", "a knight");
  c.clips[clipId] = { ...c.clips[clipId], ...patch };
  return c;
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

  it("추가하면 8개 동작 칸이 모두 '없음'이고 새 캐릭터가 선택된다", () => {
    const id = useProjectStore.getState().addCharacter("기사", "a knight");
    const st = useProjectStore.getState();
    expect(st.characters).toHaveLength(1);
    expect(st.characters[0].name).toBe("기사");
    expect(st.characters[0].prompt).toBe("a knight");
    expect(Object.keys(st.characters[0].clips).sort()).toEqual(
      [
        "base",
        "death",
        "directions",
        "lie",
        "sit",
        "skill",
        "sleep",
        "walk",
      ].sort(),
    );
    for (const clip of Object.values(st.characters[0].clips)) {
      expect(clip.status).toBe("none");
    }
    expect(st.selectedCharacterId).toBe(id);
  });

  it("추가하면 새 캐릭터의 '기본' 동작이 선택된다 — 앞 캐릭터의 동작 선택을 물려받지 않는다", () => {
    useProjectStore.getState().addCharacter("기사", "");
    useProjectStore.getState().selectClip("walk");
    const b = useProjectStore.getState().addCharacter("궁수", "");
    const st = useProjectStore.getState();
    expect(st.selectedCharacterId).toBe(b);
    expect(st.selectedClipId).toBe("base");
  });

  it("이름·프롬프트를 바꾼다", () => {
    const id = useProjectStore.getState().addCharacter("기사", "a knight");
    useProjectStore.getState().renameCharacter(id, "검사");
    useProjectStore.getState().setCharacterPrompt(id, "a swordswoman");
    const c = useProjectStore.getState().characters[0];
    expect(c.name).toBe("검사");
    expect(c.prompt).toBe("a swordswoman");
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
    const approved = characterWith("base", {
      status: "approved",
      generatedPath: "g.png",
      approvedPath: "a.png",
    });
    const same = applyMarkGenerated(approved, "base", "new.png", null);
    expect(same).toBe(approved); // 아무 것도 바뀌지 않는다
    expect(same.clips.base.status).toBe("approved");
    expect(same.clips.base.approvedPath).toBe("a.png");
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
    const approved = characterWith("base", {
      status: "approved",
      generatedPath: "g.png",
      approvedPath: "alive.png",
    });
    const locked = applyMarkGenerated(approved, "base", "new.png", null, () => true);
    expect(locked).toBe(approved);
    // 술어를 안 넘기면(기존 호출부) 보수적으로 잠근다 — 기존 계약 유지.
    const lockedDefault = applyMarkGenerated(approved, "base", "new.png", null);
    expect(lockedDefault).toBe(approved);
  });

  it("없음에서 바로 승인 금지 — 전이는 없음→만듦→승인 한 길이다", () => {
    const c = newCharacter("기사", "");
    const same = applyApprove(c, "base", "a.png", null, 8, "loop");
    expect(same).toBe(c);
    expect(same.clips.base.status).toBe("none");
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

  it("만듦→승인→버리기가 스토어에서 같게 흘러간다", () => {
    const id = useProjectStore.getState().addCharacter("기사", "");
    useProjectStore.getState().markGenerated(id, "directions", "D:\\out\\dir.png", DIRECTIONS_SHEET);
    expect(approvedFilePath(useProjectStore.getState().characters[0], "directions")).toBeNull();
    useProjectStore.getState().approveClip(id, "directions", "D:\\out\\dir_ok.png", DIRECTIONS_SHEET, 8, "loop");
    const c = useProjectStore.getState().characters[0];
    expect(approvedFilePath(c, "directions")).toBe("D:\\out\\dir_ok.png");
    expect(c.clips.directions.status).toBe("approved");
    useProjectStore.getState().discardClip(id, "directions");
    expect(approvedFilePath(useProjectStore.getState().characters[0], "directions")).toBeNull();
    expect(useProjectStore.getState().characters[0].clips.directions.status).toBe("none");
  });

  it("존재하지 않는 캐릭터 id로 액션을 눌러도 아무 일도 없다", () => {
    useProjectStore.getState().addCharacter("기사", "");
    useProjectStore.getState().approveClip("없는-id", "base", "a.png", null, 8, "loop");
    expect(useProjectStore.getState().characters).toHaveLength(1);
    expect(useProjectStore.getState().characters[0].clips.base.status).toBe("none");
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

describe("다음 동작 찾기 — 승인본이 다음 동작의 기준 한 장이 된다", () => {
  it("아무 것도 없으면 첫 동작(기본)이고 기준 한 장도 없다", () => {
    const r = nextClipFor(newCharacter("기사", ""));
    expect(r).toEqual({ clipId: "base", referencePath: null });
  });

  it("기본을 승인하면 다음은 방향이고 기준 한 장은 기본 승인본이다", () => {
    const c = characterWith("base", { status: "approved", approvedPath: "D:\\base_ok.png" });
    expect(nextClipFor(c)).toEqual({
      clipId: "directions",
      referencePath: "D:\\base_ok.png",
    });
  });

  it("기본·방향을 승인하면 다음은 걷기이고 기준은 (방향이 아니라) 기본 승인본이다 — 정정 1건", () => {
    const c = characterWith("base", { status: "approved", approvedPath: "base.png" });
    c.clips.directions = { ...c.clips.directions, status: "approved", approvedPath: "dir.png" };
    expect(nextClipFor(c)).toEqual({ clipId: "walk", referencePath: "base.png" });
  });

  it("방향 승인본(세로 시트) 경로는 어떤 동작의 기준으로도 들어가지 않는다", () => {
    const c = characterWith("base", { status: "approved", approvedPath: "base.png" });
    c.clips.directions = { ...c.clips.directions, status: "approved", approvedPath: "dir-sheet.png" };
    // 걷기의 기준도, 그 이후의 어떤 기준으로도 방향 시트 경로는 쓰이지 않는다.
    expect(nextClipFor(c)?.referencePath).toBe("base.png");
    c.clips.walk = { ...c.clips.walk, status: "approved", approvedPath: "walk.png" };
    expect(nextClipFor(c)).toBeNull(); // 전부 승인 — 기준을 꺼낼 다음 동작이 없다
  });

  it("기본 승인본이 없으면 기준 한 장은 비워 둔다 — canRunSteps 안내가 막는다", () => {
    // 기본 미승인(방향만 승인) — 다음은 순서대로 기본이고, 기준은 빈 값이다.
    const c = characterWith("directions", { status: "approved", approvedPath: "dir.png" });
    expect(nextClipFor(c)).toEqual({ clipId: "base", referencePath: null });
    // 기본 칸이 승인 상태인데 경로가 없는 망가진 칸이어도 기준은 빈 값이다.
    const broken = characterWith("base", { status: "approved", approvedPath: null });
    expect(nextClipFor(broken)).toEqual({ clipId: "directions", referencePath: null });
  });

  it("기본→방향→걷기 전부 승인하면 다음은 없다(null) — '준비 중'은 절대 안 나온다", () => {
    const c = newCharacter("기사", "");
    for (const id of ["base", "directions", "walk"] as const) {
      c.clips[id] = { ...c.clips[id], status: "approved", approvedPath: `${id}.png` };
    }
    expect(nextClipFor(c)).toBeNull();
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

  it("저장에 버전이 찍힌다", () => {
    const parsed = JSON.parse(serializeProject(aSave())) as { version: number };
    expect(parsed.version).toBe(PROJECT_SAVE_VERSION);
    expect(PROJECT_SAVE_VERSION).toBe(1);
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
          prompt: saved.characters[0].prompt,
          clips: { walk: saved.characters[0].clips.walk }, // 나머지 7개 누락
        },
      ],
      selectedCharacterId: saved.characters[0].id,
      selectedClipId: "walk",
    };
    const restored = parseProject(JSON.stringify(partial));
    expect(restored.characters).toHaveLength(1);
    expect(approvedFilePath(restored.characters[0], "walk")).toBe("D:\\walk_ok.png");
    expect(restored.characters[0].clips.base.status).toBe("none");
    expect(restored.characters[0].clips.skill.status).toBe("none");
    expect(restored.characters[0].clips.base.fps).toBe(DEFAULT_CLIP_FPS);
  });

  it("선택이 저장에 없는 캐릭터를 가리키면 선택만 풀고 내용은 살린다", () => {
    const saved = aSave();
    const json = JSON.stringify({ ...saved, selectedCharacterId: "사라진-id" });
    const restored = parseProject(json);
    expect(restored.selectedCharacterId).toBeNull();
    expect(restored.characters).toHaveLength(1);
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
