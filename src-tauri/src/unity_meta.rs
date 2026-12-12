// Unity deliverable generator (M2 pass 3) — "Unity에 복사만 하면 슬라이스된
// 스프라이트"의 실현: sheet.png(2^n 캔버스) + sheet.png.meta(TextureImporter
// Multiple) + manifest.json(런타임 소비 계약)을 한 번에 굽는다.
//
// (게이트·테스트·명령이 계약 상수와 write_deliverable을 소비한다 — 파이프라인
// 통합 카드 이어받기 전까지 lib 빌드의 dead_code 경고는 의도된 상태라 모듈
// 레벨로 억제한다.)
#![allow(dead_code)]
// Multiple) + manifest.json(런타임 소비 계약)을 한 번에 굽는다.
//
// R3 계약: Unity LTS 버전과 생성기 버전을 상수로 고정한다 — meta 포맷은
// Unity 버전별로 필드가 갈릴 수 있어(회귀 시 버전 상수로 원인 한정).
//
// 납품물 계층(카드 노트 A): 본 모듈의 출력은 **확정 납품물**(curated/ 상당) —
// 파생 캐시(cache/ 상당, 재유도 가능한 중간 프레임)와 경로가 분리된다. 파생
// 캐시에서 직접 복사해 납품하는 경로는 편집 전 이미지가 조용히 납품되는 실패
// 모드라 만들지 않는다.
//
// 셀 재사용(카드 노트 ②③): (소스 인덱스, 변형, 픽셀편집, 위상)이 같은 인스턴스는
// 아틀라스 칸 하나를 공유한다 — 프레임 복제·루프딜레이가 텍스처를 늘리지 않는다.
// frame_layout 의 rect 목록은 인스턴스(재생) 순서 그대로, 재사용 시 같은 rect 가
// 반복된다 (Aseprite JSON 동형 — 소비자는 프레임 인덱스 → rect 샘플링만).
//
// durations_ms(카드 노트 ②): 균등 round(1000/fps) 원칙. **프레임별 지속시간
// 변화는 프레임 복제가 담당**한다(복제는 rect 공유라 비용 0) — per-frame duration
// 이중 진실 금지.

use serde::Serialize;
use serde_json::Value;
use std::collections::BTreeMap;

pub type SourceFrame = (usize, usize, Vec<u8>); // (w, h, RGBA8)
// --- constants — every number carries its story --------------------------------

/// R3 계약: Unity LTS 버전 고정 (meta 포맷 회귀 시 이 상수로 원인 한정).
pub const TARGET_UNITY_VERSION: &str = "6000.0 LTS";
/// 생성기 버전 (manifest.schema_version과 별도 — 생성기 로직 자체의 버전).
pub const GENERATOR_VERSION: &str = "assetsmith-unity-meta/1.0.0";
/// manifest 스키마 버전 (런타임 소비 계약의 버전).
pub const MANIFEST_SCHEMA_VERSION: &str = "1.0.0";
/// 납품물 디렉터리 이름 — 외부 소비자(Unity)는 여기서만 설치한다 (카드 노트 A).
pub const CURATED_DIR: &str = "curated";
/// 파생 캐시 디렉터리 이름 — 재유도 가능한 중간 산출 (납품물과 절대 혼동 금지).
pub const DERIVED_CACHE_DIR: &str = "cache";
/// Unity TextureImporterType::Sprite = 8 (조사문서 §4.7).
pub const TEXTURE_TYPE_SPRITE: i64 = 8;
/// spriteImportMode::Multiple = 2 (시트 슬라이스 배열 방식).
pub const SPRITE_MODE_MULTIPLE: i64 = 2;
/// filterMode::Point = 0 — 픽셀퍼펙트 규칙 (조사문서 §2.2: 필터 보간 금지).
pub const FILTER_MODE_POINT: i64 = 0;
/// textureCompression None = 0 (픽셀아트 압축 손실 금지).
pub const COMPRESSION_NONE: i64 = 0;
/// npotScale::None = 0 — 캔버스를 2^n으로 강제하므로 리스케일 불필요 (조사문서
/// §4.7 NPOT 주의: NPOT이면 npotScale 설정에 따라 슬라이스가 무시될 수 있음).
pub const NPOT_SCALE_NONE: i64 = 0;
/// mipmap 비활성 (픽셀퍼펙트 규칙: mipmap 블러 금지).
const MIPMAP_ENABLED: i64 = 0;
/// 애니메이션 fps — durations_ms = round(1000/fps) 의 기준 (카드 노트 ②).
pub const DEFAULT_FPS: u32 = 10;

// --- layout (게이트와 생성기가 공유하는 단일 진실) -------------------------------

#[derive(Debug, Clone, PartialEq, Eq, Serialize)]
pub struct Rect {
    pub x: usize,
    pub y: usize,
    pub w: usize,
    pub h: usize,
}

/// 셀 재사용 키 = (소스 인덱스, 변형, 픽셀편집, 위상) — compose_atlas
/// `_instance_key` 계약. 동일 키는 칸 하나를 공유한다.
#[derive(Debug, Clone, PartialEq, Eq, PartialOrd, Ord, Serialize)]
pub struct CellKey {
    pub source_index: usize,
    pub variant: String,
    pub pixel_edit: u64,
    /// 위상은 연속값이지만 반복된다 — 비트 동일 double만 같은 키로 묶는다
    /// (compose_atlas: 표현 노이즈로 중복 칸이 구워진 회귀 방지).
    pub phase_bits: u64,
}

impl CellKey {
    pub fn at(source_index: usize, phase: f64) -> Self {
        CellKey {
            source_index,
            variant: "default".into(),
            pixel_edit: 0,
            phase_bits: phase.to_bits(),
        }
    }
    /// 셀 재사용 판정용 안정 키 문자열.
    pub fn key_string(&self) -> String {
        format!(
            "{}|{}|{}|{}",
            self.source_index, self.variant, self.pixel_edit, self.phase_bits
        )
    }
}

pub struct StateTimeline {
    pub state: String,
    /// 재생(인스턴스) 순서 — 같은 CellKey 반복 = rect 재사용.
    pub instances: Vec<CellKey>,
}

/// 시트 레이아웃 — 게이트(G7)와 생성기가 공유하는 단일 진실. 알파에서 격자를
/// 추론하지 않는다(카드 노트: 런타임은 rect만 소비).
#[derive(Debug, Clone, Serialize)]
pub struct SheetLayout {
    pub sheet_width: usize,
    pub sheet_height: usize,
    pub cell_width: usize,
    pub cell_height: usize,
    pub cols: usize,
    pub rows: usize,
    /// 구워진 유니크 칸 (첫 등장 순서) — rect는 좌상단 원점.
    pub cells: Vec<(CellKey, Rect)>,
    /// cells와 병렬 — 각 칸이 속한 상태 이름 (meta 스프라이트 명명 근거).
    pub cell_states: Vec<String>,
    pub states: Vec<(String, usize)>, // (state, 유니크 칸 수) — 행 배치 근거
}

