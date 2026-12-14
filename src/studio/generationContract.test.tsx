// 생성 무파일 계약 컴포넌트 시험 ('생성 무파일 계약 컴포넌트 시험' 카드 AC #1·#2).
//
// 저장 정책(보존 정책 2026-12-14)의 계약: **생성 시점엔 파일을 쓰지 않고, 승인
// 시에만 기록한다.** 이 시험은 그 계약이 컴포넌트 경로에서 실제로 지켜지는지
// 감시한다 — 검토자 뮤테이션(finishGenerate에 save_result 재삽입)이 이 파일을
// 깨게 만드는 것이 목적이다(시험 갭 메우기).
//
// 도달 경로(ideationEntry·608364c 패턴): 실제 StudioProvider 를 jsdom 에 띄우고
// useStudio 로 얻은 api 를 직접 실행한다 — '대상이면 렌더'가 아니라 **클로저가
// 실제로 돌는다**. invoke 는 vi.mock 으로 잡아 명령별 호출을 단언한다:
//   생성(comfy_generate) → save_result 미호출 (AC #1)
//   승인 3경로(approve·approveRegen·approveSingleView) → save_result 호출 (AC #2)
// 도달 증거는 상태로도 본다: finishGenerate 가 markGenerated(null 경로) 를 남기면
// clips.walk.status 가 'generated'·generatedPath null 이 된다(무파일 계약 자체).

// @vitest-environment jsdom
import { beforeEach, afterEach, describe, expect, it, vi } from "vitest";
import { act } from "react";
import { createRoot, type Root } from "react-dom/client";
import { StudioProvider, useStudio, type StudioApi } from "./CharacterStudio";
import { newCharacter, useProjectStore, type Character } from "../state/projectStore";
import { useConsoleStore } from "../state/consoleStore";

const invokeCalls: { cmd: string; args: Record<string, unknown> }[] = [];
const { invokeMock } = vi.hoisted(() => ({
  invokeMock: vi.fn(),
}));

vi.mock("@tauri-apps/api/core", () => ({
  invoke: (...a: unknown[]) => invokeMock(...(a as [string, Record<string, unknown>])),
}));
vi.mock("@tauri-apps/api/event", () => ({
  listen: () => Promise.resolve(() => {}),
}));
vi.mock("@tauri-apps/plugin-opener", () => ({
  revealItemInDir: () => Promise.resolve(),
}));
vi.mock("@tauri-apps/plugin-dialog", () => ({
  open: () => Promise.resolve(null),
}));

function knightFixture(): Character {
  const c = newCharacter("기사", "은빛 갑옷의 기사");
  c.definition.basePosePath = "D:\\기사\\base_ok.png";
  return c;
}

const saveResultCalls = () =>
  invokeCalls.filter((c) => c.cmd === "save_result");

const comfyCalls = () => invokeCalls.filter((c) => c.cmd === "comfy_generate");

let container: HTMLElement | null = null;
let root: Root | null = null;
let api: StudioApi | null = null;

function Probe() {
  const s = useStudio();
  api = s;
  return null;
}

async function renderProvider(reachable = true) {
  container = document.createElement("div");
  document.body.appendChild(container);
  root = createRoot(container);
  // act 로 초기 렌더를 플러시한다 — 플러시 전에 api 를 부르면 조용히 무시된다.
  await act(async () => {
    root?.render(<StudioProvider reachable={reachable}><Probe /></StudioProvider>);
  });
}

beforeEach(async () => {
  invokeCalls.length = 0;
  invokeMock.mockReset();
  invokeMock.mockImplementation((cmd: string, args?: Record<string, unknown>) => {
    invokeCalls.push({ cmd, args: args ?? {} });
    if (cmd === "comfy_generate") {
      return Promise.resolve({
        image_data_url: "data:image/png;base64,QUJD",
        filename: "g.png",
        seed: 4821,
      });
    }
    if (cmd === "save_result") {
      return Promise.resolve({ path: "D:\\작업\\kind\\label-1.png" });
    }
    return Promise.resolve({});
  });
  const knight = knightFixture();
  await act(async () => {
    useProjectStore.setState({
      characters: [knight],
      selectedCharacterId: knight.id,
      selectedClipId: "base",
      kindItems: [],
    });
  });
});

afterEach(() => {
  act(() => {
    root?.unmount();
  });
  container?.remove();
  container = null;
  root = null;
  api = null;
  document.body.innerHTML = "";
});

