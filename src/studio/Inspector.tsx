// 인스펙터 — 선택 기반 껍데기 ('선택 기반 인스펙터 껍데기' 카드, 설계 §3).
//
// **고정 섹션이 없다.** 옛 4섹션 스택(만들기·다시 그리기·결과·내보내기)은 폐기 —
// 선택이 바뀌면 내용이 통째로 바뀐다:
//   트리에서 캐릭터·설정(v1) 노드 → 정의 조작(설명문·규격·팔레트·필요 동작 목록)
//   트리에서 동작 칸 → 그 칸의 생성·승인·내보내기 한 흐름
//   종류 노드 → 자리만(생성 폼 이식은 나중 — 기존 종류 화면 안내)
// 대상 상태는 uiStore 계열(inspectorStore) — projectStore(캐릭터·동작 선택)와 분리.
// Case 95 반면교사: 실행 단추는 입력 바로 아래, 결과는 그 근처에 둔다.
// 생성 invoke 명령 이름·인자는 결합 컨테이너(CharacterStudio)가 소유 — 이 파일은
// 배치만 바꾼다(계약 불변).

import { useEffect, useRef, useState } from "react";
import { useStudio, type StudioApi } from "./CharacterStudio";
import { BrowseField } from "../components/BrowseField";
import { ImagePreview } from "../components/ImagePreview";
import { ProgressBar } from "../components/ProgressBar";
import { VerdictSummary } from "../components/VerdictSummary";
import { dimsFor, useGenerationSettings } from "../components/GenerationSettings";
import { canRunSteps } from "../state/workStore";
import { useUIStore } from "../state/uiStore";
import { useInspectorStore, type InspectorTarget, type SheetCell } from "../state/inspectorStore";
import {
  CLIP_IDS,
  clipLabel,
  clipSlot,
  isApprovedFileMissing,
  needsRemake,
  type AssetKindId,
  type Character,
  type ClipId,
  type ClipSlotId,
  type ViewName,
} from "../state/projectStore";
import { kindLabel } from "./kinds/kindsLogic";
import {
  BASE_DIMS,
  defaultExportCell,
  exportSummary,
  maskIsFresh,
  PROMPT_REQUIRED_MESSAGE,
  promptReady,
  REGEN_STRENGTHS,
  treeClipStatus,
  validExportCellSizes,
  type RegenStrength,
} from "./studioLogic";
import { CandidateGrid } from "./CandidateGrid";
import { sheetTabs, SHEET_VIEW_LABEL } from "./sheetLogic";
import { directionsReady, sheetCellSlot } from "./ideationFlow";
import {
  BATCH_COUNTS,
  identicalBatchWarning,
  seedReuseForm,
  variationLocksSeed,
  type BatchInputs,
  type VariationMode,
} from "./studioLogic";
import { inspectorPanelFor, toggleRequiredClip } from "./inspectorLogic";

type Ins = StudioApi;

/// 연결부 — store 읽기만 한다(선택 대상·결합 상태를 뷰에 꽂는다).
export function Inspector() {
  const s = useStudio();
  const target = useInspectorStore((st) => st.target);
  return <InspectorView s={s} target={target} />;
}

/// 순수 뷰 — 선택 대상에 따라 패널을 통째로 바꾼다(고정 섹션 없음, AC #1).
/// store 읽기가 없어 렌더 전환 테스트(Inspector.test.tsx)가 같은 함수를 props 로
/// 증명한다 — zustand 없이도 '선택 변경 → 렌더 내용 바뀜'을 본다.
export function InspectorView({ s, target }: { s: Ins; target: InspectorTarget }) {
  const panel = inspectorPanelFor(target, s.character, s.clipId);

  if (panel.panel === "empty") {
    return (
      <div className="inspector">
        <p className="muted insp-empty">
          트리에서 캐릭터를 고르거나 '+ 캐릭터 추가'로 시작한다.
        </p>
      </div>
    );
  }
  if (panel.panel === "kinds") return <KindsPanel assetKind={panel.assetKind} />;

  const character = s.character;
  // 패널 계약상 도달하지 않는다(inspectorPanelFor 가 캐릭터 없음을 '비었다'로 푼다) — 방어.
  if (character === null) return null;
  if (panel.panel === "definition") return <DefinitionPanel s={s} character={character} />;
  if (panel.panel === "sheetCell") return <SheetCellPanel s={s} character={character} cell={panel.cell} />;
  return <ClipPanel s={s} character={character} clipId={panel.clipId} />;
}

// ---------------------------------------------------------------------------
// 정의 조작 — 캐릭터·설정(v1) 노드의 내용 (설계 §3)
// ---------------------------------------------------------------------------

function DefinitionPanel({ s, character }: { s: Ins; character: Character }) {
  const d = character.definition;
  const toggleClip = (id: ClipId) => {
    s.setRequiredClips(character.id, toggleRequiredClip(d.requiredClips, id));
  };
  return (
    <div className="inspector">
      <div className="insp-node">
        <span className="insp-node-kind">캐릭터 정의</span>
        <span className="insp-node-name">{character.name || "(이름 없음)"}</span>
        <span className="tree-status tree-status--ok">설정 v{d.version}</span>
      </div>

      <label className="field">
        <span>설명문 — 이 문장이 이 캐릭터의 모든 동작 생성에 붙는다 (동결 문장)</span>
        <textarea
          rows={3}
          value={d.description}
          onChange={(e) => s.updatePrompt(e.currentTarget.value)}
          disabled={!s.reachable || s.genBusy}
          placeholder="a chibi knight in silver armor…"
        />
      </label>

      <div className="insp-block">
        <span className="insp-block-label">규격</span>
        <pre className="muted insp-spec">
          {`셀 ${d.spec.cell}px · 방향 ${d.spec.directionCount}개(앞·왼·오른·뒤) · 게임 크기 ${
            d.spec.gameSize ?? "미정"
          }`}
        </pre>
      </div>

      <div className="insp-block">
        <span className="insp-block-label">색 팔레트</span>
        {d.palette.length > 0 ? (
          <span className="insp-palette">
            {d.palette.map((hex) => (
              <span key={hex} className="insp-palette-chip" style={{ background: hex }} title={hex} />
            ))}
          </span>
        ) : (
          <p className="muted">아직 비었다 — 확정에서 고정된다.</p>
        )}
      </div>

      <div className="insp-block">
        <span className="insp-block-label">필요 동작 목록 — 체크한 동작만 칸을 만든다</span>
        <div className="insp-required">
          {CLIP_IDS.map((id) => (
            <label key={id} className="insp-required-row">
              <input
                type="checkbox"
                checked={d.requiredClips.includes(id)}
                onChange={() => toggleClip(id)}
              />
              {clipLabel(id)}
            </label>
          ))}
        </div>
        <p className="muted">동작을 만들려면 트리에서 동작 칸을 고른다.</p>
      </div>

      {/* --- 확정 — 입력들 바로 아래(Case 95): 지금 상태를 설정 v{N} 으로 굳는다.
              다시 확정하면 v 가 올라가고(버전 번호로만 판정) 옛 동작 승인본에
              '다시 만들 필요'가 붙는다(설계 §1 ③). --- */}
      <button
        type="button"
        className="insp-generate"
        onClick={() => s.confirmDefinition(character.id)}
        disabled={!promptReady(d.description)}
        title="설명문·규격·필요 동작 목록을 지금 값으로 굳는다 — 비었던 팔레트는 고정된다"
      >
        설정 확정
      </button>
      {!promptReady(d.description) && <p className="message">확정하려면 설명문이 있어야 한다.</p>}
      <p className="muted">
        확정하면 색 표가 고정된다 — 수정하고 다시 확정하면 v{d.version + 1} 이 되고, 이전
        버전으로 만든 동작들에 다시 만들 필요가 표시된다.
      </p>
    </div>
  );
}

