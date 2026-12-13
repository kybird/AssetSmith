// 뷰포트 — 시트(data URL)를 프레임으로 잘라 캔버스에 재생한다 (재생 부품 카드 AC#2).
// 제어 컴포넌트: 재생·보기 상태는 부모가 갖고, 이 컴포넌트는 onPlayback/onView 로
// 다음 상태를 보고한다. 중앙 영역 크기는 결합 카드(부모)가 정한다 — 고정 픽셀 폭 없이
// 컨테이너에 맞춘다(ResizeObserver). 타이머는 rAF + 누적 시간, 온전한 스텝만 진행한다.
import { useEffect, useMemo, useRef, useState } from "react";
import type { KeyboardEvent, WheelEvent } from "react";
import {
  advance,
  drawFrame,
  fitZoom,
  frameCount,
  setFrame,
  toggle,
  type Playback,
  type SheetImage,
  type SheetSpec,
  type ViewOptions,
} from "./playback";
import { MaskOverlay } from "./MaskOverlay";
import type { MaskResult } from "./mask";
import "./studio-playback.css";

export type ViewportProps = {
  /** 시트 이미지 URL(data URL·object URL). null = 빈 상태 안내. */
  image: string | null;
  sheet: SheetSpec;
  playback: Playback;
  onPlayback: (next: Playback) => void;
  view: ViewOptions;
  onView: (next: ViewOptions) => void;
  /** 마스크 자국 오버레이 ('눈자리 마스크' 카드) — 칠해 둔 마스크를 승인본 위에
   *  같은 배치(framePlacement)로 얹는다. 그리기 계약(drawFrame)은 불변 — 추가
   *  렌더일 뿐이다. null 이면 아무 것도 얹지 않는다. */
  overlayMask?: MaskResult | null;
};

/** 휠 한 칸당 배율 — 4/3 배·3/4 배(부드러운 단계). */
const WHEEL_STEP_UP = 4 / 3;
const WHEEL_STEP_DOWN = 3 / 4;
const ZOOM_MIN = 0.25;
const ZOOM_MAX = 16;
/** 탭 복귀 등으로 rAF 가 오래 멈췄을 때 한 틱이 최대로 진행할 시간(초). */
const MAX_TICK_DT = 0.25;

