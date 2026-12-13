// 인스펙터 — 만들기 · 결과 · 내보내기 세 섹션 (설계 §4.3, 결합 카드 AC#3).
// 방법(동작)을 고르면 필요한 입력만 보인다: 기본 한 장은 프롬프트·네거티브·
// 시드·크기·참조, 방향은 기준 한 장·셀 프리셋, 걷기는 기준 한 장.
// 생성 invoke 명령·인자는 지워진 src/screens/Character.tsx 에서 그대로다.
// 화면 문자열은 용어 규칙(§9)을 따른다 — T번호·모델 내부 이름은 없다.

import { useEffect, useRef, useState } from "react";
import { useStudio } from "./CharacterStudio";
import { methodsForScreen } from "../catalog/methods";
import { MethodCard } from "../components/MethodCard";
import { BrowseField } from "../components/BrowseField";
import { ImagePreview } from "../components/ImagePreview";
import { ProgressBar } from "../components/ProgressBar";
import { VerdictSummary } from "../components/VerdictSummary";
import { dimsFor, useGenerationSettings } from "../components/GenerationSettings";
import { canRunSteps } from "../state/workStore";
import { CLIP_CATALOG, clipSlot, isApprovedFileMissing, type ClipSlotId } from "../state/projectStore";
import {
  BASE_DIMS,
  defaultExportCell,
  exportSummary,
  maskIsFresh,
  PROMPT_REQUIRED_MESSAGE,
  promptReady,
  REGEN_STRENGTHS,
  validExportCellSizes,
  type RegenStrength,
} from "./studioLogic";

const METHODS = methodsForScreen("character");

