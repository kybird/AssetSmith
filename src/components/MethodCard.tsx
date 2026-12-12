import { methodsForScreen, type Method } from "../catalog/methods";

type CardProps = {
  method: Method;
  selected: boolean;
  onSelect: (id: string) => void;
};

/// 방법 카드 — 예시 이미지·이름·한 줄 요약·잘하는 것/한계·필요한 것.
/// 설계 §5: 고른 것이 무엇을 하는지 설명 없이도 알게 한다.
export function MethodCard({ method, selected, onSelect }: CardProps) {
  return (
    <button
      type="button"
      className={`card method-card${selected ? " method-selected" : ""}`}
      onClick={() => onSelect(method.id)}
      style={{ textAlign: "left", cursor: "pointer" }}
    >
      {method.sample ? (
        <img
          src={method.sample}
          alt={`${method.summary} 예시`}
          style={{ width: "100%", imageRendering: "pixelated" }}
        />
      ) : (
        <div
          style={{
            width: "100%",
            aspectRatio: "4 / 3",
            display: "flex",
            alignItems: "center",
            justifyContent: "center",
            background: "#2a2a2e",
            color: "#999",
          }}
        >
          예시 준비 중
        </div>
      )}
      <div style={{ padding: "6px 8px" }}>
        <div style={{ fontWeight: 700 }}>{method.summary}</div>
        <div className="muted">{method.how}</div>
        <div style={{ marginTop: 6 }}>
          {method.goodFor.map((g) => (
            <div key={g}>■ {g}</div>
          ))}
          {method.limits.map((l) => (
            <div key={l} className="muted">
              □ {l}
            </div>
          ))}
        </div>
        <div className="muted" style={{ marginTop: 6 }}>
          필요한 것: {method.needs}
        </div>
      </div>
    </button>
  );
}

type RowProps = {
  screen: Method["screen"];
  selected: string | null;
  onSelect: (id: string) => void;
  /** 특정 단계만 보여야 할 때 (예: 캐릭터 ③ 걷기) */
  stepFilter?: string;
};

/// 화면 위에 방법 카드를 나열하는 행 (설계 §5 — 각 화면 위에 나열).
export function MethodsRow({ screen, selected, onSelect, stepFilter }: RowProps) {
  const methods = methodsForScreen(screen).filter(
    (m) => !stepFilter || m.step === stepFilter,
  );
  return (
    <div
      style={{
        display: "grid",
        gridTemplateColumns: `repeat(${methods.length}, minmax(200px, 1fr))`,
        gap: 10,
      }}
    >
      {methods.map((m) => (
        <MethodCard
          key={m.id}
          method={m}
          selected={selected === m.id}
          onSelect={onSelect}
        />
      ))}
    </div>
  );
}
