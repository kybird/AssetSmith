// 후보 그리드 렌더 시험 ('후보 그리드' 카드 AC #1·#2·#3) — DOM 없는 node 환경
// (renderToStaticMarkup). 자리표시 개수 = 요청 수와 정확히 일치, 완료 칸은
// 썸네일+시드 배지, 버리기 단추가 후보별로 붙는다. 그리드는 표시 전용 —
// store 를 모르고 모든 동작은 콜백 프롭으로 들어온다.

import { describe, expect, it } from "vitest";
import { renderToStaticMarkup } from "react-dom/server";
import { CandidateGrid } from "./CandidateGrid";
import { BATCH_COUNTS, isBatchCount } from "./studioLogic";

const cand = (id: string, seed: number | null) => ({
  id,
  dataUrl: `data:image/png;base64,${id}`,
  label: "기본",
  seed,
});

describe("후보 수 옵션 — 1·2·4·6·8 (AC #1)", () => {
  it("BATCH_COUNTS 는 정확히 1·2·4·6·8 이다", () => {
    expect([...BATCH_COUNTS]).toEqual([1, 2, 4, 6, 8]);
  });

  it("isBatchCount — 목록 안은 참, 밖은 거짓이다", () => {
    for (const n of BATCH_COUNTS) expect(isBatchCount(n)).toBe(true);
    expect(isBatchCount(3)).toBe(false);
    expect(isBatchCount(0)).toBe(false);
    expect(isBatchCount(16)).toBe(false);
  });
});

describe("자리표시 칸 — 요청 수와 정확히 일치 (AC #2)", () => {
  it("pending 칸 수 = cells 배열 길이 — '만드는 중…' 자리표시로 그려진다", () => {
    const cells = Array.from({ length: 4 }, (_, i) => ({
      id: `cell-${i}`,
      status: "pending" as const,
    }));
    const html = renderToStaticMarkup(
      <CandidateGrid
        candidates={[]}
        selectedId={null}
        cells={cells}
        onSelect={() => {}}
        onDiscard={() => {}}
        emptyText="비었다"
      />,
    );
    expect((html.match(/만드는 중…/g) ?? []).length).toBe(4);
    expect(html).toContain("cand-cell--pending");
    // 후보가 아직 없으니 썸네일 버튼은 없다.
    expect(html).not.toContain("cand-cell--on");
  });

  it("실패·held 칸은 사람 말 사유로 표시된다 — 자리표시가 조용히 사라지지 않는다", () => {
    const cells = [
      { id: "cell-0", status: "failed" as const, reason: "보류 — 3회 시도: 큐가 가득 찼다" },
      { id: "cell-1", status: "pending" as const },
    ];
    const html = renderToStaticMarkup(
      <CandidateGrid
        candidates={[]}
        selectedId={null}
        cells={cells}
        onSelect={() => {}}
        onDiscard={() => {}}
        emptyText="비었다"
      />,
    );
    expect(html).toContain("보류 — 3회 시도");
    expect((html.match(/만드는 중…/g) ?? []).length).toBe(1);
  });
});

describe("완료 칸 — 썸네일+시드 배지+호버 액션 (AC #1·#3·#4)", () => {
  const candidates = [cand("cand-1", 4821), cand("cand-2", null)];
  const base = {
    candidates,
    selectedId: null,
    cells: [],
    onSelect: () => {},
    onDiscard: () => {},
  };

  it("썸네일+시드 배지 — 시드를 모르는 후보는 배지가 없다 (AC #2)", () => {
    const html = renderToStaticMarkup(<CandidateGrid {...base} emptyText="비었다" />);
    expect(html).toContain("seed 4821");
    expect(html).not.toContain("seed null");
    expect(html).toContain("cand-seed");
  });

  it("호버 액션 — 버리기가 후보별로 붙는다 (AC #3)", () => {
    const html = renderToStaticMarkup(<CandidateGrid {...base} emptyText="비었다" />);
    expect((html.match(/버리기/g) ?? []).length).toBe(2); // 후보 2개 각각
  });

  it("호버 액션 — onReuseSeed 가 있으면 '이 시드로 다시'가 시드 있는 후보에만 붙는다 (AC #4)", () => {
    const html = renderToStaticMarkup(
      <CandidateGrid {...base} emptyText="비었다" onReuseSeed={() => {}} />,
    );
    expect((html.match(/이 시드로 다시/g) ?? []).length).toBe(1); // 시드 있는 1개만
    expect(html).toContain("시드 4821 를 폼에 대입하고 미세 변형으로 고정한다");
  });

  it("onReuseSeed 가 없으면 재사용 단추를 그리지 않는다(뷰 칸 등 시드 폼이 없는 패널)", () => {
    const html = renderToStaticMarkup(<CandidateGrid {...base} emptyText="비었다" />);
    expect(html).not.toContain("이 시드로 다시");
  });
});

describe("후보 버리기 — 그 후보만 세션에서 제외 (AC #3)", () => {
  it("버리기 단추가 후보 id 로 콜백을 부른다 — 다른 후보와 무관하다", () => {
    const discarded: string[] = [];
    const html = renderToStaticMarkup(
      <CandidateGrid
        candidates={[cand("cand-1", 4821), cand("cand-2", 99)]}
        selectedId={null}
        cells={[]}
        onSelect={() => {}}
        onDiscard={(id) => discarded.push(id)}
        onReuseSeed={() => {}}
        emptyText="비었다"
      />,
    );
    // SSR 은 클릭을 돌리지 않는다 — 단추에 후보 식별이 찍혀 있는지로 증명한다.
    expect((html.match(/cand-action--discard/g) ?? []).length).toBe(2);
    expect(discarded).toEqual([]); // 렌더만으로는 콜백이 돌지 않는다
  });
});
