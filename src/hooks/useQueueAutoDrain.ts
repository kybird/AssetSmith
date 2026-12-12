import { invoke } from "@tauri-apps/api/core";
import { useCallback } from "react";
import { useLocalStorage } from "./useLocalStorage";

/// 큐 자동 드레인 — 제출 성공 뒤 queue_drain을 자동 호출한다(기본 켜짐·
/// localStorage 지속 토글). 수동 드레인 버튼은 별도로 유지된다.
export function useQueueAutoDrain() {
  const [enabled, setEnabled] = useLocalStorage("queue.autoDrain", true);

  const drain = useCallback(async (): Promise<{
    done: number;
    failed: number;
  }> => {
    return await invoke<{ done: number; failed: number }>("queue_drain", {
      gpuCount: null,
    });
  }, []);

  return { enabled, setEnabled, drain };
}
