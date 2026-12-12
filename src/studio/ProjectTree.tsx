// 프로젝트 트리 — 캐릭터 목록 → 동작 목록 (결합 카드).
// 캐릭터 데이터(projectStore)와 결합 컨테이너(CharacterStudio)의 상태 표시
// 캐시(파일 존재)를 쓴다. 상태: 없음 ○ · 만듦 ◐ · 승인 ✓ · 파일 없음.
// '준비 중' 다섯 동작은 흐리게 — 누르면 한 줄 안내만 한다.
// 다른 종류(아이콘·타일·텍스처·VFX)는 이전과 같은 종류 행 — 그 화면으로 전환.

import { useState } from "react";
import { CLIP_CATALOG, clipLabel, useProjectStore, type ClipId } from "../state/projectStore";
import { useStudio } from "./CharacterStudio";
import { approvedCount, READY_COUNT, treeClipStatus, TREE_STATUS_LABEL } from "./studioLogic";
import type { ScreenId } from "../state/uiStore";

type Props = {
  onScreen: (s: ScreenId) => void;
  screen: ScreenId;
};

const KIND_ROWS: { id: ScreenId; label: string; note: string }[] = [
  { id: "icons", label: "아이콘", note: "단일 · 목록 배치" },
  { id: "tiles", label: "타일", note: "이어지는 타일셋" },
  { id: "textures", label: "텍스처", note: "반복 질감" },
  { id: "vfx", label: "VFX", note: "불 · 연기 · 물" },
];

function StatusMark({ status }: { status: ReturnType<typeof treeClipStatus> }) {
  if (status === "missing") return <span className="tree-status tree-status--missing">파일 없음</span>;
  if (status === "approved") return <span className="tree-status tree-status--ok">✓</span>;
  if (status === "generated") return <span className="tree-status tree-status--gen">◐</span>;
  return <span className="tree-status tree-status--none" title={TREE_STATUS_LABEL.none}>○</span>;
}

export function ProjectTree({ onScreen, screen }: Props) {
  const s = useStudio();
  const characters = useProjectStore((st) => st.characters);
  const [openId, setOpenId] = useState<string | null>(null);
  const [adding, setAdding] = useState(false);
  const [name, setName] = useState("");
  const [hint, setHint] = useState<string | null>(null);

  const submitAdd = () => {
    const n = name.trim();
    if (n === "") {
      setHint("캐릭터 이름을 먼저 쓴다.");
      return;
    }
    s.addCharacter(n);
    setName("");
    setAdding(false);
    setHint(null);
  };

  const onClipClick = (characterId: string, id: ClipId, ready: boolean) => {
    if (!ready) {
      setHint(`'${clipLabel(id)}' — 아직 이 동작은 만들 수 없습니다`);
      return;
    }
    setHint(null);
    s.selectCharacter(characterId);
    s.selectClip(id);
    if (screen !== "character") onScreen("character"); // 다른 종류 화면에서 골랐다 — 캐릭터 화면으로
  };

  return (
    <div className="tree">
      <div className="tree-group">캐릭터</div>
      {characters.length === 0 && (
        <p className="muted tree-hint">캐릭터가 없다 — 아래에서 추가한다.</p>
      )}
      {characters.map((c) => {
        const open = openId === c.id;
        return (
          <div key={c.id}>
            <div className="tree-char-line">
              <button
                type="button"
                className={c.id === s.character?.id ? "tree-char tree-char--on" : "tree-char"}
                onClick={() => {
                  setOpenId(open ? null : c.id);
                  s.selectCharacter(c.id);
                }}
                title={c.prompt !== "" ? c.prompt : undefined}
              >
                <span className="tree-caret">{open ? "▾" : "▸"}</span>
                <span className="tree-label">{c.name || "(이름 없음)"}</span>
              </button>
              <span className="tree-note">
                승인 {approvedCount(c)}/{READY_COUNT}
              </span>
            </div>
            {open && (
              <div className="tree-clips">
                {CLIP_CATALOG.map((info) => {
                  const clip = c.clips[info.id];
                  const status = clip ? treeClipStatus(clip, s.verifiedExists) : "none";
                  return (
                    <button
                      key={info.id}
                      type="button"
                      className={
                        "tree-clip" +
                        (info.ready ? "" : " tree-clip--dim") +
                        (info.ready && c.id === s.character?.id && info.id === s.clipId ? " tree-clip--on" : "")
                      }
                      onClick={() => onClipClick(c.id, info.id, info.ready)}
                      title={TREE_STATUS_LABEL[status]}
                    >
                      <StatusMark status={status} />
                      <span className="tree-label">{info.label}</span>
                    </button>
                  );
                })}
              </div>
            )}
          </div>
        );
      })}
      {adding ? (
        <div className="tree-add-form">
          <input
            className="mini-input"
            value={name}
            onChange={(e) => setName(e.currentTarget.value)}
            placeholder="캐릭터 이름"
            autoFocus
            onKeyDown={(e) => {
              if (e.key === "Enter") submitAdd();
              if (e.key === "Escape") setAdding(false);
            }}
          />
          <button type="button" onClick={submitAdd}>
            추가
          </button>
          <button type="button" onClick={() => setAdding(false)}>
            취소
          </button>
        </div>
      ) : (
        <button type="button" className="tree-char tree-add-btn" onClick={() => setAdding(true)}>
          + 캐릭터 추가
        </button>
      )}
      {hint && <p className="muted tree-hint">{hint}</p>}

      <div className="tree-group">다른 종류</div>
      {KIND_ROWS.map((k) => (
        <button key={k.id} type="button" className="tree-row" onClick={() => onScreen(k.id)}>
          <span className="tree-label">{k.label}</span>
          <span className="tree-note">{k.note}</span>
        </button>
      ))}
    </div>
  );
}
