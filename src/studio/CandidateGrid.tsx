// 후보 그리드 — 배치 단위 시각화 ('후보 그리드' 카드, 설계 §3).
//
// 만들기 한 번이 배치(시도)로 보인다: 생성 시작 시 칸 자리표시('만드는 중…')가
// 생기고, 후보 도착 시 썸네일+시드 배지로 교체된다. **기준 자세 칸(착상)·방향
// 시트·동작 칸이 이 컴포넌트 하나를 공유한다**(카드 지시서 — 후보 띠 복붙 금지).
//
// 계약:
// - 칸 식별은 후보 id 로 한다 — 배치 도착 순서는 병렬로 섞일 수 있다(카드 지시서).
// - 자리표시 개수 = 요청한 후보 수와 정확히 일치한다. 실패·held 칸도 칸으로 보인다
//   (사람 말 사유 — '보류'·'실패').
// - 후보별 버리기는 그 후보만 세션 배열에서 제외한다(파일 개념 아님 — 보존 정책,
//   승인 경로 불변).
// - 호버 액션: 크게 보기(onSelect)·이 시드로 다시(onReuseSeed — 폼이 대입한다)·
//   버리기(onDiscard). onReuseSeed 가 없으면 그 칸에서는 숨긴다(시드를 모르는
//   후보·폼이 없는 칸).
// 표시 전용 컴포넌트 — invoke·store 를 모른다(모든 동작은 콜백 프롭으로 들어온다).

import type { Candidate } from "./CharacterStudio";
import { seedBadge } from "./studioLogic";

/// 진행 중·실패 칸 — 자리표시(요청 수와 정확히 같은 개수를 컨테이너가 만든다).
export type GridCell =
  | { id: string; status: "pending" }
  | { id: string; status: "failed"; reason: string };

type Props = {
  candidates: Candidate[];
  selectedId: string | null;
  cells: GridCell[];
  onSelect: (id: string | null) => void;
  onDiscard: (id: string) => void;
  onReuseSeed?: (seed: number) => void;
  /** 후보가 하나도 없을 때의 안내 문언 — 칸(자리표시·후보)이 있으면 안 보인다. */
  emptyText: string;
};

export function CandidateGrid({
  candidates,
  selectedId,
  cells,
  onSelect,
  onDiscard,
  onReuseSeed,
  emptyText,
}: Props) {
  if (candidates.length === 0 && cells.length === 0) {
    return <p className="muted">{emptyText}</p>;
  }
  return (
    <div className="cand-grid" role="list" aria-label="생성 후보">
      {cells.map((cell) =>
        cell.status === "pending" ? (
          <div key={cell.id} className="cand-cell cand-cell--pending" role="status">
            <span className="cand-pending-text">만드는 중…</span>
          </div>
        ) : (
          <div key={cell.id} className="cand-cell cand-cell--failed" role="status">
            <span className="cand-failed-text">{cell.reason}</span>
          </div>
        ),
      )}
      {candidates.map((c) => {
        const selected = c.id === selectedId;
        return (
          <div
            key={c.id}
            className={"cand-cell-wrap" + (selected ? " cand-cell-wrap--on" : "")}
          >
            <button
              type="button"
              className={"cand-cell" + (selected ? " cand-cell--on" : "")}
              onClick={() => onSelect(selected ? null : c.id)}
              title={`${c.label} — 눌러 크게 본다`}
            >
              <img src={c.dataUrl} alt={c.label} />
              {/* 시드 배지 ('한 장 생성' 카드 AC #1) — 후보별 실제 생성 시드.
                  시트 배치 후보처럼 시드를 모르는 후보는 배지가 없다. */}
              {seedBadge(c.seed) !== null && (
                <span className="cand-seed">{seedBadge(c.seed)}</span>
              )}
            </button>
            {/* 호버 액션 — 크게 보기(선택)·이 시드로 다시·버리기(세션 제외). */}
            <div className="cand-actions">
              {(() => {
                const seed = c.seed; // const — 클로저 안에서도 좁히기가 유지된다
                return onReuseSeed != null && seed !== null ? (
                  <button
                    type="button"
                    className="cand-action"
                    onClick={() => onReuseSeed(seed)}
                  title={`시드 ${seed} 를 폼에 대입하고 미세 변형으로 고정한다`}
                >
                  이 시드로 다시
                </button>
                ) : null;
              })()}
              <button
                type="button"
                className="cand-action cand-action--discard"
                onClick={() => onDiscard(c.id)}
                title="이 후보만 목록에서 제외한다 — 파일은 없고 승인 경로는 그대로다"
              >
                버리기
              </button>
            </div>
          </div>
        );
      })}
    </div>
  );
}