impl SheetLayout {
    pub fn rect_of(&self, key: &CellKey) -> Option<&Rect> {
        self.cells.iter().find(|(k, _)| k == key).map(|(_, r)| r)
    }
    pub fn internal_ids(&self, asset_id: &str) -> Vec<i64> {
        self.cells
            .iter()
            .enumerate()
            .map(|(k, (key, _))| internal_id(asset_id, &key.key_string(), k))
            .collect()
    }
}

pub(crate) fn fnv1a64(bytes: &[u8]) -> u64 {
    let mut hash: u64 = 0xcbf29ce484222325;
    for &b in bytes {
        hash ^= b as u64;
        hash = hash.wrapping_mul(0x100000001b3);
    }
    hash
}

/// internalID: Unity int64, 0 금지(0은 시트 자체 관례) — 결정론 해시에서 유도해
/// 재생성 시 동일값(참조 안정).
fn internal_id(asset_id: &str, key: &str, index: usize) -> i64 {
    let h = fnv1a64(format!("{asset_id}|{key}|{index}").as_bytes());
    let v = (h & 0x7FFF_FFFF_FFFF_FFFF) as i64;
    if v == 0 {
        -1
    } else {
        -v // Unity 관례상 음수 internalID가 흔하다 — 음수로 고정
    }
}

fn sprite_id(asset_id: &str, key: &str, index: usize) -> String {
    let a = fnv1a64(format!("sprite:{asset_id}|{key}|{index}|a").as_bytes());
    let b = fnv1a64(format!("sprite:{asset_id}|{key}|{index}|b").as_bytes());
    format!("{a:016x}{b:016x}")
}

fn file_guid(asset_id: &str) -> String {
    let a = fnv1a64(format!("guid:{asset_id}|a").as_bytes());
    let b = fnv1a64(format!("guid:{asset_id}|b").as_bytes());
    format!("{a:016x}{b:016x}")
}

fn next_pow2(x: usize) -> usize {
    x.next_power_of_two()
}

/// 그리드 레이아웃 계산: 열 = 상태별 유니크 칸 수의 최대, 행 = 상태 수.
/// 캔버스는 각 축 2^n 강제 (G7 NPOT 대응 — 조사문서 §4.7).
pub fn compute_layout(
    cell_width: usize,
    cell_height: usize,
    states: &[StateTimeline],
    _asset_id: &str,
) -> SheetLayout {
    // 1패스: 상태 순서대 유니크 칸 등록 (셀 재사용 dedup — 첫 등장 순서 유지).
    let mut cell_keys: Vec<CellKey> = Vec::new();
    let mut cell_states: Vec<String> = Vec::new();
    let mut state_rows: Vec<(String, usize)> = Vec::new();
    let mut max_unique = 1usize;
    for st in states {
        let mut new_in_state = 0usize;
        for key in &st.instances {
            let ks = key.key_string();
            if !cell_keys.iter().any(|k| k.key_string() == ks) {
                cell_keys.push(key.clone());
                cell_states.push(st.state.clone());
                new_in_state += 1;
            }
        }
        max_unique = max_unique.max(new_in_state);
        state_rows.push((st.state.clone(), new_in_state));
    }
    let cols = max_unique.max(1);
    let rows = state_rows.len().max(1);
    let mut col_cursor = vec![0usize; rows];
    let mut placed: std::collections::HashSet<String> = std::collections::HashSet::new();
    let mut rects: Vec<Rect> = Vec::new();
    let mut row_of: Vec<usize> = Vec::new();
    for (row_index, st) in states.iter().enumerate() {
        for key in &st.instances {
            let ks = key.key_string();
            if placed.contains(&ks) {
                continue;
            }
            placed.insert(ks);
            let col = col_cursor[row_index];
            col_cursor[row_index] += 1;
            row_of.push(row_index);
            rects.push(Rect {
                x: col * cell_width,
                y: row_index * cell_height,
                w: cell_width,
                h: cell_height,
            });
        }
    }
    let cells: Vec<(CellKey, Rect)> = cell_keys.into_iter().zip(rects).collect();
    let sheet_width = next_pow2(cols * cell_width);
    let sheet_height = next_pow2(rows * cell_height);
    SheetLayout {
        sheet_width,
        sheet_height,
        cell_width,
        cell_height,
        cols,
        rows,
        cells,
        cell_states,
        states: state_rows,
    }
}

// --- sheet bake -------------------------------------------------------------------

/// 소스 프레임을 셀 크기로 맞춘다 — 커버리지/색 분리 원칙: 축소는 kcentroid
/// (알파≥128 블록 지배색 — 프리멀티플라이드 혼합 없음), 확대는 정수배 NEAREST
/// (픽셀 혼합 자체가 없음). 비정수 배율 리샘플은 존재하지 않는다.
fn fit_cell(source: &SourceFrame, cell_w: usize, cell_h: usize, detail_bias: bool) -> Vec<u8> {
    let (sw, sh, rgba) = source;
    if *sw == cell_w && *sh == cell_h {
        return rgba.clone();
    }
    if *sw >= cell_w && *sh >= cell_h {
        // 축소: kcentroid (픽셀 스냅 카드의 2-means 지배색 — 저커버리지 림 방지)
        let (out, _, _) = crate::pixel::kcentroid_downscale(rgba, *sw, *sh, cell_w, cell_h, detail_bias);
        return out;
    }
    // 확대: 정수배 NEAREST (양축이 셀 이하 — 정수배로만, 비정수 금지)
    let sx = if cell_w % sw == 0 { cell_w / sw } else { 1 };
    let sy = if cell_h % sh == 0 { cell_h / sh } else { 1 };
    let scale = std::cmp::max(std::cmp::max(sx, sy), 1);
    let scaled_w = sw * scale;
    let scaled_h = sh * scale;
    let mut out = vec![0u8; scaled_w * scaled_h * 4];
    for y in 0..scaled_h {
        for x in 0..scaled_w {
            let si = ((y / scale) * sw + (x / scale)) * 4;
            let di = (y * scaled_w + x) * 4;
            out[di..di + 4].copy_from_slice(&rgba[si..si + 4]);
        }
    }
    if scaled_w == cell_w && scaled_h == cell_h {
        return out;
    }
    // 정수배로도 셀에 못 미치면 좌상단 배치 후 나머지는 투명 (패딩).
    // 주의: scale = max(sx, sy)라 한 축의 scaled가 셀을 초과할 수 있다 —
    // 소스 좌표는 반드시 (sw, sh)로 클램프한다 (T5 등록 프레임의 12×8 를
    // 32 셀에 넣는 경로에서 OOB read 실측 — 원시 Case 32).
    let mut cell = vec![0u8; cell_w * cell_h * 4];
    for y in 0..scaled_h.min(cell_h) {
        let sy_src = y / scale;
        if sy_src >= *sh {
            continue;
        }
        for x in 0..scaled_w.min(cell_w) {
            let sx_src = x / scale;
            if sx_src >= *sw {
                continue;
            }
            let di = (y * cell_w + x) * 4;
            let si = (sy_src * sw + sx_src) * 4;
            cell[di..di + 4].copy_from_slice(&rgba[si..si + 4]);
        }
    }
    cell
}

