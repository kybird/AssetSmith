// 마스크 자국 오버레이 좌표 계약 테스트 ('눈자리 마스크' 카드 지시서).
//
// 함정: 자국 오버레이가 승인본 좌표계(확대·배율 0.44× 등)와 어긋나면 크롭이 밀린다.
// 계약: MaskOverlay 는 Viewport.drawFrame 이 승인본을 그리는 바로 그 배치
// (playback.framePlacement)를 쓴다(overlayPlacement 위임). 이 테스트은
// ① 임의 배율 구간에서 두 함수가 항상 같은 값을 내는 것, ② 카드가 이름붙인
// 0.44× 배율의 실제 수치(정수 반올림 배치)를 단언한다.

import { describe, expect, it } from "vitest";
import { framePlacement } from "./playback";
import { overlayPlacement } from "./MaskOverlay";

describe("오버레이 배치 = 승인본 배치 — 같은 변환 행렬 (크롭 밀림 방지)", () => {
  it("어느 배율에서도 drawFrame 의 framePlacement 와 같다", () => {
    // 0.25(최소)~16(최대) 구간 + 카드가 지목한 0.44× 까지 — Viewport zoom 범위 전체.
    for (const zoom of [0.25, 0.44, 0.75, 1, 1.33, 2.5, 8, 16]) {
      expect(overlayPlacement(900, 600, 832, 1216, zoom)).toEqual(
        framePlacement(900, 600, 832, 1216, zoom),
      );
    }
  });

  it("0.44× 배율(832×1216 승인본, 900×600 캔버스)의 배치 수치 — 반올림 배치 그대로", () => {
    // dw = round(832×0.44) = 366(365.98→366), dh = round(1216×0.44) = 535(535.04→535)
    // dx = round((900−366)/2) = 267, dy = round((600−535)/2) = 33(32.5→33, Math.round 은 .5 에서 올린다)
    expect(overlayPlacement(900, 600, 832, 1216, 0.44)).toEqual({
      dx: 267,
      dy: 33,
      dw: 366,
      dh: 535,
    });
  });

  it("세로 시트(1024×4096 방향 시트)에서도 같은 배치를 쓴다", () => {
    expect(overlayPlacement(800, 900, 1024, 4096, 0.2)).toEqual(
      framePlacement(800, 900, 1024, 4096, 0.2),
    );
  });
});
