// 스튜디오 뼈대 — 툴바 + 좌·중·우·하단 4영역. 배치·전환·리사이즈만 담당한다.

import { useCallback, useEffect, useState } from "react";
import { invoke } from "@tauri-apps/api/core";
import "./App.css";
import "./studio/studio.css";
import { Toolbar } from "./studio/Toolbar";
import { ProjectTree } from "./studio/ProjectTree";
import { BottomPanel, type BottomTab } from "./studio/BottomPanel";
import { PanelResizer } from "./studio/PanelResizer";
import { useStudioLayout } from "./studio/layout";
import { useUIStore, type ScreenId } from "./state/uiStore";
import type { ComfyStatus, GpuInfo, QueueItemWire, RuntimeInfo } from "./wire";
import { MethodsRow } from "./components/MethodCard";
import { QueueDrawer } from "./components/QueueDrawer";
import IconsScreen from "./screens/Icons";
import CharacterScreen from "./screens/Character";
import TilesScreen from "./screens/Tiles";
import TexturesScreen from "./screens/Textures";
import VfxScreen from "./screens/Vfx";
import Review from "./screens/Review";
import LibraryScreen from "./screens/Library";
import SettingsScreen from "./screens/Settings";

const MAKE_SCREENS: ScreenId[] = ["icons", "character", "tiles", "textures", "vfx"];

export default function App() {
  const { screen, setScreen } = useUIStore();
  const [layout, setLayout] = useStudioLayout();
  const [status, setStatus] = useState<ComfyStatus | null>(null);
  const [gpus, setGpus] = useState<GpuInfo[]>([]);
  const [runtime, setRuntime] = useState<RuntimeInfo | null>(null);
  const [queue, setQueue] = useState<QueueItemWire[] | null>(null);
  const [drawerOpen, setDrawerOpen] = useState(false);
  const [bottomTab, setBottomTab] = useState<BottomTab>("timeline");
  const [leftTab, setLeftTab] = useState<"project" | "method">("project");

  // ComfyUI 연결 상태 — 3초 간격 재확인 (툴바 배지).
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

  // 큐 요약 — 5초 간격 (툴바).
  useEffect(() => {
    const pull = () => invoke<QueueItemWire[]>("queue_list").then(setQueue).catch(() => setQueue(null));
    pull();
    const t = setInterval(pull, 5000);
    return () => clearInterval(t);
  }, []);

  const reachable = status?.reachable ?? false;
  const queued = queue?.filter((q) => q.status === "queued").length ?? 0;
  const running = queue?.filter((q) => q.status === "running").length ?? 0;
  const isMakeScreen = MAKE_SCREENS.includes(screen);

  return (
    <div className="studio-shell">
      <QueueDrawer open={drawerOpen} onClose={() => setDrawerOpen(false)} />
      <Toolbar
        screen={screen}
        onScreen={setScreen}
        reachable={reachable}
        status={status}
        queued={queued}
        running={running}
        onOpenQueue={() => setDrawerOpen(true)}
        onExportTab={() => setBottomTab("export")}
      />
      <div className="studio-main">
        <aside className="studio-left" style={{ width: layout.left }}>
          <div className="panel-tabs">
            <button
              type="button"
              className={`panel-tab${leftTab === "project" ? " panel-tab-active" : ""}`}
              onClick={() => setLeftTab("project")}
            >
              프로젝트
            </button>
            <button
              type="button"
              className={`panel-tab${leftTab === "method" ? " panel-tab-active" : ""}`}
              onClick={() => setLeftTab("method")}
            >
              방법
            </button>
          </div>
          {leftTab === "project" ? (
            <ProjectTree onScreen={setScreen} />
          ) : isMakeScreen ? (
            <>
              <MethodsRow
                screen={screen as "icons"}
                selected={null}
                onSelect={() => setScreen(screen)}
              />
              <p className="muted">방법 선택은 다음 단계에서 인스펙터와 연결됩니다.</p>
            </>
          ) : (
            <p className="muted">이 화면에는 방법 카드가 없다.</p>
          )}
        </aside>
        <PanelResizer axis="x" onDelta={(d) => setLayout({ left: layout.left + d })} />
        <main className="studio-center">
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
        </main>
        <PanelResizer axis="x" onDelta={(d) => setLayout({ right: layout.right - d })} />
        <aside className="studio-right" style={{ width: layout.right }}>
          <p className="inspector-placeholder">인스펙터 — 다음 단계에서 채워집니다</p>
        </aside>
      </div>
      <PanelResizer axis="y" onDelta={(d) => setLayout({ bottom: layout.bottom - d })} />
      <BottomPanel height={layout.bottom} tab={bottomTab} onTab={setBottomTab} />
    </div>
  );
}