/// 시트 구움: 유니크 칸만 구워진다(셀 재사용 — 인스턴스 반복은 굽지 않음).
fn bake_sheet(
    sources: &[SourceFrame],
    layout: &SheetLayout,
    detail_bias: bool,
) -> Result<Vec<u8>, String> {
    let mut sheet = vec![0u8; layout.sheet_width * layout.sheet_height * 4];
    for (key, rect) in &layout.cells {
        let src = sources
            .get(key.source_index)
            .ok_or_else(|| format!("source index {} out of range", key.source_index))?;
        let cell = fit_cell(src, layout.cell_width, layout.cell_height, detail_bias);
        for y in 0..rect.h.min(layout.sheet_height.saturating_sub(rect.y)) {
            for x in 0..rect.w.min(layout.sheet_width.saturating_sub(rect.x)) {
                let di = ((rect.y + y) * layout.sheet_width + rect.x + x) * 4;
                let si = (y * rect.w + x) * 4;
                sheet[di..di + 4].copy_from_slice(&cell[si..si + 4]);
            }
        }
    }
    Ok(sheet)
}

// --- manifest -----------------------------------------------------------------------

#[derive(Debug, Clone, Serialize)]
pub struct ManifestRect {
    pub key: String,
    pub x: usize,
    pub y: usize,
    pub w: usize,
    pub h: usize,
}

#[derive(Debug, Clone, Serialize)]
pub struct ManifestState {
    pub state: String,
    /// 재생(인스턴스) 순서의 rect 배열 — 셀 재사용 시 같은 rect 반복 (Aseprite JSON 동형).
    pub frames: Vec<ManifestRect>,
    /// 균등 round(1000/fps) — 프레임별 지속시간 변화는 복제가 담당 (이중 진실 금지).
    pub durations_ms: u64,
}

#[derive(Debug, Clone, Serialize)]
pub struct Manifest {
    pub schema_version: String,
    pub generator: String,
    pub target_unity: String,
    pub asset_id: String,
    /// 게임 측 입력 기록 (납품물 5필수 — compose_atlas game_input 계약).
    pub game_input: String,
    /// 폴백 남발 방지 명시 필드 (납품물 5필수) — 정상 경로는 항상 false.
    pub degraded_static_fallback: bool,
    /// 큐레이션(사영 분할·선택) 적용 여부 (납품물 5필수).
    pub curation_applied: bool,
    /// 프레임 변형 요약 (납품물 5필수).
    pub frame_variant: String,
    /// 절대 rect 배열 (납품물 5필수 — 좌상단 원점, 런타임은 rect만 소비).
    pub rects: Vec<ManifestRect>,
    pub frame_layout: BTreeMap<String, ManifestState>,
    pub preset: PresetInfo,
    pub sheet: SheetInfo,
    /// 생성 파라미터 에코 (T4/T5 앵커·재생성 재현 소비 — pixel/matte 통과 증명).
    pub generation: Value,
}

#[derive(Debug, Clone, Serialize)]
pub struct PresetInfo {
    pub tile_size: u32,
    pub ppu: u32, // PPU = 타일 크기 (프리셋 계약)
}

#[derive(Debug, Clone, Serialize)]
pub struct SheetInfo {
    pub width: usize,
    pub height: usize,
    pub cell_width: usize,
    pub cell_height: usize,
    pub cols: usize,
    pub rows: usize,
    pub power_of_two: bool,
}

pub fn durations_ms(fps: u32) -> u64 {
    // 균등 round(1000/fps) — half-up 정수 나눗셈 (부동소수 없음).
    if fps == 0 {
        return 0;
    }
    let fps64 = fps as u64;
    (1000 + fps64 / 2) / fps64
}

// --- meta (TextureImporter YAML) ------------------------------------------------------

