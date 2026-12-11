// Review 큐레이션 화면 — 비교 뷰(수평/수직/오니언스킨)·채택/기각·앵커 핀·굽기.
// 계약 출처: 카드 Notes (sprite-gen 큐레이터 이식 목록) + docs/raw Case 26 이후 계약.
// 상태는 curationStore(Zustand)가 소유 — 이 파일은 렌더와 명령 호출만 한다.

import { useCallback, useEffect, useRef, useState } from "react";
import { invoke } from "@tauri-apps/api/core";
import { useCuration, type SnapshotState } from "../state/curationStore";
import { cellCanvasTransform, transformMatrix, type Transform } from "../state/geometry";

function cardMatrix(t: Transform): string {
  const [m00, m01, m10, m11] = transformMatrix(t);
  // CSS matrix(a, b, c, d, tx, ty): x' = a·x + c·y + tx
  return `matrix(${m00}, ${m10}, ${m01}, ${m11}, 0, 0)`;
}

function RunOpener() {
  const [runDir, setRunDir] = useState("");
  const [baseDir, setBaseDir] = useState("");
  const [busy, setBusy] = useState(false);
  const open = useCuration((s) => s.open);
  const createSample = useCuration((s) => s.createSample);
  const notice = useCuration((s) => s.notice);

  async function onOpen() {
    setBusy(true);
    try {
      await open(runDir.trim());
    } catch (e) {
      alert(`런 열기 실패: ${e}`);
    } finally {
      setBusy(false);
    }
  }

  async function onSample() {
    setBusy(true);
    try {
      await createSample(baseDir.trim() || ".");
    } catch (e) {
      alert(`샘플 런 생성 실패: ${e}`);
    } finally {
      setBusy(false);
    }
  }

  return (
    <section className="card">
      <div className="card-title">런 열기</div>
      <div className="field-row">
        <label className="field">
          <span>런 디렉터 (run.json이 있는 폴더)</span>
          <input
            value={runDir}
            onChange={(e) => setRunDir(e.currentTarget.value)}
            placeholder="D:\data\runs\hero-01"
            disabled={busy}
          />
        </label>
        <button onClick={onOpen} disabled={busy || !runDir.trim()}>
          열기
        </button>
      </div>
      <div className="field-row">
        <label className="field">
          <span>샘플 런 생성 위치 (ComfyUI 없이 화면 검증용)</span>
          <input
            value={baseDir}
            onChange={(e) => setBaseDir(e.currentTarget.value)}
            placeholder="비우면 현재 폴더"
            disabled={busy}
          />
        </label>
        <button onClick={onSample} disabled={busy}>
          샘플 런 생성
        </button>
      </div>
      {notice && <p className="message">{notice}</p>}
    </section>
  );
}

/** 표시 계약 4요소 self-report — 뷰 기동 시 1회. '데이터가 있는데 누뷰에
 * 없으면 깨진 뷰다' — 충족 여부를 숨기지 않는다. */
function SelfReport() {
  const report = useCuration((s) => s.selfReport);
  if (!report) return null;
  return (
    <div className="self-report" title="표시 계약 4요소 — 기동 self-report">
      {report.map((r) => (
        <span key={r} className={`chip ${r.includes("미충족") ? "chip-warn" : "chip-ok"}`}>
          {r}
        </span>
      ))}
    </div>
  );
}

