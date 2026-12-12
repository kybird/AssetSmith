import type { ScreenId } from "../state/uiStore";
import type { ComfyStatus } from "../wire";

type Props = {
  screen: ScreenId;
  onScreen: (s: ScreenId) => void;
  reachable: boolean;
  status: ComfyStatus | null;
  queued: number;
  running: number;
  onOpenQueue: () => void;
  onExportTab: () => void;
};

const KINDS: { id: ScreenId; label: string }[] = [
  { id: "character", label: "캐릭터" },
  { id: "icons", label: "아이콘" },
  { id: "tiles", label: "타일" },
  { id: "textures", label: "텍스처" },
  { id: "vfx", label: "VFX" },
  { id: "library", label: "소재" },
];

/// 툴바 — 종류 전환·검토·설정·ComfyUI 상태·큐·내보내기 (설계 §3).
export function Toolbar({
  screen,
  onScreen,
  reachable,
  status,
  queued,
  running,
  onOpenQueue,
  onExportTab,
}: Props) {
  const badge = !status
    ? "badge unknown"
    : reachable
      ? "badge ok"
      : "badge down";
  const badgeText = !status
    ? "확인 중"
    : reachable
      ? `준비 완료 :${status.port}`
      : "정지";

  return (
    <div className="toolbar">
      <span className="toolbar-title">AssetSmith</span>
      <span className="toolbar-divider" />
      <div className="toolbar-group">
        {KINDS.map((k) => (
          <button
            key={k.id}
            type="button"
            className={`toolbar-btn${screen === k.id ? " toolbar-btn-active" : ""}`}
            onClick={() => onScreen(k.id)}
          >
            {k.label}
          </button>
        ))}
        <button
          type="button"
          className={`toolbar-btn${screen === "review" ? " toolbar-btn-active" : ""}`}
          onClick={() => onScreen("review")}
        >
          검토
        </button>
        <button
          type="button"
          className={`toolbar-btn${screen === "settings" ? " toolbar-btn-active" : ""}`}
          onClick={() => onScreen("settings")}
        >
          설정
        </button>
      </div>
      <span className="toolbar-divider" />
      <span
        className={badge}
        role="button"
        tabIndex={0}
        onClick={() => onScreen("settings")}
        onKeyDown={(e) => {
          if (e.key === "Enter" || e.key === " ") {
            e.preventDefault();
            onScreen("settings");
          }
        }}
      >
        ComfyUI {badgeText}
      </span>
      <button type="button" className="toolbar-btn" onClick={onOpenQueue}>
        큐 ▸ 대기 {queued} · 실행 {running}
      </button>
      <span className="toolbar-flex" />
      <button type="button" className="toolbar-btn" onClick={onExportTab}>
        내보내기
      </button>
    </div>
  );
}
