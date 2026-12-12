import { useLocalStorage } from "../hooks/useLocalStorage";

export type GenerationSettings = {
  width: number;
  height: number;
  prompt: string;
  negative: string;
};

const DEFAULTS: GenerationSettings = {
  width: 1024,
  height: 1024,
  prompt: "a red potion bottle, game item icon, crisp pixel art",
  negative: "blurry, low quality",
};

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
  const num = (v: string, fallback: number) => {
    const n = Number(v);
    return Number.isFinite(n) && n > 0 ? Math.round(n) : fallback;
  };
  return (
    <>
      <div style={{ display: "flex", gap: 6, flexWrap: "wrap" }}>
        <label className="field small">
          <span>기본 폭 (px)</span>
          <input
            value={settings.width}
            onChange={(e) => onChange({ width: num(e.currentTarget.value, settings.width) })}
            disabled={false}
          />
        </label>
        <label className="field small">
          <span>기본 높이 (px)</span>
          <input
            value={settings.height}
            onChange={(e) => onChange({ height: num(e.currentTarget.value, settings.height) })}
            disabled={false}
          />
        </label>
      </div>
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
    </>
  );
}