function StaleBadges() {
  const bakeStamp = useCuration((s) => s.bakeStamp);
  const dirty = useCuration((s) => s.dirty);
  const runRevision = useCuration((s) => s.runRevision);
  const saveLost = useCuration((s) => s.saveLost);
  const dropped = useCuration((s) => s.dropped);
  const revisionConflict = useCuration((s) => s.revisionConflict);
  const busyNotice = useCuration((s) => s.busyNotice);
  const reloadView = useCuration((s) => s.reloadView);
  const unbaked = dirty || (bakeStamp != null && bakeStamp.run_revision !== runRevision);
  return (
    <>
      {unbaked && <span className="badge badge-stale">미굽음 — 저장·굽기 후 시트가 낡는다</span>}
      {busyNotice && <span className="badge badge-busy">{busyNotice} (503 busy)</span>}
      {saveLost && (
        <div className="banner banner-err">
          저장 실패 — 편집은 유지되지만 지금 저장 안 되고 있음: {saveLost}
        </div>
      )}
      {revisionConflict && (
        <div className="banner banner-warn">
          {revisionConflict}
          <button onClick={() => void reloadView()}>다시 불러오기</button>
        </div>
      )}
      {dropped.map((name) => (
        <div key={name} className="banner banner-warn">
          행 "{name}"의 큐레이션은 세대 불일치로 이번 로드에 적용되지 않았다 — 원본은
          curation.json에 그대로 있다. 다시 저장하면 curation.stale-*.json 백업이 남는다.
        </div>
      ))}
    </>
  );
}

/** 앵커 칩 — 방향별 identity 프레임. pending(unverifiable, 추출 미완료)은
 * 정상 진행이라 실패로 색칠하지 않는다. broken(regenerated)만 재지정 필요. */
function AnchorChips({ st }: { st: SnapshotState }) {
  const snapshot = useCuration((s) => s.snapshot);
  const anchorsStale = useCuration((s) => s.anchorsStale);
  const pinAnchor = useCuration((s) => s.pinAnchor);
  const direction = st.direction;
  if (!snapshot || !direction) return null;
  const resolved = snapshot.anchors.find((a) => a.direction === direction);
  const stale = anchorsStale.find((a) => a.direction === direction);
  const cls = !stale ? "chip-ok" : stale.reason === "regenerated" ? "chip-err" : "chip-pending";
  const label = !stale
    ? "앵커"
    : stale.reason === "regenerated"
      ? "앵커 broken — 재지정 필요"
      : "앵커 pending — 추출 대기";
  return (
    <button
      className={`chip ${cls} chip-btn`}
      title={`${label} — 클릭: 현재 재생 첫 인스턴스를 핀. 낡은 핀 재클릭 = 명시 재지정`}
      onClick={() => {
        if (!resolved) return;
        pinAnchor(direction, resolved.state, resolved.index);
      }}
    >
      {label}: {resolved ? `${resolved.state}#${resolved.index}` : "—"}
      {resolved?.source === "default" ? " (기본)" : " (핀)"}
    </button>
  );
}

