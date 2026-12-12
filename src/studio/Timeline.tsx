// 타임라인 — 현재 방향 행의 프레임 썸네일 띄 + 클릭·드래그 스크러빙 (재생 부품 카드 AC#3).
// 뷰포트와 같은 Playback 상태를 부모가 공유한다(제어 컴포넌트 — 상태는 부모 것).
// 썸네일은 캔버스 대신 CSS 배경으로 시트를 잘라 보인다(background-position) —
// image-rendering: pixelated 로 픽셀 보정 없이 그려진다.
import { useRef, type ReactNode } from "react";
import type { PointerEvent as ReactPointerEvent } from "react";
import {
  ROW_LABELS,
  frameCount,
  setFrame,
  setRow,
  type Playback,
  type SheetSpec,
} from "./playback";
import "./studio-playback.css";

export type TimelineProps = {
  /** 시트 이미지 URL(data URL·object URL). null = 빈 상태. */
  image: string | null;
  sheet: SheetSpec;
  playback: Playback;
  onPlayback: (next: Playback) => void;
};

/** 썸네일 한 칸 화면 크기(px) — 시트 셀을 이 크기로 확대해 보인다. */
const THUMB_PX = 48;
const GAP_PX = 4;

export function Timeline({ image, sheet, playback, onPlayback }: TimelineProps) {
  const count = frameCount(sheet);
  const rows = sheet ? Math.max(1, Math.floor(sheet.rows)) : 1;
  const cols = sheet ? Math.max(1, Math.floor(sheet.cols)) : 1;
  const stripRef = useRef<HTMLDivElement | null>(null);
  const draggingRef = useRef(false);

  /** 띠 위의 x 좌표 → 프레임 번호 (가로 스크롤까지 반영). */
  const frameFromClientX = (clientX: number): number => {
    const el = stripRef.current;
    if (!el) return playback.frame;
    const rect = el.getBoundingClientRect();
    const idx = Math.floor((clientX - rect.left + el.scrollLeft) / (THUMB_PX + GAP_PX));
    return Math.min(count - 1, Math.max(0, idx));
  };

  // 스크러빙(클릭·드래그)으로 프레임을 옮길 때는 재생을 잠시 멈춘다 —
  // 재생 루프와 스크러빙이 같은 프레임을 밀고 나가는 싸움을 막는다.
  const scrubTo = (f: number) => {
    onPlayback({ ...setFrame(playback, f, count), playing: false });
  };

  const onPointerDown = (e: ReactPointerEvent<HTMLDivElement>) => {
    if (!image) return;
    draggingRef.current = true;
    e.currentTarget.setPointerCapture(e.pointerId); // 띠 밖으로 나가도 드래그를 계속한다
    scrubTo(frameFromClientX(e.clientX));
  };
  const onPointerMove = (e: ReactPointerEvent<HTMLDivElement>) => {
    if (draggingRef.current) scrubTo(frameFromClientX(e.clientX));
  };
  const onPointerUp = (e: ReactPointerEvent<HTMLDivElement>) => {
    draggingRef.current = false;
    if (e.currentTarget.hasPointerCapture(e.pointerId)) {
      e.currentTarget.releasePointerCapture(e.pointerId);
    }
  };

  // 시트 셀 → 썸네일 배경. 배경 그림 크기 = 전체 시트를 썸네일 배율로.
  const thumbs: ReactNode[] = [];
  if (image) {
    for (let f = 0; f < count; f++) {
      const style = sheet
        ? {
            backgroundImage: `url(${image})`,
            backgroundSize: `${cols * THUMB_PX}px ${rows * THUMB_PX}px`,
            backgroundPosition: `${-f * THUMB_PX}px ${-playback.row * THUMB_PX}px`,
          }
        : {
            backgroundImage: `url(${image})`,
            backgroundSize: "contain",
            backgroundPosition: "center",
          };
      thumbs.push(
        <button
          key={f}
          type="button"
          className={f === playback.frame ? "tl-thumb tl-thumb--current" : "tl-thumb"}
          style={style}
          aria-label={`프레임 ${f + 1}/${count}`}
          onClick={() => scrubTo(f)}
        >
          <span className="tl-thumb-num">{f + 1}</span>
        </button>,
      );
    }
  }

  // 방향(행) 선택 — 걷기·방향 시트(rows>1)만. 행 순서는 t4.rs·t5.rs 의 실제 행 순서.
  const rowButtons =
    sheet && rows > 1 ? (
      <div className="tl-rows" role="group" aria-label="방향 행">
        {Array.from({ length: rows }, (_, r) => {
          const label = ROW_LABELS[r] ?? `행 ${r + 1}`;
          return (
            <button
              key={r}
              type="button"
              className={r === playback.row ? "tl-rowbtn tl-rowbtn--on" : "tl-rowbtn"}
              onClick={() => onPlayback(setRow(playback, r, sheet))}
            >
              {label}
            </button>
          );
        })}
      </div>
    ) : null;

  return (
    <div className="tl-root">
      <div className="tl-head">
        <span className="tl-title">타임라인</span>
        <span className="tl-meta">
          {image ? `프레임 ${playback.frame + 1} / ${count}` : "시트 이미지가 없다"}
        </span>
      </div>
      {rowButtons}
      <div
        className="tl-strip"
        ref={stripRef}
        onPointerDown={onPointerDown}
        onPointerMove={onPointerMove}
        onPointerUp={onPointerUp}
        onPointerCancel={onPointerUp}
      >
        {image ? thumbs : <span className="tl-none">오른쪽에서 만들기를 누르세요.</span>}
      </div>
    </div>
  );
}
