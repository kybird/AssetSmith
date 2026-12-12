// 종류 패널화 순수 로직 — 아이콘·타일·텍스처·VFX 트리·뷰포트 계산 (종류 패널화 카드).
//
// DOM 을 만지지 않는다(vitest node 환경에서 전부 단언한다). 캔버스 반복 그리기는
// drawTiled 가 context 를 주입받아 수행한다(재생 부품 playback.drawFrame 과 같은
// 방식). invoke·컴포넌트는 KindStudio.tsx (컨테이너)와 섹션 컴포넌트가 한다.
//
// 시트 배치의 사실 출처(백엔드 실측):
// - T8 VFX 시트 — 한 행의 프레임들: vfx.rs assemble_vfx_sheet → unity_meta
//   SheetLayout(cols = 유일 키 수, sheet_width = next_pow2(cols×cell)).
// - T6 타일셋 시트 — 한 행의 컷들: tile.rs assemble_tileset_sheet — 48컷
//   (47+풀타일), 상태 "blob47" 하나 → 한 행. tile_size 16|32.
// - T2 아이콘 배치 시트 — 한 행의 성공 아이콘들: batch.rs assemble_batch_sheet →
//   SheetLayout, 단일 상태 "icons"(batch.rs 테스트: 3셀 → 4열×32px 2^n 캔버스 1행).

import type { AssetKindId, KindSpec } from "../../state/projectStore";

/** 지우기 확인 문구 — 캐릭터·종류 항목 공용(보강 지시: 확인 한 번).
 *  트리에서 뺄 뿐, 승인본·시트 파일은 작업 폴더에 남는다. */
export const REMOVE_CONFIRM_MESSAGE =
  "되돌릴 수 없다 — 승인본 파일은 작업 폴더에 남는다. 지울까?";

/** 트리·안내가 쓰는 종류 사람 말 이름. */
export function kindLabel(kind: AssetKindId): string {
  if (kind === "icons") return "아이콘";
  if (kind === "tiles") return "타일";
  if (kind === "textures") return "텍스처";
  return "VFX";
}

/** save_result 종류 — preview.rs RESULT_KINDS 화이트리스트의 값 그대로.
 *  (백엔드 변경 없이 시트를 작업 폴더에 남겨 재시작 뒤에도 본다.) */
export function saveKindFor(kind: AssetKindId): "icon" | "tileset" | "texture" | "vfx" {
  if (kind === "icons") return "icon";
  if (kind === "tiles") return "tileset";
  if (kind === "textures") return "texture";
  return "vfx";
}

// --- 판정 사람 말 (용어 규칙 — 영문 상태는 [자세히] 안에만) -------------------

/** 이음새 판정(G8) 사람 말 — pass→사용 가능, 나머지→참고용. 완료 문구에 영문
 *  판정값을 노출하지 않게 한다(설계 §9 용어 규칙 — 수치·영문은 [자세히]에만). */
export function seamVerdictHuman(verdict: string): string {
  if (verdict === "pass") return "사용 가능";
  if (verdict === "mismatch") return "불일치";
  return "참고용";
}

/** t6-progress 이벤트(stage·detail) 사람 말 — 뒤단 값(tile/g8/seamless/…)을
 *  그대로 보여 주지 않는다(용어 정리 카드 19:21: 이벤트 문자열은 화면에서
 *  사람 말로 바꾼다). 모르는 조합은 '진행 중'으로 뭉뚱그린다. */
export function t6ProgressHuman(stage: string, detail: string): string {
  if (stage === "tile" && detail === "generating") return "타일 그리는 중…";
  if (stage === "g8") return "이음새 검사 중…";
  if (stage === "seamless") return "가장자리 이어 붙이는 중…";
  if (stage === "snap") return "크기 맞추는 중…";
  if (stage === "blob") return "파생 타일 만드는 중…";
  return "진행 중…";
}

// --- VFX 시트 규격 -----------------------------------------------------------

/** T8 시트 규격 — 한 행 프레임들. 프레임·셀이 온전한 양수일 때만 만든다. */
export function vfxSheetSpec(frames: number, cell: number): KindSpec | null {
  if (!Number.isFinite(frames) || !Number.isFinite(cell)) return null;
  const f = Math.floor(frames);
  const c = Math.floor(cell);
  if (f < 1 || c < 1) return null;
  return { rows: 1, cols: f, cell: c };
}

// --- 타일 컷 -----------------------------------------------------------------

/** 컷 번호를 범위 안으로 — 음수·NaN 은 0, 끝은 마지막 컷. 컷 0개는 항상 0. */
export function clampCutIndex(index: number, cuts: number): number {
  if (!Number.isFinite(index)) return 0;
  const i = Math.floor(index);
  const last = Math.max(0, Math.floor(cuts) - 1);
  return Math.min(last, Math.max(0, i));
}

/** 시트 안의 컷 사각형 — 한 행 배치이므로 y 는 항상 0. */
export function tileCutRect(cut: number, cell: number): { sx: number; sy: number; sw: number; sh: number } {
  const i = clampCutIndex(cut, Number.MAX_SAFE_INTEGER);
  return { sx: i * cell, sy: 0, sw: cell, sh: cell };
}

// --- 반복 미리보기 그리기 -----------------------------------------------------

/** 반복 그리기 — 소스 사각형을 times×times 격자로 그린다(3×3 반복 미리보기).
 *  픽셀 보정은 항상 끈다(imageSmoothingEnabled=false — 가장자리 이어짐이
 *  흐려지지 않게). 캔버스 크기는 호출부가 tilePx×times 로 맞춘다. */
export function drawTiled(
  ctx: CanvasRenderingContext2D,
  image: CanvasImageSource,
  rect: { sx: number; sy: number; sw: number; sh: number },
  tilePx: number,
  times: number,
): void {
  ctx.imageSmoothingEnabled = false;
  for (let r = 0; r < times; r++) {
    for (let c = 0; c < times; c++) {
      ctx.drawImage(
        image,
        rect.sx,
        rect.sy,
        rect.sw,
        rect.sh,
        c * tilePx,
        r * tilePx,
        tilePx,
        tilePx,
      );
    }
  }
}

// --- 아이콘 시트 격자 무늬 -----------------------------------------------------

/** 아이콘 시트(2^n 격자) 위에 얹는 격자 무늬의 칸 크기 — 백분율 문자열.
 *  이미지 표시 크기에 비례하므로 확대·축소와 무관하게 칸 선이 따라간다.
 *  열·행이 온전한 양수가 아니면 무늬를 끈다(null). */
export function gridOverlayStyle(spec: KindSpec): { backgroundSize: string } | null {
  const cols = Math.floor(spec.cols);
  const rows = Math.floor(spec.rows);
  if (cols < 1 || rows < 1) return null;
  const w = 100 / cols;
  const h = 100 / rows;
  const trim = (v: number) => (Number.isInteger(v) ? String(v) : String(v));
  return { backgroundSize: `${trim(w)}% ${trim(h)}%` };
}