function FrameCard({
  stateName,
  idx,
  zone,
}: {
  stateName: string;
  idx: number;
  zone: "sequence" | "pool";
}) {
  const snapshot = useCuration((s) => s.snapshot);
  const entry = useCuration((s) => s.entries[stateName]);
  const origOn = useCuration((s) => s.origOn[stateName]);
  const gridOn = useCuration((s) => s.gridOn[stateName]);
  const moveToZone = useCuration((s) => s.moveToZone);
  const setTransform = useCuration((s) => s.setTransform);
  const clearTransform = useCuration((s) => s.clearTransform);
  const frameUrl = useCuration((s) => s.frameUrl);
  const [url, setUrl] = useState<string | null>(null);
  const t = entry?.transforms[idx];
  const st = snapshot?.states.find((x) => x.name === stateName);
  const info = st?.frames.find((f) => f.index === idx);

  useEffect(() => {
    if (!info?.present) return;
    let live = true;
    void frameUrl(stateName, idx, Boolean(origOn && info.hasOrig)).then((u) => {
      if (live) setUrl(u);
    });
    return () => {
      live = false;
    };
  }, [stateName, idx, origOn, info?.present, info?.hasOrig, frameUrl, info]);

  if (!snapshot || !entry || !st) return null;
  const isClone = entry.clones[idx] !== undefined;
  const pitch = st.pixelScale > 1 ? st.pixelScale : 0;
  return (
    <div className="frame-card" title={`#${idx}${isClone ? ` (복제 → 원본 #${entry.clones[idx]})` : ""}`}>
      <div className="frame-thumb">
        {info?.present && url ? (
          <div className="frame-img-wrap">
            {t && <img src={url} alt={`#${idx}`} style={{ transform: cardMatrix(t) }} className="frame-img" />}
            {!t && <img src={url} alt={`#${idx}`} className="frame-img" />}
            {gridOn && pitch > 0 && <GridOverlay pitch={pitch} />}
          </div>
        ) : (
          <div className="frame-missing">{info?.present ? "로딩…" : "결측"}</div>
        )}
      </div>
      <div className="frame-actions">
        <span className="frame-idx">#{idx}</span>
        {zone === "pool" ? (
          <button onClick={() => moveToZone(stateName, idx, "sequence")}>채택</button>
        ) : (
          <button onClick={() => moveToZone(stateName, idx, "pool")}>보관</button>
        )}
        {zone === "sequence" && (
          <>
            <button onClick={() => setTransform(stateName, idx, { rotate: ((t?.rotate ?? 0) + 90 + 360) % 360 })}>
              ↺90
            </button>
            <button onClick={() => setTransform(stateName, idx, { flipX: ((t?.flipX ?? 0) === 0 ? 1 : 0) as 0 | 1 })}>
              ⇋
            </button>
            <button onClick={() => setTransform(stateName, idx, { dx: (t?.dx ?? 0) - 1 })}>◀</button>
            <button onClick={() => setTransform(stateName, idx, { dx: (t?.dx ?? 0) + 1 })}>▶</button>
            <button onClick={() => setTransform(stateName, idx, { dy: (t?.dy ?? 0) - 1 })}>▲</button>
            <button onClick={() => setTransform(stateName, idx, { dy: (t?.dy ?? 0) + 1 })}>▼</button>
            {t && <button onClick={() => clearTransform(stateName, idx)}>원복</button>}
          </>
        )}
      </div>
    </div>
  );
}

function GridOverlay({ pitch }: { pitch: number }) {
  const lines: React.ReactNode[] = [];
  for (let x = 0; x <= 100; x += (pitch / 64) * 100) {
    lines.push(<div key={`v${x}`} className="grid-line v" style={{ left: `${x}%` }} />);
  }
  for (let y = 0; y <= 100; y += (pitch / 64) * 100) {
    lines.push(<div key={`h${y}`} className="grid-line h" style={{ top: `${y}%` }} />);
  }
  return <div className="grid-overlay">{lines}</div>;
}

/** 비교 뷰 — 수평/수직/오니언스킨 3모드. 재생 순서(selected 진실)를 굽기와
 * 같은 변형 행렬(cellCanvasTransform — geometry.ts 미러)로 그린다. */
function CompareView({ st }: { st: SnapshotState }) {
  const entry = useCuration((s) => s.entries[st.name]);
  const mode = useCuration((s) => s.compareMode);
  const origOn = useCuration((s) => s.origOn[st.name]);
  const frameUrl = useCuration((s) => s.frameUrl);
  const snapshot = useCuration((s) => s.snapshot);
  const canvasRef = useRef<HTMLCanvasElement | null>(null);
  const play = entry ? entry.order.filter((i) => entry.sel.has(i)) : [];
  const cell = snapshot?.cell ?? { width: 64, height: 64 };

  const draw = useCallback(async () => {
    const canvas = canvasRef.current;
    if (!canvas) return;
    const urls = await Promise.all(play.map((i) => frameUrl(st.name, i, Boolean(origOn))));
    const imgs = await Promise.all(
      urls.map(
        (u) =>
          new Promise<HTMLImageElement | null>((res) => {
            if (!u) return res(null);
            const img = new Image();
            img.onload = () => res(img);
            img.onerror = () => res(null);
            img.src = u;
          }),
      ),
    );
    const gap = 8;
    const pad = 8;
    const w = cell.width;
    const h = cell.height;
    const cols =
      mode === "h" ? play.length : 1;
    const rows = mode === "v" ? play.length : 1;
    canvas.width = pad * 2 + (mode === "onion" ? w : cols * w + gap * (cols - 1));
    canvas.height = pad * 2 + (mode === "onion" ? h : rows * h + gap * (rows - 1));
    const ctx = canvas.getContext("2d");
    if (!ctx) return;
    ctx.imageSmoothingEnabled = false;
    ctx.clearRect(0, 0, canvas.width, canvas.height);
    play.forEach((idx, i) => {
      const img = imgs[i];
      if (!img) return;
      const t = entry?.transforms[idx];
      const slotX =
        mode === "h" ? pad + i * (w + gap) : pad;
      const slotY =
        mode === "v" ? pad + i * (h + gap) : pad;
      ctx.save();
      if (mode === "onion") {
        ctx.globalAlpha = i === 0 ? 1 : 0.45; // 첫 프레임 불투명, 나머지 겹침
      }
      if (!t) {
        ctx.drawImage(img, slotX, slotY, w, h);
      } else {
        const [a, b, c, d, e, f] = cellCanvasTransform(t, w, h);
        ctx.setTransform(a, b, c, d, e + slotX, f + slotY);
        ctx.drawImage(img, 0, 0, w, h);
        ctx.setTransform(1, 0, 0, 1, 0, 0);
      }
      ctx.restore();
    });
  }, [play, entry, mode, origOn, st.name, cell.width, cell.height, frameUrl]);

  useEffect(() => {
    void draw();
  }, [draw]);

  return (
    <div className="compare">
      <div className="compare-controls">
        {(["h", "v", "onion"] as const).map((m) => (
          <label key={m}>
            <input
              type="radio"
              name={`cmp-${st.name}`}
              checked={mode === m}
              onChange={() => useCuration.getState().setCompareMode(m)}
            />
            {m === "h" ? "수평" : m === "v" ? "수직" : "오니언스킨"}
          </label>
        ))}
        <span className="muted">
          재생 {play.length}프레임 · {cell.width}×{cell.height}
        </span>
      </div>
      <div className="compare-canvas-wrap">
        <canvas ref={canvasRef} className="compare-canvas" />
      </div>
    </div>
  );
}

function StatePanel({ st }: { st: SnapshotState }) {
  const entry = useCuration((s) => s.entries[st.name]);
  const gridOn = useCuration((s) => s.gridOn[st.name]);
  const origOn = useCuration((s) => s.origOn[st.name]);
  const toggleGrid = useCuration((s) => s.toggleGrid);
  const toggleOrig = useCuration((s) => s.toggleOrig);
  const setActiveState = useCuration((s) => s.setActiveState);
  const dropped = useCuration((s) => s.dropped);
  const droppedHere = dropped.includes(st.name);
  if (!entry) return null;
  const sequence = entry.order.filter((i) => entry.sel.has(i));
  const pool = entry.order.filter((i) => !entry.sel.has(i));
  return (
    <section className={`card state-panel${droppedHere ? " state-dropped" : ""}`}>
      <div className="card-title">
        <button className="state-name" onClick={() => setActiveState(st.name)}>
          {st.name}
        </button>
        {st.fps != null && <span className="muted"> · {st.fps}fps</span>}
        {st.pixelScale > 1 && <span className="muted"> · 격자 {st.pixelScale}px</span>}
        {/* 표시 렌즈 토글 — 표시 전용 상태, 저장하지 않는다 (계약 ⑨) */}
        <label className="lens">
          <input type="checkbox" checked={gridOn} onChange={() => toggleGrid(st.name)} />
          픽셀 격자
        </label>
        <label className="lens">
          <input type="checkbox" checked={origOn} onChange={() => toggleOrig(st.name)} />
          원본화질
        </label>
        {/* 생성재료 칩 — 표시 계약 ② */}
        {st.materials.map((m) => (
          <span key={`${m.role}-${m.label}`} className="chip chip-mat" title={m.source ?? ""}>
            {m.role}: {m.label}
          </span>
        ))}
        <AnchorChips st={st} />
      </div>
      {droppedHere && (
        <div className="banner banner-warn">
          세대 드롭 행 — 이 행의 저장된 큐레이션은 현재 프레임에 적용 불증명. 다시 선택해
          저장해라 (조용한 소실 아님 — 원본은 사이드카에 남는다).
        </div>
      )}
      <div className="zone">
        <div className="zone-label">시퀀스 (재생 — 굽기는 이 순서를 읽는다)</div>
        <div className="zone-cards">
          {sequence.length === 0 && <span className="muted">비어 있다 — 후보풀에서 채택해라</span>}
          {sequence.map((i) => (
            <FrameCard key={i} stateName={st.name} idx={i} zone="sequence" />
          ))}
        </div>
      </div>
      <div className="zone">
        <div className="zone-label">후보풀 (보관은 굽기·기본값에서 제외 — deleted는 보관함이다)</div>
        <div className="zone-cards">
          {pool.map((i) => (
            <FrameCard key={i} stateName={st.name} idx={i} zone="pool" />
          ))}
        </div>
      </div>
      <CompareView st={st} />
    </section>
  );
}

function BaseReferenceRow() {
  const snapshot = useCuration((s) => s.snapshot);
  const [url, setUrl] = useState<string | null>(null);
  useEffect(() => {
    const base = snapshot?.base;
    if (!snapshot || !base) return;
    let live = true;
    invoke<string>("curation_frame", { runDir: snapshot.runDir, rel: base })
      .then((u) => {
        if (live) setUrl(u);
      })
      .catch(() => setUrl(null));
    return () => {
      live = false;
    };
  }, [snapshot]);
  if (!snapshot?.base) return null;
  return (
    <section className="card">
      <div className="card-title">
        베이스 참조 행 <span className="muted">{snapshot.base}</span>
      </div>
      {url ? (
        <img src={url} alt="base" className="base-ref" />
      ) : (
        <span className="muted">베이스 이미지를 못 읽는다 — 경고 (조용한 생략 금지)</span>
      )}
    </section>
  );
}

function Dialogs() {
  const dialog = useCuration((s) => s.dialog);
  const confirm = useCuration((s) => s.confirmDialog);
  const dismiss = useCuration((s) => s.dismissDialog);
  if (!dialog) return null;
  return (
    <div className="dialog-backdrop">
      <div className="dialog">
        {dialog.kind === "missingSelection" && (
          <>
            <p>다음 행에 선택된 프레임이 없다: {dialog.rows.join(", ")}</p>
            <p className="muted">빈 행으로 굽기 진행할까요?</p>
            <div className="dialog-actions">
              <button onClick={() => void confirm()}>빈 행으로 진행</button>
              <button onClick={dismiss}>취소</button>
            </div>
          </>
        )}
        {dialog.kind === "impossible" && (
          <>
            <p>{dialog.message}</p>
            <div className="dialog-actions">
              <button onClick={() => void confirm()}>다시 불러오기</button>
              <button onClick={dismiss}>취소</button>
            </div>
          </>
        )}
        {dialog.kind === "confirmDefaultSave" && (
          <>
            <p>변경 없음 — 기본값(빈 큐레이션)을 저장할까요?</p>
            <p className="muted">프롬프트·경로·창작물은 절대 기본값으로 저장되지 않는다.</p>
            <div className="dialog-actions">
              <button onClick={() => void confirm()}>저장</button>
              <button onClick={dismiss}>취소</button>
            </div>
          </>
        )}
      </div>
    </div>
  );
}

function LoudRejects() {
  const rejects = useCuration((s) => s.rejects);
  const dismiss = useCuration((s) => s.dismissRejects);
  if (!rejects.length) return null;
  return (
    <div className="banner banner-err">
      <div>범위 밖 입력 거부 (클램프하지 않는다):</div>
      {rejects.map((r, i) => (
        <div key={i}>{r}</div>
      ))}
      <button onClick={dismiss}>확인</button>
    </div>
  );
}

function BakeButton() {
  const snapshot = useCuration((s) => s.snapshot);
  const save = useCuration((s) => s.save);
  const [busy, setBusy] = useState(false);
  const [result, setResult] = useState<string | null>(null);
  if (!snapshot) return null;

  async function onBake() {
    setBusy(true);
    setResult(null);
    try {
      // 누락 선택 질문 (대화 상자 1종) — 빈 행은 승인 후에만 굽는다.
      const s0 = useCuration.getState();
      const empty = Object.entries(s0.entries)
        .filter(([, e]) => e.sel.size === 0)
        .map(([name]) => name);
      if (empty.length) {
        useCuration.setState({ dialog: { kind: "missingSelection", rows: empty } });
        setBusy(false);
        return;
      }
      await save();
      const s = useCuration.getState();
      // 굽기는 selected만 읽는다 — 행 플랜(재생 순서·원본 해소)을 수집한다.
      const frames: string[] = [];
      const frameIndex = new Map<string, number>();
      const states: string[] = [];
      const instances: number[][] = [];
      for (const st of snapshot!.states) {
        const e = s.entries[st.name];
        if (!e) continue;
        const play = e.order.filter((i) => e.sel.has(i));
        states.push(st.name);
        instances.push(
          play.map((i) => {
            const src = e.clones[i] ?? i; // 복제 → 원본 (rect 공유, 텍스처 0추가)
            const rel = `frames/${st.name}/frame-${src}.png`;
            if (!frameIndex.has(rel)) {
              frameIndex.set(rel, frames.length);
              frames.push(rel);
            }
            return frameIndex.get(rel)!;
          }),
        );
      }
      const dataUrls = await Promise.all(
        frames.map((rel) =>
          invoke<string>("curation_frame", { runDir: snapshot!.runDir, rel }),
        ),
      );
      const b64 = dataUrls.map((u) => u.replace(/^data:image\/png;base64,/, ""));
      const out = await invoke<Record<string, unknown>>("unity_generate_deliverable", {
        frames: b64,
        states,
        instances,
        cellWidth: snapshot!.cell.width,
        cellHeight: snapshot!.cell.height,
        tileSize: snapshot!.cell.width,
        assetId: "curation-" + (snapshot!.runDir.split(/[\\/]/).pop() ?? "run"),
        gameInput: "keyboard",
        frameVariant: "pixel",
        curationApplied: true,
      });
      const stamp = await invoke<unknown>("curation_stamp_bake", { runDir: snapshot!.runDir });
      useCuration.setState({ bakeStamp: stamp as never, dirty: false });
      const g7 = (out as { g7?: { verdict?: string } }).g7;
      setResult(`굽기 완료 — G7: ${g7?.verdict ?? "?"} · 스프라이트 시트 생성`);
    } catch (e) {
      setResult(`굽기 실패: ${e}`);
    } finally {
      setBusy(false);
    }
  }

  return (
    <div className="bake">
      <button onClick={() => void onBake()} disabled={busy}>
        {busy ? "굽는 중…" : "시트 굽기 (selected만)"}
      </button>
      {result && <span className="message">{result}</span>}
    </div>
  );
}

export default function Review() {
  const snapshot = useCuration((s) => s.snapshot);
  const activeState = useCuration((s) => s.activeState);
  const st = snapshot?.states.find((x) => x.name === activeState) ?? snapshot?.states[0];
  return (
    <div className="review">
      <RunOpener />
      {snapshot && (
        <>
          <section className="card">
            <div className="card-title">
              Review — {snapshot.runDir}
              <span className="chip chip-ok">세대 {snapshot.runRevision.slice(0, 8)}</span>
              {snapshot.runRevision && <StaleBadges />}
            </div>
            <SelfReport />
            <LoudRejects />
            <BakeButton />
            <div className="state-tabs">
              {snapshot.states.map((s) => (
                <StateTabButton key={s.name} name={s.name} />
              ))}
            </div>
          </section>
          <BaseReferenceRow />
          {st && <StatePanel st={st} />}
          <Dialogs />
        </>
      )}
    </div>
  );
}

function StateTabButton({ name }: { name: string }) {
  const activeState = useCuration((s) => s.activeState);
  const setActiveState = useCuration((s) => s.setActiveState);
  const dropped = useCuration((s) => s.dropped);
  const droppedHere = dropped.includes(name);
  return (
    <button
      className={`tab${activeState === name ? " tab-active" : ""}${droppedHere ? " tab-dropped" : ""}`}
      onClick={() => setActiveState(name)}
    >
      {name}
      {droppedHere && " ⚠"}
    </button>
  );
}
