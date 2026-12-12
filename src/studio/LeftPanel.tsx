// 좌측 패널 — '프로젝트'·'방법' 탭 (결합 카드 → 종류 패널화 카드). App.tsx 의
// 줄 수 한도(150)를 지키기 위해 탭 전환을 여기로 둔다 — 배치만, 결합 로직은 없다.
import { useState } from "react";
import { ProjectTree } from "./ProjectTree";
import { StudioMethodsTab } from "./CharacterStudio";
import { MethodsRow } from "../components/MethodCard";
import type { ScreenId } from "../state/uiStore";

type Props = {
  screen: ScreenId;
  onScreen: (s: ScreenId) => void;
};

/** '방법' 탭 — 캐릭터는 결합물(인스펙터와 연결), 종류는 읽는 카드(만들기는
 *  인스펙터에서), 소재·검토·설정은 방법 카드가 없다. */
function MethodTab({ screen }: { screen: ScreenId }) {
  const [sel, setSel] = useState<string | null>(null);
  if (screen === "character") return <StudioMethodsTab screen={screen} />;
  if (screen === "icons" || screen === "tiles" || screen === "textures" || screen === "vfx") {
    return (
      <>
        <MethodsRow screen={screen} selected={sel} onSelect={setSel} />
        <p className="muted tree-hint">
          방법 카드 — 잘하는 것·한계·필요한 것. 만들기는 오른쪽 인스펙터에서 한다.
        </p>
      </>
    );
  }
  return <p className="muted">이 화면에는 방법 카드가 없다 — 소재는 왼쪽에서 검색한다.</p>;
}

export function LeftPanel({ screen, onScreen }: Props) {
  const [tab, setTab] = useState<"project" | "method">("project");
  return (
    <>
      <div className="panel-tabs">
        <button
          type="button"
          className={`panel-tab${tab === "project" ? " panel-tab-active" : ""}`}
          onClick={() => setTab("project")}
        >
          프로젝트
        </button>
        <button
          type="button"
          className={`panel-tab${tab === "method" ? " panel-tab-active" : ""}`}
          onClick={() => setTab("method")}
        >
          방법
        </button>
      </div>
      {tab === "project" ? <ProjectTree screen={screen} onScreen={onScreen} /> : <MethodTab screen={screen} />}
    </>
  );
}
