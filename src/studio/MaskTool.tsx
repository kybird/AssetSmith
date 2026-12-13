// 마스크 도구 — 재생 부품 Viewport 위에 겹쳐 쓰는 래퍼 (마스크 도구 카드).
//
// Viewport 를 그대로 안에 두고 그 위에 오버레이 캔버스 + 도구 한 줄을 얹는다.
// 상태 계약:
// - 마스크는 **원본 이미지 픽셀 좌표**로만 갖고 있다(mask.ts) — 화면 배율·'맞춤'·
//   1배 미만과 무관. 화면↔이미지 변환은 뷰포트와 같은 배치(playback.framePlacement)를 쓴다.
// - 편집 중: 재생 정지(마운트 때 한 번), 휠 확대 차단(오버레이가 휠을 삼킨다),
//   pointer capture 로 캔버스 밖으로 나가도 선이 끊기지 않는다.
// - 되돌리기 = 마지막 스트로크를 빼고 다시 그린 것(renderMask).
// - 닫기 = 실증 계약 적용(가우시안 σ8 원본 px → 원본 해상도 PNG, 흰색=다시 그릴 곳,
//   넓이 %) → 스튜디오 상태에 올린다. 저장·전송은 다음 카드('뒤 단 명령·인스펙터 섹션')가 한다.
// - 부위 선택: 부위 데이터가 있을 때만 목록이 보인다 — 없으면 아무것도 보이지 않는다(AC#3).

import { useEffect, useMemo, useRef, useState } from "react";
import type { PointerEvent as ReactPointerEvent } from "react";
import { Viewport } from "./Viewport";
import { fitZoom, framePlacement, type Playback, type SheetSpec, type ViewOptions } from "./playback";
import {
  applyStroke,
  featherMask,
  imageToScreen,
  maskAreaPercent,
  maskFromParts,
  maskToPngDataUrl,
  renderMask,
  screenToImage,
  visiblePartList,
  type MaskPart,
  type MaskPoint,
  type MaskResult,
  type MaskStroke,
} from "./mask";
import "./studio-mask.css";

export type MaskToolProps = {
  /** 마스크의 대상 그림(data URL) — 뷰포트에 로드된 그림, 자연 크기가 좌표계의 기준. */
  image: string;
  spec: SheetSpec;
  playback: Playback;
  onPlayback: (p: Playback) => void;
  view: ViewOptions;
  onView: (v: ViewOptions) => void;
  /** 부위 데이터 — 리그 재료. 비어 있으면(아직 리그 편집기가 없다) 목록이 아예 보이지 않는다. */
  parts?: MaskPart[];
  /** 닫을 때 결과를 올린다(흰색=다시 그릴 곳 PNG·넓이 %). 아무 것도 칠하지 않았으면 null. */
  onApply: (result: MaskResult | null) => void;
  onClose: () => void;
};

type Tool = "brush" | "erase" | "rect";

/** 실증 계약 — 가장자리 블러 σ8(원본 px). 작은 그림에서는 비율로 줄인다. */
function sigmaFor(width: number, height: number): number {
  return Math.min(8, Math.max(1, Math.round(Math.min(width, height) / 8)));
}

const BRUSH_MAX = 256;

