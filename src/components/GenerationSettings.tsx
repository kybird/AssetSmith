import { useLocalStorage } from "../hooks/useLocalStorage";
import { METHODS } from "../catalog/methods";

export type Dims = { width: number; height: number };

export type GenerationSettings = {
  prompt: string;
  negative: string;
  /** 방법별 덮어쓴 해상도 — 없는 방법은 카탈로그 defaultDims를 따른다.
   *  (설정 화면이 카탈로그 기본값을 보여주고 덮어쓰게 하는 계약) */
  dimsOverride: Record<string, Dims>;
};

const DEFAULTS: GenerationSettings = {
  prompt: "a red potion bottle, game item icon, crisp pixel art",
  negative: "blurry, low quality",
  dimsOverride: {},
};

/// 설정의 덮어쓰기가 있으면 그 값, 없으면 카탈로그 기본값.
export function dimsFor(
  settings: GenerationSettings,
  methodId: string,
  catalogDefault: Dims | null,
): Dims | null {
  return settings.dimsOverride[methodId] ?? catalogDefault;
}

/// 생성 프리셋 지속 훅 — 폭·높이·기본 프롬프트를 localStorage에 저장한다.
/// TEMPLATE_DIMS 상수(코드 고정 기본값)를 대체하는 설정 지속 계층.
export function useGenerationSettings(): [
  GenerationSettings,
  (patch: Partial<GenerationSettings>) => void,
] {
  const [settings, setSettingsRaw] = useLocalStorage<GenerationSettings>(
    "settings.generate",
    DEFAULTS,
  );
  const set = (patch: Partial<GenerationSettings>) => {
    setSettingsRaw({ ...settings, ...patch });
  };
  return [settings, set];
}

type Props = {
  settings: GenerationSettings;
  onChange: (patch: Partial<GenerationSettings>) => void;
};

/// 생성 프리셋 편집 폼 부품 — 폭·높이·기본 프롬프트·네거티브 편집을
/// localStorage에 지속한다. 화면 구조와 무관하게 재사용 가능한 부품 단위
/// (계획 §4.6-6 최소판).
export function GenerationSettingsForm({ settings, onChange }: Props) {
  return (
    <>
      <label className="field">
        <span>기본 프롬프트</span>
        <input
          value={settings.prompt}
          onChange={(e) => onChange({ prompt: e.currentTarget.value })}
        />
      </label>
      <label className="field">
        <span>기본 네거티브</span>
        <input
          value={settings.negative}
          onChange={(e) => onChange({ negative: e.currentTarget.value })}
        />
      </label>
      <div style={{ marginTop: 8 }}>
        <div style={{ fontWeight: 700, marginBottom: 4 }}>
          방법별 기본 해상도 — 카탈로그 기본값 위에 덮어쓴다
        </div>
        <table style={{ borderCollapse: "collapse", width: "100%" }}>
          <tbody>
            {METHODS.map((m) => {
              if (m.defaultDims === null) return null;
              const override = settings.dimsOverride[m.id];
              const shown = override ?? m.defaultDims;
              const cell = (key: "width" | "height") => (
                <input
                  value={shown[key]}
                  onChange={(e) => {
                    const n = Number(e.currentTarget.value);
                    if (!Number.isFinite(n) || n <= 0) return;
                    onChange({
                      dimsOverride: {
                        ...settings.dimsOverride,
                        [m.id]: { ...shown, [key]: Math.round(n) },
                      },
                    });
                  }}
                  style={{ width: 64 }}
                />
              );
              return (
                <tr key={m.id}>
                  <td style={{ padding: "3px 8px 3px 0" }}>{m.summary}</td>
                  <td style={{ padding: "3px 8px" }} className="muted">
                    기본 {m.defaultDims.width}×{m.defaultDims.height}
                  </td>
                  <td style={{ padding: "3px 8px" }}>
                    {cell("width")} × {cell("height")}
                    {override && (
                      <button
                        type="button"
                        onClick={() => {
                          const next = { ...settings.dimsOverride };
                          delete next[m.id];
                          onChange({ dimsOverride: next });
                        }}
                        style={{ marginLeft: 6 }}
                      >
                        기본값으로
                      </button>
                    )}
                  </td>
                </tr>
              );
            })}
          </tbody>
        </table>
      </div>
    </>
  );
}