/// TextureImporter .meta — Unity 6000.3이 스스로 쓴 canonical meta를 템플릿으로
/// 쓰고 우리 규격 값만 치환한다. Unity 6000.3은 구 필드(mipMapFadeDistance·
/// buildTargetSettings·ignoreMasterTextureLimit·spritePackingTag 등)가 남아
/// 있으면 TextureImporter 역직렬화를 중단하고 전부 기본값으로 떨어뜨린다
/// (raw Case 24) — 그래서 필드 집합·순서를 canonical 그대로 유지하고 값만 바꾼다.
/// canonical_template: docs/reference/unity-6000.3-canonical.meta (Unity 실출력).
pub fn render_meta(
    canonical_template: &str,
    layout: &SheetLayout,
    asset_id: &str,
    base_name: &str,
    ppu: usize,
) -> String {
    let nl = newline();
    let mut t = canonical_template.replace('\r', ""); // CRLF → LF (Unity 파서 거부 방지)

    // internalIDToNameTable: [] → 유니크 칸 엔트리 (internalID ↔ 이름 매핑)
    let mut table = String::new();
    for (k, (key, _rect)) in layout.cells.iter().enumerate() {
        let state = layout.cell_states.get(k).cloned().unwrap_or_default();
        let name = format!("{base_name}_{state}_{k}");
        let internal = internal_id(asset_id, &key.key_string(), k);
        table.push_str("  - first:");
        table.push_str(&nl);
        table.push_str("      first: ");
        table.push_str(&internal.to_string());
        table.push_str(&nl);
        table.push_str("    second: ");
        table.push_str(&name);
        table.push_str(&nl);
    }
    if t.contains("  internalIDToNameTable: []") {
        t = t.replace(
            "  internalIDToNameTable: []",
            &format!("  internalIDToNameTable:{}{}", nl, table),
        );
    }

    // sprites: [] → 슬라이스 배열 (rect는 좌하단 원점 — Unity 좌표계 그대로)
    let mut sprite_list = String::new();
    for (k, (key, rect)) in layout.cells.iter().enumerate() {
        let state = layout.cell_states.get(k).cloned().unwrap_or_default();
        let name = format!("{base_name}_{state}_{k}");
        let internal = internal_id(asset_id, &key.key_string(), k);
        let sid = sprite_id(asset_id, &key.key_string(), k);
        let unity_y = layout.sheet_height.saturating_sub(rect.y + rect.h);
        sprite_list.push_str("    - name: \"");
        sprite_list.push_str(&name);
        sprite_list.push_str("\"");
        sprite_list.push_str(&nl);
        sprite_list.push_str(&format!("      rect:"));
        sprite_list.push_str(&nl);
        sprite_list.push_str(&format!("        serializedVersion: 2"));
        sprite_list.push_str(&nl);
        sprite_list.push_str(&format!("        x: {}", rect.x));
        sprite_list.push_str(&nl);
        sprite_list.push_str(&format!("        y: {unity_y}"));
        sprite_list.push_str(&nl);
        sprite_list.push_str(&format!("        width: {}", rect.w));
        sprite_list.push_str(&nl);
        sprite_list.push_str(&format!("        height: {}", rect.h));
        sprite_list.push_str(&nl);
        sprite_list.push_str(&format!("      spriteID: {sid}"));
        sprite_list.push_str(&nl);
        sprite_list.push_str(&format!("      internalID: {internal}"));
        sprite_list.push_str(&nl);
        sprite_list.push_str("      vertices: []");
        sprite_list.push_str(&nl);
        sprite_list.push_str("      indices: ");
        sprite_list.push_str(&nl);
        sprite_list.push_str("      edges: []");
        sprite_list.push_str(&nl);
        sprite_list.push_str("      weights: []");
        sprite_list.push_str(&nl);
    }
    if t.contains("    sprites: []") {
        t = t.replace("    sprites: []", &format!("    sprites:{}{}", nl, sprite_list));
    }

    // nameFileIdTable: {} → name ↔ internalID (Unity가 슬라이스 참조 복구에 씀)
    let mut file_id = String::new();
    for (k, (key, _rect)) in layout.cells.iter().enumerate() {
        let state = layout.cell_states.get(k).cloned().unwrap_or_default();
        let name = format!("{base_name}_{state}_{k}");
        let internal = internal_id(asset_id, &key.key_string(), k);
        file_id.push_str("      ");
        file_id.push_str(&name);
        file_id.push_str(": ");
        file_id.push_str(&internal.to_string());
        file_id.push_str(&nl);
    }
    if t.contains("    nameFileIdTable: {}") {
        t = t.replace("    nameFileIdTable: {}", &format!("    nameFileIdTable:{}{}", nl, file_id));
    }

    // 값 치환 (canonical 기본값 → 우리 규격; 전부 canonical이 아는 필드만)
    t = t
        .replace("enableMipMap: 1", "enableMipMap: 0")
        .replace("textureType: 0", "textureType: 8")
        .replace("filterMode: 1", "filterMode: 0")
        .replace("spriteMode: 0", "spriteMode: 2")
        .replace("spritePixelsToUnits: 100", &format!("spritePixelsToUnits: {ppu}"))
        .replace("textureCompression: 1", "textureCompression: 0")
        .replace("nPOTScale: 1", "nPOTScale: 0");
    t
}

fn newline() -> &'static str {
    "\n"
}


// --- deliverable ---------------------------------------------------------------------

#[derive(Debug, Clone, Serialize)]
pub struct UnityDeliverable {
    /// 확정 납품물 — 2^n 캔버스에 유니크 칸만 구워진 시트.
    pub sheet_png: Vec<u8>,
    /// TextureImporter Multiple meta (좌하단 원점 rect·Point 필터·spriteID).
    pub sheet_meta_yaml: String,
    /// 런타임 소비 계약 manifest (frame_layout·durations_ms·필수 5필드).
    pub manifest_json: String,
    pub layout: SheetLayout,
}

pub struct DeliverableRequest<'a> {
    /// 소스 프레임들 (HD 알파 PNG 디코딩 결과 — 파생 캐시 계층의 입력)
    pub sources: &'a [SourceFrame],
    /// 상태별 재생 순서 (CellKey 인스턴스 목록)
    pub states: &'a [StateTimeline],
    pub cell_width: usize,
    pub cell_height: usize,
    /// PPU = 프리셋 타일 크기 (16 | 32)
    pub tile_size: u32,
    pub fps: u32,
    pub asset_id: &'a str,
    pub base_name: &'a str,
    pub game_input: &'a str,
    pub frame_variant: &'a str,
    pub curation_applied: bool,
    /// 생성 파라미터 에코 (재생성 재현 소비)
    pub generation_params: &'a Value,
    pub detail_bias: bool,
}

pub fn generate_deliverable(req: &DeliverableRequest) -> Result<UnityDeliverable, String> {
    if req.sources.is_empty() {
        return Err("no source frames — 파생 캐시가 비어 있다 (No Silent Fallback)".into());
    }
    if req.states.is_empty() {
        return Err("no states — 납품물은 최소 1개 상태를 필요로 한다".into());
    }
    if req.cell_width == 0 || req.cell_height == 0 {
        return Err("cell size must be non-zero".into());
    }
    let layout = compute_layout(req.cell_width, req.cell_height, req.states, req.asset_id);
    // G7이 검사하는 것과 같은 레이아웃 — 생성기 스스로도 NPOT/커버리지를 단언한다
    assert!(
        layout.sheet_width.is_power_of_two() && layout.sheet_height.is_power_of_two(),
        "sheet must be power-of-two: {}x{}",
        layout.sheet_width,
        layout.sheet_height
    );
    let sheet_png = bake_sheet(req.sources, &layout, req.detail_bias)?;
    let encoded = {
        let img = image::RgbaImage::from_raw(
            layout.sheet_width as u32,
            layout.sheet_height as u32,
            sheet_png,
        )
        .ok_or("sheet buffer size mismatch")?;
        let mut cursor = std::io::Cursor::new(Vec::new());
        img.write_to(&mut cursor, image::ImageFormat::Png)
            .map_err(|e| format!("sheet encode failed: {e}"))?;
        cursor.into_inner()
    };
    let rects: Vec<ManifestRect> = layout
        .cells
        .iter()
        .map(|(key, rect)| ManifestRect {
            key: key.key_string(),
            x: rect.x,
            y: rect.y,
            w: rect.w,
            h: rect.h,
        })
        .collect();
    let mut frame_layout: BTreeMap<String, ManifestState> = BTreeMap::new();
    for (row_index, (state, _)) in layout.states.iter().enumerate() {
        let timeline = &req.states[row_index];
        let duration = durations_ms(req.fps);
        // 재생(인스턴스) 순서 그대로 — 셀 재사용 시 같은 rect 반복 (Aseprite JSON 동형)
        let mut frames: Vec<ManifestRect> = Vec::new();
        for key in &timeline.instances {
            let rect = layout
                .rect_of(key)
                .ok_or_else(|| format!("layout missing rect for cell key {}", key.key_string()))?
                .clone();
            frames.push(ManifestRect {
                key: key.key_string(),
                x: rect.x,
                y: rect.y,
                w: rect.w,
                h: rect.h,
            });
        }
        frame_layout.insert(
            state.clone(),
            ManifestState {
                state: state.clone(),
                frames,
                durations_ms: duration,
            },
        );
    }
    let manifest = Manifest {
        schema_version: MANIFEST_SCHEMA_VERSION.into(),
        generator: GENERATOR_VERSION.into(),
        target_unity: TARGET_UNITY_VERSION.into(),
        asset_id: req.asset_id.into(),
        game_input: req.game_input.into(),
        degraded_static_fallback: false,
        curation_applied: req.curation_applied,
        frame_variant: req.frame_variant.into(),
        rects,
        frame_layout,
        preset: PresetInfo {
            tile_size: req.tile_size,
            ppu: req.tile_size, // PPU = 타일 크기 (프리셋 계약)
        },
        sheet: SheetInfo {
            width: layout.sheet_width,
            height: layout.sheet_height,
            cell_width: layout.cell_width,
            cell_height: layout.cell_height,
            cols: layout.cols,
            rows: layout.rows,
            power_of_two: layout.sheet_width.is_power_of_two() && layout.sheet_height.is_power_of_two(),
        },
        generation: req.generation_params.clone(),
    };
    let manifest_json = serde_json::to_string_pretty(&manifest).map_err(|e| format!("manifest serialize: {e}"))?;
    let canonical = include_str!("../../docs/reference/unity-6000.3-canonical.meta");
    let meta = render_meta(canonical, &layout, req.asset_id, req.base_name, req.tile_size as usize);
    Ok(UnityDeliverable {
        sheet_png: encoded,
        sheet_meta_yaml: meta,
        manifest_json,
        layout,
    })
}

