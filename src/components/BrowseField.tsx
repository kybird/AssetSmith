import { open } from "@tauri-apps/plugin-dialog";

type Props = {
  label: string;
  value: string;
  onChange: (v: string) => void;
  placeholder?: string;
  /** true면 폴더 선택, false(기본)면 파일 선택 */
  directory?: boolean;
  filters?: { name: string; extensions: string[] }[];
  disabled?: boolean;
  small?: boolean;
};

/// 경로 입력 + 파일/폴더 선택 버튼 (tauri-plugin-dialog).
/// 텍스트 입력은 유지(붙여넣기 허용), 대화상자 취소(null) 시 기존 값 유지.
export function BrowseField({
  label,
  value,
  onChange,
  placeholder,
  directory = false,
  filters,
  disabled,
  small,
}: Props) {
  async function browse() {
    const picked = await open({
      directory,
      multiple: false,
      filters: directory ? undefined : filters,
    });
    if (typeof picked === "string") {
      onChange(picked);
    }
  }
  return (
    <label className={`field${small ? " small" : ""}`}>
      <span>{label}</span>
      <div style={{ display: "flex", gap: 6 }}>
        <input
          value={value}
          onChange={(e) => onChange(e.currentTarget.value)}
          placeholder={placeholder}
          disabled={disabled}
          style={{ flex: 1, minWidth: 0 }}
        />
        <button type="button" onClick={browse} disabled={disabled}>
          {directory ? "폴더…" : "파일…"}
        </button>
      </div>
    </label>
  );
}
