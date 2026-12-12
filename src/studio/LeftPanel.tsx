// 좌측 패널 — '프로젝트'·'방법' 탭 (결합 카드). App.tsx 의 줄 수 한도(150)를
// 지키기 위해 탭 전환을 여기로 옮겼다 — 배치만, 결합 로직은 없다.
import { useState } from "react";
import { ProjectTree } from "./ProjectTree";
import { StudioMethodsTab } from "./CharacterStudio";
import type { ScreenId } from "../state/uiStore";

type Props = {
  screen: ScreenId;
  onScreen: (s: ScreenId) => void;
};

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
      {tab === "project" ? <ProjectTree screen={screen} onScreen={onScreen} /> : <StudioMethodsTab screen={screen} />}
    </>
  );
}