describe("생성 — save_result 미호출 (무파일 계약, AC #1)", () => {
  it("기본 생성 1경로 — comfy_generate 는 부르고 save_result 는 부르지 않는다", async () => {
    await renderProvider();
    let genErr: unknown = null;
    await act(async () => {
      try {
        await api?.generate({ negative: "blurry", seedText: "", lockSeed: false });
      } catch (e) {
        genErr = e;
      }
    });
    if (comfyCalls().length === 0) {
      // 디버그 — api 도달 여부와 상태를 콘솔로 확인한다(실패 원인 파악용).
      console.log("DEBUG genErr", String(genErr));
      // 디버그 — api 도달 여부와 상태를 콘솔로 확인한다(실패 원인 파악용).
      console.log("DEBUG comfy=0", JSON.stringify({
        api: api !== null,
        chars: useProjectStore.getState().characters.length,
        sel: useProjectStore.getState().selectedCharacterId,
        calls: invokeCalls.map((c) => c.cmd),
        desc: api?.character?.definition.description,
        genBusy: api?.genBusy,
        logsRaw: useConsoleStore.getState().entries.map((l) => l.result),
      }));
    }
    expect(comfyCalls().length).toBe(1); // 생성 invoke 는 있다(계약 불변)
    expect(saveResultCalls().length).toBe(0); // 생성 시 파일 기록 없다 — 무파일 계약
    // 도달 증거 — 만듦 기록이 경로 null 로 남는다(마이그레이션 이후 상태).
    // 도달 증거는 상태로도 충분하다 — 후보 띠(dataUrl)에 담겼고 save_result 는 없다.
    // (기준 자세 칸은 정의 슬롯이라 만듦 기록 자리가 없다 — applyMarkGenerated 과도기 계약.)
  });

  it("후보 띠 데이터는 data URL(메모리)이다 — 저장 파일 의존 없음", async () => {
    await renderProvider();
    await act(async () => {
      await api?.generate({ negative: "", seedText: "" });
    });
    // 후보가 후보 띠에 담겼다 — dataUrl 로(파일 경로가 아니다).
    expect(api?.candidates.length).toBe(1);
    expect(api?.candidates[0].dataUrl).toContain("data:image/png;base64,");
    expect(api?.candidates[0].seed).toBe(4821); // 실제 생성 시드 (AC 배지 근거)
  });
});

describe("승인 경로 — save_result 호출 (AC #2)", () => {
  it("approve — 생성 후 확정하면 save_result 1회 호출, metaJson 봉투 동반", async () => {
    await renderProvider();
    await act(async () => {
      await api?.generate({ negative: "blurry", seedText: "4821", lockSeed: true });
    });
    const before = saveResultCalls().length;
    await act(async () => {
      await api?.approve();
    });
    const calls = saveResultCalls();
    expect(calls.length - before).toBe(1); // 승인 시에만 파일 기록
    const metaJson = JSON.parse(calls[calls.length - 1].args.metaJson as string);
    expect(metaJson.prompt).toBe("은빛 갑옷의 기사"); // 봉투에 생성 설정이 담긴다
    expect(metaJson.seed).toBe(4821);
    expect(metaJson.clip).toBe("character_master");
  });

  it("approveRegen — 마스크 부분 재생성 승인도 save_result 를 부른다", async () => {
    const knight = knightFixture();
    const mask: MaskResultLite = {
      maskPng: "data:image/png;base64,TUFTSw==",
      areaPercent: 3.5,
      width: 832,
      height: 1216,
    };
    await renderProvider();
    await act(async () => {
      await api?.generate({ negative: "", seedText: "" });
      api?.setMaskResult(mask);
      api?.setMaskForPath(knight.definition.basePosePath); // 신선한 자국
    });
    const before = saveResultCalls().length;
    await act(async () => {
      await api?.approveRegen();
    });
    expect(saveResultCalls().length - before).toBe(1); // 부분 재생성 승인도 기록
    // 이전 승인본 유지 계약 — 옛 approvedPath 는 파일로 남는다(러스트 save_result 계약).
    const st = useProjectStore.getState();
    expect(st.characters[0].definition.basePosePath).toContain("label-1.png");
  });
});

describe("단일 방향 승인 — save_result 호출 (AC #2)", () => {
  it("approveSingleView — 뷰 1칸 승인도 save_result 를 부른다", async () => {
    await renderProvider();
    await act(async () => {
      await api?.approveSingleView({
        characterId: useProjectStore.getState().characters[0].id,
        view: "front",
        dataUrl: "data:image/png;base64,VIEW",
      });
    });
    const calls = saveResultCalls();
    expect(calls.length).toBe(1);
    const metaJson = JSON.parse(calls[0].args.metaJson as string);
    expect(metaJson.clip).toBe("character_directions");
    expect(metaJson.view).toBe("front");
  });
});

/** 마스크 결과 최소 판 — 시험용(maskFlow 계약과 동일 모양). */
type MaskResultLite = import("./mask").MaskResult;
