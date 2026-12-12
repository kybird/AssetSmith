import { describe, expect, it } from "vitest";
import appSrc from "./App.tsx?raw";

// 2026-12-12: 화면 뼈대를 다시 쓰면서 App.css import 가 빠져 앱이 무스타일로
// 렌더됐다(뼈대 카드, 커밋 dd0da71). tsc·vitest·cargo 는 이런 구멍을 못 잡는다 —
// 화면 스타일의 진입점을 여기서 고정한다.
describe("스타일 진입점", () => {
  it("App.tsx 가 App.css 를 가져온다", () => {
    expect(appSrc).toMatch(/import\s+["']\.\/App\.css["']/);
  });
});
