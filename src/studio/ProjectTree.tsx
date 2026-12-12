import type { ScreenId } from "../state/uiStore";

type Props = {
  onScreen: (s: ScreenId) => void;
};

const KIND_ROWS: { id: ScreenId; label: string; note: string }[] = [
  { id: "character", label: "캐릭터", note: "기본 한 장 · 방향 · 걷기" },
  { id: "icons", label: "아이콘", note: "단일 · 목록 배치" },
  { id: "tiles", label: "타일", note: "이어지는 타일셋" },
  { id: "textures", label: "텍스처", note: "반복 질감" },
  { id: "vfx", label: "VFX", note: "불 · 연기 · 물" },
];

/// 프로젝트 탭 — 초판은 종류 목록만. 트리 본체(캐릭터 데이터)는 결합 카드.
export function ProjectTree({ onScreen }: Props) {
  return (
    <div className="tree">
      {KIND_ROWS.map((k) => (
        <button
          key={k.id}
          type="button"
          className="tree-row"
          onClick={() => onScreen(k.id)}
        >
          <span className="tree-label">{k.label}</span>
          <span className="tree-note">{k.note}</span>
        </button>
      ))}
      <p className="muted tree-hint">항목을 누르면 중앙 화면이 바뀐다.</p>
    </div>
  );
}
