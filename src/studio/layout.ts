import { useState } from "react";

/// 스튜디오 패널 크기 — 앱을 꺼도 유지된다 (localStorage 지속).
export type StudioLayout = {
  left: number;
  right: number;
  bottom: number;
};

export const LAYOUT_DEFAULTS: StudioLayout = { left: 260, right: 340, bottom: 180 };
const LAYOUT_MIN: StudioLayout = { left: 180, right: 240, bottom: 100 };
const LAYOUT_MAX: StudioLayout = { left: 420, right: 520, bottom: 480 };

/// 최소·최대 범위로 잘라낸다 — 리사이저가 범위를 넘는 델타를 줘도 여기서 걸린다.
export function clampLayout(l: StudioLayout): StudioLayout {
  return {
    left: Math.min(LAYOUT_MAX.left, Math.max(LAYOUT_MIN.left, Math.round(l.left))),
    right: Math.min(LAYOUT_MAX.right, Math.max(LAYOUT_MIN.right, Math.round(l.right))),
    bottom: Math.min(LAYOUT_MAX.bottom, Math.max(LAYOUT_MIN.bottom, Math.round(l.bottom))),
  };
}

const KEY = "studio.layout";

export function readLayout(): StudioLayout {
  try {
    const raw = localStorage.getItem(KEY);
    if (raw === null) return { ...LAYOUT_DEFAULTS };
    const parsed = JSON.parse(raw) as Partial<StudioLayout>;
    return clampLayout({
      left: typeof parsed.left === "number" ? parsed.left : LAYOUT_DEFAULTS.left,
      right: typeof parsed.right === "number" ? parsed.right : LAYOUT_DEFAULTS.right,
      bottom: typeof parsed.bottom === "number" ? parsed.bottom : LAYOUT_DEFAULTS.bottom,
    });
  } catch {
    return { ...LAYOUT_DEFAULTS };
  }
}

export function saveLayout(l: StudioLayout) {
  try {
    localStorage.setItem(KEY, JSON.stringify(clampLayout(l)));
  } catch {
    // 저장 실패는 메모리 상태로만 유지 — 화면 동작은 계속된다.
  }
}

/// App 이 쓰는 훅 — 첫 읽기는 저장값, 바뀔 때마다 저장한다.
export function useStudioLayout(): [StudioLayout, (patch: Partial<StudioLayout>) => void] {
  const [value, setValue] = useState<StudioLayout>(readLayout);
  const set = (patch: Partial<StudioLayout>) => {
    setValue((cur) => {
      const next = clampLayout({ ...cur, ...patch });
      saveLayout(next);
      return next;
    });
  };
  return [value, set];
}
