import { create } from "zustand";
import { persist } from "zustand/middleware";

export type ScreenId =
  | "icons"
  | "character"
  | "tiles"
  | "textures"
  | "vfx"
  | "review"
  | "library"
  | "settings";

type UIState = {
  screen: ScreenId;
  setScreen: (s: ScreenId) => void;
};

/// 화면 위치 — 앱을 다시 켜도 마지막 화면이 유지된다 (localStorage 지속).
export const useUIStore = create<UIState>()(
  persist(
    (set) => ({
      screen: "character",
      setScreen: (screen) => set({ screen }),
    }),
    { name: "ui.screen" },
  ),
);
