/// 판정 사람 말 요약 + [자세히 ▸] 원문 (설계 §9 — 영문 상태·수치는 자세히 안에만).
/// 캐릭터 화면에서 만든 부품 — 타일·텍스처·VFX가 재사용한다.
import { useState } from "react";

export function VerdictSummary({ human, detail }: { human: string; detail: string }) {
  const [open, setOpen] = useState(false);
  return (
    <div>
      <p className="message">{human}</p>
      <button type="button" onClick={() => setOpen((o) => !o)}>
        {open ? "자세히 ▾" : "자세히 ▸"}
      </button>
      {open && <pre className="muted">{detail}</pre>}
    </div>
  );
}