// ---------------------------------------------------------------------------
// 시트 칸 — 착상·시트 흐름 ('착상·시트 흐름' 카드, 설계 §1 ①②).
// 뷰포트 칸 클릭(cellTarget)이 이 패널을 열고, 만들기·후보 비교·확정(승인)이
// 모두 이 패널에서 끝난다 — 칸에서 만들기가 열리고 결과가 그 근처에 있다(Case 95).
// 기준 자세 확정 = 정의 basePosePath 기록, 방향 시트 승인 = 뷰 4칸 채움
// (1번 카드 승격 규약 그대로). 마스크 칠하기·부분 재생성은 여전히 기본 칸(동작
// 패널)에 산다 — '눈자리 마스크' 카드가 시트 안으로 들인다.
// ---------------------------------------------------------------------------

/// 시트 칸의 후보 그리드 — 같은 배치(한 번의 생성으로 나온 후보들)를 나란히
/// 비교한다('후보 그리드' 카드 — 후보 띠 복붙 금지, 공유 컴포넌트). 칸을 눌러
/// 크게 고르고(큰 보기 배지는 뷰포트에), 확정 단추가 고른 후보를 기록한다.
/// ('크게 보기에 피드백' 카드) 누르면 큰 보기 배지가 뷰포트에 뜬다.
function CellCandidates({
  s,
  character,
  cell,
  onReuseSeed,
}: {
  s: Ins;
  character: Character;
  cell: SheetCell;
  /// '이 시드로 다시' — 폼이 있는 패널(기준 자세)만 전달한다. 없으면 그리드는
  /// 재사용 단추를 그리지 않는다(뷰 칸·방향 시트 패널은 시드 폼이 없다).
  onReuseSeed?: (seed: number) => void;
}) {
  const stripKey = `${character.id}:${s.clipId}`;
  const cells = s.batchCells && s.batchCells.clipKey === stripKey ? s.batchCells.cells : [];
  const bigViewLabel = cell === "basePose" ? "기준 자세" : `${SHEET_VIEW_LABEL[cell as ViewName]} 뷰`;
  return (
    <CandidateGrid
      candidates={s.candidates}
      selectedId={s.selectedCandidateId}
      cells={cells}
      emptyText="만들면 후보가 여기에 모인다 — 같은 배치로 나온 후보를 나란히 비교한다."
      onSelect={(id) => {
        s.selectCandidate(id);
        // 큰 보기 표시 — 선택이 해제되면(null) 배지도 내린다.
        s.setBigView(id === null ? null : { label: bigViewLabel, slot: sheetCellSlot(cell), cell: cell === "basePose" ? "basePose" : cell });
      }}
      onDiscard={(id) => s.discardCandidate(id)}
      onReuseSeed={onReuseSeed}
    />
  );
}

function SheetCellPanel({ s, character, cell }: { s: Ins; character: Character; cell: SheetCell }) {
  // 칸 슬롯 동기 — 대상(시트 칸)은 그대로 두고 projectStore 선택만 이 칸의
  // 만들기 슬롯(base|directions)으로 맞춘다. 후보 띠·기준 경로·승인이 이 선택을
  // 따른다(컨테이너 syncSheetCellSlot).
  useEffect(() => {
    s.syncSheetCellSlot(cell);
    // eslint-disable-next-line react-hooks/exhaustive-deps
  }, [cell, character.id]);
  // 머리글 탭 ('시트 칸 머리글을 탭으로' 카드) — 겉모습이 탭 같은데 정적 텍스트였던
  // insp-node 를 칸 전환 탭으로: 기준 자세 + 뷰 4칸, 클릭이 뷰포트 칸 클릭과 같은
  // 전환(openSheetCell — setTarget(cellTarget)). 상태 배지(✓확정·✓채움·○)는 표시
  // 전용(버튼 밖, 툴팁) — 눌러도 선택이 아니다(AC #2). 선택 칸은 강조(AC #3).
  const tabs = sheetTabs(character, cell);
  return (
    <div className="inspector">
      <div className="insp-node insp-tabs-row">
        <span className="insp-node-kind">시트</span>
        <div className="insp-tabs" role="tablist" aria-label="설정 시트 칸 전환">
          {tabs.map((tab) => (
            <span key={tab.cell} className="insp-tab-item">
              <button
                type="button"
                role="tab"
                aria-selected={tab.selected}
                className={"insp-tab" + (tab.selected ? " insp-tab--on" : "")}
                onClick={() => s.openSheetCell(tab.cell)}
                title={`${tab.label} — 이 칸의 조작을 연다`}
              >
                {tab.label}
              </button>
              {/* 상태 배지 — 버튼 밖의 표시 전용 요소: 눌러도 선택이 아니다(AC #2). */}
              <span className="insp-tab-status" title={tab.statusTooltip}>
                {tab.statusMark}
              </span>
            </span>
          ))}
        </div>
      </div>
      {cell === "basePose" ? <BasePosePanel s={s} character={character} /> : <ViewCellPanel s={s} character={character} cell={cell} />}
    </div>
  );
}