export function MaskTool({
  image,
  spec,
  playback,
  onPlayback,
  view,
  onView,
  parts,
  onApply,
  onClose,
}: MaskToolProps) {
  const stageRef = useRef<HTMLDivElement | null>(null);
  const overlayRef = useRef<HTMLCanvasElement | null>(null);
  const [size, setSize] = useState({ w: 0, h: 0 });
  const [natural, setNatural] = useState<{ w: number; h: number } | null>(null);

  // 편집 상태 — 스트로크 목록이 원본(되돌리기의 근거), alpha 는 합성 결과 캐시.
  const [tool, setTool] = useState<Tool>("brush");
  const [brushSize, setBrushSize] = useState(32); // 지름(원본 px)
  const [strokes, setStrokes] = useState<MaskStroke[]>([]);
  const [area, setArea] = useState(0);
  const [version, setVersion] = useState(0); // 알파가 바뀔 때마다 올린다 — 오버레이 다시 그리기 트리거
  const [rectDraft, setRectDraft] = useState<{ x0: number; y0: number; x1: number; y1: number } | null>(null);
  const [cursor, setCursor] = useState<MaskPoint | null>(null);
  const [busy, setBusy] = useState(false);

  const alphaRef = useRef<Float32Array | null>(null);
  const activeRef = useRef<MaskStroke | null>(null); // 지금 그리고 있는 획
  const tintRef = useRef<HTMLCanvasElement | null>(null); // 오버레이용 색입힌 마스크 캔버스

  // 최신 값 참조 — 이벤트 핸들러가 리렌더 없이 읽는다.
  const playbackRef = useRef(playback);
  playbackRef.current = playback;
  const onPlaybackRef = useRef(onPlayback);
  onPlaybackRef.current = onPlayback;
  const strokesRef = useRef(strokes);
  strokesRef.current = strokes;
  const busyRef = useRef(busy);
  busyRef.current = busy;

  // 그림 자연 크기 — 마스크 좌표계의 기준(원본 해상도).
  useEffect(() => {
    let cancelled = false;
    const el = new Image();
    el.onload = () => {
      if (!cancelled) setNatural({ w: el.naturalWidth, h: el.naturalHeight });
    };
    el.src = image;
    return () => {
      cancelled = true;
    };
  }, [image]);

  // 편집 시작 — 재생 정지(설계 §13.2 마스크 편집 상태). 한 번만.
  useEffect(() => {
    if (playbackRef.current.playing) {
      onPlaybackRef.current({ ...playbackRef.current, playing: false });
    }
    // eslint-disable-next-line react-hooks/exhaustive-deps
  }, []);

  // 그림이 정해지면 알파 버퍼를 준비한다(그림이 바뀌면 마스크도 처음부터).
  useEffect(() => {
    if (!natural) return;
    alphaRef.current = new Float32Array(natural.w * natural.h);
    tintRef.current = null;
    setStrokes([]);
    setArea(0);
    setVersion((v) => v + 1);
  }, [natural]);

  // 컨테이너 크기 추적 — Viewport 와 같은 상자(오버레이가 정확히 겹치게).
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

  // 편집 중 휠 확대 차단 — 오버레이가 휠을 삼킨다(뷰포트의 onWheel 로 못 가게).
  useEffect(() => {
    const el = overlayRef.current;
    if (!el) return;
    const swallow = (e: WheelEvent) => {
      e.preventDefault();
      e.stopPropagation();
    };
    el.addEventListener("wheel", swallow, { passive: false });
    return () => el.removeEventListener("wheel", swallow);
  }, []);

  const contentW = spec ? spec.cell : natural?.w ?? 0;
  const contentH = spec ? spec.cell : natural?.h ?? 0;
  // 뷰포트와 같은 계산 — '맞춤'은 컨테이너 크기로, 이후 배치는 framePlacement 하나로.
  const zoom = useMemo(() => {
    if (view.zoom !== "fit") return view.zoom;
    return fitZoom(size.w, size.h, contentW, contentH);
  }, [view.zoom, size.w, size.h, contentW, contentH]);
  const placement = useMemo(
    () => framePlacement(size.w, size.h, contentW, contentH, zoom),
    [size.w, size.h, contentW, contentH, zoom],
  );

  // --- 합성 갱신 도우미 --------------------------------------------------------

  const rerenderFrom = (next: MaskStroke[]) => {
    if (!natural) return;
    alphaRef.current = renderMask(natural.w, natural.h, next);
    setArea(maskAreaPercent(alphaRef.current));
    setVersion((v) => v + 1);
  };

  const addStroke = (stroke: MaskStroke) => {
    if (!natural || !alphaRef.current) return;
    applyStroke(alphaRef.current, natural.w, natural.h, stroke);
    setStrokes((s) => [...s, stroke]);
    setArea(maskAreaPercent(alphaRef.current));
    setVersion((v) => v + 1);
  };

  const undo = () => {
    const next = strokesRef.current.slice(0, -1);
    rerenderFrom(next);
    setStrokes(next);
  };

  const clearAll = () => {
    rerenderFrom([]);
    setStrokes([]);
  };

  const addPart = (part: MaskPart) => {
    addStroke({ kind: "parts", shapes: maskFromParts(visiblePartList(parts), [part.id]) });
  };

  // --- 오버레이 그리기 --------------------------------------------------------

  // 알파 → 색입힌 캔버스(원본 해상도). version 이 오를 때마다 다시 만든다.
  useEffect(() => {
    if (!natural || !alphaRef.current) return;
    let c = tintRef.current;
    if (!c) {
      c = document.createElement("canvas");
      tintRef.current = c;
    }
    if (c.width !== natural.w || c.height !== natural.h) {
      c.width = natural.w;
      c.height = natural.h;
    }
    const cctx = c.getContext("2d");
    if (!cctx) return;
    const data = cctx.createImageData(natural.w, natural.h);
    const alpha = alphaRef.current;
    for (let i = 0; i < alpha.length; i++) {
      const v = Math.min(1, Math.max(0, alpha[i]));
      data.data[i * 4] = 255; // 붉은 기운 — 다시 그릴 곳이 보이게
      data.data[i * 4 + 1] = 82;
      data.data[i * 4 + 2] = 116;
      data.data[i * 4 + 3] = Math.round(v * 150);
    }
    cctx.putImageData(data, 0, 0);
  }, [version, natural]);

  // 오버레이 — 마스크 틴트 + 사각형 미리보기 + 브러시 커서. 논리 px 좌표,
  // devicePixelRatio 배수로 배킹을 잡아 흐려지지 않게 한다.
  useEffect(() => {
    const canvas = overlayRef.current;
    if (!canvas || size.w <= 0 || size.h <= 0) return;
    const dpr = window.devicePixelRatio || 1;
    const bw = Math.round(size.w * dpr);
    const bh = Math.round(size.h * dpr);
    if (canvas.width !== bw || canvas.height !== bh) {
      canvas.width = bw;
      canvas.height = bh;
    }
    const ctx = canvas.getContext("2d");
    if (!ctx) return;
    ctx.setTransform(dpr, 0, 0, dpr, 0, 0);
    ctx.clearRect(0, 0, size.w, size.h);

    if (tintRef.current && natural) {
      ctx.imageSmoothingEnabled = false; // 뷰포트와 같게 — 픽셀 보정 금지
      ctx.drawImage(tintRef.current, placement.dx, placement.dy, placement.dw, placement.dh);
    }

    if (rectDraft) {
      const a = imageToScreen(rectDraft.x0, rectDraft.y0, placement, contentW, contentH);
      const b = imageToScreen(rectDraft.x1, rectDraft.y1, placement, contentW, contentH);
      ctx.strokeStyle = "rgba(255, 138, 168, 0.95)";
      ctx.lineWidth = 1;
      ctx.setLineDash([5, 4]);
      ctx.strokeRect(
        Math.min(a.x, b.x),
        Math.min(a.y, b.y),
        Math.abs(b.x - a.x),
        Math.abs(b.y - a.y),
      );
      ctx.setLineDash([]);
    }

    if (cursor && (tool === "brush" || tool === "erase") && contentW > 0) {
      const scale = placement.dw / contentW; // 원본 px → 화면 px
      ctx.beginPath();
      ctx.arc(cursor.x, cursor.y, Math.max(2, (brushSize / 2) * scale), 0, Math.PI * 2);
      ctx.strokeStyle = tool === "erase" ? "rgba(143, 163, 192, 0.9)" : "rgba(255, 138, 168, 0.9)";
      ctx.lineWidth = 1;
      ctx.stroke();
    }
  }, [version, natural, size.w, size.h, placement, rectDraft, cursor, tool, brushSize, contentW, contentH]);

  // --- 포인터 — 그리기 --------------------------------------------------------

  const toImage = (e: ReactPointerEvent<HTMLCanvasElement>): MaskPoint | null => {
    const canvas = overlayRef.current;
    if (!canvas || size.w <= 0) return null;
    const rect = canvas.getBoundingClientRect();
    return screenToImage(e.clientX - rect.left, e.clientY - rect.top, placement, contentW, contentH);
  };

  const onPointerDown = (e: ReactPointerEvent<HTMLCanvasElement>) => {
    if (busyRef.current || !natural || !alphaRef.current) return;
    const pt = toImage(e);
    if (!pt) return;
    e.preventDefault();
    // 캔버스 밖으로 나가도 선이 끊기지 않게 — 포인터를 잡아 둔다(지시서).
    e.currentTarget.setPointerCapture(e.pointerId);
    if (tool === "rect") {
      setRectDraft({ x0: pt.x, y0: pt.y, x1: pt.x, y1: pt.y });
      return;
    }
    const stroke: MaskStroke = { kind: tool, radius: brushSize / 2, points: [pt] };
    activeRef.current = stroke;
    applyStroke(alphaRef.current, natural.w, natural.h, { ...stroke }); // 첫 점 하나 찍기
    setVersion((v) => v + 1);
  };

  const onPointerMove = (e: ReactPointerEvent<HTMLCanvasElement>) => {
    const pt = toImage(e);
    const canvas = overlayRef.current;
    if (canvas && pt) {
      const rect = canvas.getBoundingClientRect();
      setCursor({ x: e.clientX - rect.left, y: e.clientY - rect.top });
    }
    if (busyRef.current || !natural || !alphaRef.current || !pt) return;
    const active = activeRef.current;
    if (tool === "rect") {
      if (rectDraft) setRectDraft({ ...rectDraft, x1: pt.x, y1: pt.y });
      return;
    }
    if (!active || active.kind !== tool) return;
    const prev = active.points[active.points.length - 1];
    active.points.push(pt);
    // 이번 구간만 찍는다 — 전체 궤적을 매번 다시 찍지 않게(점진 칠하기).
    applyStroke(alphaRef.current, natural.w, natural.h, { kind: active.kind, radius: active.radius, points: [prev, pt] });
    setVersion((v) => v + 1);
  };

  const endStroke = () => {
    const active = activeRef.current;
    activeRef.current = null;
    if (tool === "rect") {
      if (rectDraft) {
        addStroke({ kind: "rect", x0: rectDraft.x0, y0: rectDraft.y0, x1: rectDraft.x1, y1: rectDraft.y1 });
        setRectDraft(null);
      }
      return;
    }
    if (active) addStroke(active);
  };

  // --- 닫기 — 실증 계약 적용(σ8 블러 → 원본 해상도 PNG) ------------------------

  const close = () => {
    const alpha = alphaRef.current;
    const nat = natural;
    if (!alpha || !nat || strokesRef.current.length === 0 || maskAreaPercent(alpha) === 0) {
      onApply(null);
      onClose();
      return;
    }
    setBusy(true);
    // 큰 그림의 σ8 블러는 잠깐 걸린다 — '만들고 있다'를 한 프레임 먼저 보여 준다.
    setTimeout(() => {
      const soft = featherMask(alpha, nat.w, nat.h, sigmaFor(nat.w, nat.h));
      const png = maskToPngDataUrl(soft, nat.w, nat.h);
      setBusy(false);
      onApply(png ? { maskPng: png, areaPercent: maskAreaPercent(soft), width: nat.w, height: nat.h } : null);
      onClose();
    }, 30);
  };

  const partList = visiblePartList(parts);

  return (
    <div className="mask-root">
      <div className="mask-stage" ref={stageRef}>
        <Viewport image={image} sheet={spec} playback={playback} onPlayback={onPlayback} view={view} onView={onView} />
        <canvas
          ref={overlayRef}
          className="mask-canvas"
          onPointerDown={onPointerDown}
          onPointerMove={onPointerMove}
          onPointerUp={endStroke}
          onPointerCancel={endStroke}
          onPointerLeave={() => setCursor(null)}
        />
      </div>
      {/* 도구 한 줄 — 브러시 크기·브러시·지우개·사각형·되돌리기·전체 지우기·넓이 %·닫기 */}
      <div className="mask-bar">
        <span className="mask-title">다시 그릴 부분 고르기</span>
        <span className="mask-field">
          <label className="mask-label" htmlFor="mask-brush-size">
            브러시 크기
          </label>
          <input
            id="mask-brush-size"
            type="range"
            min={2}
            max={BRUSH_MAX}
            step={1}
            value={brushSize}
            disabled={!natural || busy}
            onChange={(e) => setBrushSize(Number(e.target.value))}
          />
          <span className="mask-num">{brushSize}px</span>
        </span>
        {(
          [
            ["brush", "브러시"],
            ["erase", "지우개"],
            ["rect", "사각형"],
          ] as [Tool, string][]
        ).map(([id, label]) => (
          <button
            key={id}
            type="button"
            className={tool === id ? "mask-btn mask-btn--on" : "mask-btn"}
            disabled={busy}
            onClick={() => setTool(id)}
          >
            {label}
          </button>
        ))}
        <button type="button" className="mask-btn" disabled={strokes.length === 0 || busy} onClick={undo}>
          되돌리기
        </button>
        <button type="button" className="mask-btn" disabled={strokes.length === 0 || busy} onClick={clearAll}>
          전체 지우기
        </button>
        {/* 부위 목록 — 부위 데이터가 있을 때만 보인다. 없으면 이 줄 자체가 없다(AC#3). */}
        {partList.length > 0 &&
          partList.map((p) => (
            <button key={p.id} type="button" className="mask-btn mask-part-btn" disabled={busy} onClick={() => addPart(p)}>
              {p.name}
            </button>
          ))}
        <span className="mask-area" role="status">
          {busy ? "마스크를 만들고 있다…" : `넓이 ${area.toFixed(1)}%`}
        </span>
        <button type="button" className="mask-btn mask-btn--close" disabled={busy} onClick={close}>
          이 부분으로 확정
        </button>
      </div>
    </div>
  );
}