/// 납품물 기록 — 반드시 `curated/` 하위로 (파생 캐시 `cache/`와 경로 분리).
///
/// `guard`가 있으면 기록 직후 3파일 각각의 실경로를 재검증한다
/// ([crate::recovery::InputGuard::verify_output_after_write] — 정션 경유
/// 간접 겹침의 마지막 방어선, 소건 재작업 2026-12-12 연결). Err이면 **이번에
/// 쓴 파일만** 되돌린다(입력 파일과 동일 실경로는 절대 미삭제 — 입력 보호
/// 우선)하고 loud 실패를 돌려준다.
pub fn write_deliverable(
    base_dir: &std::path::Path,
    d: &UnityDeliverable,
    guard: Option<&crate::recovery::InputGuard>,
) -> Result<std::path::PathBuf, String> {
    // 납품물 계층 계약: 파생 캐시(cache/) 밑으로의 납품은 편집 전 이미지가 조용히
    // 납품되는 실패 모드라 거부한다 (No Silent Fallback).
    if base_dir.ends_with(DERIVED_CACHE_DIR) {
        return Err(format!(
            "refusing to write a deliverable under the derived cache dir ({}) — 납품물은 curated/로만",
            DERIVED_CACHE_DIR
        ));
    }
    let dir = base_dir.join(CURATED_DIR);
    std::fs::create_dir_all(&dir).map_err(|e| format!("mkdir curated failed: {e}"))?;
    let png_path = dir.join("sheet.png");
    let meta_path = dir.join("sheet.png.meta");
    let manifest_path = dir.join("manifest.json");
    // 사전 스냅샷 — 기록이 입력 파일을 덮어쓴 경우(정션 착지) 원본 **내용** 복원용.
    // 삭제만으론 부족하다: 덮어쓴 입력의 바이트는 삭제로 돌아오지 않는다.
    let snapshot: Vec<(std::path::PathBuf, Option<Vec<u8>>)> = [&png_path, &meta_path, &manifest_path]
        .iter()
        .map(|p| ((*p).clone(), std::fs::read(p).ok()))
        .collect();
    std::fs::write(&png_path, &d.sheet_png).map_err(|e| format!("write sheet.png: {e}"))?;
    std::fs::write(&meta_path, &d.sheet_meta_yaml).map_err(|e| format!("write sheet.png.meta: {e}"))?;
    std::fs::write(&manifest_path, &d.manifest_json).map_err(|e| format!("write manifest.json: {e}"))?;

    // 기록 직후 재검증 — 실경로가 입력 지문 경로와 겹치면(정션 경유 간접 겹침)
    // 스냅샷으로 원본을 복원(덮어쓴 입력 포함)하고 loud 실패. 원래 없던 파일은 제거.
    if let Some(guard) = guard {
        for written in [&png_path, &meta_path, &manifest_path] {
            if let Err(e) = guard.verify_output_after_write(written) {
                for (p, old) in &snapshot {
                    match old {
                        Some(bytes) => {
                            let _ = std::fs::write(p, bytes);
                        }
                        None => {
                            let _ = std::fs::remove_file(p);
                        }
                    }
                }
                return Err(format!(
                    "납품물 기록 후 겹침 재검증 실패 — 기록 롤백(스냅샷 복원·신규 3파일 정리, 입력 내용 보존): {e}"
                ));
            }
        }
    }
    Ok(dir)
}



// --- tests -----------------------------------------------------------------------

#[cfg(test)]
mod tests {
    use super::*;
    use crate::gates::{GateAction, GatePolicy, GateVerdict};

    fn frame(w: usize, h: usize) -> SourceFrame {
        let mut rgba = vec![0u8; w * h * 4];
        for y in 0..h {
            for x in 0..w {
                let edge = x < 2 || y < 2 || x >= w - 2 || y >= h - 2;
                let c = if edge { [40u8, 10, 10] } else { [180u8, 40, 40] };
                rgba[(y * w + x) * 4..(y * w + x) * 4 + 4]
                    .copy_from_slice(&[c[0], c[1], c[2], 255]);
            }
        }
        (w, h, rgba)
    }

    fn two_state_timelines() -> Vec<StateTimeline> {
        vec![
            StateTimeline {
                state: "idle".into(),
                instances: vec![CellKey::at(0, 0.0), CellKey::at(1, 0.0), CellKey::at(0, 0.0)],
                // 세 번째 인스턴스는 소스 0 재사용 — 셀 재사용 계약 (rect 공유)
            },
            StateTimeline {
                state: "walk".into(),
                instances: vec![CellKey::at(1, 0.0), CellKey::at(2, 0.0)],
            },
        ]
    }

    #[test]
    fn layout_is_power_of_two_and_grid() {
        let timelines = two_state_timelines();
        let layout = compute_layout(32, 32, &timelines, "asset-1");
        assert!(
            layout.sheet_width.is_power_of_two() && layout.sheet_height.is_power_of_two(),
            "canvas must be 2^n: {}x{}",
            layout.sheet_width,
            layout.sheet_height
        );
        // 유니크 칸: idle {0,1} + walk {1,2} = {0,1,2} = 3칸 (셀 재사용)
        assert_eq!(layout.cells.len(), 3, "duplicate cell keys must share a cell");
        assert_eq!(layout.cols, 2); // idle의 유니크 2개 → 최대 열
        assert_eq!(layout.rows, 2); // 상태 2개 → 행
        assert!(
            layout.sheet_width >= 2 * 32 && layout.sheet_height >= 2 * 32,
            "canvas must fit the grid"
        );
    }