/// 기준 자세 칸 본문 — 착상(설명·참고 그림·시드·크기) → 후보 비교 → 확정.
/// 확정된 뒤에는 부분 다시 그리기(마스크) 흐름이 같은 패널에서 이어진다
/// ('눈자리 마스크' 카드 — 칠하기·후보·확정이 한 자리, AC #2).
/// 머리글(탭)은 SheetCellPanel 이 공용으로 그린다 — 이 컴포넌트는 본문만.
function BasePosePanel({ s, character }: { s: Ins; character: Character }) {
  const [genSettings] = useGenerationSettings();
  const baseDims = dimsFor(genSettings, "character-still", BASE_DIMS) ?? BASE_DIMS;
  const [negative, setNegative] = useState(genSettings.negative);
  const [seedText, setSeedText] = useState("");
  // 변형 2단계 ('변형 2단계' 카드, 설계 §2.3) — '시드 고정' 체크박스를 사람 말
  // 두 갈래로: 미세 변형(같은 시드 — 설명문 한 변수만 수정) / 새로 뽑기(무작위,
  // 기본 — 복불복이 기본이다). effectiveSeed 계약 불변: fine = 시드 고정.
  const [variation, setVariation] = useState<VariationMode>("fresh");
  // 후보 수 ('후보 그리드' 카드 AC #1) — 배치(만들기 1회)가 만들 후보 장수.
  const [batchCount, setBatchCount] = useState<number>(1);
  const [widthText, setWidthText] = useState(String(baseDims.width));
  const [heightText, setHeightText] = useState(String(baseDims.height));
  // 다시 그리기 폼의 지역 값 — 캐릭터가 바뀌면 비운다.
  const [partPrompt, setPartPrompt] = useState("");
  const [strength, setStrength] = useState<RegenStrength>("much");
  const [regenCount, setRegenCount] = useState(2);
  const [regenSeedText, setRegenSeedText] = useState("");
  const [regenSeedLocked, setRegenSeedLocked] = useState(false);
  useEffect(() => {
    setPartPrompt("");
    setRegenSeedText("");
    setRegenSeedLocked(false);
  }, [character.id]);
  // 시드 재사용 ('한 장 생성' 카드 AC #3) — 선택 후보의 시드를 폼에 대입·고정.
  // 착상 폼과 부분 재생성 폼이 같은 선택 후보의 시드를 쓴다.
  const selectedCand = s.candidates.find((c) => c.id === s.selectedCandidateId) ?? null;
  const reuse = seedReuseForm(selectedCand?.seed ?? null);
  const applyReuse = () => {
    if (reuse === null) return;
    setSeedText(reuse.seedText);
    setVariation("fine"); // 재사용은 곧 미세 변형이다 — 같은 시드로 다시 그린다
  };
  const applyReuseFor = (seed: number) => {
    setSeedText(String(seed));
    setVariation("fine");
  };
  const d = character.definition;
  const confirmed = d.basePosePath !== null;
  const promptOk = promptReady(d.description);
  const dimsOk =
    Number(widthText) >= 16 && Number(heightText) >= 16 && Number.isFinite(Number(widthText));
  // 변형 — 사람 말 2단계(AC #1). 미세 변형만 시드를 고정한다(effectiveSeed 계약).
  const locked = variationLocksSeed(variation);
  // 무의미 배치 경고 (AC #2·#3) — 고정 + 이전 생성과 입력이 같으면 생성 단추 위에
  // 한 줄 경고(차단이 아니라 경고). 입력이 바뀌면 사라진다(identicalBatchWarning).
  const batchInputs: BatchInputs = {
    description: d.description,
    negative,
    width: widthText,
    height: heightText,
    reference: s.referencePath,
    seedText,
    locked,
  };
  const batchWarning = identicalBatchWarning(batchInputs, s.lastBatch);
  const basePosePath = d.basePosePath;
  // 마스크 — 칠해 둔 자국 상태·신선도(maskFlow 계약과 같은 판정).
  const maskFresh = maskIsFresh(s.maskForPath, basePosePath);
  return (
    <>
      <p className="muted">
        설명 한 줄로 후보를 만들어 고른다 — 고른 한 장이 이 캐릭터의 기준 자세가 되고
        방향 뷰·걷기의 기준이 된다.
      </p>

      {/* --- 착상 입력 (설명·참고 그림·시드·크기) --- */}
      <label className="field">
        <span>설명문 (이 캐릭터의 모든 생성에 붙는다 — 동결 문장)</span>
        <textarea
          rows={3}
          value={d.description}
          onChange={(e) => s.updatePrompt(e.currentTarget.value)}
          disabled={!s.reachable || s.genBusy}
          placeholder="a chibi knight in silver armor…"
        />
      </label>
      <label className="field">
        <span>네거티브</span>
        <input
          value={negative}
          onChange={(e) => setNegative(e.currentTarget.value)}
          disabled={!s.reachable || s.genBusy}
        />
      </label>
      <div className="field-row">
        <label className="field small">
          <span>시드 (비우면 무작위)</span>
          <input
            value={seedText}
            onChange={(e) => setSeedText(e.currentTarget.value)}
            placeholder="123"
            disabled={!s.reachable || s.genBusy}
          />
        </label>
        {/* 변형 2단계 ('변형 2단계' 카드 AC #1) — 사람 말 두 갈래: 미세 변형은
            같은 시드(설명문 한 변수만 수정), 새로 뽑기는 무작위(기본 — 복불복). */}
        <div className="field small insp-variation" role="radiogroup" aria-label="변형 방식">
          <span>변형</span>
          <label className="insp-variation-opt">
            <input
              type="radio"
              name="variation"
              checked={variation === "fine"}
              onChange={() => setVariation("fine")}
            />
            미세 변형 (같은 시드)
          </label>
          <label className="insp-variation-opt">
            <input
              type="radio"
              name="variation"
              checked={variation === "fresh"}
              onChange={() => setVariation("fresh")}
            />
            새로 뽑기 (무작위)
          </label>
        </div>
        <label className="field small">
          <span>크기</span>
          <span className="size-pair">
            <input
              value={widthText}
              onChange={(e) => setWidthText(e.currentTarget.value)}
              disabled={!s.reachable || s.genBusy}
              inputMode="numeric"
            />
            ×
            <input
              value={heightText}
              onChange={(e) => setHeightText(e.currentTarget.value)}
              disabled={!s.reachable || s.genBusy}
              inputMode="numeric"
            />
          </span>
        </label>
      </div>
      {/* 후보 수 ('후보 그리드' 카드 AC #1) — 배치 칸 수가 따라간다. */}
      <div className="field small insp-batchcount">
        <span>후보 수</span>
        <div className="insp-batchcount-opts" role="radiogroup" aria-label="후보 수">
          {BATCH_COUNTS.map((n) => (
            <label key={n} className="insp-variation-opt">
              <input
                type="radio"
                name="batchcount"
                checked={batchCount === n}
                onChange={() => setBatchCount(n)}
              />
              {n}장
            </label>
          ))}
        </div>
      </div>
      {/* 이 시드로 다시 ('한 장 생성' 카드 AC #3) — 선택 후보의 시드를 폼에
          대입하고 고정까지 켠다. 시드를 모르는 후보(시트 배치)면 단추가 없다. */}
      {reuse !== null && (
        <button
          type="button"
          className="seed-reuse-btn"
          onClick={applyReuse}
          title={`선택 후보의 시드 ${reuse.seedText} 를 시드 칸에 대입하고 고정한다`}
        >
          이 시드로 다시 ({reuse.seedText})
        </button>
      )}
      <BrowseField
        label="참고 그림 경로 (선택 — 넣으면 생김새를 고정하는 참조 방식)"
        value={s.referencePath}
        onChange={s.setReferencePath}
        placeholder="D:\path\to\reference.png"
        filters={[{ name: "이미지", extensions: ["png", "jpg", "jpeg", "webp"] }]}
        disabled={!s.reachable || s.genBusy}
      />
      {s.referencePath.trim() !== "" && (
        <ImagePreview path={s.referencePath.trim()} alt="참고 그림 미리보기" />
      )}

      {/* --- 무의미 배치 경고 ('변형 2단계' 카드 AC #2) — 차단이 아니라 한 줄
          경고다: 고정 + 이전 생성과 입력이 같으면 같은 그림이 나온다. 입력이
          바뀌면 사라진다(AC #3 — identicalBatchWarning 순수 판정). --- */}
      {batchWarning !== null && (
        <p className="message" role="status">
          {batchWarning}
        </p>
      )}
      {/* --- 생성 단추는 입력 바로 아래 (Case 95) --- */}
      <button
        type="button"
        className="insp-generate"
        onClick={() =>
          s.generateBatch({
            negative,
            seedText,
            lockSeed: locked,
            batch: batchInputs,
            referencePath: s.referencePath,
            count: batchCount,
          })
        }
        disabled={!s.reachable || s.genBusy || !promptOk || !dimsOk}
      >
        {s.genBusy ? "만드는 중…" : confirmed ? "다시 만들기" : "후보 만들기"}
      </button>
      {!promptOk && <p className="message">{PROMPT_REQUIRED_MESSAGE}</p>}
      {s.progress && s.genBusy && <ProgressBar p={s.progress} />}
      {s.stageText && s.genBusy && <p className="message">{s.stageText}</p>}
      {!s.reachable && <p className="muted">ComfyUI 기동 후 생성 가능 — 설정에서 기동한다.</p>}
      {!dimsOk && <p className="message">크기는 16 이상의 숫자여야 한다.</p>}

      {/* --- 후보 비교 + 확정 — 결과는 실행 단추 근처에 (Case 95) --- */}
      <CellCandidates s={s} character={character} cell="basePose" onReuseSeed={(seed) => applyReuseFor(seed)} />
      <button
        type="button"
        className="insp-approve"
        onClick={s.approve}
        disabled={!s.lastResult || s.approveBusy || s.genBusy}
        title="고른 후보를 기준 자세로 기록한다 — 이전 승인본은 파일로 남는다"
      >
        {s.approveBusy ? "확정 중…" : "확정 →"}
      </button>
      {confirmed && (
        <p className="muted">
          확정된 기준 자세가 있다 — 다시 만들어 확정하면 칸이 새 장으로 바뀐다(이전본은 파일로 남는다).
        </p>
      )}

      {/* --- 부분 다시 그리기(마스크) — 확정된 기준 자세 위, 같은 패널에서 끝난다
              ('눈자리 마스크' 카드 AC #2: 칠하기는 뷰포트 칸 안, 실행·후보·확정은
              여기 — 후보 띠·확정 단추는 위와 같은 자리를 공유한다). --- */}
      {confirmed && (
        <div className="insp-block">
          <div className="insp-block-label">부분 다시 그리기</div>
          {s.maskResult ? (
            maskFresh ? (
              <p className="muted">
                칠한 자국이 뷰포트 기준 자세 칸에 남아 있다 — 넓이 {s.maskResult.areaPercent.toFixed(1)}%
                (확정 뒤에도 유지된다)
              </p>
            ) : (
              <p className="message">
                기준 자세가 바뀌어 자국이 오래됐다 — 뷰포트 기준 자세 칸의 '다시 그릴 부분 고르기'로 다시 칠한다.
              </p>
            )
          ) : (
            <p className="muted">
              뷰포트 기준 자세 칸 위 '다시 그릴 부분 고르기'로 칠한다 — 칠한 부분만 새 그림으로 바꾸고
              나머지는 원본 그대로다. 자국은 확정 뒤에도 남는다.
            </p>
          )}
          <label className="field">
            <span>이 부분에 넣을 것 (비우면 캐릭터 설명문을 유지한다)</span>
            <input
              value={partPrompt}
              onChange={(e) => setPartPrompt(e.currentTarget.value)}
              placeholder="the cape is crimson red"
              disabled={!s.reachable || s.genBusy}
            />
          </label>
          <div className="field-row">
            <label className="field small">
              <span>바꾸는 정도</span>
              <select
                value={strength}
                onChange={(e) => setStrength(e.currentTarget.value as RegenStrength)}
                disabled={!s.reachable || s.genBusy}
              >
                {REGEN_STRENGTHS.map((r) => (
                  <option key={r.id} value={r.id}>
                    {r.label}
                  </option>
                ))}
              </select>
            </label>
            <label className="field small">
              <span>후보 수</span>
              <select
                value={regenCount}
                onChange={(e) => setRegenCount(Number(e.currentTarget.value))}
                disabled={!s.reachable || s.genBusy}
              >
                {[2, 3, 4].map((n) => (
                  <option key={n} value={n}>
                    {n}장
                  </option>
                ))}
              </select>
            </label>
            <label className="field small">
              <span>시드 (비우면 후보마다 다르게)</span>
              <input
                value={regenSeedText}
                onChange={(e) => setRegenSeedText(e.currentTarget.value)}
                disabled={!s.reachable || s.genBusy}
              />
            </label>
            {/* 시드 고정 ('한 장 생성' 카드 AC #2) — 부분 재생성도 같은 스위치다. */}
            <label className="field small insp-seedlock">
              <input
                type="checkbox"
                checked={regenSeedLocked}
                onChange={(e) => setRegenSeedLocked(e.currentTarget.checked)}
              />
              시드 고정
            </label>
          </div>
          {/* 이 시드로 다시 (AC #3) — 선택 후보의 시드를 부분 재생성 시드에 대입·고정. */}
          {reuse !== null && (
            <button
              type="button"
              className="seed-reuse-btn"
              onClick={() => {
                setRegenSeedText(reuse.seedText);
                setRegenSeedLocked(reuse.locked);
              }}
              title={`선택 후보의 시드 ${reuse.seedText} 를 부분 재생성 시드에 대입하고 고정한다`}
            >
              이 시드로 다시 ({reuse.seedText})
            </button>
          )}
          <button
            type="button"
            onClick={() =>
              s.regeneratePart({ partPrompt, strength, count: regenCount, seedText: regenSeedText, lockSeed: regenSeedLocked })
            }
            disabled={!s.reachable || s.genBusy}
          >
            {s.genBusy ? "다시 그리는 중…" : "이 부분만 다시 그리기"}
          </button>
          {!s.reachable && <p className="muted">ComfyUI 기동 후 생성 가능 — 설정에서 기동한다.</p>}
          <p className="muted">
            결과는 위 후보 띠에 모인다 — 눌러 크게 보고 골라 '확정 →' 로 끝낸다(이전본은 파일로 남는다).
          </p>
        </div>
      )}
      <button
        type="button"
        onClick={() => s.selectClip("base")}
        title="옛 동작 칸(재생·내보내기·부분 재생성 폼) — 재생은 이쪽이 담당한다"
      >
        기본 칸 열기 — 재생·내보내기
      </button>
    </>
  );
}

