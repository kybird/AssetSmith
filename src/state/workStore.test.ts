// 캐릭터 화면 계약 테스트 — 승인 연결·복원·입력 부족 안내·단계 구조·기본 해상도.
// DOM 렌더 검증(화면에서 직접 누르는 것)은 리뷰어 앱 실행이 담당 — 이 파일은
// 화면의 순수 계약(상태 전이·기본값 연결·구조 상수)을 node에서 증명한다.
import { describe, expect, it } from "vitest";
import {
  canRunSteps,
  masterPathFor,
  parseApprovals,
  serializeApprovals,
  useWorkStore,
  EMPTY_APPROVALS,
  type Approval,
  type Approvals,
} from "./workStore";
import { CHARACTER_STEPS } from "../screens/Character";
import { dimsFor } from "../components/GenerationSettings";
import { METHODS } from "../catalog/methods";

const anApproval = (kind: Approval["kind"], path: string): Approval => ({
  kind,
  label: "테스트",
  path,
  approvedAt: 1,
});

describe("승인 연결 — ① 승인이 ②·③ 입력 기본값이 된다", () => {
  it("approve → kind별 최신 승인 경로가 갱신된다", () => {
    const st = useWorkStore.getState();
    st.approve(anApproval("character_master", "D:\\작업\\character_master\\기본-1.png"));
    expect(
      masterPathFor(useWorkStore.getState().approvals, "character_master"),
    ).toBe("D:\\작업\\character_master\\기본-1.png");
  });

  it("재승인 — 같은 kind의 경로를 최신 것으로 덮어쓴다 (기록은 누적)", () => {
    const st = useWorkStore.getState();
    st.approve(anApproval("character_master", "old.png"));
    st.approve(anApproval("character_master", "new.png"));
    const approvals = useWorkStore.getState().approvals;
    expect(masterPathFor(approvals, "character_master")).toBe("new.png");
    expect(useWorkStore.getState().history.length).toBeGreaterThanOrEqual(2);
  });

  it("masterPathFor — 승인 전에는 null (기본 한 장 없음)", () => {
    const empty: Approvals = { ...EMPTY_APPROVALS };
    expect(masterPathFor(empty, "character_directions")).toBeNull();
  });
});

describe("복원 — 앱을 꺼도 승인 경로가 남는다", () => {
  it("serialize → parse 왕복으로 승인 상태가 보존된다", () => {
    const approvals: Approvals = {
      ...EMPTY_APPROVALS,
      character_master: anApproval("character_master", "kept.png"),
    };
    const restored = parseApprovals(serializeApprovals(approvals));
    expect(restored).toEqual(approvals);
    expect(masterPathFor(restored, "character_master")).toBe("kept.png");
  });

  it("일부 kind만 저장된 옛 형식도 빈 슬롯으로 복원한다", () => {
    const restored = parseApprovals(
      JSON.stringify({ character_master: anApproval("character_master", "a.png") }),
    );
    expect(restored.character_master?.path).toBe("a.png");
    expect(restored.character_directions).toBeNull();
    expect(restored.character_walk).toBeNull();
  });
});

describe("입력 부족 안내 — 기본 한 장 없이 ②·③ 실행 금지", () => {
  it("경로가 비었으면 이유를 말한다", () => {
    const r = canRunSteps("");
    expect(r.ok).toBe(false);
    expect(r.reason).toContain("먼저 ①에서 기본 한 장을 승인하거나 파일을 고르세요");
  });

  it("공백만 있는 경로도 거절한다", () => {
    expect(canRunSteps("   ").ok).toBe(false);
  });

  it("경로가 있으면 통과한다", () => {
    expect(canRunSteps("D:\\작업\\character_master\\a.png").ok).toBe(true);
  });
});

describe("캐릭터 ① UI 존재 + 기본 해상도 832×1216", () => {
  it("단계 구조에 ① 기본 한 장이 있고 기본 해상도가 832×1216이다", () => {
    expect(CHARACTER_STEPS.length).toBe(3);
    expect(CHARACTER_STEPS[0].step).toContain("① 기본 한 장");
    expect(CHARACTER_STEPS[0].dims).toEqual({ width: 832, height: 1216 });
  });

  it("기본 해상도는 카탈로그 defaultDims와도 일치한다 (전역 1024² 통합 금지)", () => {
    const still = METHODS.find((m) => m.id === "character-still");
    expect(still?.defaultDims).toEqual({ width: 832, height: 1216 });
    const dims = dimsFor(
      useGenerationSettingsStateForTest(),
      "character-still",
      still?.defaultDims ?? null,
    );
    expect(dims).toEqual({ width: 832, height: 1216 });
  });
});

// 테스트용 설정 상태 — 훅 대신 기본값 객체를 직접 쓴다 (node 환경).
function useGenerationSettingsStateForTest() {
  return {
    prompt: "",
    negative: "",
    dimsOverride: {},
  };
}
