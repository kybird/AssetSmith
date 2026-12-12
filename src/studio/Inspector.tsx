// 인스펙터 — 만들기 · 결과 · 내보내기 세 섹션 (설계 §4.3, 결합 카드 AC#3).
// 방법(동작)을 고르면 필요한 입력만 보인다: 기본 한 장은 프롬프트·네거티브·
// 시드·크기·참조, 방향은 기준 한 장·셀 프리셋, 걷기는 기준 한 장.
// 생성 invoke 명령·인자는 지워진 src/screens/Character.tsx 에서 그대로다.
// 화면 문자열은 용어 규칙(§9)을 따른다 — T번호·모델 내부 이름은 없다.

import { useEffect, useState } from "react";
import { useStudio } from "./CharacterStudio";
import { methodsForScreen } from "../catalog/methods";
import { MethodCard } from "../components/MethodCard";
import { BrowseField } from "../components/BrowseField";
import { ImagePreview } from "../components/ImagePreview";
import { ProgressBar } from "../components/ProgressBar";
import { VerdictSummary } from "../components/VerdictSummary";
import { dimsFor, useGenerationSettings } from "../components/GenerationSettings";
import { canRunSteps } from "../state/workStore";
import { CLIP_CATALOG, isApprovedFileMissing, type ClipId } from "../state/projectStore";
import { BASE_DIMS, exportSummary, PROMPT_REQUIRED_MESSAGE, promptReady } from "./studioLogic";

const METHODS = methodsForScreen("character");

