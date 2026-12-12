import { useState } from "react";

/// localStorage 지속 상태 훅 — 설정 화면·프리셋 (계획 §4.6-6 최소판).
/// JSON 직렬화로 저장·복원하며, 저장소 접근 실패(사생활 보호 모드 등)는
/// 메모리 상태로만 폴백한다(조용한 폴백 — 설정은 필수 기능이 아니다).
export function useLocalStorage<T>(
  key: string,
  initial: T,
): [T, (v: T) => void] {
  const [value, setValue] = useState<T>(() => {
    try {
      const raw = localStorage.getItem(key);
      return raw !== null ? (JSON.parse(raw) as T) : initial;
    } catch {
      return initial;
    }
  });
  const set = (v: T) => {
    setValue(v);
    try {
      localStorage.setItem(key, JSON.stringify(v));
    } catch {
      // 저장 실패는 메모리 상태로만 유지 — 화면 동작은 계속된다.
    }
  };
  return [value, set];
}
