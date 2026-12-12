// 소재(Kenney) — 좌: 검색 폼 · 중앙: 썸네일 격자 · 우: 큰 미리보기·채택.
// 설계 §7 — "Kenney 격자를 인스펙터(340px)에 넣지 않는다": 격자는 중앙 영역이
// 자리를 갖고, 인스펙터에는 선택한 것의 큰 미리보기와 채택만 둔다.
// invoke(kenney_contact_sheet·kenney_adopt)의 인자는 지워진 Library.tsx 와
// 같다 — 상태와 호출은 컨테이너(KindStudio)가 갖고 여기는 보기뿐이다.

import { BrowseField } from "../../components/BrowseField";
import { useKindStudio } from "./KindStudio";

/// 썸네일 한 칸 표시 크기(px) — 지워진 Library.tsx 의 THUMB_DISPLAY 와 같은 값.
const THUMB_DISPLAY = 64;

/** 좌측 검색 폼 — 트리 '소재' 행 아래에 열린다(설계 §7 표: 소재 트리 = 검색). */
export function KindLibrarySearch() {
  const k = useKindStudio();
  const n = k.kenney;
  return (
    <div className="kn-search">
      <label className="field small">
        <span>검색 쿼리</span>
        <input
          value={n.query}
          onChange={(e) => n.setQuery(e.currentTarget.value)}
          placeholder="character, tile, grass…"
          disabled={n.busy}
        />
      </label>
      <div className="kn-search-row">
        <label className="field small">
          <span>역할</span>
          <select value={n.roleFilter} onChange={(e) => n.setRoleFilter(e.currentTarget.value)} disabled={n.busy}>
            <option value="">전체</option>
            {["character", "tile", "ui", "pickup", "background", "particle", "object"].map((r) => (
              <option key={r} value={r}>
                {r}
              </option>
            ))}
          </select>
        </label>
        <label className="field small">
          <span>스타일</span>
          <select value={n.styleFilter} onChange={(e) => n.setStyleFilter(e.currentTarget.value)} disabled={n.busy}>
            <option value="">전체</option>
            {["pixel", "vector", "platformer", "topdown", "roguelike", "racing", "board-game", "puzzle", "tower-defense", "shooter", "sports"].map((st) => (
              <option key={st} value={st}>
                {st}
              </option>
            ))}
          </select>
        </label>
      </div>
      <BrowseField
        small
        label="팩 루트"
        value={n.packRoot}
        onChange={n.setPackRoot}
        placeholder="D:\AssetSmith\kenney_packs\extracted"
        directory
        disabled={n.busy}
      />
      <button type="button" onClick={n.onSearch} disabled={n.busy || !n.packRoot.trim()}>
        {n.busy ? "검색 중…" : "검색"}
      </button>
      {!n.packRoot.trim() && <p className="muted kn-search-hint">팩 루트를 먼저 고른다.</p>}
    </div>
  );
}

/** 중앙 썸네일 격자 — 컨택트시트 PNG에 셀 좌표의 클릭 영역을 얹는다.
 *  클릭 = 선택(토글) + 큰 미리보기(인스펙터). 인자는 컨테이너와 같다. */
export function KenneyGrid() {
  const k = useKindStudio();
  const n = k.kenney;
  if (!n.sheet) {
    return (
      <div className="vp-root">
        <div className="vp-stage">
          <div className="vp-empty">
            {n.message
              ? n.message
              : "왼쪽에서 검색하면 Kenney 썸네일 격자가 여기에 열린다 — 눌러 고른다."}
          </div>
        </div>
      </div>
    );
  }
  return (
    <div className="kind-view">
      <div className="kind-view-head">
        <span className="tree-label">Kenney 격자</span>
        <span className="tree-note">
          선택 {n.selected.size}건 — 누르면 고르고, 오른쪽에서 크게 본다
        </span>
      </div>
      {/* 썸네일 격자 — 시트 PNG를 표시 배율로 줄여 셀 좌표에 클릭 영역을 얹는다 */}
      <div className="kn-grid" style={{ width: n.sheet.cols * THUMB_DISPLAY }}>
        <img
          src={`data:image/png;base64,${n.sheet.pngBase64}`}
          alt="컨택트시트"
          className="kn-grid-img"
          style={{ width: n.sheet.cols * THUMB_DISPLAY }}
        />
        {n.sheet.cells.map((c) => {
          const sheet = n.sheet;
          if (!sheet) return null;
          return (
            <button
              key={c.index}
              type="button"
              onClick={() => n.onCellClick(c.index)}
              title={c.path}
              aria-label={c.name}
              className={
                n.selected.has(c.index) || n.mainCell === c.index
                  ? "kn-cell kn-cell--on"
                  : "kn-cell"
              }
              style={{
                left: (c.x * THUMB_DISPLAY) / sheet.cellSize,
                top: (c.y * THUMB_DISPLAY) / sheet.cellSize,
                width: THUMB_DISPLAY,
                height: THUMB_DISPLAY,
              }}
            />
          );
        })}
      </div>
      {n.message && <p className="message">{n.message}</p>}
    </div>
  );
}

/** 우측 인스펙터 — 선택한 것의 큰 미리보기·이름·경로·채택 (설계 §7). */
export function KenneyAdoptPanel() {
  const k = useKindStudio();
  const n = k.kenney;
  const cell = n.sheet?.cells.find((c) => c.index === n.mainCell) ?? null;
  return (
    <section className="insp-section">
      <div className="insp-title">선택한 소재</div>
      {!n.sheet && <p className="muted">왼쪽에서 검색하면 여기에 큰 미리보기가 열린다.</p>}
      {n.sheet && !cell && <p className="muted">썸네일을 누르면 큰 미리보기가 열린다.</p>}
      {n.sheet && cell && (
        <>
          {/* 큰 미리보기 — CSS 배경 위치 자르기 (지워진 Library.tsx 와 같은 방식) */}
          <div
            className="kn-big"
            style={{
              width: n.sheet.cellSize * 4,
              height: n.sheet.cellSize * 4,
              backgroundImage: `url(data:image/png;base64,${n.sheet.pngBase64})`,
              backgroundPosition: `-${cell.x * 4}px -${cell.y * 4}px`,
              backgroundSize: `${n.sheet.cols * n.sheet.cellSize * 4}px auto`,
            }}
          />
          <div className="kn-name">{cell.name}</div>
          <div className="muted kn-path">{cell.path}</div>
        </>
      )}
      <BrowseField
        small
        label="채택 출력 루트"
        value={n.adoptOutRoot}
        onChange={n.setAdoptOutRoot}
        placeholder="비우면 <앱 데이터>/output — 참조 에셋(obj→mtl→텍스처)까지 같이 복사됨"
        directory
        disabled={n.busy}
      />
      <button
        type="button"
        onClick={n.onAdopt}
        disabled={n.selected.size === 0 || !n.packRoot.trim()}
      >
        채택 ({n.selected.size}건)
      </button>
      <p className="muted">
        고른 소재를 작업 폴더로 복사한다 — 같은 파일을 다시 채택하면 건너뛴다.
      </p>
    </section>
  );
}
