// 프로젝트 트리 — 캐릭터 목록 → 동작 목록 + 종류별 항목 (결합 카드 → 종류 패널화 카드).
// 캐릭터 데이터(projectStore)와 결합 컨테이너(CharacterStudio)의 상태 표시
// 캐시(파일 존재)를 쓴다. 상태: 없음 ○ · 만듦 ◐ · 승인 ✓ · 파일 없음.
// '준비 중' 다섯 동작은 흐리게 — 누르면 한 줄 안내만 한다.
//
// 트리 항목 관리(종류 패널화 보강): 캐릭터 줄에서 이름 바꾸기·지우기 — 액션은
// projectStore 의 renameCharacter·removeCharacter(이미 있던 것). 종류 항목도
// 같은 방식으로 지운다(removeKindItem). 지우기는 확인 한 번 — 되돌릴 수 없고
// 승인본·시트 파일은 작업 폴더에 남는다(kindsLogic.REMOVE_CONFIRM_MESSAGE).

import { useRef, useState, type ChangeEvent } from "react";
import { CLIP_CATALOG, clipLabel, clipSlot, needsRemake, useProjectStore, type ClipSlotId } from "../state/projectStore";
import { DEFAULT_INSPECTOR_TARGET, isBigViewSlot, useInspectorStore } from "../state/inspectorStore";
import {
  applyImportedSave,
  buildProjectFile,
  downloadTextFile,
  parseImportedFile,
  projectFileName,
} from "../state/projectIo";
import { useStudio } from "./CharacterStudio";
import { useKindStudio } from "./kinds/KindStudio";
import { KindLibrarySearch } from "./kinds/KindLibrary";
import { kindLabel, REMOVE_CONFIRM_MESSAGE } from "./kinds/kindsLogic";
import { approvedCount, READY_COUNT, treeClipStatus, treeShowsClip, TREE_STATUS_LABEL } from "./studioLogic";
import type { ScreenId } from "../state/uiStore";

type Props = {
  onScreen: (s: ScreenId) => void;
  screen: ScreenId;
};

/** 종류 그룹 — 트리 펼침 목록. 소재는 항목이 없다(검색). */
const KIND_GROUPS: { kind: "icons" | "tiles" | "textures" | "vfx"; screen: ScreenId; note: string }[] = [
  { kind: "icons", screen: "icons", note: "단일 · 목록 배치" },
  { kind: "tiles", screen: "tiles", note: "이어지는 타일셋" },
  { kind: "textures", screen: "textures", note: "반복 질감" },
  { kind: "vfx", screen: "vfx", note: "불 · 연기 · 물" },
];

function StatusMark({ status }: { status: ReturnType<typeof treeClipStatus> }) {
  if (status === "missing") return <span className="tree-status tree-status--missing">파일 없음</span>;
  if (status === "approved") return <span className="tree-status tree-status--ok">✓</span>;
  if (status === "generated") return <span className="tree-status tree-status--gen">◐</span>;
  return <span className="tree-status tree-status--none" title={TREE_STATUS_LABEL.none}>○</span>;
}

