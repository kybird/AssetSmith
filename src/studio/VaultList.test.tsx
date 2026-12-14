// 보존함 그리드 렌더·인터랙션 시험 ('보존함 화면' 카드 AC #1·#2·#3).
//
// jsdom 환경에서 @tauri-apps/api/core invoke 를 mock 하고:
//   list_saved_images → 그리드(최신순·종류 필터 칩) 렌더 (AC #1)
//   썸네일 클릭 → 큰 보기 콜백(부모가 setBigView 로 배지를 띄운다 — AC #2 실압 대기)
//   '참고 그림으로 넣기' → onUseReference 콜백(열려 있는 입력의 referencePath 대입 — AC #3 실압 대기)
// ImagePreview 는 image_preview invoke 를 쓰지만 mock 이 data_url 을 돌려주므로
// 썸네일 <img> 가 렌더된다. list_saved_images invoke 계약(최신순·500 상한)은
// dc73fb3 의 러스트 시험이 소유 — 여기선 렌더·인터랙션만 감시한다.

// @vitest-environment jsdom
import { act } from "react";
import { beforeEach, afterEach, describe, expect, it, vi } from "vitest";
import { createRoot, type Root } from "react-dom/client";
import { VaultList } from "./VaultList";
import type { SavedImageEntry } from "../wire";

const invokeCalls: { cmd: string; args: Record<string, unknown> }[] = [];
const { invokeMock } = vi.hoisted(() => ({ invokeMock: vi.fn() }));

vi.mock("@tauri-apps/api/core", () => ({
  invoke: (...a: unknown[]) => invokeMock(...(a as [string, Record<string, unknown>])),
}));

const fixture: SavedImageEntry[] = [
  { path: "D:\\작업\\character_master\\기본-100.png", kind: "character_master", label: "기본", mtime_ms: 100, size: 1024 },
  { path: "D:\\작업\\icon\\red_potion-200.png", kind: "icon", label: "red_potion", mtime_ms: 200, size: 2048 },
  { path: "D:\\작업\\icon\\blue_potion-300.png", kind: "icon", label: "blue_potion", mtime_ms: 300, size: 3072 },
];

let container: HTMLElement | null = null;
let root: Root | null = null;
let bigViewCalls: { label: string; path: string }[] = [];
let useReferenceCalls: string[] = [];

const props = (over: Partial<Parameters<typeof VaultList>[0]> = {}) => ({
  onBigView: (label: string, path: string) => bigViewCalls.push({ label, path }),
  onUseReference: (p: string) => useReferenceCalls.push(p),
  canUseReference: true,
  ...over,
});

async function renderVault(over: Partial<Parameters<typeof VaultList>[0]> = {}) {
  container = document.createElement("div");
  document.body.appendChild(container);
  root = createRoot(container);
  await act(async () => {
    root?.render(<VaultList {...props(over)} />);
  });
  // invoke 목록 로드 + 썸네일 image_preview 완료 대기
  await act(async () => {});
  return container;
}

function thumbButtons(el: HTMLElement): HTMLButtonElement[] {
  return [...el.querySelectorAll<HTMLButtonElement>("button.vault-thumb")];
}

beforeEach(() => {
  invokeCalls.length = 0;
  bigViewCalls.length = 0;
  useReferenceCalls.length = 0;
  invokeMock.mockReset();
  invokeMock.mockImplementation((cmd: string, args?: Record<string, unknown>) => {
    invokeCalls.push({ cmd, args: args ?? {} });
    if (cmd === "list_saved_images") {
      // rust 계약 — mtime 최신순 정렬 후 반환(dc73fb3).
      return Promise.resolve(
        [...fixture].sort((a, b) => b.mtime_ms - a.mtime_ms),
      );
    }
    if (cmd === "image_preview") {
      return Promise.resolve({ data_url: "data:image/png;base64,THUMB", width: 32, height: 32 });
    }
    return Promise.resolve({});
  });
  container = null;
  root = null;
});

afterEach(() => {
  act(() => {
    root?.unmount();
  });
  container?.remove();
  container = null;
  root = null;
  document.body.innerHTML = "";
});

