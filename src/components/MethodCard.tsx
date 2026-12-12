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
    >
      {method.sample ? (
        <img src={method.sample} alt={`${method.summary} 예시`} className="method-sample" />
      ) : (
        <div className="method-sample method-sample-empty">예시 준비 중</div>
      )}
      <div className="method-body">
        <div className="method-name">{method.summary}</div>
        <div className="muted">{method.how}</div>
        <div>
          {method.goodFor.map((g) => (
            <div key={g}>■ {g}</div>
          ))}
          {method.limits.map((l) => (
            <div key={l} className="muted">
              □ {l}
            </div>
          ))}
        </div>
        <div className="muted">필요한 것: {method.needs}</div>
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
    <div className={`method-grid method-${methods.length}`}>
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