    #[test]
    fn meta_yaml_reparses_with_unity_contract() {
        let timelines = two_state_timelines();
        let sources = [frame(32, 32), frame(32, 32), frame(32, 32)];
        let layout = compute_layout(32, 32, &timelines, "asset-1");
        let canonical = include_str!("../../docs/reference/unity-6000.3-canonical.meta");
        let meta = render_meta(canonical, &layout, "asset-1", "hero", 32);
        std::fs::write("../unity-verify/dump-meta.yaml", &meta).unwrap();
        let doc: serde_yaml::Value =
            serde_yaml::from_str(&meta).expect("generated meta must be parseable YAML");
        let ti = &doc["TextureImporter"];
        assert_eq!(ti["spriteMode"], SPRITE_MODE_MULTIPLE, "Multiple(2)");
        assert_eq!(ti["textureType"], TEXTURE_TYPE_SPRITE, "Sprite(8)");
        assert_eq!(ti["textureSettings"]["filterMode"], FILTER_MODE_POINT, "Point(0)");
        assert_eq!(ti["nPOTScale"], NPOT_SCALE_NONE);
        assert_eq!(ti["mipmaps"]["enableMipMap"], MIPMAP_ENABLED);
        assert_eq!(ti["spritePixelsToUnits"], 32, "PPU = 프리셋 타일 크기");
        assert_eq!(
            ti["platformSettings"][0]["textureCompression"], COMPRESSION_NONE,
            "압축 없음 (픽셀퍼펙트 규칙)"
        );
        let sprites = ti["spriteSheet"]["sprites"].as_sequence().expect("sprites seq");
        assert_eq!(sprites.len(), layout.cells.len(), "one sprite per baked cell");
        // 좌하단 원점 변환 단정: unity_y = sheetH − (genY + h)
        let sheet_h = layout.sheet_height;
        for (k, sprite) in sprites.iter().enumerate() {
            let rect = &sprite["rect"];
            let uy = rect["y"].as_i64().expect("rect.y");
            let rh = rect["height"].as_i64().expect("rect.height");
            let gen_y = layout.cells[k].1.y as i64;
            assert_eq!(uy as i64, sheet_h as i64 - gen_y - rh, "bottom-left transform");
            assert!(uy >= 0 && uy + rh <= sheet_h as i64, "rect inside the sheet");
        }
        // spriteID 유니크 + 32hex
        let mut ids: Vec<String> = Vec::new();
        for sprite in sprites.iter() {
            let sid = sprite["spriteID"].as_str().expect("spriteID");
            assert_eq!(sid.len(), 32, "spriteID is 32 hex");
            assert!(!ids.contains(&sid.to_string()), "spriteID must be unique");
            ids.push(sid.to_string());
        }
        // internalID 유니크·비영
        let mut internals: Vec<i64> = Vec::new();
        for sprite in sprites.iter() {
            let iid = sprite["internalID"].as_i64().expect("internalID");
            assert_ne!(iid, 0);
            assert!(!internals.contains(&iid));
            internals.push(iid);
        }
        // 이름 규약 base_state_k
        assert!(sprites[0]["name"].as_str().unwrap().starts_with("hero_"));
    }

    #[test]
    fn manifest_roundtrip_and_reuse() {
        let timelines = two_state_timelines();
        let sources = [frame(32, 32), frame(32, 32), frame(32, 32)];
        let layout = compute_layout(32, 32, &timelines, "asset-1");
        let req = DeliverableRequest {
            sources: &sources,
            states: &timelines,
            cell_width: 32,
            cell_height: 32,
            tile_size: 32,
            fps: 10,
            asset_id: "asset-1",
            base_name: "hero",
            game_input: "hd-alpha.png",
            frame_variant: "default",
            curation_applied: false,
            generation_params: &serde_json::json!({"seed": 42, "params": {"prompt": "x"}}),
            detail_bias: true,
        };
        let d = generate_deliverable(&req).expect("deliverable must generate");
        let manifest: Value = serde_json::from_str(&d.manifest_json).expect("manifest parse");

        // 필수 5필드 + 스키마/에코
        assert_eq!(manifest["schema_version"], MANIFEST_SCHEMA_VERSION);
        assert_eq!(manifest["asset_id"], "asset-1");
        assert_eq!(manifest["game_input"], "hd-alpha.png");
        assert_eq!(manifest["degraded_static_fallback"], false);
        assert_eq!(manifest["curation_applied"], false);
        assert_eq!(manifest["frame_variant"], "default");
        assert!(manifest["rects"].is_array(), "절대 rect 배열");
        assert_eq!(manifest["generation"]["seed"], 42, "params echo");

        // durations 균등 round(1000/fps) — fps 10 → 100
        let idle = &manifest["frame_layout"]["idle"];
        assert_eq!(idle["durations_ms"], 100);
        // 인스턴스 순서 rect 배열: idle은 3 인스턴스 (0,1,0 재사용)
        let frames = idle["frames"].as_array().expect("frames array");
        assert_eq!(frames.len(), 3);
        assert_eq!(frames[0], frames[2], "reused instance must repeat the same rect");
        assert_ne!(frames[0], frames[1], "distinct cells must have distinct rects");
        // rect가 절대 좌표 4종 (x,y,w,h)을 다 갖는다
        for f in frames {
            assert!(f["x"].is_u64() && f["y"].is_u64() && f["w"].is_u64() && f["h"].is_u64());
        }
        // walk: 2 인스턴스
        assert_eq!(manifest["frame_layout"]["walk"]["frames"].as_array().unwrap().len(), 2);
    }

    #[test]
    fn g7_gate_passes_valid_layout_and_fails_breaks() {
        let timelines = two_state_timelines();
        let layout = compute_layout(32, 32, &timelines, "asset-1");
        let ids = layout.internal_ids("asset-1");
        let strict = GatePolicy { strict: true };

        // 정상 레이아웃
        let outcome = crate::gates::g7_unity_meta(&layout, &ids, &strict);
        assert_eq!(outcome.verdict, GateVerdict::Pass, "{:?}", outcome.detail);

        // NPOT 위반: 캔버스 조작
        let mut bad = layout.clone();
        bad.sheet_width = 100;
        let outcome = crate::gates::g7_unity_meta(&bad, &ids, &strict);
        assert_eq!(outcome.verdict, GateVerdict::Fail);
        assert_eq!(outcome.action, Some(GateAction::Regenerate));

        // ID 중복
        let dup_ids = vec![ids[0], ids[0], ids[0]];
        let outcome = crate::gates::g7_unity_meta(&layout, &dup_ids, &strict);
        assert_eq!(outcome.verdict, GateVerdict::Fail);

        // ID 0 포함
        let zero_ids = vec![0i64, 1, 2];
        let outcome = crate::gates::g7_unity_meta(&layout, &zero_ids, &strict);
        assert_eq!(outcome.verdict, GateVerdict::Fail);
        assert_eq!(outcome.action, Some(GateAction::Regenerate));
        assert_eq!(outcome.action, Some(GateAction::Regenerate));

        // ID 중복
        let dup_ids = vec![ids[0], ids[0], ids[0]];
        let outcome = crate::gates::g7_unity_meta(&layout, &dup_ids, &strict);
        assert_eq!(outcome.verdict, GateVerdict::Fail);

        // ID 0 포함
        let zero_ids = vec![0i64, 1, 2];
        let outcome = crate::gates::g7_unity_meta(&layout, &zero_ids, &strict);
        assert_eq!(outcome.verdict, GateVerdict::Fail);
    }