/// 방향 뷰 칸 — 기준 자세(확정)로 방향 시트 4행을 만들고 승인으로 칸을 채운다.
/// 네 뷰 칸은 모두 같은 방향 시트로 채워진다(과도기 규약 — 뷰포트가 행별로 자른다).
/// 방향 뷰 칸 본문 — 기준 자세(확정)로 방향 시트 4행을 만들고 승인으로 칸을 채운다.
/// 머리글(탭)은 SheetCellPanel 이 공용으로 그린다 — 이 컴포넌트는 본문만.
function ViewCellPanel({ s, character, cell }: { s: Ins; character: Character; cell: SheetCell }) {
  const gate = directionsReady(character.definition.basePosePath);
  // 이 뷰만 다시 그리기 ('앞 뷰 칸에서 이 뷰만 다시 그리기' 카드) — 단일 방향
  // 생성 결과를 기억해(후보 id) 승인 시 방향 시트 4칸이 아니라 **이 뷰 1칸만**
  // 교체하게 한다. 방향 시트(4방향 한 번에) 흐름과 갈라 놓는다.
  const [single, setSingle] = useState<{ view: ViewName; candidateId: string } | null>(null);
  const singleActive =
    single !== null && single.view === cell && single.candidateId === s.selectedCandidateId;
  const singleDataUrl =
    singleActive
      ? (s.candidates.find((c) => c.id === s.selectedCandidateId)?.dataUrl ?? null)
      : null;
  const onRegenerateSingleView = async () => {
    try {
      const r = await s.generateSingleView({
        view: cell as ViewName,
        referencePath:
          s.referencePath.trim() !== ""
            ? s.referencePath.trim()
            : (character.definition.basePosePath ?? ""),
        characterPrompt: character.definition.description,
      });
      setSingle({ view: cell as ViewName, candidateId: r.candidateId });
    } catch {
      // 생성 실패 로그는 컨테이너가 남긴다 — 패널은 상태만 정리한다.
    }
  };
  const onApproveSingleView = () => {
    if (singleDataUrl === null) return;
    void s.approveSingleView({ characterId: character.id, view: cell as ViewName, dataUrl: singleDataUrl });
    setSingle(null);
  };
  return (
    <>
      <p className="muted">
        방향 시트는 각 방향을 따로 그려 4행 시트로 모은다 — 승인하면 네 뷰 칸이 함께
        채워지고 뷰포트가 이 칸의 행을 잘라 보여 준다. 한 칸만 다시 그릴 때는 아래
        '이 뷰만 다시 그리기'를 쓴다.
      </p>

      {/* --- 입력 — 기준 자세 게이트 --- */}
      <BrowseField
        label="기준 한 장 경로 (기준 자세가 기본값)"
        value={s.referencePath}
        onChange={s.setReferencePath}
        placeholder="D:\game\curated\master-still.png"
        filters={[{ name: "이미지", extensions: ["png"] }]}
        disabled={!s.reachable || s.genBusy || s.singleBusy || !gate.ok}
      />
      {!gate.ok && <p className="message">{gate.reason}</p>}

      {/* --- 실행 단추는 입력 바로 아래 (Case 95) --- */}
      {/* 이 뷰만 다시 그리기 — 그 방향 한 장만 생성해 이 칸을 교체한다.
          기준 한 장 참조 + 해당 방향 고정 문구(t4.rs Direction)로 1024² 1장. */}
      <button
        type="button"
        className="insp-generate"
        onClick={() => void onRegenerateSingleView()}
        disabled={!s.reachable || s.genBusy || s.singleBusy || !gate.ok}
        title={`기준 한 장을 참조해 ${SHEET_VIEW_LABEL[cell as ViewName]} 방향 1장만 1024² 로 그린다 — 확정하면 이 칸만 교체된다`}
      >
        {s.singleBusy ? "이 뷰를 다시 그리는 중…" : "이 뷰만 다시 그리기"}
      </button>
      {/* 4방향 한 번에 — 문언 정직화 (AC #2): 칸을 골라도 이 단추는 네 방향 전부다. */}
      <button
        type="button"
        onClick={() => s.generate({ negative: "", seedText: "" })}
        disabled={!s.reachable || s.genBusy || s.singleBusy || !gate.ok}
        title="앞·왼·오른·뒷 4방향을 한 번에 그려 4행 시트로 모은다"
      >
        4방향 한 번에 만들기
      </button>
      {s.progress && (s.genBusy || s.singleBusy) && <ProgressBar p={s.progress} />}
      {s.stageText && (s.genBusy || s.singleBusy) && <p className="message">{s.stageText}</p>}
      {!s.reachable && <p className="muted">ComfyUI 기동 후 생성 가능 — 설정에서 기동한다.</p>}

      {/* --- 후보 비교 + 승인 — 결과는 실행 단추 근처에 (Case 95) --- */}
      <CellCandidates s={s} character={character} cell={cell} />
      {singleActive ? (
        <button
          type="button"
          className="insp-approve"
          onClick={onApproveSingleView}
          disabled={singleDataUrl === null || s.approveBusy || s.genBusy}
          title={`고른 후보로 ${SHEET_VIEW_LABEL[cell]} 칸만 교체한다 — 다른 뷰 칸과 방향 시트는 그대로다`}
        >
          {s.approveBusy ? "승인 중…" : "이 뷰 승인 →"}
        </button>
      ) : (
        <button
          type="button"
          className="insp-approve"
          onClick={s.approve}
          disabled={!s.lastResult || s.approveBusy || s.genBusy}
          title="고른 시트를 뷰 4칸의 기록으로 쓴다 — 이전 시트는 파일로 남는다"
        >
          {s.approveBusy ? "승인 중…" : "승인 →"}
        </button>
      )}
    </>
  );
}

