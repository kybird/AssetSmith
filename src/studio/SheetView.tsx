// 설정 시트 뷰 — 뷰포트가 설정 시트 그 자체다 ('뷰포트 = 설정 시트' 카드, 설계 §3).
//
// 기준 자세 칸 + 방향 뷰 칸들 + 색 표 + 소품 줄을 렌더하고, 칸 클릭이 선택
// 이벤트(onCellClick)로 나간다 — 컨테이너가 inspectorStore.setTarget(cellTarget)
// 로 인스펙터에 전달한다(2번 카드의 선택 기반 전환과 같은 store).
//
// - 방향 뷰 칸은 과도기 규약대로 방향 시트(t4 · 세로 4행×1열)에서 이 칸의 행을
//   잘라 보여 준다(sheetLogic.sheetCrop — 시트 원본 1회 로드).
// - 착상 전(기준 자세·뷰 모두 없음)은 빈 칸 placeholder 가 아니라 '착상 안내'
//   상태로 그린다 — 빈 칸 그림은 만들어진 것으로 오해하게 한다(카드 지시서).
// - 재생 부품(playback)·마스크 칠하기는 이 뷰가 관여하지 않는다(다른 카드 몫).

import { useEffect, useState } from "react";
import { invoke } from "@tauri-apps/api/core";
import { VIEW_ORDER, type Character } from "../state/projectStore";
import type { SheetCell } from "../state/inspectorStore";
import type { MaskResult } from "./mask";
import {
  isIncubating,
  SHEET_VIEW_LABEL,
  sheetCropStyle,
  viewImage,
} from "./sheetLogic";

type Props = {
  character: Character;
  /// 칸 클릭 — 컨테이너가 setTarget(cellTarget(cell)) 로 연결한다(칸 클릭이 선택).
  onCellClick: (cell: SheetCell) => void;
  /// 착상 안내의 첫 걸음 — 정의(설명문 쓰기)로 보낸다.
  onOpenDefinition: () => void;
  /// 착상 안내의 두 번째 걸음 — 기본 칸(기준 자세 만들기·승인)으로 보낸다.
  onOpenBaseClip: () => void;
  /// 마스크 — 뷰포트(시트) 안 동작 ('눈자리 마스크' 카드). 칠해 둔 자국을 기준
  /// 자세 칸 그림 위에 얹고(확정 뒤에도 남는다), 칠하기 단추를 그 칸에 둔다.
  mask?: {
    overlay: MaskResult | null;
    canPaint: boolean;
    onPaint: () => void;
  };
  /// 큰 보기 중인 시트 칸 ('크게 보기에 피드백' 카드 AC #3) — 해당 칸에 강조 클래스.
  bigViewCell?: SheetCell | null;
};

type Loaded = { url: string } | "error";

/// 시트에 필요한 경로를 image_preview 로 한 번씩 읽어 data_url 로 본다 —
/// 읽기 명령일 뿐 생성·후처리 invoke 는 없다(계약 불변). 실패 칸은 '파일 없음'으로
/// 사람 말을 보인다(조용한 누락 금지).
function useSheetImages(paths: string[]): Record<string, Loaded> {
  const [loaded, setLoaded] = useState<Record<string, Loaded>>({});
  const key = paths.join("\n");
  useEffect(() => {
    let live = true;
    (async () => {
      for (const p of paths) {
        try {
          const w = await invoke<{ data_url: string }>("image_preview", { path: p, maxEdge: 2048 });
          if (!live) return;
          setLoaded((m) => ({ ...m, [p]: { url: w.data_url } }));
        } catch {
          if (!live) return;
          setLoaded((m) => ({ ...m, [p]: "error" }));
        }
      }
    })();
    return () => {
      live = false;
    };
    // 경로 목록이 바뀔 때만 다시 읽는다.
    // eslint-disable-next-line react-hooks/exhaustive-deps
  }, [key]);
  return loaded;
}

function CellImage({
  cropStyle,
  loaded,
}: {
  /// 시트에서 이 칸의 행만 보여 주는 스타일 — 없으면 전체 그림(기준 자세·칸별 이미지).
  cropStyle?: { backgroundSize: string; backgroundPosition: string };
  loaded: Loaded | undefined;
}) {
  if (loaded === undefined) {
    return <div className="sheet-cell-img sheet-cell-img--loading" role="status">불러오는 중…</div>;
  }
  if (loaded === "error") {
    return <div className="sheet-cell-img sheet-cell-img--missing">파일 없음</div>;
  }
  return (
    <div
      className="sheet-cell-img"
      style={{ backgroundImage: `url(${loaded.url})`, ...cropStyle }}
    />
  );
}