describe("보존함 탭 — 그리드 렌더 (AC #1)", () => {
  it("list_saved_images 결과가 최신순 그리드로 렌더된다 — 썸네일·종류 칩·라벨", async () => {
    const el = await renderVault();
    // 썸네일 3장(전체 칩) — 칸 클릭 = 크게 보기 대상.
    const thumbs = thumbButtons(el);
    expect(thumbs.length).toBe(3);
    expect(thumbs[0].textContent).toContain("blue_potion"); // mtime 최신순
    expect(thumbs[1].textContent).toContain("red_potion");
    // 종류 필터 칩 — 전체 + 등장한 종류만.
    expect(el.textContent).toContain("전체 3");
    expect(el.textContent).toContain("기준 자세 1");
    expect(el.textContent).toContain("아이콘 2");
    // 라벨·크기 메타 표시.
    expect(el.textContent).toContain("기본");
    expect(el.textContent).toContain("1.0 KB");
  });

  it("list_saved_images 가 1회 호출된다 (invoke 계약 — 렌더당 1회)", async () => {
    await renderVault();
    expect(invokeCalls.filter((c) => c.cmd === "list_saved_images").length).toBe(1);
  });

  it("빈 보존함은 오류가 아니라 빈 상태 안내다 (dc73fb3 계약 — 빈 목록)", async () => {
    invokeMock.mockImplementation((cmd: string) => {
      if (cmd === "list_saved_images") return Promise.resolve([]);
      return Promise.resolve({ data_url: "data:image/png;base64,T", width: 8, height: 8 });
    });
    const el = await renderVault();
    expect(el.textContent).toContain("보존함이 비어 있다");
    expect(thumbButtons(el).length).toBe(0);
  });

  it("invoke 실패는 사람 말 오류를 보인다 — 빈 그리드로 조용히 넘어가지 않는다", async () => {
    invokeMock.mockReset();
    invokeMock.mockImplementation((cmd: string) => {
      if (cmd === "list_saved_images") return Promise.reject(new Error("작업 폴더를 못 읽는다"));
      return Promise.resolve({ data_url: "data:image/png;base64,T", width: 8, height: 8 });
    });
    const el = await renderVault();
    expect(el.textContent).toContain("작업 폴더를 못 읽는다");
  });
});

describe("종류 필터 칩 — 클릭하면 해당 종류만 남는다 (AC #1)", () => {
  it("아이콘 칩 클릭 → 아이콘 2장만 남는다", async () => {
    const el = await renderVault();
    const chip = [...el.querySelectorAll("button.vault-chip")].find((b) =>
      b.textContent?.includes("아이콘"),
    );
    expect(chip).toBeTruthy();
    act(() => {
      chip?.dispatchEvent(new MouseEvent("click", { bubbles: true }));
    });
    const thumbs = thumbButtons(el);
    expect(thumbs.length).toBe(2);
    expect(thumbs.every((t) => !t.textContent?.includes("기본"))).toBe(true);
  });
});

describe("크게 보기 — 썸네일 클릭이 큰 보기 콜백으로 간다 (AC #2)", () => {
  it("썸네일 클릭 → onBigView('보존함 — <종류> · <라벨>', path)", async () => {
    const onBigView = vi.fn();
    const el = await renderVault({ onBigView: (label, path) => onBigView(label, path) });
    const thumb = thumbButtons(el).find((b) => b.textContent?.includes("red_potion"));
    act(() => {
      thumb?.dispatchEvent(new MouseEvent("click", { bubbles: true }));
    });
    expect(onBigView).toHaveBeenCalledWith("보존함 — 아이콘 · red_potion", "D:\\작업\\icon\\red_potion-200.png");
  });
});

describe("참고 그림으로 넣기 — 열려 있는 입력의 referencePath 대입 (AC #3)", () => {
  it("썸네일 선택 후 단추 클릭 → onUseReference(경로)", async () => {
    const onUseReference = vi.fn();
    const el = await renderVault({ onUseReference } as never);
    const thumb = thumbButtons(el)[1]; // red_potion
    act(() => {
      thumb?.dispatchEvent(new MouseEvent("click", { bubbles: true }));
    });
    const useBtn = [...el.querySelectorAll("button")].find((b) =>
      b.textContent?.includes("참고 그림으로 넣기"),
    );
    expect(useBtn).toBeTruthy();
    act(() => {
      useBtn?.dispatchEvent(new MouseEvent("click", { bubbles: true }));
    });
    expect(onUseReference).toHaveBeenCalledWith("D:\\작업\\icon\\red_potion-200.png");
  });

  it("canUseReference 가 거짓이면 단추가 잠기고 힌트가 보인다", async () => {
    const el = await renderVault({ canUseReference: false } as never);
    // 먼저 썸네일을 선택한다(선택돼야 단추가 그려진다).
    const thumb = thumbButtons(el)[0];
    act(() => {
      thumb?.dispatchEvent(new MouseEvent("click", { bubbles: true }));
    });
    const useBtn = [...el.querySelectorAll("button")].find((b) =>
      b.textContent?.includes("참고 그림으로 넣기"),
    );
    expect(useBtn).toBeTruthy();
    expect(useBtn?.disabled ?? false).toBe(true);
    expect(el.textContent).toContain("캐릭터 화면에서 만들기를 열면");
  });
});
