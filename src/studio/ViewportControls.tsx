// 재생·보기 컨트롤 바 — 재생/정지·속도·반복·확대·격자·배경·오니언 (재생 부품 카드 AC#2).
// 제어 컴포넌트 — 상태는 부모가 갖는다. 아이콘은 인라인 SVG(npm 설치 금지).
import { useRef } from "react";
import {
  MIN_FPS,
  setFps,
  setLoop,
  toggle,
  type LoopMode,
  type Playback,
  type ViewOptions,
} from "./playback";
import "./studio-playback.css";

export type ViewportControlsProps = {
  playback: Playback;
  onPlayback: (next: Playback) => void;
  view: ViewOptions;
  onView: (next: ViewOptions) => void;
  /**
   * 현재 행의 프레임 수(선택). '한 번' 모드가 끝 프레임에서 멈춰 있을 때 재생을
   * 다시 누르면 0부터 시작하려면 끝을 알아야 한다 — 아는 곳에서만 넘긴다.
   */
  count?: number;
};

/** 확대 단계 — 설계 §4.2 (맞춤·1×·2×·4×·8×). */
const ZOOM_CHOICES: readonly ("fit" | number)[] = ["fit", 1, 2, 4, 8];
const LOOP_LABELS: Record<LoopMode, string> = { loop: "반복", once: "한 번", pingpong: "왕복" };
const BG_LABELS: Record<ViewOptions["background"], string> = {
  checker: "바둑판",
  solid: "단색",
  dark: "어두운 바닥",
};
/** 격자 간격 순환(소스 px) — 끔 → 8 → 16 → 32 → 끔. 셀 안 픽셀 격자도 볼 수 있게. */
const GRID_STEPS = [8, 16, 32];

const PlayIcon = () => (
  <svg viewBox="0 0 16 16" width="12" height="12" aria-hidden="true">
    <path d="M4 2l9 6-9 6z" fill="currentColor" />
  </svg>
);
const PauseIcon = () => (
  <svg viewBox="0 0 16 16" width="12" height="12" aria-hidden="true">
    <path d="M3 2h3.5v12H3zM9.5 2H13v12H9.5z" fill="currentColor" />
  </svg>
);

export function ViewportControls({ playback, onPlayback, view, onView, count }: ViewportControlsProps) {
  const lastGridRef = useRef<number>(GRID_STEPS[0]); // 격자를 다시 켤 때 마지막 간격

  const gridCycle = () => {
    if (view.grid === null) {
      onView({ ...view, grid: lastGridRef.current });
      return;
    }
    const idx = (GRID_STEPS as readonly number[]).indexOf(view.grid);
    const next = idx < 0 || idx === GRID_STEPS.length - 1 ? null : GRID_STEPS[idx + 1];
    if (next !== null) lastGridRef.current = next;
    onView({ ...view, grid: next });
  };

  return (
    <div className="vpc-bar">
      <button
        type="button"
        className="vpc-btn"
        onClick={() => onPlayback(toggle(playback, count))}
        aria-label={playback.playing ? "정지" : "재생"}
      >
        {playback.playing ? <PauseIcon /> : <PlayIcon />}
        {playback.playing ? "정지" : "재생"}
      </button>

      <label className="vpc-field">
        <span className="vpc-label">미리보기</span>
        <input
          type="number"
          className="vpc-input"
          min={MIN_FPS}
          max={120}
          step={1}
          value={playback.fps}
          onChange={(e) => onPlayback(setFps(playback, Number(e.target.value)))}
          title="미리보기 전용 속도 — 결과물에 기록되는 동작 속도는 인스펙터 내보내기 섹션에서 고친다"
        />
        <span className="vpc-label">fps</span>
      </label>

      <label className="vpc-field">
        <span className="vpc-label">반복</span>
        <select
          className="vpc-select"
          value={playback.loop}
          onChange={(e) => onPlayback(setLoop(playback, e.target.value as LoopMode))}
        >
          {(Object.keys(LOOP_LABELS) as LoopMode[]).map((m) => (
            <option key={m} value={m}>
              {LOOP_LABELS[m]}
            </option>
          ))}
        </select>
      </label>

      <div className="vpc-field" role="group" aria-label="확대">
        {ZOOM_CHOICES.map((z) => (
          <button
            key={String(z)}
            type="button"
            className={view.zoom === z ? "vpc-btn vpc-btn--on" : "vpc-btn"}
            onClick={() => onView({ ...view, zoom: z })}
          >
            {z === "fit" ? "맞춤" : `${z}×`}
          </button>
        ))}
      </div>

      <button
        type="button"
        className={view.grid === null ? "vpc-btn" : "vpc-btn vpc-btn--on"}
        onClick={gridCycle}
      >
        {view.grid === null ? "격자" : `격자 ${view.grid}px`}
      </button>

      <label className="vpc-field">
        <span className="vpc-label">배경</span>
        <select
          className="vpc-select"
          value={view.background}
          onChange={(e) => onView({ ...view, background: e.target.value as ViewOptions["background"] })}
        >
          {(Object.keys(BG_LABELS) as ViewOptions["background"][]).map((b) => (
            <option key={b} value={b}>
              {BG_LABELS[b]}
            </option>
          ))}
        </select>
      </label>

      <button
        type="button"
        className={view.onion ? "vpc-btn vpc-btn--on" : "vpc-btn"}
        onClick={() => onView({ ...view, onion: !view.onion })}
        aria-pressed={view.onion}
      >
        오니언
      </button>
    </div>
  );
}
