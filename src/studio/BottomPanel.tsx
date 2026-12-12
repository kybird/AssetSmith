
export type BottomTab = "timeline" | "console" | "export";

type Props = {
  height: number;
  tab: BottomTab;
  onTab: (t: BottomTab) => void;
};

const TABS: { id: BottomTab; label: string }[] = [
  { id: "timeline", label: "타임라인" },
  { id: "console", label: "콘솔" },
  { id: "export", label: "내보내기" },
];

const TAB_PLACEHOLDER: Record<BottomTab, string> = {
  timeline: "재생 부품이 연결되면 프레임 타임라인이 여기에 표시된다.",
  console: "생성·게이트 로그가 여기에 흐른다.",
  export: "승인한 결과를 Unity 폴더로 내보내는 자리다 (다음 단계에서 채워진다).",
};

/// 하단 패널 — 타임라인·콘솔·내보내기 탭 틀만. 내용은 결합 카드에서 채운다.
export function BottomPanel({ height, tab, onTab }: Props) {
  return (
    <div className="bottom-panel" style={{ height }}>
      <div className="panel-tabs">
        {TABS.map((t) => (
          <button
            key={t.id}
            type="button"
            className={`panel-tab${tab === t.id ? " panel-tab-active" : ""}`}
            onClick={() => onTab(t.id)}
          >
            {t.label}
          </button>
        ))}
      </div>
      <div className="bottom-body">
        <p className="muted bottom-hint">{TAB_PLACEHOLDER[tab]}</p>
      </div>
    </div>
  );
}