export function ProjectTree({ onScreen, screen }: Props) {
  const s = useStudio();
  const k = useKindStudio();
  const characters = useProjectStore((st) => st.characters);
  const kindItems = useProjectStore((st) => st.kindItems);
  const removeCharacter = useProjectStore((st) => st.removeCharacter);
  const renameCharacter = useProjectStore((st) => st.renameCharacter);
  const removeKindItem = useProjectStore((st) => st.removeKindItem);
  // 인스펙터 대상 — 설정 노드의 '지금 보고 있다' 표시에 쓴다(껍데기 전용 상태).
  const inspectorTarget = useInspectorStore((st) => st.target);
  // 큰 보기 — 이 칸의 후보를 크게 보고 있으면 트리 칸도 강조한다(AC #3).
  const bigView = useInspectorStore((st) => st.bigView);
  const [openId, setOpenId] = useState<string | null>(null);
  const [adding, setAdding] = useState(false);
  const [name, setName] = useState("");
  const [hint, setHint] = useState<string | null>(null);
  // 트리 항목 관리 — 이름 바꾸기·지우기(확인 한 번).
  const [renamingId, setRenamingId] = useState<string | null>(null);
  const [renameText, setRenameText] = useState("");
  const [confirming, setConfirming] = useState<{ type: "char" | "kind"; id: string } | null>(null);
  const [openKinds, setOpenKinds] = useState<Record<string, boolean>>({});
  // 저장소 이식 ('프로젝트 내보내기·불러오기' 카드) — 배포판 exe(tauri.localhost)와
  // 개발용(localhost:1420)은 WebView 저장소가 달라 localStorage 가 통하지 않는다.
  // 프로젝트 데이터를 JSON 파일 하나로 옮긴다(웹 File API — 러스트 0변경).
  const fileInputRef = useRef<HTMLInputElement | null>(null);

  const onExportProject = () => {
    const st = useProjectStore.getState();
    const filename = projectFileName(Date.now());
    downloadTextFile(
      filename,
      buildProjectFile({
        characters: st.characters,
        selectedCharacterId: st.selectedCharacterId,
        selectedClipId: st.selectedClipId,
        kindItems: st.kindItems,
      }),
    );
    setHint(`프로젝트를 내보냈다 — ${filename} (다운로드 저장을 확인한다)`);
  };

  const onImportFile = async (e: ChangeEvent<HTMLInputElement>) => {
    const file = e.target.files?.[0];
    e.target.value = ""; // 같은 파일 재선택 허용 — change 가 다시 돌게
    if (!file) return;
    const out = parseImportedFile(await file.text());
    if (!out.ok) {
      setHint(out.error); // 사람 말 오류 (AC #3)
      return;
    }
    // 적용 — 프로젝트 데이터만(inspectorStore 선택·큰 보기는 초기화: 카드 지시서).
    useProjectStore.setState(applyImportedSave(out.save));
    useInspectorStore.getState().setTarget(DEFAULT_INSPECTOR_TARGET);
    useInspectorStore.getState().setBigView(null);
    setHint(`프로젝트를 불러왔다 — 캐릭터 ${out.save.characters.length}개 (저장 버전 v${out.save.version} → 현재 스키마로 승격)`);
  };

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

  const startRename = (id: string, current: string) => {
    setConfirming(null);
    setRenamingId(id);
    setRenameText(current);
  };

  const submitRename = () => {
    if (renamingId === null) return;
    const n = renameText.trim();
    if (n !== "") renameCharacter(renamingId, n);
    setRenamingId(null);
  };

  /** 지우기 — 확인 한 번을 거친 뒤 실제로 뺀다. 파일은 작업 폴더에 남는다. */
  const doRemove = () => {
    if (confirming === null) return;
    if (confirming.type === "char") removeCharacter(confirming.id);
    else removeKindItem(confirming.id);
    setConfirming(null);
  };

  const onClipClick = (characterId: string, id: ClipSlotId, ready: boolean) => {
    if (!ready) {
      setHint(`'${clipLabel(id)}' — 아직 이 동작은 만들 수 없습니다`);
      return;
    }
    setHint(null);
    s.selectCharacter(characterId);
    s.selectClip(id); // 동작 선택은 동작 패널 전환까지 같이 간다(inspectorStore 연결)
    if (screen !== "character") onScreen("character"); // 다른 종류 화면에서 골랐다 — 캐릭터 화면으로
  };

  /** 캐릭터·설정(v1) 노드 선택 — 인스펙터를 정의 조작 패널로 바꾼다 (설계 §3).
   *  단추 클릭 = 선택 — 펼침은 캐럿과 분리다(Case 96 오니언 무반응 해소). */
  const onCharacterClick = (characterId: string) => {
    setHint(null);
    s.selectCharacter(characterId);
    useInspectorStore.getState().setTarget({ kind: "definition" });
    if (screen !== "character") onScreen("character");
  };

  const onKindItemClick = (kindScreen: ScreenId, itemId: string) => {
    setHint(null);
    k.selectItem(itemId);
    if (screen !== kindScreen) onScreen(kindScreen); // 다른 화면에서 골랐다 — 그 종류 화면으로
  };

  const toggleKind = (kind: string) => {
    setOpenKinds((m) => ({ ...m, [kind]: !m[kind] }));
  };

  const confirmRow = (type: "char" | "kind", id: string) =>
    confirming !== null && confirming.type === type && confirming.id === id ? (
      <div className="tree-confirm" role="alertdialog" aria-label="지우기 확인">
        <span className="tree-confirm-text">{REMOVE_CONFIRM_MESSAGE}</span>
        <span className="tree-confirm-btns">
          <button type="button" className="tree-danger" onClick={doRemove}>
            지운다
          </button>
          <button type="button" onClick={() => setConfirming(null)}>
            아니오
          </button>
        </span>
      </div>
    ) : null;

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
              {renamingId === c.id ? (
                <span className="tree-rename">
                  <input
                    className="mini-input"
                    value={renameText}
                    onChange={(e) => setRenameText(e.currentTarget.value)}
                    autoFocus
                    onKeyDown={(e) => {
                      if (e.key === "Enter") submitRename();
                      if (e.key === "Escape") setRenamingId(null);
                    }}
                    aria-label="캐릭터 이름 바꾸기"
                  />
                  <button type="button" onClick={submitRename}>
                    저장
                  </button>
                  <button type="button" onClick={() => setRenamingId(null)}>
                    취소
                  </button>
                </span>
              ) : (
                <>
                  {/* 펼침은 캐럿으로만 — 단추 클릭은 곧 선택이다 (Case 96 해소) */}
                  <button
                    type="button"
                    className="tree-caret-btn"
                    onClick={() => setOpenId(open ? null : c.id)}
                    aria-label={`${c.name || "(이름 없음)"} ${open ? "접기" : "펼치기"}`}
                  >
                    <span className="tree-caret">{open ? "▾" : "▸"}</span>
                  </button>
                  <button
                    type="button"
                    className={c.id === s.character?.id ? "tree-char tree-char--on" : "tree-char"}
                    onClick={() => onCharacterClick(c.id)}
                    title={c.definition.description !== "" ? c.definition.description : undefined}
                  >
                    <span className="tree-label">{c.name || "(이름 없음)"}</span>
                  </button>
                  <span className="tree-tools">
                    <span className="tree-note">
                      승인 {approvedCount(c)}/{READY_COUNT}
                    </span>
                    <button
                      type="button"
                      className="tree-tool"
                      onClick={() => startRename(c.id, c.name)}
                      aria-label={`${c.name} 이름 바꾸기`}
                      title="이름 바꾸기"
                    >
                      ✎
                    </button>
                    <button
                      type="button"
                      className="tree-tool tree-tool--danger"
                      onClick={() => {
                        setRenamingId(null);
                        setConfirming({ type: "char", id: c.id });
                      }}
                      aria-label={`${c.name} 지우기`}
                      title="지우기"
                    >
                      ✕
                    </button>
                  </span>
                </>
              )}
            </div>
            {confirmRow("char", c.id)}
            {open && (
              <div className="tree-clips">
                {/* 설정(v1) 노드 — 인스펙터 정의 패널로 전환 (설계 §3: 캐릭터 → 설정(v1) → 동작들) */}
                <button
                  type="button"
                  className={
                    "tree-clip tree-settings" +
                    (c.id === s.character?.id && inspectorTarget.kind === "definition" ? " tree-clip--on" : "")
                  }
                  onClick={() => onCharacterClick(c.id)}
                  title={`캐릭터 정의 — 설정 v${c.definition.version}`}
                >
                  <span className="tree-label">설정 v{c.definition.version}</span>
                </button>
                {CLIP_CATALOG.map((info) => {
                  // (정의/파생 분리) 기본·방향은 정의 슬롯 보기(clipSlot)로 읽는다.
                  // ('확정·동작·내보내기' 카드) 동작 칸은 **필요 동작 목록이 정한다**
                  // (treeShowsClip — 체크하지 않은 동작은 칸이 아예 생기지 않는다,
                  // 설계 §1 ④ · 고정 8칸 폐지). 기본·방향은 시트의 칸이므로 항상 나온다.
                  const isClip = info.id !== "base" && info.id !== "directions";
                  if (!treeShowsClip(info.id, c.definition.requiredClips)) {
                    return null;
                  }
                  const clip = clipSlot(c, info.id);
                  const status = clip ? treeClipStatus(clip, s.verifiedExists) : "none";
                  // '다시 만들 필요' — 설정 v2 같은 확정 뒤 옛 승인본(needsRemake).
                  // 기본·방향은 정의 슬롯이라 needsRemake 대상이 아니다(정의가 곧 근원).
                  const remake =
                    clip !== null &&
                    isClip &&
                    needsRemake(clip, c.definition.version);
                  // 큰 보기 중 강조 (AC #3) — 이 칸의 슬롯에서 나온 후보를 크게 보고 있다.
                  const bigViewRow = isBigViewSlot(bigView, info.id) && c.id === s.character?.id;
                  return (
                    <button
                      key={info.id}
                      type="button"
                      className={
                        "tree-clip" +
                        (info.ready ? "" : " tree-clip--dim") +
                        (bigViewRow ? " tree-clip--bigview" : "") +
                        (info.ready &&
                        c.id === s.character?.id &&
                        info.id === s.clipId &&
                        inspectorTarget.kind === "clip"
                          ? " tree-clip--on"
                          : "")
                      }
                      onClick={() => onClipClick(c.id, info.id, info.ready)}
                      title={
                        remake
                          ? `${TREE_STATUS_LABEL[status]} — 설정 v${c.definition.version} 과 달라 다시 만들어야 한다`
                          : TREE_STATUS_LABEL[status]
                      }
                    >
                      <StatusMark status={status} />
                      <span className="tree-label">{info.label}</span>
                      {remake && (
                        <span className="tree-remake" role="status" title={`설정 v${c.definition.version} 이전 승인본 — 다시 만들 필요`}>
                          ↻
                        </span>
                      )}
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
      {/* 저장소 이식 ('프로젝트 내보내기·불러오기' 카드) — 프로젝트 데이터를
          JSON 파일 하나로 옮긴다(배포판 exe ↔ 개발용, WebView 저장소 주소가 달라
          localStorage 는 통하지 않는다). 불러오기는 숨은 파일 입력(웹 File API)을
          연다 — fs 플러그인·러스트 0변경. */}
      <div className="tree-io">
        <button type="button" className="tree-io-btn" onClick={onExportProject}>
          파일로 내보내기
        </button>
        <button
          type="button"
          className="tree-io-btn"
          onClick={() => fileInputRef.current?.click()}
        >
          파일에서 불러오기
        </button>
        <input
          ref={fileInputRef}
          type="file"
          accept=".json,application/json"
          className="tree-io-input"
          onChange={onImportFile}
        />
      </div>
      {hint && <p className="muted tree-hint">{hint}</p>}

      <div className="tree-group">다른 종류</div>
      {KIND_GROUPS.map((g) => {
        const items = kindItems.filter((i) => i.kind === g.kind);
        const open = !!openKinds[g.kind];
        return (
          <div key={g.kind}>
            <div className="tree-char-line">
              <button
                type="button"
                className={k.kindScreen === g.screen && screen === g.screen ? "tree-char tree-char--on" : "tree-char"}
                onClick={() => {
                  toggleKind(g.kind);
                  onScreen(g.screen);
                }}
                title={g.note}
              >
                <span className="tree-caret">{open ? "▾" : "▸"}</span>
                <span className="tree-label">{kindLabel(g.kind)}</span>
              </button>
              <span className="tree-note">{items.length > 0 ? `${items.length}개` : g.note}</span>
            </div>
            {open &&
              (items.length === 0 ? (
                <p className="muted tree-hint">아직 없다 — 오른쪽에서 만든다.</p>
              ) : (
                <div className="tree-clips">
                  {items.map((item) => (
                    <div key={item.id}>
                      <div className="tree-char-line">
                        <button
                          type="button"
                          className={
                            "tree-clip" +
                            (k.selectedItem?.id === item.id && screen === g.screen ? " tree-clip--on" : "")
                          }
                          onClick={() => onKindItemClick(g.screen, item.id)}
                          title={item.note}
                        >
                          <span className="tree-label tree-item-label">{item.name}</span>
                        </button>
                        <button
                          type="button"
                          className="tree-tool tree-tool--danger"
                          onClick={() => setConfirming({ type: "kind", id: item.id })}
                          aria-label={`${item.name} 지우기`}
                          title="지우기"
                        >
                          ✕
                        </button>
                      </div>
                      {confirmRow("kind", item.id)}
                      {/* 아이콘 세트의 항목들 (세트 → 항목 — 설계 §7) */}
                      {item.children.length > 0 && k.selectedItem?.id === item.id && (
                        <div className="tree-clips">
                          {item.children.map((c) => (
                            <span
                              key={c.name}
                              className={c.ok ? "tree-child" : "tree-child tree-child--bad"}
                              title={c.ok ? "성공" : "실패"}
                            >
                              {c.ok ? "○" : "✕"} {c.name}
                            </span>
                          ))}
                        </div>
                      )}
                    </div>
                  ))}
                </div>
              ))}
          </div>
        );
      })}
      <div className="tree-char-line">
        <button
          type="button"
          className={screen === "library" ? "tree-char tree-char--on" : "tree-char"}
          onClick={() => onScreen("library")}
          title="Kenney 소재 검색"
        >
          <span className="tree-caret">▸</span>
          <span className="tree-label">소재</span>
        </button>
        <span className="tree-note">Kenney 검색</span>
      </div>
      {screen === "library" && <KindLibrarySearch />}
    </div>
  );
}
