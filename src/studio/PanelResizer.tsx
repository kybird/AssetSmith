import { useRef, useState } from "react";

type Props = {
  /** x = 세로 경계(좌우 폭 조절), y = 가로 경계(하단 높이 조절) */
  axis: "x" | "y";
  /** 드래그 동안 포인터 이동량(px)을 전달한다 — 클램프는 부모가 한다. */
  onDelta: (delta: number) => void;
  /** 드래그 시작·끝을 알린다 — 시각 상태용. */
  onDraggingChange?: (dragging: boolean) => void;
};

/// 패널 경계 리사이저 — pointer capture로 잡고 pointerup·capturelost에서
/// 반드시 해제한다. 드래그 중 텍스트 선택을 막는다.
export function PanelResizer({ axis, onDelta, onDraggingChange }: Props) {
  const [dragging, setDragging] = useState(false);
  const last = useRef(0);

  function down(e: React.PointerEvent<HTMLDivElement>) {
    e.preventDefault();
    e.currentTarget.setPointerCapture(e.pointerId);
    last.current = axis === "x" ? e.clientX : e.clientY;
    setDragging(true);
    onDraggingChange?.(true);
    document.body.classList.add("resizer-active"); // 드래그 중 텍스트 선택 방지
  }

  function move(e: React.PointerEvent<HTMLDivElement>) {
    if (!dragging) return;
    const cur = axis === "x" ? e.clientX : e.clientY;
    const delta = cur - last.current;
    last.current = cur;
    if (delta !== 0) onDelta(delta);
  }

  function release(e: React.PointerEvent<HTMLDivElement>) {
    if (!dragging) return;
    if (e.currentTarget.hasPointerCapture(e.pointerId)) {
      e.currentTarget.releasePointerCapture(e.pointerId);
    }
    setDragging(false);
    onDraggingChange?.(false);
    document.body.classList.remove("resizer-active");
  }

  return (
    <div
      className={`resizer resizer-${axis}${dragging ? " resizer-dragging" : ""}`}
      onPointerDown={down}
      onPointerMove={move}
      onPointerUp={release}
      onLostPointerCapture={release}
    />
  );
}