export function SheetView({ character, onCellClick, onOpenDefinition, onOpenBaseClip, mask, bigViewCell }: Props) {
  const d = character.definition;

  // 칸에 필요한 경로 — 기준 자세 + 뷰들의 고유 경로(과도기엔 뷰들이 시트 1장을 공유).
  const paths: string[] = [];
  if (d.basePosePath !== null) paths.push(d.basePosePath);
  for (const v of d.views) {
    if (v.imagePath !== null && !paths.includes(v.imagePath)) paths.push(v.imagePath);
  }
  const loaded = useSheetImages(paths);

  // 착상 전 — 빈 칸이 아니라 착상 안내를 그린다 (카드 지시서).
  if (isIncubating(character)) {
    return (
      <div className="sheet sheet--incubating" data-testid="sheet-incubating">
        <p className="sheet-title">시트가 아직 비어 있다 — 착상부터 시작한다</p>
        <ol className="sheet-incubating-steps">
          <li>
            <button type="button" className="sheet-step-btn" onClick={onOpenDefinition}>
              정의 열기 — 설명문(동결 문장)을 쓴다
            </button>
          </li>
          <li>
            <button type="button" className="sheet-step-btn" onClick={onOpenBaseClip}>
              기본 칸 열기 — 기준 자세 한 장을 만들고 승인한다
            </button>
          </li>
        </ol>
        <p className="muted">
          기준 자세가 승인되면 여기 시트에 기준 자세 칸과 방향 뷰 칸이 그려진다.
        </p>
      </div>
    );
  }

  const baseLoaded = d.basePosePath !== null ? loaded[d.basePosePath] : undefined;

  return (
    <div className="sheet" data-testid="sheet-ready">
      <div className="sheet-head">
        <span className="sheet-title">{character.name || "(이름 없음)"} — 설정 시트</span>
        <span className="tree-status tree-status--ok">설정 v{d.version}</span>
      </div>

      {/* --- 칸들 — 클릭이 선택이다 --- */}
      <div className="sheet-grid">
        <div className="sheet-cell-wrap">
          <button
            type="button"
            className={
              "sheet-cell" + (bigViewCell === "basePose" ? " sheet-cell--bigview" : "")
            }
            data-cell="basePose"
            onClick={() => onCellClick("basePose")}
            title="기준 자세 — 이 칸의 조작을 연다"
          >
            <span className="sheet-cell-label">기준 자세</span>
            <span className="sheet-cell-art">
              {d.basePosePath === null ? (
                <span className="sheet-cell-empty">비었음</span>
              ) : (
                <CellImage loaded={baseLoaded} />
              )}
              {/* 마스크 자국 — 칸 그림(background contain·가운데)과 같은 변환
                  (object-fit contain)으로 얹는다. 확정('이 부분으로 확정') 뒤에도
                  컨테이너의 자국 유지 전이(maskFlow)가 지우지 않는 한 남는다(AC #1). */}
              {mask?.overlay && d.basePosePath !== null && (
                <img
                  className="sheet-cell-mask"
                  src={mask.overlay.maskPng}
                  alt=""
                  aria-hidden="true"
                />
              )}
            </span>
          </button>
          {/* 칠하기 진입 — 마스크는 별개 모드가 아니라 이 칸 안의 동작이다.
              칸 버튼의 형제로 둔다(버튼 안에 버튼을 못 두니까) — 눌러도 칸 선택이
              아니라 칠하기만 일어난다. 후보를 크게 보는 중이 아니고 승인본 파일이
              살아 있을 때만 연다(컨테이너 maskAvailable). */}
          {mask?.canPaint && (
            <button type="button" className="sheet-cell-paint" onClick={mask.onPaint}>
              다시 그릴 부분 고르기
            </button>
          )}
        </div>
        {VIEW_ORDER.map((view) => {
          const img = viewImage(d.views, view);
          const cellLoaded = img !== null ? loaded[img.path] : undefined;
          return (
            <button
              key={view}
              type="button"
              className={
                "sheet-cell" + (bigViewCell === view ? " sheet-cell--bigview" : "")
              }
              data-cell={view}
              onClick={() => onCellClick(view)}
              title={`${SHEET_VIEW_LABEL[view]} 뷰 — 이 칸의 조작을 연다`}
            >
              <span className="sheet-cell-label">{SHEET_VIEW_LABEL[view]}</span>
              <span className="sheet-cell-art">
                {img === null ? (
                  <span className="sheet-cell-empty">비었음</span>
                ) : (
                  <CellImage
                    cropStyle={img.crop ? sheetCropStyle(view) : undefined}
                    loaded={cellLoaded}
                  />
                )}
              </span>
            </button>
          );
        })}
      </div>

      {/* --- 색 표 — 확정에서 고정된 팔레트 --- */}
      <div className="sheet-row">
        <span className="sheet-row-label">색 표</span>
        {d.palette.length > 0 ? (
          <span className="sheet-palette">
            {d.palette.map((hex) => (
              <span key={hex} className="sheet-palette-chip" style={{ background: hex }} title={hex} />
            ))}
          </span>
        ) : (
          <span className="muted">아직 비었다 — 확정에서 고정된다.</span>
        )}
      </div>

      {/* --- 소품 줄 — 정의의 소품 (이식은 이후 카드) --- */}
      <div className="sheet-row">
        <span className="sheet-row-label">소품</span>
        <span className="muted">정의에 소품이 없다 — 소품 정의는 이후 카드가 채운다.</span>
      </div>
    </div>
  );
}
