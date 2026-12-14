// 보존함 그리드 ('보존함 화면 — 하단 탭·크게 보기·참고 그림 대입' 카드).
//
// 보존 정책(승인본만 파일) 이후 작업 폴더는 승인 이력이다 — list_saved_images
// invoke(dc73fb3)로 열거한 저장 그림을 최신순 그리드로 보여 주고, 종류 필터 칩,
// 썸네일 클릭(크게 보기 — setBigView 재사용), '참고 그림으로 넣기'(열려 있는
// 인스펙터 입력의 referencePath 대입)를 제공한다.
//
// 계약:
// - 썸네일은 image_preview invoke maxEdge 128 소형 — 다수 로드 성능(카드 Notes).
// - 그리드는 가상화 없이 상한(VAULT_UI_CAP = 100개)까지만 렌더한다.
// - 큰 보기는 bigView 재사용 — 세션 전용(저장 복원 X, '크게 보기' 카드 계약).
// - list_saved_images invoke 계약(최신순·500 상한·빈 목록) 불변.

import { useEffect, useMemo, useState } from "react";
import { invoke } from "@tauri-apps/api/core";
import { ImagePreview } from "../components/ImagePreview";
import type { SavedImageEntry } from "../wire";
import { firstLine, filterVaultByKind, humanBytes, VAULT_KINDS, vaultKindLabel, formatClock } from "./studioLogic";

const VAULT_UI_CAP = 100;

type Props = {
  /// 썸네일 클릭 — 부모가 bigView('큰 보기 — <라벨>')로 남긴다(AC #2).
  onBigView: (label: string, path: string) => void;
  /// '참고 그림으로 넣기' — 열려 있는 인스펙터 입력의 referencePath 대입(AC #3).
  onUseReference: (path: string) => void;
  /// 열려 있는 입력 유무 — 캐릭터 화면이면 참(아니면 단추 비활성+힌트).
  canUseReference: boolean;
};

export function VaultList({ onBigView, onUseReference, canUseReference }: Props) {
  const [entries, setEntries] = useState<SavedImageEntry[] | null>(null);
  const [error, setError] = useState<string | null>(null);
  const [kindFilter, setKindFilter] = useState<string>("all");
  const [selectedPath, setSelectedPath] = useState<string | null>(null);

  useEffect(() => {
    let live = true;
    invoke<SavedImageEntry[]>("list_saved_images")
      .then((list) => {
        if (live) setEntries(list);
      })
      .catch((e) => {
        if (live) setError(firstLine(String(e)));
      });
    return () => {
      live = false;
    };
  }, []);

  const list = entries ?? [];
  const filtered = useMemo(
    () => filterVaultByKind(list, kindFilter).slice(0, VAULT_UI_CAP),
    [list, kindFilter],
  );
  const kinds = useMemo(() => {
    const seen = new Set(list.map((e) => e.kind));
    return VAULT_KINDS.filter((k) => seen.has(k.id));
  }, [list]);

  const selected = filtered.find((e) => e.path === selectedPath) ?? null;

  return (
    <div className="vault-wrap">
      {error !== null ? (
        <p className="muted bottom-hint" role="alert">
          보존함을 읽을 수 없다 — {error}
        </p>
      ) : entries === null ? (
        <p className="muted bottom-hint">보존함을 읽는 중…</p>
      ) : list.length === 0 ? (
        <p className="muted bottom-hint">
          보존함이 비어 있다 — 만들기를 확정하면 승인본이 여기에 쌓인다.
        </p>
      ) : (
        <>
          {/* --- 종류 필터 칩 (AC #1) --- */}
          <div className="vault-chips" role="group" aria-label="종류 필터">
            <button
              type="button"
              className={"vault-chip" + (kindFilter === "all" ? " vault-chip--on" : "")}
              onClick={() => setKindFilter("all")}
            >
              전체 {list.length}
            </button>
            {kinds.map((k) => (
              <button
                key={k.id}
                type="button"
                className={"vault-chip" + (kindFilter === k.id ? " vault-chip--on" : "")}
                onClick={() => setKindFilter(k.id)}
              >
                {k.label} {list.filter((e) => e.kind === k.id).length}
              </button>
            ))}
          </div>

          {/* --- 그리드 — 최신순(rust 정렬) — 썸네일 클릭이 크게 보기다 --- */}
          <div className="vault-grid" role="list" aria-label="보존함 그림">
            {filtered.map((e) => (
              <button
                key={e.path}
                type="button"
                role="listitem"
                className={
                  "vault-thumb" + (selectedPath === e.path ? " vault-thumb--on" : "")
                }
                onClick={() => {
                  setSelectedPath(e.path);
                  onBigView(`보존함 — ${vaultKindLabel(e.kind)} · ${e.label}`, e.path);
                }}
                title={`${e.label} — 눌러 크게 본다`}
              >
                <ImagePreview path={e.path} maxEdge={128} alt={e.label} />
                <span className="vault-thumb-kind">{vaultKindLabel(e.kind)}</span>
                <span className="vault-thumb-label">{e.label}</span>
                <span className="vault-thumb-meta">
                  {humanBytes(e.size)} · {formatClock(e.mtime_ms)}
                </span>
              </button>
            ))}
          </div>

          {/* --- 선택 후보 행동 — 참고 그림으로 넣기 (AC #3) --- */}
          <div className="vault-actions">
            {selected ? (
              <>
                <button
                  type="button"
                  className="vault-use-btn"
                  disabled={!canUseReference}
                  onClick={() => onUseReference(selected.path)}
                  title={`이 그림 경로를 인스펙터 참고 입력에 대입한다 — ${selected.path}`}
                >
                  '참고 그림으로 넣기' — {selected.label}
                </button>
                {!canUseReference && (
                  <p className="muted">캐릭터 화면에서 만들기를 열면 참고 그림으로 넣을 수 있다.</p>
                )}
              </>
            ) : (
              <p className="muted">그림을 눌러 크게 보고 — '참고 그림으로 넣기'를 쓴다.</p>
            )}
          </div>
        </>
      )}
    </div>
  );
}
