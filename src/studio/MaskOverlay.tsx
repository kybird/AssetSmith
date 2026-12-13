// 마스크 자국 오버레이 — 뷰포트 안 동작 ('눈자리 마스크' 카드).
//
// 칠한 자국(maskPng — 원본 해상도, 흰색=다시 그릴 곳)을 뷰포트 위에 절반 투명하게
// 얹어 둔다. **좌표계 계약(카드 지시서)**: Viewport.drawFrame 이 승인본을 그리는
// 배치(framePlacement — playback.ts)와 같은 변환으로 자국도 얹는다. 확대(0.44×
// 배율 포함)에서 자국이 승인본과 어긋나면 크롭이 밀린다 — drawFrame 과 같은 식
// (framePlacement)을 쓴다. ref 기반 캔버스 — MaskTool 안에도 Viewport 가 있어
// id 조회로는 어떤 캔버스인지 보장할 수 없다.
//
// 확정('이 부분으로 확정') 뒤에도 이 오버레이가 남는다(AC #1) — maskFlow 전이가
// maskResult 를 지우지 않는 한 자국은 유지된다. 오버레이는 표시일 뿐 마스크 생성
// 계약(σ8→원본 해상도 PNG)·partial_regen 인자는 그대로다.

import { useEffect, useRef, useState } from "react";
import { framePlacement } from "./playback";
import type { MaskResult } from "./mask";

type Props = {
  /// 칠해 둔 마스크 — 없으면 오버레이가 아예 그려지지 않는다.
  mask: MaskResult | null;
  /// 승인본(자국을 얹는 그림)의 콘텐츠 픽셀 크기 — drawFrame 의 contentW/H 와
  /// 같은 값(시트면 셀 크기, 한 장이면 원본 픽셀)을 넘긴다.
  contentWidth: number;
  contentHeight: number;
  /// 오버레이 캔버스 크기(px) — Viewport 캔버스와 같은 크기여야 같은 배치가 나온다.
  width: number;
  height: number;
  zoom: number;
};

/// 오버레이 배치 — drawFrame 이 승인본을 그리는 framePlacement(plyback.ts) 와
/// 같은 식. 순수 함수라 좌표 계약을 단위 시험으로 묶는다(0.44× 같은 배율 포함).
export function overlayPlacement(
  canvasW: number,
  canvasH: number,
  contentWidth: number,
  contentHeight: number,
  zoom: number,
): { dx: number; dy: number; dw: number; dh: number } {
  return framePlacement(canvasW, canvasH, contentWidth, contentHeight, zoom);
}

export function MaskOverlay({ mask, contentWidth, contentHeight, width, height, zoom }: Props) {
  const canvasRef = useRef<HTMLCanvasElement | null>(null);
  const [maskImage, setMaskImage] = useState<HTMLImageElement | null>(null);

  // 마스크 PNG 를 한 번만 디코드한다 — 자국 그림 자체는 바뀌지 않는다.
  const src = mask?.maskPng ?? null;
  useEffect(() => {
    if (!src) {
      setMaskImage(null);
      return;
    }
    let live = true;
    const el = new Image();
    el.onload = () => {
      if (live) setMaskImage(el);
    };
    el.onerror = () => {
      if (live) setMaskImage(null);
    };
    el.src = src;
    return () => {
      live = false;
    };
  }, [src]);

  // 자국 그리기 — 승인본 배치(framePlacement)와 같은 변환. 마스크 PNG 는 승인본과
  // 1:1 픽셀이므로(원본 해상도 계약) 같은 배치 사각형에 그대로 늘리면 정확히 겹친다.
  useEffect(() => {
    const canvas = canvasRef.current;
    if (!canvas || !maskImage || !mask) return;
    if (canvas.width !== width) canvas.width = width;
    if (canvas.height !== height) canvas.height = height;
    const ctx = canvas.getContext("2d");
    if (!ctx || width <= 0 || height <= 0) return;
    ctx.clearRect(0, 0, width, height);
    const place = overlayPlacement(width, height, contentWidth, contentHeight, zoom);
    ctx.imageSmoothingEnabled = false;
    ctx.globalAlpha = 0.55; // 흰색 자국 반투명 — 승인본을 완전히 가리지 않게
    ctx.drawImage(maskImage, place.dx, place.dy, place.dw, place.dh);
    ctx.globalAlpha = 1;
  }, [maskImage, mask, width, height, zoom, contentWidth, contentHeight]);

  if (!mask || width <= 0 || height <= 0) return null;
  return (
    <canvas
      ref={canvasRef}
      className="mask-overlay-canvas"
      width={width}
      height={height}
      aria-hidden="true"
    />
  );
}
