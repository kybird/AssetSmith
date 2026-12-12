// 중앙 영역 — 종류별 뷰포트 + 결과/검토 탭 + 설정 대화상자 (종류 패널화 카드).
// 설계 §7 표: 아이콘=시트(2^n 격자) · 타일=타일셋+3×3 반복 · 텍스처=이미지+반복
// · VFX=프레임 재생(재생 부품 재사용) · 소재=Kenney 썸네일 격자(클릭 선택).
// 검토·설정의 내부(Review.tsx·Settings.tsx)는 그대로 — 자리만 옮겼다.

import { useEffect, useRef, useState } from "react";
import Review from "../../screens/Review";
import SettingsScreen from "../../screens/Settings";
import { Viewport } from "../Viewport";
import { ViewportControls } from "../ViewportControls";
import { frameCount, type SheetSpec } from "../playback";
import { useKindStudio } from "./KindStudio";
import { KenneyGrid } from "./KindLibrary";
import { drawTiled, gridOverlayStyle, tileCutRect, clampCutIndex } from "./kindsLogic";
import type { KindSpec } from "../../state/projectStore";

/** 시트 한 장 표시 — pixelated + (규격이 있으면) 칸 격자 무늬. */
function SheetImage({ src, spec, alt }: { src: string; spec: KindSpec | null; alt: string }) {
  const overlay = spec ? gridOverlayStyle(spec) : null;
  return (
    <div className="kind-sheet">
      <img src={src} alt={alt} className="kind-sheet-img" />
      {overlay && <div className="kind-sheet-grid" style={overlay} aria-hidden="true" />}
    </div>
  );
}

/** 반복(3×3) 미리보기 — 캔버스·pixelated 로 가장자리 이어짐을 보인다(카드 AC#2).
 *  rect 를 주면 그 사각형(타일 컷), 없으면 이미지 전체(텍스처)를 반복한다. */
function RepeatPreview({
  src,
  rect,
  whole,
  tilePx = 96,
}: {
  src: string;
  rect?: { sx: number; sy: number; sw: number; sh: number };
  whole?: boolean;
  tilePx?: number;
}) {
  const canvasRef = useRef<HTMLCanvasElement | null>(null);
  const [img, setImg] = useState<HTMLImageElement | null>(null);
  useEffect(() => {
    let live = true;
    const el = new Image();
    el.onload = () => {
      if (live) setImg(el);
    };
    el.src = src;
    return () => {
      live = false;
    };
  }, [src]);
  useEffect(() => {
    const canvas = canvasRef.current;
    if (!canvas || !img) return;
    const r =
      rect ??
      (whole ? { sx: 0, sy: 0, sw: img.naturalWidth, sh: img.naturalHeight } : null);
    if (!r) return;
    canvas.width = tilePx * 3;
    canvas.height = tilePx * 3;
    const ctx = canvas.getContext("2d");
    if (!ctx) return;
    drawTiled(ctx, img, r, tilePx, 3);
  }, [img, rect, whole, tilePx]);
  return <canvas ref={canvasRef} className="kind-repeat" aria-label="3×3 반복 미리보기" />;
}

/** 타일 컷 고르기 — 시트는 한 행의 컷들(blob47 48컷). ◀ ▶ 로 고른 컷을 반복한다. */
function TileRepeat({ src, spec }: { src: string; spec: KindSpec | null }) {
  const cuts = spec ? Math.max(1, Math.floor(spec.cols)) : 1;
  const cell = spec ? Math.max(1, Math.floor(spec.cell)) : 32;
  const [cut, setCut] = useState(0);
  const idx = clampCutIndex(cut, cuts);
  return (
    <div className="kind-repeat-wrap">
      <div className="kind-repeat-head">
        <span className="tree-note">반복 미리보기 — 컷 {idx + 1}/{cuts}</span>
        <span className="kind-repeat-btns">
          <button type="button" onClick={() => setCut(idx - 1)} disabled={idx <= 0} aria-label="이전 컷">
            ◀
          </button>
          <button
            type="button"
            onClick={() => setCut(idx + 1)}
            disabled={idx >= cuts - 1}
            aria-label="다음 컷"
          >
            ▶
          </button>
        </span>
      </div>
      <RepeatPreview src={src} rect={tileCutRect(idx, cell)} tilePx={96} />
      <p className="muted kind-repeat-note">
        같은 컷을 3×3으로 이어 붙였다 — 가장자리가 이어져야 반복 타일로 쓸 수 있다.
      </p>
    </div>
  );
}

function EmptyNotice({ text }: { text: string }) {
  return (
    <div className="vp-root">
      <div className="vp-stage">
        <div className="vp-empty">{text}</div>
      </div>
    </div>
  );
}

