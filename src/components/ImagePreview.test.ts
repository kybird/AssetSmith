// ImagePreview 계약 테스트 — buildPreviewArgs가 image_preview 명령 시그니처
// (path: String, max_edge: Option<u32>, 기본 512·상한 2048·loud reject)와
// 맞는지 증명한다 (미리보기 카드 ④ — 코드 경로 증명, queueForm.test.ts 방식).
import { describe, expect, it } from "vitest";
import {
  buildPreviewArgs,
  PREVIEW_DEFAULT_EDGE,
  PREVIEW_MAX_EDGE,
} from "./ImagePreview";

describe("buildPreviewArgs — image_preview 시그니처 미러", () => {
  it("정상 경로는 args를 만들고 기본 512·상한 2048을 지킨다", () => {
    // 기본 — maxEdge 생략은 백엔드 Option None(=기본 512)에 맡긴다.
    const bare = buildPreviewArgs("D:\\game\\hero.png");
    expect(bare.ok).toBe(true);
    if (bare.ok) expect(bare.args).toEqual({ path: "D:\\game\\hero.png" });
    // 지정 — maxEdge 그대로 전달(Tauri 2가 camelCase→snake_case 변환).
    const edged = buildPreviewArgs(" D:\\game\\hero.png ", 128);
    expect(edged.ok).toBe(true);
    if (edged.ok) expect(edged.args).toEqual({ path: "D:\\game\\hero.png", maxEdge: 128 });
    // 상수 — 백엔드 DEFAULT_MAX_EDGE=512·MAX_EDGE_CAP=2048과 쌍이다.
    expect(PREVIEW_DEFAULT_EDGE).toBe(512);
    expect(PREVIEW_MAX_EDGE).toBe(2048);
  });

  it("빈 경로·범위 밖 maxEdge는 호출 전에 거절한다 (loud reject 미러)", () => {
    const empty = buildPreviewArgs("   ");
    expect(empty.ok).toBe(false);
    if (!empty.ok) expect(empty.error).toContain("파일이 없다");
    expect(buildPreviewArgs("x.png", 0).ok).toBe(false);
    expect(buildPreviewArgs("x.png", 2049).ok).toBe(false);
    expect(buildPreviewArgs("x.png", 12.5).ok).toBe(false);
  });
});