    #[test]
    fn deliverable_writes_curated_and_refuses_cache() {
        let timelines = two_state_timelines();
        let sources = [frame(32, 32), frame(32, 32), frame(32, 32)];
        let req = DeliverableRequest {
            sources: &sources,
            states: &timelines,
            cell_width: 32,
            cell_height: 32,
            tile_size: 32,
            fps: 10,
            asset_id: "asset-1",
            base_name: "hero",
            game_input: "hd.png",
            frame_variant: "default",
            curation_applied: false,
            generation_params: &serde_json::Value::Null,
            detail_bias: true,
        };
        let d = generate_deliverable(&req).expect("generate");
        let base = std::env::temp_dir().join(format!("assetsmith-meta-test-{}", std::process::id()));
        let dir = write_deliverable(&base, &d, None).expect("write curated");
        assert!(dir.ends_with(CURATED_DIR), "deliverable must land in curated/");
        assert!(dir.join("sheet.png").is_file());
        assert!(dir.join("sheet.png.meta").is_file());
        assert!(dir.join("manifest.json").is_file());
        // 파생 캐시 경로 거부 (납품물 계층 계약)
        let cache_base = base.join(DERIVED_CACHE_DIR);
        assert!(write_deliverable(&cache_base, &d, None).is_err());
        let _ = std::fs::remove_dir_all(&base);
    }

    /// 기록 직후 재검증 — 정션 경유 간접 겹침이 실기록 지점(write_deliverable)에서
    /// 거절되고, 롤백이 이번에 쓴 파일만 되돌리며 입력 파일은 보존된다.
    /// (소건 재작업 2026-12-12 — mklink /J, Windows 전용)
    #[cfg(windows)]
    #[test]
    fn write_deliverable_junction_overlap_rolls_back() {
        let dir = std::env::temp_dir().join(format!(
            "asm-ud-jn-{}",
            std::time::SystemTime::now()
                .duration_since(std::time::UNIX_EPOCH)
                .unwrap()
                .as_nanos()
        ));
        // 입력 — base가 정션으로 가리킬 실제 curated 폴더의 sheet.png.
        let real_curated = dir.join("real").join("curated");
        std::fs::create_dir_all(&real_curated).unwrap();
        let input = real_curated.join("sheet.png");
        std::fs::write(&input, b"original input sheet").unwrap();
        let mut guard = crate::recovery::InputGuard::new();
        guard.fingerprint(&input).unwrap();

        // 정션 — base 디렉터리가 real을 가리킨다 (기록이 입력 위에 착지한다).
        let base = dir.join("outj");
        let out = std::process::Command::new("cmd")
            .args([
                "/C",
                "mklink",
                "/J",
                &format!("\\\\?\\{}", base.display()),
                &format!("\\\\?\\{}", dir.join("real").display()),
            ])
            .output()
            .expect("mklink 실행");
        assert!(out.status.success(), "정션 실패: {}", String::from_utf8_lossy(&out.stderr));

        let d = generate_deliverable(&crate::unity_meta::DeliverableRequest {
            sources: &[frame(32, 32), frame(32, 32), frame(32, 32)],
            states: &two_state_timelines(),
            cell_width: 32,
            cell_height: 32,
            tile_size: 32,
            fps: crate::unity_meta::DEFAULT_FPS,
            asset_id: "jn-test",
            base_name: "jn-test",
            game_input: "hd-alpha.png",
            frame_variant: "pixel",
            curation_applied: false,
            generation_params: &serde_json::json!({"seed": 1}),
            detail_bias: true,
        })
        .expect("deliverable");
        let err = write_deliverable(&base, &d, Some(&guard)).unwrap_err();
        assert!(err.contains("기록 롤백"), "{err}");

        // 롤백 검증 — sheet.png는 입력과 동일 실경로라 **미삭제**(내용 보존),
        // meta·manifest만 제거. 입력 파일은 원본 그대로.
        assert_eq!(
            std::fs::read(&input).unwrap(),
            b"original input sheet",
            "입력 파일은 절대 지워지지 않는다"
        );
        assert!(!real_curated.join("sheet.png.meta").exists(), "meta는 롤백");
        assert!(!real_curated.join("manifest.json").exists(), "manifest는 롤백");

        // 뒷정리 — rmdir로 정션만 제거(대상 내용물 무손상).
        let rm = std::process::Command::new("cmd")
            .args(["/C", "rmdir", &format!("\\\\?\\{}", base.display())])
            .output()
            .expect("rmdir 실행");
        assert!(rm.status.success(), "정션 제거 실패");
        std::fs::remove_dir_all(&dir).ok();
    }

    /// fit_cell 직접 회귀 — 축소(kcentroid)·동일 크기 단일 returns·확대 정수배
    /// NEAREST+클램프. Case 32의 OOB read(12×8 소스 → 32 셀, 소수 스트라이드)가
    /// 이 경로였다 — 클램프 없이는 패닉한다.
    #[test]
    fn fit_cell_shrink_lands_on_preset() {
        let src = frame(64, 64);
        let out = fit_cell(&src, 32, 32, true);
        assert_eq!(out.len(), 32 * 32 * 4, "축소는 프리셋 크기로 수렴");
        let visible = out.chunks_exact(4).filter(|p| p[3] >= 128).count();
        assert!(visible > 0, "축소 결과에 내용이 남는다 — {visible}px");
    }

    #[test]
    fn fit_cell_same_size_is_identity() {
        let src = frame(32, 32);
        let (_, _, rgba) = &src;
        let out = fit_cell(&src, 32, 32, true);
        assert_eq!(out, *rgba, "동일 크기는 버퍼 그대로(바이트 동일)");
    }

