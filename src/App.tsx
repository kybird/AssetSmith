// 화면 뼈대 — 상단 바·왼쪽 메뉴·화면 전환 (만들 것별 메뉴, 설계 §3·§11).
// 화면 본체는 src/screens/, 재사용 부품은 src/components/ 이다.
// 이 파일은 배치와 전환만 담당한다.

import { useCallback, useEffect, useState } from "react";
import { invoke } from "@tauri-apps/api/core";
import { useUIStore, type ScreenId } from "./state/uiStore";
import type { ComfyStatus, GpuInfo, QueueItemWire, RuntimeInfo } from "./wire";
import IconsScreen from "./screens/Icons";
import CharacterScreen from "./screens/Character";
import TilesScreen from "./screens/Tiles";
import TexturesScreen from "./screens/Textures";
import VfxScreen from "./screens/Vfx";
import Review from "./screens/Review";
import LibraryScreen from "./screens/Library";
import SettingsScreen from "./screens/Settings";
import { QueueDrawer } from "./components/QueueDrawer";
import "./App.css";

const MENU_MAKE: { id: ScreenId; label: string }[] = [
  { id: "icons", label: "아이콘" },
  { id: "character", label: "캐릭터" },
  { id: "tiles", label: "타일" },
  { id: "textures", label: "텍스처" },
  { id: "vfx", label: "VFX" },
];
const MENU_REST: { id: ScreenId; label: string }[] = [
  { id: "review", label: "검토" },
  { id: "library", label: "소재" },
  { id: "settings", label: "설정" },
];

export default function App() {
  const { screen, setScreen } = useUIStore();
  const [status, setStatus] = useState<ComfyStatus | null>(null);
  const [gpus, setGpus] = useState<GpuInfo[]>([]);
  const [runtime, setRuntime] = useState<RuntimeInfo | null>(null);
  const [queue, setQueue] = useState<QueueItemWire[] | null>(null);
  const [drawerOpen, setDrawerOpen] = useState(false);

  // ComfyUI 연결 상태 — 3초 간격 재확인 (상단 배지).
  const refresh = useCallback(async () => {
    setStatus(await invoke<ComfyStatus>("comfy_status").catch(() => null));
  }, []);

  useEffect(() => {
    refresh();
    const t = setInterval(refresh, 3000);
    return () => clearInterval(t);
  }, [refresh]);

  // 런타임 정보·GPU — 설정 화면이 소비한다.
  useEffect(() => {
    invoke<GpuInfo[]>("comfy_gpus").then(setGpus).catch(() => setGpus([]));
    invoke<RuntimeInfo>("comfy_runtime_info")
      .then(setRuntime)
      .catch(() => setRuntime(null));
  }, []);

  // 큐 요약 — 대기·실행 수 (상단 바). 5초 간격.
  useEffect(() => {
    const pull = () =>
      invoke<QueueItemWire[]>("queue_list")
        .then(setQueue)
        .catch(() => setQueue(null));
    pull();
    const t = setInterval(pull, 5000);
    return () => clearInterval(t);
  }, []);

  const reachable = status?.reachable ?? false;
  const badge = !status ? "badge unknown" : reachable ? "badge ok" : "badge down";
  const badgeText = !status
    ? "확인 중"
    : reachable
      ? `준비 완료 :${status.port}${status.spawned_by_app ? "" : " (연결)"}`
      : "정지";
  const queued = queue?.filter((q) => q.status === "queued").length ?? 0;
  const running = queue?.filter((q) => q.status === "running").length ?? 0;

  return (
    <main className="shell">
      <QueueDrawer open={drawerOpen} onClose={() => setDrawerOpen(false)} />
      <header className="appbar">
        <span className="title">AssetSmith</span>
        <span className={badge} onClick={() => setScreen("settings")}>
          ComfyUI {badgeText}
        </span>
        <button
          type="button"
          className="appbar-btn"
          onClick={() => setDrawerOpen(true)}
          title="큐 패널 열기"
        >
          큐 ▸ 대기 {queued} · 실행 {running}
        </button>
      </header>
      <nav className="sidebar">
          {MENU_MAKE.map((m) => (
            <button
              key={m.id}
              className={`menu${screen === m.id ? " menu-active" : ""}`}
              onClick={() => setScreen(m.id)}
            >
              {m.label}
            </button>
          ))}
          <div className="menu-divider" />
          {MENU_REST.map((m) => (
            <button
              key={m.id}
              className={`menu${screen === m.id ? " menu-active" : ""}`}
              onClick={() => setScreen(m.id)}
            >
              {m.label}
            </button>
          ))}
        </nav>
        <div className="content">
          {!reachable && status !== null && (
            <div className="banner">
              생성 화면을 쓰려면 먼저 ComfyUI를 기동해야 한다.
              <button type="button" onClick={() => setScreen("settings")}>
                설정으로
              </button>
            </div>
          )}
          {screen === "icons" && <IconsScreen reachable={reachable} />}
          {screen === "character" && <CharacterScreen reachable={reachable} />}
          {screen === "tiles" && <TilesScreen reachable={reachable} />}
          {screen === "textures" && <TexturesScreen reachable={reachable} />}
          {screen === "vfx" && <VfxScreen />}
          {screen === "review" && <Review />}
          {screen === "library" && <LibraryScreen reachable={reachable} />}
          {screen === "settings" && (
            <SettingsScreen
              reachable={reachable}
              status={status}
              gpus={gpus}
              runtime={runtime}
              refresh={refresh}
            />
          )}
        </div>
    </main>
  );
}