export function Viewport({ image, sheet, playback, onPlayback, view, onView, overlayMask }: ViewportProps) {
  const stageRef = useRef<HTMLDivElement | null>(null);
  const canvasRef = useRef<HTMLCanvasElement | null>(null);
  const [size, setSize] = useState({ w: 0, h: 0 });
  const [sheetImage, setSheetImage] = useState<SheetImage | null>(null);

  // 최신 값 참조 — rAF 루프와 이펙트가 리렌더 없이 읽는다
  const pbRef = useRef(playback);
  pbRef.current = playback;
  const sheetRef = useRef(sheet);
  sheetRef.current = sheet;
  const onPlaybackRef = useRef(onPlayback);
  onPlaybackRef.current = onPlayback;
  const sentRef = useRef<Playback | null>(null); // 부모가 아직 반영 못 한 진행 값 — 프레임 연속 진행 방어

  const count = frameCount(sheet);

  // data URL → <img> 로드. 취소 표시로 언마운트 뒤 setState 를 막는다.
  useEffect(() => {
    if (!image) {
      setSheetImage(null);
      return;
    }
    let cancelled = false;
    const el = new Image();
    el.onload = () => {
      if (!cancelled) {
        setSheetImage({ source: el, width: el.naturalWidth, height: el.naturalHeight });
      }
    };
    el.src = image;
    return () => {
      cancelled = true;
    };
  }, [image]);

  // 이미지가 바뀌면 프레임 0 (지시서) — 방향(행) 선택은 유지한다.
  useEffect(() => {
    onPlaybackRef.current({ ...pbRef.current, frame: 0, dir: 1 });
  }, [sheetImage]);

  // 부모가 진행 값을 반영하면 미반영분 버퍼를 비운다.
  useEffect(() => {
    sentRef.current = null;
  }, [playback]);

  // 컨테이너 크기 추적 — 부모가 정한 영역에 맞춘다.
  useEffect(() => {
    const el = stageRef.current;
    if (!el) return;
    const ro = new ResizeObserver((entries) => {
      const r = entries[0]?.contentRect;
      if (r && (r.width > 0 || r.height > 0)) {
        setSize({ w: Math.max(1, Math.round(r.width)), h: Math.max(1, Math.round(r.height)) });
      }
    });
    ro.observe(el);
    return () => ro.disconnect();
  }, []);

  // 재생 루프 — rAF + 누적 시간. 온전한 스텝(floor(acc·fps))만큼만 진행해
  // 소수 나머지를 다음 틱으로 넘긴다(드리프트 없음). '한 번'이 끝나면 정지.
  useEffect(() => {
    if (!playback.playing) return;
    let raf = 0;
    let last = performance.now();
    let acc = 0;
    const tick = (now: number) => {
      raf = requestAnimationFrame(tick);
      const dt = Math.min(MAX_TICK_DT, (now - last) / 1000);
      last = now;
      acc += dt;
      const fps = pbRef.current.fps;
      const moved = Math.floor(acc * fps) / fps;
      if (moved <= 0) return;
      acc -= moved;
      const base = sentRef.current ?? pbRef.current;
      const next = advance(base, moved, frameCount(sheetRef.current));
      sentRef.current = next;
      onPlaybackRef.current(next);
      if (!next.playing) cancelAnimationFrame(raf); // '한 번' 끝 — 정리 함수가 해제한다(중복 무해)
    };
    raf = requestAnimationFrame(tick);
    return () => {
      cancelAnimationFrame(raf);
      sentRef.current = null;
    };
  }, [playback.playing]);

  // 그리기 — 상태·보기·크기가 바뀔 때마다 한 프레임을 그린다.
  const zoom = useMemo(() => {
    if (view.zoom !== "fit") return view.zoom;
    const contentW = sheet ? sheet.cell : (sheetImage?.width ?? 0);
    const contentH = sheet ? sheet.cell : (sheetImage?.height ?? 0);
    return fitZoom(size.w, size.h, contentW, contentH);
  }, [view.zoom, sheet, sheetImage, size.w, size.h]);

  useEffect(() => {
    const canvas = canvasRef.current;
    if (!canvas || !sheetImage || size.w <= 0 || size.h <= 0) return;
    if (canvas.width !== size.w) canvas.width = size.w;
    if (canvas.height !== size.h) canvas.height = size.h;
    const ctx = canvas.getContext("2d");
    if (!ctx) return;
    drawFrame(ctx, sheetImage, sheet, playback.frame, playback.row, view, zoom, size.w, size.h);
  }, [sheetImage, sheet, playback.frame, playback.row, view, zoom, size.w, size.h]);

  const onKeyDown = (e: KeyboardEvent<HTMLDivElement>) => {
    // 설계 §8 — 스페이스 재생/정지, ←/→ 이전/다음 프레임(뷰포트에 포커스가 있을 때)
    if (e.key === " ") {
      e.preventDefault();
      onPlayback(toggle(pbRef.current, count));
    } else if (e.key === "ArrowLeft") {
      e.preventDefault();
      onPlayback(setFrame(pbRef.current, pbRef.current.frame - 1, count));
    } else if (e.key === "ArrowRight") {
      e.preventDefault();
      onPlayback(setFrame(pbRef.current, pbRef.current.frame + 1, count));
    }
  };

  const onWheel = (e: WheelEvent<HTMLDivElement>) => {
    // 설계 §4.2 — 마우스 휠 확대. '맞춤' 상태에서는 현재 배율부터 시작한다.
    const base = view.zoom === "fit" ? zoom : view.zoom;
    const raw = base * (e.deltaY < 0 ? WHEEL_STEP_UP : WHEEL_STEP_DOWN);
    const next = Math.min(ZOOM_MAX, Math.max(ZOOM_MIN, raw));
    onView({ ...view, zoom: Math.round(next * 100) / 100 });
  };

  return (
    <div className="vp-root" tabIndex={0} onKeyDown={onKeyDown} onWheel={onWheel}>
      <div className="vp-stage" ref={stageRef}>
        {sheetImage ? (
          <canvas ref={canvasRef} className="vp-canvas" />
        ) : (
          <div className="vp-empty">
            {image ? "시트 이미지를 읽는 중…" : "시트 이미지가 없다 — 오른쪽에서 만들기를 누르세요."}
          </div>
        )}
        {/* 마스크 자국 — drawFrame 과 같은 contentW/H(시트면 셀, 한 장이면 원본
            픽셀)·zoom 으로 framePlacement 를 쓴다(어긋나면 크롭이 밀린다 — 카드). */}
        {overlayMask && sheetImage && (
          <MaskOverlay
            mask={overlayMask}
            contentWidth={sheet ? sheet.cell : sheetImage.width}
            contentHeight={sheet ? sheet.cell : sheetImage.height}
            width={size.w}
            height={size.h}
            zoom={zoom}
          />
        )}
      </div>
      {/* 현재 배율 — 휠로 바꾸면 단추(1×·2×…) 어느 것도 켜지지 않아 지금 몇 배인지
          알 방법이 없었다(용어 정리 카드 19:04 보강). '맞춤'일 때도 실제 배율을
          함께 보인다. zoom 은 위 useMemo 의 실효값이다. */}
      <span className="vp-zoom-badge" aria-live="off">
        {view.zoom === "fit" ? "맞춤 " : ""}
        {formatZoom(zoom)}
      </span>
    </div>
  );
}

/** 배율 표시 — 1.234× 처럼 소수 둘째에서 반올림. 정수배는 붙임 없이. */
function formatZoom(z: number): string {
  const r = Math.round(z * 100) / 100;
  return `${Number.isInteger(r) ? r : r.toFixed(2)}×`;
}
