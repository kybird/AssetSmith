// 하단 패널 — 타임라인 · 콘솔 · 내보내기 (결합 카드 AC#4 → 종류 패널화 카드).
// 타임라인은 재생 부품 Timeline — 뷰포트와 같은 재생 상태(컨테이너 소유)를
// 공유한다. 캐릭터는 캐릭터 컨테이너의 상태, VFX 는 종류 컨테이너의 재생 상태
// (같은 Timeline 부품 재사용 — 설계 §7 "프레임 재생(타임라인과 연동)").
// 콘솔은 사람 말 기록(시각 · 대상 · 결과 — 실패는 첫 줄 + [자세히]).
// 내보내기는 내보낸 파일 목록(경로 · 크기 · 시각)과 폴더 열기.

import { useState } from "react";
import { useStudio, type ConsoleEntry, type ExportEntry } from "./CharacterStudio";
import { useKindStudio } from "./kinds/KindStudio";
import { Timeline } from "./Timeline";
import { VaultList } from "./VaultList";
import { formatClock, humanBytes } from "./studioLogic";
import type { ScreenId } from "../state/uiStore";

export type BottomTab = "timeline" | "console" | "export" | "vault";

type Props = {
  height: number;
  tab: BottomTab;
  onTab: (t: BottomTab) => void;
  screen: ScreenId;
};

const TABS: { id: BottomTab; label: string }[] = [
  { id: "timeline", label: "타임라인" },
  { id: "console", label: "콘솔" },
  { id: "export", label: "내보내기" },
  { id: "vault", label: "보존함" },
];

function DetailToggle({ detail }: { detail: string }) {
  const [open, setOpen] = useState(false);
  return (
    <>
      <button type="button" className="console-detail-btn" onClick={() => setOpen((o) => !o)}>
        {open ? "자세히 ▾" : "자세히 ▸"}
      </button>
      {open && <pre className="muted console-detail">{detail}</pre>}
    </>
  );
}

function ConsoleList({ entries }: { entries: ConsoleEntry[] }) {
  if (entries.length === 0) {
    return <p className="muted bottom-hint">아직 기록이 없다 — 만들기·승인·내보내기를 하면 여기에 흐른다.</p>;
  }
  return (
    <div className="console-list">
      {entries.map((e) => (
        <div key={e.id} className="console-line">
          <span className="console-time">{formatClock(e.at)}</span>
          <span className="console-target">{e.target}</span>
          <span className="console-result">{e.result}</span>
          {e.detail && <DetailToggle detail={e.detail} />}
        </div>
      ))}
    </div>
  );
}

function ExportList({ entries, onReveal }: { entries: ExportEntry[]; onReveal: (p: string) => void }) {
  if (entries.length === 0) {
    return (
      <p className="muted bottom-hint">
        아직 내보낸 파일이 없다 — 인스펙터 '내보내기' 섹션의 Unity로 내보내기를 쓴다.
      </p>
    );
  }
  return (
    <div className="export-list">
      {entries.map((e) => (
        <div key={e.id} className="export-row">
          <span className="export-path" title={e.path}>
            {e.target} — {e.path}
          </span>
          <span className="muted">{humanBytes(e.bytes)}</span>
          <span className="muted">{formatClock(e.at)}</span>
          <button type="button" onClick={() => onReveal(e.path)}>
            폴더 열기
          </button>
        </div>
      ))}
    </div>
  );
}

export function BottomPanel({ height, tab, onTab, screen }: Props) {
  const s = useStudio();
  const k = useKindStudio();
  const vfx = screen === "vfx";
  return (
    <div className="bottom-panel" style={{ height }}>
      <div className="panel-tabs">
        {TABS.map((t) => (
          <button
            key={t.id}
            type="button"
            className={`panel-tab${tab === t.id ? " panel-tab-active" : ""}`}
            onClick={() => onTab(t.id)}
          >
            {t.label}
            {t.id === "console" && s.consoleList.length > 0 ? ` ${s.consoleList.length}` : ""}
          </button>
        ))}
      </div>
      <div className="bottom-body">
        {tab === "timeline" && (
          <div className="tl-wrap">
            {vfx ? (
              <Timeline
                image={k.itemImage}
                sheet={k.selectedItem?.spec ?? null}
                playback={k.vfxPlayback}
                onPlayback={k.onVfxPlayback}
              />
            ) : (
              <Timeline image={s.image} sheet={s.spec} playback={s.playback} onPlayback={s.onPlayback} />
            )}
            <p className="muted tl-note">
              {vfx
                ? "VFX 프레임 — 프레임을 누르거나 끌면 재생이 멈춘다 — 다시 재생을 누른다."
                : "프레임을 누르거나 끌면 재생이 멈춘다 — 다시 재생을 누른다. 방향 시트는 행(앞·왼·오른·뒤)을 고를 수 있다."}
            </p>
          </div>
        )}
        {tab === "console" && <ConsoleList entries={s.consoleList} />}
        {tab === "export" && <ExportList entries={s.exportList} onReveal={s.reveal} />}
        {tab === "vault" && (
          screen === "character" ? (
            <VaultList
              onBigView={(label) => s.setBigView({ label, slot: null, cell: null })}
              onUseReference={(p) => s.setReferencePath(p)}
              canUseReference={s.character !== null}
            />
          ) : (
            <div className="vault-wrap">
              <p className="muted bottom-hint">
                보존함은 캐릭터 화면의 하단 탭에서 쓴다 — 승인 이력 그림을 찾아
                참고 그림으로 넣는 자리다.
              </p>
            </div>
          )
        )}
      </div>
    </div>
  );
}