export function Inspector() {
  const s = useStudio();
  const character = s.character;
  const clip = character ? character.clips[s.clipId] : null;
  const [genSettings] = useGenerationSettings();
  const baseDims = dimsFor(genSettings, "character-still", BASE_DIMS) ?? BASE_DIMS;

  // 만들기 폼의 지역 값 — 동작이 바뀌면 시드만 비운다(재현 입력 초기화).
  const [negative, setNegative] = useState(genSettings.negative);
  const [seedText, setSeedText] = useState("");
  const [widthText, setWidthText] = useState(String(baseDims.width));
  const [heightText, setHeightText] = useState(String(baseDims.height));
  const [cellSize, setCellSize] = useState(32);
  useEffect(() => setSeedText(""), [s.clipId, character?.id]);

  if (!character || !clip) {
    return (
      <div className="inspector">
        <p className="muted insp-empty">
          트리에서 캐릭터를 고르거나 '+ 캐릭터 추가'로 시작한다.
        </p>
      </div>
    );
  }

  const gate = canRunSteps(s.referencePath);
  const method = METHODS.find((m) => m.id === s.methodId) ?? METHODS[0];
  const fileMissing = isApprovedFileMissing(clip, s.verifiedExists);
  // 승인된 동작은 기록이 얼어 있다(projectStore 가드 — 되돌림은 버리기로만).
  // 다시 만들려면 먼저 버리게 안내한다 — 승인 뒤 무의미한 재생성·재승인 막기.
  // 예외(정정 4건): 승인본 파일이 실제로 없으면('파일 없음') 보호할 승인본이
  // 없으므로 [생성]을 다시 누를 수 있다.
  const approved = clip.status === "approved" && !fileMissing;
  // 빈 프롬프트 차단 (정정 2건) — 공백만 있어도 막는다(trim 뒤 기준).
  const promptOk = promptReady(character.prompt);

  const dimsOk =
    Number(widthText) >= 16 && Number(heightText) >= 16 && Number.isFinite(Number(widthText));

  return (
    <div className="inspector">
      {/* --- 만들기 --- */}
      <section className="insp-section">
        <div className="insp-title">만들기</div>
        <div className="field-row">
          <label className="field small">
            <span>동작</span>
            <select value={s.clipId} onChange={(e) => s.selectClip(e.currentTarget.value as ClipId)}>
              {CLIP_CATALOG.filter((c) => c.ready).map((c) => (
                <option key={c.id} value={c.id}>
                  {c.label}
                </option>
              ))}
            </select>
          </label>
          <label className="field small">
            <span>방법</span>
            <select value={s.methodId} onChange={(e) => s.setMethodId(e.currentTarget.value)}>
              {METHODS.map((m) => (
                <option key={m.id} value={m.id}>
                  {m.step}
                </option>
              ))}
            </select>
          </label>
        </div>
        {method && <MethodCard method={method} selected onSelect={s.setMethodId} />}

        {s.clipId === "base" ? (
          <label className="field">
            <span>프롬프트 (이 캐릭터의 모든 동작이 공유)</span>
            <textarea
              rows={3}
              value={character.prompt}
              onChange={(e) => s.updatePrompt(e.currentTarget.value)}
              disabled={!s.reachable || s.genBusy}
              placeholder="a chibi knight in silver armor…"
            />
          </label>
        ) : (
          <label className="field">
            <span>프롬프트 (기본 한 장과 공유 — 기본 동작에서 고친다)</span>
            <input value={character.prompt} readOnly />
          </label>
        )}

        {s.clipId === "base" ? (
          <>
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
              label="기본 한 장 경로 (기본 동작 승인본이 기본값)"
              value={s.referencePath}
              onChange={s.setReferencePath}
              placeholder="D:\game\curated\master-still.png"
              filters={[{ name: "이미지", extensions: ["png"] }]}
              disabled={!s.reachable || s.genBusy}
            />
            {s.referencePath.trim() !== "" && (
              <ImagePreview path={s.referencePath.trim()} alt="기준 한 장 미리보기" />
            )}
            {!gate.ok && <p className="message">생성을 실행하려면 기본 한 장이 필요하다 — {gate.reason}</p>}
            {s.clipId === "directions" ? (
              <label className="field small">
                <span>셀 프리셋</span>
                <select
                  value={cellSize}
                  onChange={(e) => setCellSize(Number(e.currentTarget.value))}
                  disabled={!s.reachable || s.genBusy}
                >
                  <option value={16}>16</option>
                  <option value={32}>32</option>
                </select>
              </label>
            ) : (
              <p className="muted">셀 32 · 4행(방향) × 4열(프레임) 시트를 만든다.</p>
            )}
          </>
        )}

        <button
          type="button"
          onClick={() => s.generate({ negative, seedText, cellSize })}
          disabled={!s.reachable || s.genBusy || !promptOk || approved || (s.clipId !== "base" && !gate.ok) || (s.clipId === "base" && !dimsOk)}
        >
          {s.genBusy ? "생성 중…" : "생성"}
        </button>
        {!promptOk && <p className="message">{PROMPT_REQUIRED_MESSAGE}</p>}
        {approved && <p className="muted">승인된 동작이다 — 다시 만들려면 먼저 버리기로 비운다.</p>}
        {s.progress && s.genBusy && <ProgressBar p={s.progress} />}
        {s.stageText && s.genBusy && <p className="message">{s.stageText}</p>}
        {!s.reachable && <p className="muted">ComfyUI 기동 후 생성 가능 — 설정에서 기동한다.</p>}
        {!dimsOk && s.clipId === "base" && <p className="message">크기는 16 이상의 숫자여야 한다.</p>}
      </section>

      {/* --- 결과 --- */}
      <section className="insp-section">
        <div className="insp-title">결과</div>
        {s.verdict ? (
          <VerdictSummary human={s.verdict.human} detail={s.verdict.detail} />
        ) : s.genBusy ? (
          <p className="message">만드는 중…</p>
        ) : (
          <p className="muted">만들면 판정이 여기에 보인다. 마음에 들면 승인한다.</p>
        )}
        <div className="field-row">
          <button
            type="button"
            onClick={s.discard}
            disabled={clip.status === "none" || s.approveBusy || s.genBusy}
          >
            버리기
          </button>
          <button
            type="button"
            className="insp-approve"
            onClick={s.approve}
            disabled={!s.lastResult || s.approveBusy || s.genBusy || approved}
            title="승인 기록 속도·반복은 동작 칸의 값(아래 내보내기 섹션에서 고친다) — 뷰포트 재생 속도는 미리보기 전용"
          >
            {s.approveBusy ? "승인 중…" : "승인 →"}
          </button>
        </div>
        <p className="muted">
          {clip.status === "approved"
            ? fileMissing
              ? "승인본 파일이 없다 — 다시 만들거나 버린다."
              : "승인했다 — 트리에 ✓, 다음 동작의 기준 한 장으로 쓴다."
            : "승인하면 트리에 ✓ 이 붙는다."}
        </p>
        {clip.approvedPath && !fileMissing && (
          <div className="insp-approved">
            <ImagePreview path={clip.approvedPath} maxEdge={128} alt="승인본 썸네일" />
            <span className="muted">승인본</span>
          </div>
        )}
      </section>

      {/* --- 내보내기 --- */}
      <section className="insp-section">
        <div className="insp-title">내보내기</div>
        <BrowseField
          label="출력 폴더 (비워 두면 앱 데이터 작업 폴더)"
          directory
          value={s.exportDir}
          onChange={s.setExportDir}
          placeholder="D:\game\assets"
          disabled={s.exportBusy}
        />
        {/* 동작 속도 (정정 3건) — 결과물에 기록되는 값은 이 동작 칸의 것. 뷰포트
            속도는 미리보기 전용이라 여기에 반영되지 않는다. */}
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
        <pre className="muted insp-spec">{exportSummary(clip.sheet, clip.fps).join("\n")}</pre>
        {clip.sheet ? (
          clip.approvedPath ? (
            <button type="button" onClick={s.exportUnity} disabled={s.exportBusy}>
              {s.exportBusy ? "내보내는 중…" : "Unity로 내보내기"}
            </button>
          ) : (
            <p className="muted">승인본이 생기면 내보낼 수 있다.</p>
          )
        ) : (
          <p className="muted">기본 한 장은 시트가 아니어서 내보내지 않는다 — 방향·걷기를 고른다.</p>
        )}
        {s.exportNote && (
          <p
            className={`insp-export-note ${s.exportNote.kind === "error" ? "message" : "muted"}`}
            role="status"
          >
            {s.exportNote.text}
          </p>
        )}
        <p className="muted">
          내보내면 납품 3종(시트·Unity 메타·목록)이 한 폴더에 묶인다 — 내보낸 묶음은 하단 '내보내기' 탭 목록에.
        </p>
      </section>
    </div>
  );
}
