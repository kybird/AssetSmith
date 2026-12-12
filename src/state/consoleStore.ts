// 앱 수준 콘솔·직접 생성 카운터 (용어 정리 카드, 2026-12-12T20:15 보강).
//
// 콘솔은 "지금까지 한 일"(설계 §4.4)이라 화면 컨테이너가 아니라 앱이 소유한다 —
// 캐릭터·종류 어느 화면에서 쓴 기록이든 같은 목록에 쌓이고 종류를 바꿔도
// 남는다. directBusy 는 큐를 거치지 않고 인스펙터에서 바로 만드는 작업 수 —
// 툴바가 "만드는 중"을 보여 큐 대기 0·실행 0 인 채 멈춘 것처럼 보이는 것을
// 막는다(같은 카드 19:04 보강). zustand 를 쓴다 — projectStore·uiStore 와 같은
// 방식, 컴포넌트 밖(모듈)이 상태를 갖는다.

import { create } from "zustand";

export type ConsoleEntry = {
  id: number;
  at: number;
  target: string;
  result: string;
  detail?: string;
};

/** 콘솔에 남는 최대 줄 수 — 넘치면 오래된 것부터 버린다(세션 기록, 파일 아님). */
const MAX_ENTRIES = 200;

let nextId = 0;

type ConsoleState = {
  entries: ConsoleEntry[];
  /** 한 줄 기록 — target 은 사람 말 대상(예: "기본"), detail 은 [자세히] 원문. */
  log: (target: string, result: string, detail?: string) => void;
  /** 인스펙터에서 바로 만드는 중인 작업 수(큐 밖). begin/end 짝으로 쓴다. */
  directBusy: number;
  beginDirect: () => void;
  endDirect: () => void;
};

export const useConsoleStore = create<ConsoleState>((set) => ({
  entries: [],
  log: (target, result, detail) =>
    set((s) => ({
      entries: [
        { id: ++nextId, at: Date.now(), target, result, detail },
        ...s.entries,
      ].slice(0, MAX_ENTRIES),
    })),
  directBusy: 0,
  beginDirect: () => set((s) => ({ directBusy: s.directBusy + 1 })),
  endDirect: () => set((s) => ({ directBusy: Math.max(0, s.directBusy - 1) })),
}));

/** 이벤트 핸들러·비동기 흐름에서 쓰는 로그 함수(구독 없이 최신 액션을 얻는다). */
export function logToConsole(target: string, result: string, detail?: string): void {
  useConsoleStore.getState().log(target, result, detail);
}
