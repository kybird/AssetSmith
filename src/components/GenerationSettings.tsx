import { useLocalStorage } from "../hooks/useLocalStorage";
import { METHODS, type Method } from "../catalog/methods";

export type Dims = { width: number; height: number };

export type GenerationSettings = {
  prompt: string;
  negative: string;
  /** 방법별 덮어쓴 해상도 — 없는 방법은 카탈로그 defaultDims 를 따른다.
   *  (설정 화면이 카탈로그 기본값을 보여주고 덮어쓰게 하는 계약) */
  dimsOverride: Record<string, Dims>;
};

const DEFAULTS: GenerationSettings = {
  prompt: "a red potion bottle, game item icon, crisp pixel art",
  negative: "blurry, low quality",
  dimsOverride: {},
};

/// 해상도 덮어쓰기가 생성에 소비되지 않는 방법 — 설정 표에서 편집 칸 대신
/// 고정 안내로 표시한다. 걷기(character-walk): 프레임(셀) 크기는 생성 규격
/// WALK_SHEET.cell=1024 로 파이프라인이 고정한다(walk_generate_hd_sheet 셀
/// 크기 — 덮어쓰기 입력을 줘도 어디도 소비하지 않는다). 카탈로그 defaultDims
/// 가 곧 그 고정값이다(methods.test.ts 계약 시험이 WALK_SHEET.cell 과 고정).
/// 2026-12-14 카드 '설정 표 걷기 해상도 덮어쓰기 행 정리'.
const DIMS_FIXED_METHODS = new Set(["character-walk"]);

/// 이 방법의 해상도는 고정(덮어쓰기 불가)인가 — 설정 표 렌더와 dimsFor 가
/// 같은 판정을 쓴다.
export function isDimsFixed(method: Method): boolean {
  return DIMS_FIXED_METHODS.has(method.id);
}

/// 설정의 덮어쓰기가 있으면 그 값, 없으면 카탈로그 기본값. 고정 방법은
/// 덮어쓰기를 무시한다 — 옛 저장에 남은 무효 덮어쓰기(이제 표에서 편집할 수
/// 없는 값)가 새 소비처가 생길 때 소용없는 값으로 스며드는 일을 막는다.
export function dimsFor(
  settings: GenerationSettings,
  methodId: string,
  catalogDefault: Dims | null,
): Dims | null {
  if (DIMS_FIXED_METHODS.has(methodId)) return catalogDefault;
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
              if (isDimsFixed(m)) {
                // 걷기 — 프레임 크기가 생성 규격에 고정이다. 편집 칸을 주면
                // "덮어쓴 것처럼 보이는데 어디도 소비하지 않는" 거짓 조작이
                // 된다 — 고정 안내만 보인다(값은 카탈로그 defaultDims).
                return (
                  <tr key={m.id}>
                    <td style={{ padding: "3px 8px 3px 0" }}>{m.summary}</td>
                    <td style={{ padding: "3px 8px" }} className="muted">
                      고정 {m.defaultDims.width}×{m.defaultDims.height}
                    </td>
                    <td style={{ padding: "3px 8px" }} className="muted">
                      프레임 크기 고정 — 덮어쓸 수 없다
                    </td>
                  </tr>
                );
              }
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
