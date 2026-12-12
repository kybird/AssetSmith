import { useState } from "react";
import { invoke } from "@tauri-apps/api/core";
import {
  GenerationSettingsForm,
  useGenerationSettings,
} from "../components/GenerationSettings";
import { useQueueAutoDrain } from "../hooks/useQueueAutoDrain";
import type { ComfyStatus, GpuInfo, RuntimeInfo } from "../wire";

type Props = {
  reachable: boolean;
  status: ComfyStatus | null;
  gpus: GpuInfo[];
  runtime: RuntimeInfo | null;
  refresh: () => Promise<void>;
};

export default function SettingsScreen({ reachable, status, gpus, runtime, refresh }: Props) {
  const [busy, setBusy] = useState(false);
  const [message, setMessage] = useState<string | null>(null);
  const [genSettings, setGenSettings] = useGenerationSettings();
  const { enabled: autoDrain, setEnabled: setAutoDrain } = useQueueAutoDrain();
  const device = status?.system_stats?.devices?.[0];
  const vramGb = device ? (device.vram_total / 1024 ** 3).toFixed(1) : null;

  async function onStart() {
    setBusy(true);
    setMessage(null);
    try {
      const s = await invoke<ComfyStatus>("comfy_start");
      setMessage(s.spawned_by_app ? "ComfyUI 기동 완료" : "이미 실행 중인 인스턴스에 연결됨");
      await refresh();
    } catch (e) {
      setMessage(`기동 실패: ${e}`);
    } finally {
      setBusy(false);
    }
  }

  async function onStop() {
    setBusy(true);
    setMessage(null);
    try {
      setMessage(await invoke<string>("comfy_stop"));
    } catch (e) {
      setMessage(`정지 실패: ${e}`);
    } finally {
      setBusy(false);
      await refresh();
    }
  }

  return (
    <>
      <section className="card">
        <div className="card-title">생성 설정 (localStorage 지속)</div>
        <GenerationSettingsForm settings={genSettings} onChange={setGenSettings} />
        <label className="field small">
          <span>
            <input
              type="checkbox"
              checked={autoDrain}
              onChange={(e) => setAutoDrain(e.currentTarget.checked)}
            />{" "}
            큐 제출 뒤 자동 실행
          </span>
        </label>
      </section>
      <section className="card">
        <div className="card-title">ComfyUI 런타임</div>
        <div className="actions">
          <button onClick={onStart} disabled={busy || reachable}>
            기동
          </button>
          <button onClick={onStop} disabled={busy || !status?.spawned_by_app}>
            정지
          </button>
        </div>
        {runtime && (
          <dl className="kv">
            <dt>런타임 루트</dt>
            <dd className={runtime.python_exists && runtime.main_py_exists ? "" : "bad"}>
              {runtime.root}
              {runtime.python_exists && runtime.main_py_exists
                ? ""
                : " — 실행 파일/main.py 없음"}
            </dd>
            <dt>SageAttention</dt>
            <dd>{runtime.use_sage_attention ? "켜짐" : "꺼짐"}</dd>
            {status?.system_stats?.system?.comfyui_version && (
              <>
                <dt>ComfyUI 버전</dt>
                <dd>{status.system_stats.system.comfyui_version}</dd>
              </>
            )}
            {device && (
              <>
                <dt>연산 장치</dt>
                <dd>
                  {device.name} · {vramGb}GB
                </dd>
              </>
            )}
          </dl>
        )}

      </section>

      <section className="card">
        <div className="card-title">GPU</div>
        <div className="chips">
          {gpus.length === 0 && <span className="muted">nvidia-smi 감지 결과 없음</span>}
          {gpus.map((g) => (
            <span key={g.index} className="chip">
              {g.name} · {g.vram_mb}MB
            </span>
          ))}
        </div>
      </section>
      {message && <p className="message">{message}</p>}
    </>
  );
}