/** 종류별 뷰포트 본문 — 선택한 항목의 그림(또는 VFX 재생·Kenney 격자). */
function KindViewportBody() {
  const k = useKindStudio();
  const item = k.selectedItem;

  if (k.kindScreen === "library") return <KenneyGrid />;

  if (k.kindScreen === "vfx") {
    const spec: SheetSpec = item?.spec ?? null;
    const count = frameCount(spec);
    return (
      <div className="viewport-stack">
        <Viewport
          image={k.itemImage}
          sheet={spec}
          playback={k.vfxPlayback}
          onPlayback={k.onVfxPlayback}
          view={k.vfxView}
          onView={k.onVfxView}
        />
        <ViewportControls
          playback={k.vfxPlayback}
          onPlayback={k.onVfxPlayback}
          view={k.vfxView}
          onView={k.onVfxView}
          count={count}
        />
        <p className="muted vp-status">
          {item
            ? `${item.name} — 아래 타임라인에서 프레임을 옮길 수 있다.`
            : "왼쪽에서 VFX 항목을 고르거나 오른쪽에서 만든다 — 재생은 생성 모델 없이도 볼 수 있다."}
        </p>
      </div>
    );
  }

  if (!item) {
    return (
      <EmptyNotice
        text={
          k.kindScreen === "icons"
            ? "아직 고른 세트가 없다 — 오른쪽에서 단일·목록 배치로 만들면 시트가 여기에 보인다."
            : k.kindScreen === "tiles"
              ? "아직 고른 타일셋이 없다 — 오른쪽에서 만들면 여기에 보인다."
              : "아직 고른 텍스처가 없다 — 오른쪽에서 만들면 여기에 보인다."
        }
      />
    );
  }
  if (k.itemLoad === "loading") {
    return <EmptyNotice text="시트 이미지를 읽는 중…" />;
  }
  if (k.itemLoad === "missing" || !k.itemImage) {
    return (
      <EmptyNotice
        text={
          item.path
            ? "저장 파일을 읽을 수 없다 — 작업 폴더에서 지워졌을 수 있다. 오른쪽에서 다시 만든다."
            : "이 결과는 저장 파일 없이 세션에만 남아 있다 — 앱을 다시 켜면 그림은 사라진다."
        }
      />
    );
  }

  return (
    <div className="kind-view">
      <div className="kind-view-head">
        <span className="tree-label">{item.name}</span>
        <span className="tree-note">{item.note}</span>
      </div>
      <SheetImage
        src={k.itemImage}
        spec={k.kindScreen === "icons" ? item.spec : null}
        alt={item.name}
      />
      {k.kindScreen === "tiles" && <TileRepeat src={k.itemImage} spec={item.spec} />}
      {k.kindScreen === "textures" && (
        <div className="kind-repeat-wrap">
          <div className="kind-repeat-head">
            <span className="tree-note">반복 미리보기 — 같은 그림을 3×3으로 이어 붙였다</span>
          </div>
          <RepeatPreview src={k.itemImage} whole />
          <p className="muted kind-repeat-note">
            가장자리가 이어져야 반복 질감으로 쓸 수 있다 — 판정은 오른쪽 결과 섹션에.
          </p>
        </div>
      )}
    </div>
  );
}

/** 설정 대화상자 — Settings.tsx 내부 그대로, 자리만 대화상자(설계 §7). */
function KindSettingsDialog() {
  const k = useKindStudio();
  return (
    <div className="kind-dialog-backdrop" role="dialog" aria-modal="true" aria-label="설정">
      <div className="kind-dialog">
        <div className="kind-dialog-head">
          <span className="kind-dialog-title">설정</span>
          <button type="button" onClick={k.closeOverlay}>
            닫기
          </button>
        </div>
        <div className="kind-dialog-body">
          <SettingsScreen
            reachable={k.reachable}
            status={k.status}
            gpus={k.gpus}
            runtime={k.runtime}
            refresh={k.refresh}
          />
        </div>
      </div>
    </div>
  );
}

/** 중앙 — 결과/검토 탭 + 종류별 뷰포트. 검토는 중앙 탭으로 연다(설계 §7). */
export function KindCenter() {
  const k = useKindStudio();
  return (
    <div className="kind-center">
      <div className="kind-tabs" role="tablist" aria-label="중앙 보기">
        <button
          type="button"
          role="tab"
          aria-selected={k.mode === "normal"}
          className={`kind-tab${k.mode === "normal" ? " kind-tab--on" : ""}`}
          onClick={() => k.onScreen(k.kindScreen)}
        >
          결과
        </button>
        <button
          type="button"
          role="tab"
          aria-selected={k.mode === "review"}
          className={`kind-tab${k.mode === "review" ? " kind-tab--on" : ""}`}
          onClick={() => k.onScreen("review")}
        >
          검토
        </button>
      </div>
      {k.mode === "review" ? <Review /> : <KindViewportBody />}
      {k.mode === "settings" && <KindSettingsDialog />}
    </div>
  );
}