export function Inspector() {
  const s = useStudio();
  const character = s.character;
  // (정의/파생 분리 — 과도기) base·directions 는 정의에서 풀어 읽는다(clipSlot 보기).
  // 인스펙터 통째 전환은 다음 카드('선택 기반 인스펙터 껍데기') 몫.
  const clip = character ? clipSlot(character, s.clipId) : null;
  const [genSettings] = useGenerationSettings();
  const baseDims = dimsFor(genSettings, "character-still", BASE_DIMS) ?? BASE_DIMS;
  // 다시 그리기 섹션 — 마스크를 확정하면 그 섹션으로 굴려 보낸다. 칠하기(뷰포트)와
  // 실행 단추(인스펙터 아래)가 시선 흐름에서 떨어져 있던 Case 95 후속.
  const regenSectionRef = useRef<HTMLElement | null>(null);
  useEffect(() => {
    if (s.maskResult && !s.maskOpen) regenSectionRef.current?.scrollIntoView({ block: "nearest", behavior: "smooth" });
  }, [s.maskResult, s.maskOpen]);

  // 만들기 폼의 지역 값 — 동작이 바뀌면 시드만 비운다(재현 입력 초기화).
  const [negative, setNegative] = useState(genSettings.negative);
  const [seedText, setSeedText] = useState("");
  const [widthText, setWidthText] = useState(String(baseDims.width));
  const [heightText, setHeightText] = useState(String(baseDims.height));
  useEffect(() => setSeedText(""), [s.clipId, character?.id]);

  // 다시 그리기 폼의 지역 값 — 부분 프롬프트는 캐릭터가 바뀌면 비운다.
  const [partPrompt, setPartPrompt] = useState("");
  const [strength, setStrength] = useState<RegenStrength>("much");
  const [regenCount, setRegenCount] = useState(2);
  const [regenSeedText, setRegenSeedText] = useState("");
  useEffect(() => {
    setPartPrompt("");
    setRegenSeedText("");
  }, [character?.id]);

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
  const promptOk = promptReady(character.definition.description);
  // 마스크 신선도 — 마스크를 올린 승인본이 지금 기준 자세(정의 승인본)와 같을 때만 유효하다.
  const maskFresh = maskIsFresh(s.maskForPath, character.definition.basePosePath);
  // 내보내기 셀 크기(카드 '내보내기 축소 규격') — 이 규격에서 정수로 나눠
  // 떨어지는 값만 고를 수 있다. 저장된 값이 지금 규격에 안 맞으면 기본값으로
  // 부리낸 셈이 보인다(선택 목록이 곧 진실 — 속이지 않는다).
  const cellOptions = validExportCellSizes(clip.sheet);
  const cellSize = cellOptions.includes(s.exportCellSize)
    ? s.exportCellSize
    : defaultExportCell(clip.sheet);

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
            <select value={s.clipId} onChange={(e) => s.selectClip(e.currentTarget.value as ClipSlotId)}>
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
              value={character.definition.description}
              onChange={(e) => s.updatePrompt(e.currentTarget.value)}
              disabled={!s.reachable || s.genBusy}
              placeholder="a chibi knight in silver armor…"
            />
          </label>
        ) : (
          <label className="field">
            <span>프롬프트 (기본 한 장과 공유 — 기본 동작에서 고친다)</span>
            <input value={character.definition.description} readOnly />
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
              <p className="muted">
                셀 1024 · 4행(방향) 시트를 만든다 — 각 방향을 기본 한 장과 같은 해상도(1024²)로 따로 그린다.
              </p>
            ) : (
              <p className="muted">셀 32 · 4행(방향) × 4열(프레임) 시트를 만든다.</p>
            )}
          </>
        )}

        <button
          type="button"
          onClick={() => s.generate({ negative, seedText })}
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

      {/* --- 다시 그리기 (기본 동작 — 승인본 위의 부분 재생성, 설계 §13.2) ---
          늘 승인본 원본 + 마스크에서 시작한다(Case 55). 마스크는 뷰포트 도구가
          컨텍스트에 올려 둔 것(maskResult) — 승인본이 바뀌면 오래된 것으로
          안내하고 다시 고르게 한다. */}
      {s.clipId === "base" && (
        <section className="insp-section" ref={regenSectionRef}>
          <div className="insp-title">다시 그리기</div>
          {!s.maskResult ? (
            s.maskOpen ? (
              <p className="message">
                지금 칠하는 중이다 — 다 그렸으면 도구 줄 맨 오른쪽 '이 부분으로 확정'을 누른다. 칠한 넓이는 도구 줄에 보인다.
              </p>
            ) : (
              <p className="muted">
                뷰포트 위 '다시 그릴 부분 고르기'로 다시 그릴 부분을 칠한다 — 칠한 부분만 새 그림으로 바꾸고 나머지는 원본 그대로다.
              </p>
            )
          ) : !maskFresh ? (
            <p className="message">
              승인본이 바뀌어 마스크가 오래됐다 — 뷰포트 위 '다시 그릴 부분 고르기'로 부분을 다시 고른다.
            </p>
          ) : (
            <>
              <p className="muted">
                다시 그릴 부분 — 넓이 {s.maskResult.areaPercent.toFixed(1)}% · 승인본 위에 칠한 마스크
              </p>
              <label className="field">
                <span>이 부분에 넣을 것 (비우면 캐릭터 프롬프트를 유지한다)</span>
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
                    placeholder="123"
                    disabled={!s.reachable || s.genBusy}
                  />
                </label>
              </div>
              <button
                type="button"
                onClick={() =>
                  s.regeneratePart({ partPrompt, strength, count: regenCount, seedText: regenSeedText })
                }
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
                      title="고른 후보(뷰포트 아래)를 새 승인본으로 기록한다 — 원본 승인본은 파일로 남는다"
                    >
                      {s.approveBusy ? "승인 중…" : "승인 →"}
                    </button>
                  </div>
                  <p className="muted">
                    뷰포트 아래에서 후보를 눌러 크게 본다 — 승인하면 새 승인본이 되고 트리 ✓ 이 그대로 유지된다.
                  </p>
                </>
              ) : (
                <p className="muted">만들어진 후보는 뷰포트 아래 후보 띠에 모인다.</p>
              )}
            </>
          )}
        </section>
      )}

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
        <pre className="muted insp-spec">{exportSummary(clip.sheet, clip.fps, cellSize).join("\n")}</pre>
        {clip.sheet ? (
          clip.approvedPath ? (
            <>
              {/* 내보내기 축소(카드 '내보내기 축소 규격') — 승인 원본은 크게 유지
                  하고 내보낼 때만 셀 크기(32·64·128·256, 기본 32 = 기존 계약)를
                  골라 정수 축소한다. 재생·미리보기는 원본 그대로다. */}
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