    #[test]
    fn fit_cell_enlarge_integer_nearest_with_clamp() {
        // 12×8 소스 → 32 셀: sx=1(32%12≠0)·sy=4(32%8=0) → scale=max=4 →
        // 48×32 확대가 셀 폭을 초과 — 좌상단 배치+클램프(Case 32 회귀점).
        let (w, h) = (12usize, 8usize);
        let mut rgba = vec![0u8; w * h * 4];
        for y in 0..h {
            for x in 0..w {
                let v = ((x * 7 + y * 13) % 251) as u8;
                rgba[(y * w + x) * 4..(y * w + x) * 4 + 4]
                    .copy_from_slice(&[v, v, v, 255]);
            }
        }
        let src: SourceFrame = (w, h, rgba.clone());
        let out = fit_cell(&src, 32, 32, false);
        assert_eq!(out.len(), 32 * 32 * 4, "확대+클램프도 셀 크기로 수렴");
        // (31,31) → 소스 (7,7) — scale 4 정수배 NEAREST 매핑 (OOB 없이).
        let got = &out[(31 * 32 + 31) * 4..(31 * 32 + 31) * 4 + 4];
        let want = &rgba[(7 * w + 7) * 4..(7 * w + 7) * 4 + 4];
        assert_eq!(got, want, "확대 픽셀은 소스 (x/scale, y/scale)와 동일");
    }
}

/// 실물 납품물 export (Unity 임포트 실증 카드 소비) — 테스트로만 호출.
/// 실물 T1 green 픽스처(1024×1024)를 512px 셀 4칸(2×2) 시트로 굽고 검증
/// 프로젝트(.unity-verify)에 curated 3종을 기록한다.
#[cfg(test)]
mod unity_verify_export {
    use super::*;
    use crate::gates::{g7_unity_meta, GatePolicy};

    #[test]
    fn export_curated_fixture_for_unity_verify() {
        let png = std::fs::read(
            std::path::Path::new(env!("CARGO_MANIFEST_DIR"))
                .join("tests/fixtures/t1_green_fixture.png"),
        )
        .expect("green fixture must exist");
        let img = image::load_from_memory(&png).unwrap().to_rgba8();
        let src_frame: SourceFrame = (img.width() as usize, img.height() as usize, img.into_raw());
        let sources = vec![
            src_frame.clone(),
            src_frame.clone(),
            src_frame.clone(),
            src_frame,
        ];
        // 2상태 × 2인스턴스 — 2×2 그리드(1024×1024 캔버스). idle은 0번 셀을
        // 재사용해 두 인스턴스가 같은 rect를 반복하는 셀 재사용 계약도 함께 검증.
        let timelines = vec![
            StateTimeline {
                state: "idle".into(),
                instances: vec![CellKey::at(0, 0.0), {
                    let mut k = CellKey::at(0, 0.0);
                    k.pixel_edit = 0; // 동일 키 — rect 재사용 인스턴스
                    k
                }],
            },
            StateTimeline {
                state: "walk".into(),
                instances: vec![CellKey::at(1, 0.0), CellKey::at(2, 0.0)],
            },
        ];
        let req = DeliverableRequest {
            sources: &sources,
            states: &timelines,
            cell_width: 512,
            cell_height: 512,
            tile_size: 32,
            fps: 10,
            asset_id: "unity-verify-1",
            base_name: "verify",
            game_input: "tests/fixtures/t1_green_fixture.png",
            frame_variant: "quarter-tiles",
            curation_applied: false,
            generation_params: &serde_json::json!({
                "fixture": "t1_green_fixture",
                "grid": "2x2 of 512px cells on 1024 canvas"
            }),
            detail_bias: true,
        };
        let d = generate_deliverable(&req).expect("deliverable must generate");
        assert_eq!((d.layout.sheet_width, d.layout.sheet_height), (1024, 1024));
        assert_eq!(d.layout.cells.len(), 3, "duplicate keys share one baked cell");
        let ids = d.layout.internal_ids("unity-verify-1");
        let g7 = g7_unity_meta(&d.layout, &ids, &GatePolicy { strict: true });
        assert_eq!(g7.verdict, crate::gates::GateVerdict::Pass, "{:?}", g7.detail);
        let out_dir = std::path::Path::new(env!("CARGO_MANIFEST_DIR"))
            .join("../unity-verify/curated");
        std::fs::create_dir_all(&out_dir).expect("mkdir verify dir");
        std::fs::write(out_dir.join("sheet.png"), &d.sheet_png).unwrap();
        // sheet.png.meta는 Unity가 임포트 시 자체 생성 — C# 검증기가 공식 API로
        // 설정을 적용하므로 손작성 meta는 납품하지 않는다.
        std::fs::write(out_dir.join("manifest.json"), &d.manifest_json).unwrap();

        // expected.json — C# 검증기(JsonUtility)가 소비하는 평면 기대값.
        // rect는 이미 좌하단 원점으로 변환된 값 (Unity sprite.rect와 직접 대조).
        #[derive(serde::Serialize)]
        struct ExpectedRect {
            state: String,
            order: usize,
            sprite_name: String,
            x: i64,
            y: i64,
            w: i64,
            h: i64,
        }
        let sheet_h = d.layout.sheet_height as i64;
        let mut rects: Vec<ExpectedRect> = Vec::new();
        let mut states_dto: Vec<Value> = Vec::new();
        for (row_index, st) in timelines.iter().enumerate() {
            let _ = row_index;
            let mut durations: Vec<i64> = Vec::new();
            for (order, key) in st.instances.iter().enumerate() {
                let rect = match d.layout.rect_of(key) {
                    Some(r) => r,
                    None => panic!("missing rect for {}", key.key_string()),
                };
                let unity_y = sheet_h - (rect.y as i64 + rect.h as i64);
                let sprite_name = format!(
                    "{}_{}_{:03?}",
                    req.base_name,
                    st.state,
                    d.layout
                        .cells
                        .iter()
                        .position(|(k, _)| k.key_string() == key.key_string())
                        .unwrap_or(usize::MAX)
                );
                rects.push(ExpectedRect {
                    state: st.state.clone(),
                    order,
                    sprite_name: sprite_name.clone(),
                    x: rect.x as i64,
                    y: unity_y,
                    w: rect.w as i64,
                    h: rect.h as i64,
                });
                durations.push(durations_ms(req.fps) as i64);
                let _ = order;
            }
            states_dto.push(serde_json::json!({
                "name": st.state,
                "durationsMs": durations,
            }));
        }
        let expected = serde_json::json!({
            "sheetWidth": d.layout.sheet_width,
            "sheetHeight": d.layout.sheet_height,
            "ppu": req.tile_size,
            "fps": req.fps,
            "rects": rects,
            "states": states_dto,
        });
        std::fs::write(
            out_dir.join("expected.json"),
            serde_json::to_string_pretty(&expected).unwrap(),
        )
        .unwrap();
        println!(
            "[export] curated 3종 기록: {} (sheet {}x{})",
            out_dir.display(),
            d.layout.sheet_width,
            d.layout.sheet_height
        );
    }
}
