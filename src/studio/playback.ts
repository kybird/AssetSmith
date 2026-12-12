// 재생 상태 계산 + 시트 프레임 자르기 수학 — 순수 함수 전용 (재생 부품 카드).
//
// 이 모듈은 DOM 을 만지지 않는다(vitest node 환경에서 전부 단언한다).
// 캔버스 그리기는 drawFrame 이 context 를 주입받아 수행하고, 컴포넌트
// (Viewport·Timeline·ViewportControls)는 여기의 상태 전이 함수만 쓴다.
//
// 시트 규격 — 코드에서 확인한 수치(주석 출처):
// - 걷기(T5): 4방향 × 4프레임, 셀 32, 시트 128×128
//   src-tauri/src/t5.rs:1043 `assert_eq!((img.width(), img.height()), (128, 128), "4방향×4프레임 32px");`
//   행 순서 = walking_suffix 프롬프트 순서(src-tauri/src/t5.rs:61-64, Front·Left·Right·Back —
//   4walk LoRA 학습 어휘 순서 down/left/right/up 에 행을 맞춘다, t5.rs:58-59).
// - 방향(T4): 4방향 × 1셀, 셀 1024, 시트 1024×4096(세로 4행)
//   src-tauri/src/t4.rs `t4_hd_sheet_is_1024x4096` —
//   `assert_eq!((img.width(), img.height()), (1024, 4096), ...)`, 행 순서는
//   t4_sheet_is_four_state_grid 와 같다 (0 front, 1 left, 2 right, 3 back;
//   DIRECTIONS_ALL 순서). 셀 1024 = 기본 한 장 해상도(카드 '방향 4장 고해상도',
//   2026-12-12) — 32px 픽셀 트랙(폴백)은 `t4_sheet_is_four_state_grid`(32×128)에
//   남는다. 설계 문서 §5 의 "방향 1행×4열" 은 코드와 반대다(코드는 4행×1열) —
//   결합 카드는 코드 쪽 수치를 SheetSpec 으로 넘겨야 한다.

/** 시트 규격. null = 단일 이미지 1프레임(잘라낼 격자가 없다). */
export type SheetSpec = { rows: number; cols: number; cell: number } | null;

/** 반복 모드 — 반복 / 한 번(끝에서 멈춤) / 왕복(끝에서 방향 반전). */
export type LoopMode = "loop" | "once" | "pingpong";

/**
 * 재생 상태 — 부모가 갖고 뷰포트·타임라인·컨트롤이 공유한다(제어 컴포넌트).
 * `dir` 은 지시서 계약에 없는 추가 필드(선택): 왕복 모드의 진행 방향 기억.
 * 내부 프레임 위치만으로는 왕복 방향을 복원할 수 없다(내부 프레임은 올라갈 때와
 * 내려갈 때 같은 값을 지나므로) — 상태가 수학적으로 부족해 한 필드가 필요하다.
 */
export type Playback = {
  frame: number;
  playing: boolean;
  fps: number;
  loop: LoopMode;
  row: number;
  dir?: 1 | -1;
};

/** 보기 옵션 — 확대 / 배경 / 격자(간격, 소스 px) / 오니언 스킨. */
export type ViewOptions = {
  zoom: "fit" | number;
  background: "checker" | "solid" | "dark";
  grid: number | null;
  onion: boolean;
};

/** 잘라낸 프레임 사각형 — 시트 이미지 위의 소스 픽셀 좌표. */
export type FrameRect = { sx: number; sy: number; sw: number; sh: number };

/** fps 하한 — 지시서 "fps 최소 1". */
export const MIN_FPS = 1;
/** 기본 속도 — 설계 §4.2 "속도(fps, 기본 8)". */
export const DEFAULT_FPS = 8;

/** 방향 행 표시 이름 — t4.rs DIRECTIONS_ALL(t4.rs:39-40)·t5.rs 행 순서와 같다. */
export const ROW_LABELS = ["앞", "왼", "오른", "뒤"] as const;

/** 캔버스에 그릴 시트 이미지 — 뷰포트가 로드한 <img> 를 담는다.
 *  width·height 는 소스 픽셀 크기(naturalWidth·Height). 테스트는 가짜 객체를 넣는다. */
export type SheetImage = { source: CanvasImageSource; width: number; height: number };

/** 현재 행의 프레임 수 — null(단일 이미지)은 1프레임. */
export function frameCount(spec: SheetSpec): number {
  if (!spec) return 1;
  return Math.max(1, Math.floor(spec.cols));
}

/** 시트에서 프레임 사각형을 잘라낸다. 범위 밖(프레임·행·셀 크기 이상)은 null.
 *  null 규격은 잘라낼 사각이 없다는 뜻 — 단일 이미지는 통째로 그린다. */
export function frameRect(spec: SheetSpec, frame: number, row: number): FrameRect | null {
  if (!spec) return null;
  const { rows, cols, cell } = spec;
  if (!Number.isInteger(cell) || cell <= 0) return null;
  if (!Number.isInteger(frame) || frame < 0 || frame >= cols) return null;
  if (!Number.isInteger(row) || row < 0 || row >= rows) return null;
  return { sx: frame * cell, sy: row * cell, sw: cell, sh: cell };
}