// ---------------------------------------------------------------------------
// 동작 칸 — 그 칸의 생성·승인·내보내기 한 흐름 (실행 단추는 입력 바로 아래, AC #3)
// ---------------------------------------------------------------------------

function ClipPanel({ s, character, clipId }: { s: Ins; character: Character; clipId: ClipSlotId }) {
  const [genSettings] = useGenerationSettings();
  const baseDims = dimsFor(genSettings, "character-still", BASE_DIMS) ?? BASE_DIMS;
  // 만들기 폼의 지역 값 — 동작이 바뀌면 시드만 비운다(재현 입력 초기화).
  const [negative, setNegative] = useState(genSettings.negative);
  const [seedText, setSeedText] = useState("");
  const [widthText, setWidthText] = useState(String(baseDims.width));
  const [heightText, setHeightText] = useState(String(baseDims.height));
  useEffect(() => setSeedText(""), [s.clipId, character.id]);
  // 다시 그리기 폼의 지역 값 — 캐릭터가 바뀌면 비운다.
  const [partPrompt, setPartPrompt] = useState("");
  const [strength, setStrength] = useState<RegenStrength>("much");
  const [regenCount, setRegenCount] = useState(2);
  const [regenSeedText, setRegenSeedText] = useState("");
  // 시드 실험 ('한 장 생성' 카드) — 동작 칸의 부분 재생성도 같은 스위치를 쓴다.
  const [regenSeedLocked, setRegenSeedLocked] = useState(false);
  useEffect(() => {
    setPartPrompt("");
    setRegenSeedText("");
    setRegenSeedLocked(false);
  }, [character.id]);
  // 시드 재사용 ('한 장 생성' 카드 AC #3) — 선택 후보의 시드를 부분 재생성 시드에
  // 대입·고정한다(후보 띠는 이 동작 칸의 것이다).
  const selectedCand = s.candidates.find((c) => c.id === s.selectedCandidateId) ?? null;
  const reuse = seedReuseForm(selectedCand?.seed ?? null);
  // 다시 그리기 섹션 — 마스크를 확정하면 그 자리로 굴려 보낸다.
  const regenRef = useRef<HTMLDivElement | null>(null);
  useEffect(() => {
    if (s.maskResult && !s.maskOpen) regenRef.current?.scrollIntoView({ block: "nearest", behavior: "smooth" });
  }, [s.maskResult, s.maskOpen]);

  // 승인본 보기 — base·directions 는 정의 슬롯이라 없을 수 있다(없음 상태).
  // 승인 기록이 없어도 만들기 흐름은 그려야 한다 — 빈 상태로 가리지 않는다.
  const clip = clipSlot(character, clipId);
  const fileMissing = clip !== null && isApprovedFileMissing(clip, s.verifiedExists);
  const status = clip ? treeClipStatus(clip, s.verifiedExists) : "none";
  const approved = clip !== null && clip.status === "approved" && !fileMissing;
  const promptOk = promptReady(character.definition.description);
  const baseApprovedPath = character.definition.basePosePath;
  const gate = canRunSteps(s.referencePath);
  const cellOptions = validExportCellSizes(clip?.sheet ?? null);
  const cellSize = cellOptions.includes(s.exportCellSize)
    ? s.exportCellSize
    : defaultExportCell(clip?.sheet ?? null);
  const dimsOk =
    Number(widthText) >= 16 && Number(heightText) >= 16 && Number.isFinite(Number(widthText));
  const isBase = clipId === "base";
  const regenPossible = isBase && baseApprovedPath !== null && !fileMissing;
  // '다시 만들 필요' ('확정·동작·내보내기' 카드) — 동작 칸만: 이 승인본을 만든 설정
  // 버전(madeForVersion)이 지금 정의 버전과 다르다. 기본·방향은 정의 슬롯이라 대상
  // 아니다(정의가 곧 근원). 버전 번호로만 판정한다(카드 지시서 — 깊이 비교 오탐).
  const remake =
    !isBase &&
    clipId !== "directions" &&
    clip !== null &&
    needsRemake(clip, character.definition.version);

  return (
    <div className="inspector">
      <div className="insp-node">
        <span className="insp-node-kind">동작</span>
        <span className="insp-node-name">{clipLabel(clipId)}</span>
        <span className="tree-status" title={`상태: ${status}${fileMissing ? " · 승인본 파일 없음" : ""}`}>
          {fileMissing ? "파일 없음" : status === "approved" ? "✓ 승인" : status === "generated" ? "◐ 만듦" : "○ 없음"}
        </span>
        {remake && (
          <span
            className="tree-remake"
            role="status"
            title={`설정 v${character.definition.version} 이전에 만든 승인본 — 다시 만들어야 한다`}
          >
            ↻ 다시 만들 필요
          </span>
        )}
      </div>

      {/* --- 입력 — 실행 단추는 이 입력 바로 아래에 있다 (Case 95, AC #3) --- */}
      {isBase ? (
        <>
          <label className="field">
            <span>설명문 (이 캐릭터의 모든 동작이 공유)</span>
            <textarea
              rows={3}
              value={character.definition.description}
              onChange={(e) => s.updatePrompt(e.currentTarget.value)}
              disabled={!s.reachable || s.genBusy}
              placeholder="a chibi knight in silver armor…"
            />
          </label>
          <label className="field">
            <span>네거티브</span>
            <input
              value={negative}
              onChange={(e) => setNegative(e.currentTarget.value)}
              disabled={!s.reachable || s.genBusy}
            />
          </label>
          <div className="field-row">
            <label className="field small">
              <span>시드 (비우면 무작위)</span>
              <input
                value={seedText}
                onChange={(e) => setSeedText(e.currentTarget.value)}
                placeholder="123"
                disabled={!s.reachable || s.genBusy}
              />
            </label>
            <label className="field small">
              <span>크기</span>
              <span className="size-pair">
                <input
                  value={widthText}
                  onChange={(e) => setWidthText(e.currentTarget.value)}
                  disabled={!s.reachable || s.genBusy}
                  inputMode="numeric"
                />
                ×
                <input
                  value={heightText}
                  onChange={(e) => setHeightText(e.currentTarget.value)}
                  disabled={!s.reachable || s.genBusy}
                  inputMode="numeric"
                />
              </span>
            </label>
          </div>
          <BrowseField
            label="참조 이미지 경로 (선택 — 넣으면 생김새를 고정하는 참조 방식)"
            value={s.referencePath}
            onChange={s.setReferencePath}
            placeholder="D:\path\to\reference.png"
            filters={[{ name: "이미지", extensions: ["png", "jpg", "jpeg", "webp"] }]}
            disabled={!s.reachable || s.genBusy}
          />
          {s.referencePath.trim() !== "" && (
            <ImagePreview path={s.referencePath.trim()} alt="참조 이미지 미리보기" />
          )}
        </>
      ) : (
        <>
          <BrowseField
            label="기준 한 장 경로 (기준 자세 승인본이 기본값)"
            value={s.referencePath}
            onChange={s.setReferencePath}
            placeholder="D:\game\curated\master-still.png"
            filters={[{ name: "이미지", extensions: ["png"] }]}
            disabled={!s.reachable || s.genBusy}
          />
          {s.referencePath.trim() !== "" && (
            <ImagePreview path={s.referencePath.trim()} alt="기준 한 장 미리보기" />
          )}
          {!gate.ok && <p className="message">생성을 실행하려면 기준 한 장이 필요하다 — {gate.reason}</p>}
          {clipId === "directions" ? (
            <p className="muted">
              셀 1024 · 4행(방향) 시트를 만든다 — 각 방향을 기준 한 장과 같은 해상도(1024²)로 따로 그린다.
            </p>
          ) : (
            <p className="muted">셀 32 · 4행(방향) × 4열(프레임) 시트를 만든다.</p>
          )}
        </>
      )}

      <button
        type="button"
        className="insp-generate"
        onClick={() => s.generate({ negative, seedText })}
        disabled={!s.reachable || s.genBusy || !promptOk || approved || (!isBase && !gate.ok) || (isBase && !dimsOk)}
      >
        {s.genBusy ? "생성 중…" : "생성"}
      </button>
      {!promptOk && <p className="message">{PROMPT_REQUIRED_MESSAGE}</p>}
      {approved && <p className="muted">승인된 동작이다 — 다시 만들려면 먼저 버리기로 비운다.</p>}
      {s.progress && s.genBusy && <ProgressBar p={s.progress} />}
      {s.stageText && s.genBusy && <p className="message">{s.stageText}</p>}
      {!s.reachable && <p className="muted">ComfyUI 기동 후 생성 가능 — 설정에서 기동한다.</p>}
      {!dimsOk && isBase && <p className="message">크기는 16 이상의 숫자여야 한다.</p>}

      {/* --- 결과 — 실행 단추 바로 아래 근처에 둔다 (Case 95) --- */}
      {s.verdict ? (
        <VerdictSummary human={s.verdict.human} detail={s.verdict.detail} />
      ) : (
        s.genBusy && <p className="message">만드는 중…</p>
      )}
      <div className="field-row">
        <button
          type="button"
          onClick={s.discard}
          disabled={clip === null || clip.status === "none" || s.approveBusy || s.genBusy}
        >
          버리기
        </button>
        <button
          type="button"
          className="insp-approve"
          onClick={s.approve}
          disabled={!s.lastResult || s.approveBusy || s.genBusy || approved}
          title="승인 기록 속도·반복은 동작 칸의 값 — 뷰포트 재생 속도는 미리보기 전용"
        >
          {s.approveBusy ? "승인 중…" : "승인 →"}
        </button>
      </div>
      <p className="muted">
        {clip !== null && clip.status === "approved"
          ? fileMissing
            ? "승인본 파일이 없다 — 다시 만들거나 버린다."
            : "승인했다 — 트리에 ✓, 다음 동작의 기준 한 장으로 쓴다."
          : "승인하면 트리에 ✓ 이 붙는다."}
      </p>
      {clip !== null && clip.approvedPath && !fileMissing && (
        <div className="insp-approved">
          <ImagePreview path={clip.approvedPath} maxEdge={128} alt="승인본 썸네일" />
          <span className="muted">승인본</span>
        </div>
      )}

      {/* --- 승인본 위 부분 재생성 — 기준 자세 칸에서만, 마스크가 있는 자리에서 --- */}
      {regenPossible && (
        <div className="insp-block" ref={regenRef}>
          {!s.maskResult ? (
            s.maskOpen ? (
              <p className="message">
                지금 칠하는 중이다 — 다 그렸으면 도구 줄 맨 오른쪽 '이 부분으로 확정'을 누른다. 칠한 넓이는 도구 줄에 보인다.
              </p>
            ) : (
              <p className="muted">
                뷰포트 위 '다시 그릴 부분 고르기'로 칠한다 — 칠한 부분만 새 그림으로 바꾸고 나머지는 원본 그대로다.
              </p>
            )
          ) : !maskIsFresh(s.maskForPath, baseApprovedPath) ? (
            <p className="message">
              승인본이 바뀌어 마스크가 오래됐다 — 뷰포트 위 '다시 그릴 부분 고르기'로 부분을 다시 고른다.
            </p>
          ) : (
            <>
              <p className="muted">
                다시 그릴 부분 — 넓이 {s.maskResult.areaPercent.toFixed(1)}% · 승인본 위에 칠한 마스크
              </p>
              <label className="field">
                <span>이 부분에 넣을 것 (비우면 캐릭터 설명문을 유지한다)</span>
                <input
                  value={partPrompt}
                  onChange={(e) => setPartPrompt(e.currentTarget.value)}
                  placeholder="the cape is crimson red"
                  disabled={!s.reachable || s.genBusy}
                />
              </label>
              <div className="field-row">
                <label className="field small">
                  <span>바꾸는 정도</span>
                  <select
                    value={strength}
                    onChange={(e) => setStrength(e.currentTarget.value as RegenStrength)}
                    disabled={!s.reachable || s.genBusy}
                  >
                    {REGEN_STRENGTHS.map((r) => (
                      <option key={r.id} value={r.id}>
                        {r.label}
                      </option>
                    ))}
                  </select>
                </label>
                <label className="field small">
                  <span>후보 수</span>
                  <select
                    value={regenCount}
                    onChange={(e) => setRegenCount(Number(e.currentTarget.value))}
                    disabled={!s.reachable || s.genBusy}
                  >
                    {[2, 3, 4].map((n) => (
                      <option key={n} value={n}>
                        {n}장
                      </option>
                    ))}
                  </select>
                </label>
                <label className="field small">
                  <span>시드 (비우면 후보마다 다르게)</span>
                  <input
                    value={regenSeedText}
                    onChange={(e) => setRegenSeedText(e.currentTarget.value)}
                    disabled={!s.reachable || s.genBusy}
                  />
                </label>
                {/* 시드 고정 ('한 장 생성' 카드 AC #2) — 부분 재생성도 같은 스위치다. */}
                <label className="field small insp-seedlock">
                  <input
                    type="checkbox"
                    checked={regenSeedLocked}
                    onChange={(e) => setRegenSeedLocked(e.currentTarget.checked)}
                  />
                  시드 고정
                </label>
              </div>
              {/* 이 시드로 다시 (AC #3) — 선택 후보의 시드를 부분 재생성 시드에 대입·고정. */}
              {reuse !== null && (
                <button
                  type="button"
                  className="seed-reuse-btn"
                  onClick={() => {
                    setRegenSeedText(reuse.seedText);
                    setRegenSeedLocked(reuse.locked);
                  }}
                  title={`선택 후보의 시드 ${reuse.seedText} 를 부분 재생성 시드에 대입하고 고정한다`}
                >
                  이 시드로 다시 ({reuse.seedText})
                </button>
              )}
              <button
                type="button"
                onClick={() => s.regeneratePart({ partPrompt, strength, count: regenCount, seedText: regenSeedText, lockSeed: regenSeedLocked })}
                disabled={!s.reachable || s.genBusy}
              >
                {s.genBusy ? "다시 그리는 중…" : "이 부분만 다시 그리기"}
              </button>
              {!s.reachable && <p className="muted">ComfyUI 기동 후 생성 가능 — 설정에서 기동한다.</p>}
              {s.candidates.length > 0 ? (
                <>
                  <div className="field-row">
                    <button type="button" onClick={s.discardRegenCandidate} disabled={s.approveBusy || s.genBusy}>
                      후보 버리기
                    </button>
                    <button
                      type="button"
                      className="insp-approve"
                      onClick={s.approveRegen}
                      disabled={s.approveBusy || s.genBusy}
                      title="고른 후보(뷰포트 아래)를 새 기준 자세로 기록한다 — 원본 승인본은 파일로 남는다"
                    >
                      {s.approveBusy ? "승인 중…" : "승인 →"}
                    </button>
                  </div>
                  <p className="muted">
                    뷰포트 아래에서 후보를 눌러 크게 본다 — 승인하면 새 기준 자세가 되고 트리 ✓ 은 유지된다.
                  </p>
                </>
              ) : (
                <p className="muted">만들어진 후보는 뷰포트 아래 후보 띠에 모인다.</p>
              )}
            </>
          )}
        </div>
      )}

      {/* --- Unity 내보내기 — 시트가 있는 동작(방향·걷기)만, 그 칸의 결과물 --- */}
      <div className="insp-block">
        {clip?.sheet ? (
          clip.approvedPath && !fileMissing ? (
            <>
              <BrowseField
                label="출력 폴더 (비워 두면 앱 데이터 작업 폴더)"
                directory
                value={s.exportDir}
                onChange={s.setExportDir}
                placeholder="D:\game\assets"
                disabled={s.exportBusy}
              />
              {/* 동작 속도 — 결과물에 기록되는 값은 이 동작 칸의 것. 뷰포트 속도는
                  미리보기 전용이라 여기에 반영되지 않는다. */}
              <label className="field small">
                <span>동작 속도 (이 값이 meta·manifest와 승인 기록에 들어간다)</span>
                <span className="size-pair">
                  <input
                    type="number"
                    min={1}
                    step={1}
                    inputMode="numeric"
                    value={clip.fps}
                    onChange={(e) => s.setClipFps(Number(e.currentTarget.value))}
                    disabled={s.exportBusy}
                  />
                  <span className="muted">fps</span>
                </span>
              </label>
              <pre className="muted insp-spec">{exportSummary(clip.sheet, clip.fps, cellSize).join("\n")}</pre>
              <label className="field small">
                <span>내보내기 셀 크기 (정수 축소 — 기본 32, 기존 계약)</span>
                <select
                  value={cellSize}
                  onChange={(e) => s.setExportCellSize(Number(e.currentTarget.value))}
                  disabled={s.exportBusy || s.matteBusy}
                >
                  {cellOptions.map((v) => (
                    <option key={v} value={v}>
                      {v} ({clip.sheet!.cell / v}× 축소)
                    </option>
                  ))}
                </select>
              </label>
              <button
                type="button"
                className="matte-preview-btn"
                onClick={s.runMattePreview}
                disabled={s.exportBusy || s.matteBusy}
              >
                {s.matteBusy ? "매트 확인 중…" : "매트 미리보기 (배경 제거 확인)"}
              </button>
              <button type="button" onClick={s.exportUnity} disabled={s.exportBusy || s.matteBusy}>
                {s.exportBusy ? "내보내는 중…" : "Unity로 내보내기"}
              </button>
              {s.mattePreview && (
                <div className="matte-preview">
                  <div className="matte-preview-row">
                    {s.mattePreview.cells.map((c, i) => (
                      <figure
                        key={i}
                        className={c.fallback_kept_original ? "matte-cell matte-cell--warn" : "matte-cell"}
                      >
                        <img
                          src={`data:image/png;base64,${c.preview_png_base64}`}
                          alt={`셀 ${i + 1} 매트 결과 (HD)`}
                        />
                        <figcaption>
                          {i + 1}번 셀 · 제거 {c.matte.removed_pct}% · 유령 {c.pruned_blobs}기
                          {c.fallback_kept_original ? " · 원본 유지(과다 제거)" : ""}
                          {c.matte.native_alpha ? " · 이미 투명" : ""}
                        </figcaption>
                      </figure>
                    ))}
                  </div>
                  {s.mattePreview.warnings.map((w, i) => (
                    <p key={i} className="message matte-preview-warn">
                      {w}
                    </p>
                  ))}
                  <p className="muted">
                    매트 결과를 HD 해상도로 눈으로 확인한다 — 유령·파편이 보이면 여기서 멈춘다(게이트 전
                    확인 지점). 승인 원본은 축소되지 않는다.
                  </p>
                </div>
              )}
            </>
          ) : (
            <p className="muted">승인본이 생기면 내보낼 수 있다.</p>
          )
        ) : (
          <p className="muted">기준 자세는 시트가 아니어서 Unity 클립으로 내보내지 않는다 — 방향·걷기 칸을 고른다.</p>
        )}
        {s.exportNote && (
          <p
            className={`insp-export-note ${s.exportNote.kind === "error" ? "message" : "muted"}`}
            role="status"
          >
            {s.exportNote.text}
          </p>
        )}
        {clip?.sheet && (
          <p className="muted">
            내보내면 납품 3종(시트·Unity 메타·목록)이 한 폴더에 묶인다 — 내보낸 묶음은 하단 목록에.
          </p>
        )}
      </div>
    </div>
  );
}

// ---------------------------------------------------------------------------
// 종류 노드 — 자리만 확보 (생성 폼 이식은 나중 — 카드 지시서)
// ---------------------------------------------------------------------------

function KindsPanel({ assetKind }: { assetKind: AssetKindId }) {
  const setScreen = useUIStore((st) => st.setScreen);
  return (
    <div className="inspector">
      <div className="insp-node">
        <span className="insp-node-kind">종류</span>
        <span className="insp-node-name">{kindLabel(assetKind)}</span>
      </div>
      <p className="muted">
        종류 생성 폼은 캐릭터 재건 뒤에 이식된다 — 지금은 기존 종류 화면을 쓴다(같은 뒷단 명령).
      </p>
      <button type="button" onClick={() => setScreen(assetKind)}>
        기존 {kindLabel(assetKind)} 화면 열기
      </button>
    </div>
  );
}
