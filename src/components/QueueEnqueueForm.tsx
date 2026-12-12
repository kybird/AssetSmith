import { useState } from "react";
import {
  buildEnqueueArgs,
  QUEUE_KINDS,
  QUEUE_WIDTHS,
  type QueueEnqueueArgs,
} from "../queueForm";

type Props = {
  disabled?: boolean;
  /** 검증 통과한 등록 인자 — 부모가 queue_enqueue를 호출하고 뒤처리를 한다. */
  onSubmit: (args: QueueEnqueueArgs) => void | Promise<void>;
};

/// 큐 등록 폼 부품 — 이름·종류(icon|noop)·프롬프트·크기·seed_base.
/// queue_item_plan 계약(queueForm.ts)으로만 인자를 조립하며, 빈 이름·빈
/// 프롬프트·프리셋 밖·비정수 seed_base는 등록 전에 거절한다(조용한 빈
/// 문자열 등록 금지). 화면 구조와 무관하게 재사용 가능한 부품 단위.
export function QueueEnqueueForm({ disabled, onSubmit }: Props) {
  const [name, setName] = useState("");
  const [kind, setKind] = useState<string>("icon");
  const [prompt, setPrompt] = useState("");
  const [width, setWidth] = useState<number>(512);
  const [seedBase, setSeedBase] = useState<string>("");
  const [error, setError] = useState<string | null>(null);

  function submit() {
    setError(null);
    const validation = buildEnqueueArgs({
      name,
      kind,
      prompt,
      width,
      seedBase,
    });
    if (!validation.ok) {
      setError(validation.error);
      return;
    }
    void onSubmit(validation.args);
    setName("");
    if (kind === "icon") setPrompt("");
  }

  return (
    <>
      <div style={{ display: "flex", gap: 6, flexWrap: "wrap" }}>
        <label className="field">
          <span>항목 이름</span>
          <input
            value={name}
            onChange={(e) => setName(e.currentTarget.value)}
            placeholder="icon-01"
            disabled={disabled}
          />
        </label>
        <label className="field small">
          <span>종류</span>
          <select
            value={kind}
            onChange={(e) => setKind(e.currentTarget.value)}
            disabled={disabled}
          >
            {QUEUE_KINDS.map((k) => (
              <option key={k} value={k}>
                {k === "icon" ? "icon (실생성)" : "noop (빈 작업)"}
              </option>
            ))}
          </select>
        </label>
        {kind === "icon" && (
          <>
            <label className="field">
              <span>프롬프트</span>
              <input
                value={prompt}
                onChange={(e) => setPrompt(e.currentTarget.value)}
                placeholder="a red potion bottle, game item icon"
                disabled={disabled}
              />
            </label>
            <label className="field small">
              <span>크기</span>
              <select
                value={width}
                onChange={(e) => setWidth(Number(e.currentTarget.value))}
                disabled={disabled}
              >
                {QUEUE_WIDTHS.map((w) => (
                  <option key={w} value={w}>
                    {w}²
                  </option>
                ))}
              </select>
            </label>
            <label className="field small">
              <span>seed_base (빈칸=서버 기본값, 0 유효)</span>
              <input
                value={seedBase}
                onChange={(e) => setSeedBase(e.currentTarget.value)}
                placeholder="비우면 서버 기본값"
                disabled={disabled}
              />
            </label>
          </>
        )}
        <button type="button" onClick={submit} disabled={disabled || !name.trim()}>
          큐 제출
        </button>
      </div>
      {error && <p className="message">제출 거절: {error}</p>}
    </>
  );
}