/** 시작 상태 — 정지, 기본 8fps, 반복, frame 0. */
export function initialPlayback(row = 0): Playback {
  return { frame: 0, playing: false, fps: DEFAULT_FPS, loop: "loop", row, dir: 1 };
}

function clampIndex(v: number, max: number): number {
  if (!Number.isFinite(v)) return 0;
  return Math.min(max, Math.max(0, Math.floor(v)));
}

/** 프레임 이동 — 범위 밖은 잘라낸다. 왕복 방향도 끝에 맞춘다(끝에서 다시 누르면 안쪽으로). */
export function setFrame(p: Playback, frame: number, count: number): Playback {
  const nf = clampIndex(frame, count - 1);
  if (nf === p.frame) return p;
  return { ...p, frame: nf, dir: nf === count - 1 && count > 1 ? -1 : 1 };
}

/** 속도 변경 — 최소 1fps(지시서), 소수는 반올림. 숫자가 아니면 그대로 둔다. */
export function setFps(p: Playback, fps: number): Playback {
  if (!Number.isFinite(fps)) return p;
  const nf = Math.max(MIN_FPS, Math.round(fps));
  if (nf === p.fps) return p;
  return { ...p, fps: nf };
}

/** 반복 모드 변경 — 왕복 방향을 앞으로 되돌린다. */
export function setLoop(p: Playback, loop: LoopMode): Playback {
  if (loop === p.loop) return p;
  return { ...p, loop, dir: 1 };
}

/** 방향(행) 선택 — 범위 밖은 잘라내고, 행이 바뀌면 프레임 0 부터. */
export function setRow(p: Playback, row: number, spec: SheetSpec): Playback {
  const rows = spec ? Math.max(1, Math.floor(spec.rows)) : 1;
  const nr = clampIndex(row, rows - 1);
  if (nr === p.row) return p;
  return { ...p, row: nr, frame: 0, dir: 1 };
}

/** 재생/정지 전환. '한 번' 모드에서 끝 프레임에 멈춰 있다가 다시 누르면 0 부터
 *  (count 를 아는 곳에서만 — 컨트롤 바는 count 를 선택적으로 받는다). */
export function toggle(p: Playback, count?: number): Playback {
  const playing = !p.playing;
  if (playing && count && count > 1 && p.loop === "once" && p.frame === count - 1) {
    return { ...p, playing, frame: 0, dir: 1 };
  }
  return { ...p, playing };
}

/** 시간(초)만큼 상태를 진행한다 — 반복·한 번·왕복.
 *  온전한 스텝(floor(dt·fps))만 진행하고 소수 나머지는 버린다. 호출자(rAF 루프)가
 *  누적 시간을 모아 온전한 스텝 크기만큼씩 불러야 드리프트가 없다.
 *  왕복은 끝에서 방향을 바꾼다 — 끝 프레임을 두 번 밟지 않는다. */
export function advance(p: Playback, dtSeconds: number, count: number): Playback {
  if (!Number.isFinite(dtSeconds) || dtSeconds <= 0 || count < 1) return p;
  const steps = Math.floor(dtSeconds * p.fps);
  if (steps < 1) return p;

  if (p.loop === "loop") {
    return { ...p, frame: (p.frame + steps) % count };
  }
  if (p.loop === "once") {
    const nf = Math.min(p.frame + steps, count - 1);
    if (nf === p.frame) return p;
    return { ...p, frame: nf, playing: nf >= count - 1 ? false : p.playing };
  }

  // pingpong — 한 칸씩 진행하며 끝에서 반사한다.
  let frame = clampIndex(p.frame, count - 1);
  let dir: 1 | -1 = p.dir ?? 1;
  for (let i = 0; i < steps && count >= 2; i++) {
    const next = frame + dir;
    if (next > count - 1) {
      frame = count - 2; // 윗 끝에서 반사 — 끝 프레임 한 번만 밟는다
      dir = -1;
    } else if (next < 0) {
      frame = 1; // 아래 끝에서 반사
      dir = 1;
    } else {
      frame = next;
    }
  }
  if (frame === p.frame && dir === (p.dir ?? 1)) return p;
  return { ...p, frame, dir };
}

/** '맞춤' 배율 — 컨테이너와 내용물 크기로 정한다. 1배 이상은 정수배 우선
 *  (픽셀이 반 보이지 않게), 내용물이 더 크면 축소 소수 배율. */
export function fitZoom(
  containerW: number,
  containerH: number,
  contentW: number,
  contentH: number,
): number {
  if (containerW <= 0 || containerH <= 0 || contentW <= 0 || contentH <= 0) return 1;
  const raw = Math.min(containerW / contentW, containerH / contentH);
  return raw >= 1 ? Math.max(1, Math.floor(raw)) : raw;
}

/** 프레임 배치 — 캔버스 안에서 내용물이 그려지는 사각형(가운데 정렬·정수 반올림).
 *  drawFrame 이 쓰는 계산을 그대로 내보낸 것 — 뷰포트 위에 겹쳐 그리는 부품
 *  (마스크 도구 오버레이)이 같은 좌표계를 써야 흐림·어긋남이 없다(마스크 도구 카드).
 *  drawFrame 의 동작·시그니처 변경은 없다 — 같은 식을 함수 하나로 묶었을 뿐이다. */
export type FramePlacement = { dx: number; dy: number; dw: number; dh: number };

export function framePlacement(
  canvasW: number,
  canvasH: number,
  contentW: number,
  contentH: number,
  zoom: number,
): FramePlacement {
  const dw = Math.max(1, Math.round(contentW * zoom));
  const dh = Math.max(1, Math.round(contentH * zoom));
  return {
    dx: Math.round((canvasW - dw) / 2),
    dy: Math.round((canvasH - dh) / 2),
    dw,
    dh,
  };
}

// --- 그리기 (context 주입 — vitest 는 가짜 context 로 단언한다) ---

const CHECKER_TILE = 16;
const CHECKER_A = "#1c1f26";
const CHECKER_B = "#262b35";
const BG_SOLID = "#20242c"; // 단색 — 패널(#1c1f26)보다 조금 밝은 회색
const BG_DARK = "#0f1115"; // 어두운 바닥 — 앱 배경(#14161a)보다 어렵다
const GRID_COLOR = "rgba(143, 163, 192, 0.35)"; // #8fa3c0 35%
const ONION_PREV_ALPHA = 0.3;
const ONION_NEXT_ALPHA = 0.2;
/** 격자 선 화면 간격이 이보다 작으면 생략 — 촘촘한 선 폭탄 방지. */
const GRID_MIN_SPACING_PX = 2;

/**
 * 한 프레임을 캔버스에 그린다 — 배경 → 오니언 스킨 → 현재 프레임 → 격자 순서.
 * 픽셀 보정은 항상 끈다(imageSmoothingEnabled=false — AC#4). 좌표는 정수로
 * 반올림해 픽셀이 흐려지지 않게 한다. 격자는 프레임 원점 기준으로 캔버스 전체에
 * 셀 간격(view.grid 소스 px × 배율)으로 친다 — 이웃 칸이 어디인지 보이게.
 */
export function drawFrame(
  ctx: CanvasRenderingContext2D,
  image: SheetImage,
  spec: SheetSpec,
  frame: number,
  row: number,
  view: ViewOptions,
  zoom: number,
  canvasW: number,
  canvasH: number,
): void {
  ctx.imageSmoothingEnabled = false;

  if (view.background === "checker") {
    for (let y = 0, i = 0; y < canvasH; y += CHECKER_TILE, i++) {
      for (let x = 0, j = 0; x < canvasW; x += CHECKER_TILE, j++) {
        ctx.fillStyle = (i + j) % 2 === 0 ? CHECKER_A : CHECKER_B;
        ctx.fillRect(x, y, Math.min(CHECKER_TILE, canvasW - x), Math.min(CHECKER_TILE, canvasH - y));
      }
    }
  } else {
    ctx.fillStyle = view.background === "solid" ? BG_SOLID : BG_DARK;
    ctx.fillRect(0, 0, canvasW, canvasH);
  }

  const contentW = spec ? spec.cell : image.width;
  const contentH = spec ? spec.cell : image.height;
  const { dx, dy, dw, dh } = framePlacement(canvasW, canvasH, contentW, contentH, zoom);

  if (view.onion && spec) {
    const prev = frameRect(spec, frame - 1, row);
    if (prev) {
      ctx.save();
      ctx.globalAlpha = ONION_PREV_ALPHA;
      ctx.drawImage(image.source, prev.sx, prev.sy, prev.sw, prev.sh, dx, dy, dw, dh);
      ctx.restore();
    }
    const next = frameRect(spec, frame + 1, row);
    if (next) {
      ctx.save();
      ctx.globalAlpha = ONION_NEXT_ALPHA;
      ctx.drawImage(image.source, next.sx, next.sy, next.sw, next.sh, dx, dy, dw, dh);
      ctx.restore();
    }
  }

  const rect = frameRect(spec, frame, row);
  if (rect) {
    ctx.drawImage(image.source, rect.sx, rect.sy, rect.sw, rect.sh, dx, dy, dw, dh);
  } else if (!spec) {
    ctx.drawImage(image.source, 0, 0, image.width, image.height, dx, dy, dw, dh);
  }

  if (spec && view.grid) {
    const spacing = view.grid * zoom;
    if (spacing >= GRID_MIN_SPACING_PX) {
      ctx.strokeStyle = GRID_COLOR;
      ctx.beginPath();
      for (let x = dx % spacing; x <= canvasW; x += spacing) {
        ctx.moveTo(x, 0);
        ctx.lineTo(x, canvasH);
      }
      for (let y = dy % spacing; y <= canvasH; y += spacing) {
        ctx.moveTo(0, y);
        ctx.lineTo(canvasW, y);
      }
      ctx.stroke();
    }
  }
}
