//! Review 큐레이션 사이드카 — sprite-gen 큐레이터 계약의 AssetSmith 이식.
//!
//! `curation.json`은 런 디렉터 안의 선택적 비파괴 사이드카다. 추출된 프레임 PNG는
//! 절대 재작성하지 않는다 — 채택(selected)/표시 배열(order)/보관함(deleted)/복제
//! (clones)/변형(transforms 7키)은 모두 사이드카가 소유하고, 굽기(Unity 납품물)가
//! 읽어 적용한다. 큐레이션 결정은 사이드카를 고쳐 언제든 되돌린다.
//!
//! 세대 계약(AC#2):
//! - 지문은 **입력 기반**이다 — run.json + frames/manifest.json 바이트와 프레임
//!   파일의 경로·크기·mtime, 그리고 행의 세그먼트(원료) 내용. 결과 픽셀 해시는
//!   리샘플러 차이로 영구 불일치를 만들므로 금지된다(카드 노트 ⑩).
//! - 2층: 런 전체 `run_revision` fast-path + 행별 `revision` 세그먼트 접두 일치
//!   구제. 재추출(같은 원료 → 프레임 mtime만 변함)은 fast-path를 깨지만 행 접두가
//!   살아 해당 행의 선택을 구제하고, 원료 리롤은 그 행만 드롭한다 — 다른 행의
//!   선택은 살아남는다(카드 노트 ②).
//! - 저장 POST는 로드 시 받은 `run_revision`을 에코해야 한다. 불일치면 조용한
//!   덮어쓰기 대신 **Revision 오류(409 계약) + reload 안내**다(카드 노트 ①).
//! - 락 보유 = in-flight 재계산 → Busy(503 계약, {error,busy,progress} 표준형),
//!   손상된 사이드카는 Corrupt — 둘은 구분된다(카드 노트 ④).

use serde::{Deserialize, Serialize};
use serde_json::Value;
use std::collections::BTreeMap;
use std::path::{Path, PathBuf};
use std::time::UNIX_EPOCH;

pub const CURATION_FILENAME: &str = "curation.json";
pub const RUN_MANIFEST_FILENAME: &str = "run.json";
pub const FRAMES_MANIFEST_REL: &str = "frames/manifest.json";
pub const CURATION_KIND: &str = "assetsmith-curation";
pub const RUN_KIND: &str = "assetsmith-run";
pub const SCHEMA_VERSION: u32 = 1;
pub const BAKE_STAMP_FILENAME: &str = "bake-stamp.json";

/// 변형 7키 — 굽기(unity_meta 파이프라인)와 프리뷰(canvas)가 같은 공식을 쓰는
/// 행렬 단일 소스의 입력. rotate는 도, 반시계 양수. dx/dy는 셀 픽셀 오프셋.
#[derive(Debug, Clone, Serialize, Deserialize, PartialEq)]
pub struct Transform {
    #[serde(default)]
    pub rotate: f64,
    #[serde(default)]
    pub scale: f64,
    #[serde(default)]
    pub dx: f64,
    #[serde(default)]
    pub dy: f64,
    #[serde(default)]
    pub shx: f64,
    #[serde(default)]
    pub shy: f64,
    #[serde(rename = "flipX", default)]
    pub flip_x: u8,
}

impl Transform {
    pub fn identity() -> Self {
        Self { rotate: 0.0, scale: 1.0, dx: 0.0, dy: 0.0, shx: 0.0, shy: 0.0, flip_x: 0 }
    }
}

impl Default for Transform {
    fn default() -> Self {
        Self::identity()
    }
}

/// 구조적 건전성 — 유한 수·scale>0·flip∈{0,1}. 범위 밖은 클램프하지 않고
/// 요란하게 거부한다(카드 노트 ⑮: loud reject — 값 고쳐쓰기 금지).
pub fn validate_transform(t: &Transform) -> Result<(), String> {
    let finite = [t.rotate, t.scale, t.dx, t.dy, t.shx, t.shy];
    if finite.iter().any(|v| !v.is_finite()) {
        return Err(format!("transform has a non-finite value: {t:?}"));
    }
    if t.scale <= 0.0 {
        return Err(format!("transform scale = {} — 0보다 커야 한다 (조용히 고치지 않는다)", t.scale));
    }
    if t.flip_x > 1 {
        return Err(format!("transform flipX = {} — 0|1 뿐이다", t.flip_x));
    }
    Ok(())
}

/// 전방 2x2 행렬 (M00, M01, M10, M11) = Rotate · Shear · Scale · FlipX.
/// 화면 좌표(y-down), 양의 rotate는 반시계. **이 공식이 단일 소스다** — 굽기
/// (Rust)와 프리뷰(src/state/geometry.ts 미러)가 같은 수치를 내야 하며, 양쪽의
/// 골든 벡터 테스트가 같은 상수를 본다(`transform_matrix_golden_vectors`).
/// 굽기 쪽 소비자(시트 변형 반영)는 M3 배치 파이프라인이 붙인다 — 그때까지
/// 프리뷰 미러와 이 정의는 골든 벡터 테스트로 묶여 있다.
#[allow(dead_code)]
pub fn transform_matrix(t: &Transform) -> (f64, f64, f64, f64) {
    let rr = t.rotate.to_radians();
    let (c, sn) = (rr.cos(), rr.sin());
    let (s, shx, shy) = (t.scale, t.shx, t.shy);
    let mut m00 = s * (c + sn * shy);
    let m01 = s * (c * shx + sn);
    let mut m10 = s * (-sn + c * shy);
    let m11 = s * (c - sn * shx);
    if t.flip_x != 0 {
        // flipX는 가장 오른쪽에 diag(-1,1)을 곱한다 — 0열 부호 반전.
        m00 = -m00;
        m10 = -m10;
    }
    (m00, m01, m10, m11)
}

pub fn is_identity_transform(t: &Transform) -> bool {
    t.rotate.abs() < 1e-6
        && (t.scale - 1.0).abs() < 1e-6
        && t.dx.abs() < 1e-6
        && t.dy.abs() < 1e-6
        && t.shx.abs() < 1e-6
        && t.shy.abs() < 1e-6
        && t.flip_x == 0
}

/// 앵커 지정 — 방향별 identity 프레임. `revision`은 핀 시점의 행 세대 지문이고
/// 낡으면 게이트가 표식을 붙인다(재도장·조용한 해제 금지). `repin`은 명시
/// 재지정 의도 — 저장 경로에서 소비되고 새 지문을 받는 유일한 길이다.
#[derive(Debug, Clone, Serialize, Deserialize, PartialEq)]
pub struct AnchorPick {
    pub state: String,
    pub index: i64,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub revision: Option<Vec<String>>,
    #[serde(default, skip_serializing_if = "std::ops::Not::not")]
    pub stale: bool,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub stale_reason: Option<String>,
    #[serde(default, skip_serializing_if = "std::ops::Not::not")]
    pub repin: bool,
}

/// 행 엔트리 — selected(재생 멤버십·재생 순서)와 order(표시 배열)는 **분리된
/// 두 진실**이다(카드 노트 ⑦). 굽기는 selected만 읽는다. deleted는 보관함
/// (UI 행·굽기 기본값에서 제외). clones는 {복제 인덱스: 원본 인덱스} — 원본
/// rect를 공유해 텍스처를 0 추가한다(카드 노트 ⑧).
#[derive(Debug, Clone, Serialize, Deserialize, Default, PartialEq)]
pub struct StateEntry {
    #[serde(default, skip_serializing_if = "Vec::is_empty")]
    pub revision: Vec<String>,
    #[serde(default)]
    pub selected: Vec<i64>,
    #[serde(default)]
    pub order: Vec<i64>,
    #[serde(default, skip_serializing_if = "Vec::is_empty")]
    pub deleted: Vec<i64>,
    #[serde(default, skip_serializing_if = "BTreeMap::is_empty")]
    pub clones: BTreeMap<String, i64>,
    #[serde(default, skip_serializing_if = "Vec::is_empty")]
    pub unlinked: Vec<i64>,
    #[serde(default, skip_serializing_if = "BTreeMap::is_empty")]
    pub transforms: BTreeMap<String, Transform>,
    /// 엔진 소유 필드 — 뷰가 몰라도 이월된다(카드 노트 ⑤). 뷰 payload에 없어도
    /// 저장이 이 키를 지우면 안 된다.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub frozen: Option<Value>,
}

/// 사이드카 문서. `run_revision`은 전송 에코이자 로드 fast-path 지문 — 저장 시
/// 현재 값으로 재도장된다. `anchors`는 Option이다 — **None은 "건드리지 않음"**
/// (저장이 기존 지정을 이월한다 — 뷰가 모르는 저장이 CLI가 심어둔 지정을 지우지
/// 않게, 카드 노트 ⑤). Some(빈 맵)은 명시적 "지정 없음"이고 Some(내용)은 지정
/// 의도다 — 뷰는 항상 Some을 싣는다(해제도 의도다).
#[derive(Debug, Clone, Serialize, Deserialize, PartialEq)]
pub struct CurationDoc {
    #[serde(default)]
    pub version: u32,
    #[serde(default)]
    pub kind: String,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub run_revision: Option<String>,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub anchors: Option<BTreeMap<String, AnchorPick>>,
    #[serde(default)]
    pub states: BTreeMap<String, StateEntry>,
}

impl Default for CurationDoc {
    fn default() -> Self {
        Self {
            version: SCHEMA_VERSION,
            kind: CURATION_KIND.to_string(),
            run_revision: None,
            anchors: None,
            states: BTreeMap::new(),
        }
    }
}

impl CurationDoc {
    pub fn anchor_pick(&self, direction: &str) -> Option<&AnchorPick> {
        self.anchors.as_ref().and_then(|m| m.get(direction))
    }
}

// ── 런 디렉터 (데이터 소스) ────────────────────────────────────────────
// <run>/run.json                     — 요청 매니페스트 (셀·행·세그먼트·생성재료)
// <run>/frames/manifest.json         — 추출 매니페스트 (재추출이 재작성하는 것)
// <run>/frames/<state>/frame-N.png   — 캐노니컬(스냅) 프레임
// <run>/frames/<state>/orig/frame-N.png — 원본 화질 쌍둥이 (선택 — 표시 렌즈용)
// <run>/inputs/<segment input>       — 세그먼트 원료 (지문의 입력 기반 근거)

#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct CellSpec {
    pub width: usize,
    pub height: usize,
}

#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct Segment {
    #[serde(default)]
    pub label: Option<String>,
    #[serde(default)]
    pub start: usize,
    #[serde(default)]
    pub frames: usize,
    /// 원료 정체성 — 런 디렉터 상대 파일 경로(내용 해시) 또는 파라미터 서명
    /// 문자열(문자열 해시). 둘 다 **입력** 기반이다.
    #[serde(default)]
    pub input: Option<String>,
}

#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct Material {
    pub role: String,
    pub label: String,
    #[serde(default)]
    pub source: Option<String>,
}

#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct RunState {
    pub name: String,
    #[serde(default)]
    pub direction: Option<String>,
    #[serde(default)]
    pub fps: Option<u32>,
    #[serde(default)]
    pub materials: Vec<Material>,
    #[serde(default)]
    pub segments: Vec<Segment>,
}

#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct RunManifest {
    #[serde(default)]
    pub version: u32,
    #[serde(default)]
    pub kind: String,
    pub cell: CellSpec,
    #[serde(default)]
    pub base: Option<String>,
    pub states: Vec<RunState>,
    #[serde(default)]
    pub params: Value,
}

#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct FramesRow {
    pub state: String,
    #[serde(default)]
    pub files: Vec<String>,
}

#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct FramesManifest {
    #[serde(default)]
    pub rows: Vec<FramesRow>,
}

#[derive(Debug, Clone, PartialEq)]
pub enum CurationError {
    /// 사이드카 JSON 손상 — in-flight(busy)와 구분된다(카드 노트 ④).
    Corrupt(String),
    /// 런 매니페스트 문제 (kind 불일치 등) — loud.
    InvalidRun(String),
    Io(String),
}

impl std::fmt::Display for CurationError {
    fn fmt(&self, f: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        match self {
            Self::Corrupt(m) => write!(f, "curation sidecar is corrupt: {m}"),
            Self::InvalidRun(m) => write!(f, "run manifest is invalid: {m}"),
            Self::Io(m) => write!(f, "io: {m}"),
        }
    }
}

pub fn load_run(run_dir: &Path) -> Result<RunManifest, CurationError> {
    let text = std::fs::read_to_string(run_dir.join(RUN_MANIFEST_FILENAME))
        .map_err(|e| CurationError::Io(format!("{RUN_MANIFEST_FILENAME}: {e}")))?;
    let run: RunManifest = serde_json::from_str(&text)
        .map_err(|e| CurationError::InvalidRun(format!("{RUN_MANIFEST_FILENAME}: {e}")))?;
    if run.kind != RUN_KIND {
        return Err(CurationError::InvalidRun(format!(
            "{RUN_MANIFEST_FILENAME} is not a {RUN_KIND} file (kind={:?})",
            run.kind
        )));
    }
    Ok(run)
}

pub fn load_frames_manifest(run_dir: &Path) -> Result<FramesManifest, CurationError> {
    let text = std::fs::read_to_string(run_dir.join(FRAMES_MANIFEST_REL))
        .map_err(|e| CurationError::Io(format!("{FRAMES_MANIFEST_REL}: {e}")))?;
    serde_json::from_str(&text)
        .map_err(|e| CurationError::Io(format!("{FRAMES_MANIFEST_REL}: {e}")))
}

fn row_of<'a>(manifest: &'a FramesManifest, state: &str) -> Option<&'a FramesRow> {
    manifest.rows.iter().find(|r| r.state == state)
}

/// 행의 물리 프레임 수 — 추출 매니페스트의 파일 수가 진실이다.
pub fn frame_total(manifest: &FramesManifest, state: &str) -> usize {
    row_of(manifest, state).map(|r| r.files.len()).unwrap_or(0)
}

// ── 지문 (입력 기반, FNV-1a 64) ──────────────────────────────────────

fn hex64(bytes: &[u8]) -> String {
    format!("{:016x}", crate::unity_meta::fnv1a64(bytes))
}

fn mtime_ns(path: &Path) -> u128 {
    path.metadata()
        .and_then(|m| m.modified())
        .ok()
        .and_then(|t| t.duration_since(UNIX_EPOCH).ok())
        .map(|d| d.as_nanos())
        .unwrap_or(0)
}

fn file_bytes(path: &Path) -> Vec<u8> {
    std::fs::read(path).unwrap_or_default()
}

/// 파일 내용 FNV-1a 64 (없으면 None).
fn content_digest(path: &Path) -> Option<String> {
    std::fs::read(path).ok().map(|b| hex64(&b))
}

/// 세그먼트 원료 정체성 — 입력 기반(카드 노트 ⑩). 파일이면 내용 해시,
/// 문자열이면(파라미터 서명) 문자열 해시. 결과 픽셀은 읽지 않는다.
fn input_digest(run_dir: &Path, input: &str) -> String {
    let p = run_dir.join(input);
    if p.is_file() {
        content_digest(&p).unwrap_or_else(|| hex64(input.as_bytes()))
    } else {
        hex64(input.as_bytes())
    }
}

/// 런 전체 세대 지문 (fast-path) — run.json + frames/manifest.json 바이트와
/// 캐노니컬 프레임의 경로·크기·mtime. 재추출이 프레임을 다시 쓰면 반드시
/// 바뀐다. orig 쌍둥이는 세대 정체성에 불포함한다(스냅 재계산과 무관).
pub fn run_revision(run_dir: &Path) -> String {
    let mut h = crate::unity_meta::fnv1a64(&[]);
    let mut mix = |bytes: &[u8]| {
        h ^= crate::unity_meta::fnv1a64(bytes);
        h = h.wrapping_mul(0x100000001b3);
    };
    for name in [RUN_MANIFEST_FILENAME, FRAMES_MANIFEST_REL] {
        let b = file_bytes(&run_dir.join(name));
        if b.is_empty() {
            mix(&[0]);
        } else {
            mix(&b);
        }
    }
    let frames_root = run_dir.join("frames");
    if let Ok(rd) = std::fs::read_dir(&frames_root) {
        let mut state_dirs: Vec<PathBuf> = rd
            .filter_map(|e| e.ok())
            .map(|e| e.path())
            .filter(|p| p.is_dir() && p.file_name().map(|n| n != "orig").unwrap_or(true))
            .collect();
        state_dirs.sort();
        for dir in state_dirs {
            let state = dir.file_name().unwrap_or_default().to_string_lossy().to_string();
            let mut files: Vec<PathBuf> = std::fs::read_dir(&dir)
                .into_iter()
                .flatten()
                .filter_map(|e| e.ok())
                .map(|e| e.path())
                .filter(|p| {
                    p.is_file()
                        && p.file_name()
                            .map(|n| {
                                let n = n.to_string_lossy();
                                n.starts_with("frame-") && n.ends_with(".png")
                            })
                            .unwrap_or(false)
                })
                .collect();
            files.sort();
            for f in files {
                let rel = format!(
                    "frames/{state}/{}",
                    f.file_name().unwrap_or_default().to_string_lossy()
                );
                let size = f.metadata().map(|m| m.len()).unwrap_or(0);
                mix(format!("{rel}:{size}:{}", mtime_ns(&f)).as_bytes());
            }
        }
    }
    format!("{h:016x}")
}

/// 행 단위 세대 지문 — 순서 있는 세그먼트 다이제스트 리스트. 저장된 리스트가
/// 현재 리스트의 **접두**면 유효하다(행 접두 구제 — 카드 노트 ②). 세그먼트는
/// 원료 내용·프레임 수·셀 기하의 함수다 — 프레임 mtime이나 엔진 리비전은
/// 넣지 않으므로 같은 원료의 재추출은 지문을 유지한다.
pub fn state_revision(
    run_dir: &Path,
    run: &RunManifest,
    manifest: &FramesManifest,
    state: &str,
) -> Option<Vec<String>> {
    let rs = run.states.iter().find(|s| s.name == state)?;
    let row = row_of(manifest, state)?;
    let basis = format!("{}x{}", run.cell.width, run.cell.height);
    let total = row.files.len();
    let segments: Vec<Segment> = if rs.segments.is_empty() {
        vec![Segment { label: None, start: 0, frames: total, input: None }]
    } else {
        rs.segments.clone()
    };
    let mut digests = Vec::new();
    for seg in segments {
        let content = match &seg.input {
            Some(input) => input_digest(run_dir, input),
            None => {
                // 원료 선언이 없는 행 — 세그먼트가 낳은 프레임 파일 내용이 곧 원료.
                let parts: Vec<String> = row
                    .files
                    .iter()
                    .skip(seg.start)
                    .take(seg.frames.max(0).min(total.saturating_sub(seg.start)))
                    .map(|rel| {
                        content_digest(&run_dir.join(rel))
                            .unwrap_or_else(|| "missing".to_string())
                    })
                    .collect();
                hex64(parts.join("|").as_bytes())
            }
        };
        let basis_seg = format!(
            "{}:{}:{}:{}:{}",
            seg.label.as_deref().unwrap_or(""),
            seg.input.as_deref().unwrap_or(""),
            content,
            seg.frames,
            basis
        );
        digests.push(hex64(basis_seg.as_bytes()));
    }
    Some(digests)
}

fn is_prefix(stored: &[String], current: &[String]) -> bool {
    !stored.is_empty() && stored.len() <= current.len() && stored[..] == current[..stored.len()]
}

// ── 로드 게이트 ───────────────────────────────────────────────────────

/// 앵커 낡음 2계급 — pending(추출 미완료·증명 불가, 정상 진행) vs
/// broken(재생성됨, 재지정 필요). 뷰는 pending을 실패로 색칠해서는 안 된다.
#[derive(Debug, Clone, Serialize, PartialEq)]
pub struct StaleAnchor {
    pub direction: String,
    /// "regenerated" (broken — 재지정 필요) | "unverifiable" (pending — 추출 미완료)
    pub reason: String,
}

#[derive(Debug, Clone, Serialize, Default, PartialEq)]
pub struct LoadReport {
    /// 세대 불일치로 이번 로드에 적용하지 않은 행 — **판정**이지 파일 삭제가
    /// 아니다. curation.json은 디스크에 그대로 남는다(조용한 소실 금지).
    pub dropped: Vec<String>,
    pub anchors_stale: Vec<StaleAnchor>,
}

/// 사이드카 로드 + 세대 검증 보고 — **읽기만 한다**(런 디렉터 바이트 불변).
/// - run_revision 일치 → 문서 전체 유효 (fast path).
/// - 불일치 → 행별 구제: `revision` 스탬프가 현재 세그먼트의 접두인 행만 유지.
/// - 앵커 검증은 fast path와 무관하게 **항상** 돈다 — 낡은 핀을 안은 채 다른
///   편집을 저장하면 문서 지문만 새것이 되어 낡은 핀이 세탁된다.
pub fn load_report(
    run_dir: &Path,
    run: &RunManifest,
    manifest: &FramesManifest,
) -> Result<(Option<CurationDoc>, LoadReport), CurationError> {
    let path = run_dir.join(CURATION_FILENAME);
    if !path.is_file() {
        return Ok((None, LoadReport::default()));
    }
    let text = std::fs::read_to_string(&path)
        .map_err(|e| CurationError::Io(format!("{CURATION_FILENAME}: {e}")))?;
    let data: CurationDoc = serde_json::from_str(&text).map_err(|e| {
        CurationError::Corrupt(format!(
            "curation.json is not a valid {CURATION_KIND} document: {e}"
        ))
    })?;
    if data.kind != CURATION_KIND {
        return Err(CurationError::Corrupt(format!(
            "{CURATION_FILENAME} is not a {CURATION_KIND} file (kind={:?})",
            data.kind
        )));
    }
    let mut report = LoadReport::default();
    // 앵커 — 파생 표식(stale)은 매번 재판정한다. 파일에 쓰지 않는다.
    let mut anchors_out = BTreeMap::new();
    for (direction, pick) in data.anchors.iter().flatten() {
        let mut entry = pick.clone();
        entry.stale = false;
        entry.stale_reason = None;
        if let Some(stored) = &pick.revision {
            let current = state_revision(run_dir, run, manifest, &pick.state);
            let fresh = current
                .as_ref()
                .map(|cur| is_prefix(stored, cur))
                .unwrap_or(false);
            if !fresh {
                entry.stale = true;
                // 왜 낡았나를 구분한다: 재생성됐다(broken) vs 증명 불가(pending).
                entry.stale_reason = Some(
                    if current.is_some() {
                        "regenerated"
                    } else {
                        "unverifiable"
                    }
                    .to_string(),
                );
                report.anchors_stale.push(StaleAnchor {
                    direction: direction.clone(),
                    reason: entry.stale_reason.clone().unwrap_or_default(),
                });
            }
        }
        anchors_out.insert(direction.clone(), entry);
    }
    if data.run_revision.as_deref() == Some(run_revision(run_dir).as_str()) {
        let mut out = data.clone();
        out.anchors = Some(anchors_out);
        return Ok((Some(out), report));
    }
    let mut kept = BTreeMap::new();
    for (name, entry) in &data.states {
        let fresh = entry
            .revision
            .as_slice()
            .is_empty()
            .then_some(false)
            .unwrap_or_else(|| {
                state_revision(run_dir, run, manifest, name)
                    .map(|cur| is_prefix(&entry.revision, &cur))
                    .unwrap_or(false)
            });
        if fresh {
            kept.insert(name.clone(), entry.clone());
        } else {
            report.dropped.push(name.clone());
        }
    }
    let mut out = data.clone();
    out.states = kept;
    out.anchors = Some(anchors_out);
    Ok((Some(out), report))
}

// ── 저장 (409 계약 + 이월 + 원자적 교체) ──────────────────────────────

#[derive(Debug, Clone, Serialize)]
pub struct SaveOutcome {
    pub ok: bool,
    /// 이 저장이 덮어쓰며 잃어버린 선택의 관측 가능한 사본 (없으면 null).
    pub backup: Option<String>,
}

#[derive(Debug, Clone, Serialize)]
pub struct SaveError {
    /// "revision" (409 계약) | "busy" (503 계약) | "corrupt" | "rejected" | "io"
    pub code: String,
    pub error: String,
    #[serde(skip_serializing_if = "Option::is_none")]
    pub busy: Option<bool>,
    #[serde(skip_serializing_if = "Option::is_none")]
    pub progress: Option<Value>,
}

impl SaveError {
    pub fn revision(message: impl Into<String>) -> Self {
        Self { code: "revision".into(), error: message.into(), busy: None, progress: None }
    }
    pub fn busy(progress: Option<Value>) -> Self {
        Self {
            code: "busy".into(),
            error: "재추출 진행 중 — 끝나면 다시 시도하라".into(),
            busy: Some(true),
            progress,
        }
    }
    pub fn corrupt(message: impl Into<String>) -> Self {
        Self { code: "corrupt".into(), error: message.into(), busy: None, progress: None }
    }
    pub fn rejected(message: impl Into<String>) -> Self {
        Self { code: "rejected".into(), error: message.into(), busy: None, progress: None }
    }
    pub fn io(message: impl Into<String>) -> Self {
        Self { code: "io".into(), error: message.into(), busy: None, progress: None }
    }
}

/// 저장 전 구조 검증 — 범위 밖 값은 클램프하지 않고 거부한다(카드 노트 ⑮).
fn validate_doc(doc: &CurationDoc) -> Result<(), SaveError> {
    for (state, entry) in &doc.states {
        for (idx, t) in &entry.transforms {
            validate_transform(t)
                .map_err(|e| SaveError::rejected(format!("states.{state}.transforms.{idx}: {e}")))?;
        }
        for list_name in ["selected", "order", "deleted"] {
            let list = match list_name {
                "selected" => &entry.selected,
                "order" => &entry.order,
                _ => &entry.deleted,
            };
            if list.iter().any(|i| *i < 0) {
                return Err(SaveError::rejected(format!(
                    "states.{state}.{list_name} has a negative index — 조용히 깎지 않는다"
                )));
            }
        }
    }
    Ok(())
}

/// 소유 필드 이월(카드 노트 ⑤): 엔진 소유(`frozen`)는 뷰가 몰라도 이월 —
/// 클라 저장에 조용히 드랍되면 보호 계약이 사라진다. 앵커는 payload가 None일
/// 때만 이월한다(뷰는 항상 Some을 싣는다 — 빈 맵이 "지정 없음"의 의도다).
fn carry_engine_owned(run_dir: &Path, payload: &mut CurationDoc) {
    let existing: CurationDoc = match std::fs::read_to_string(run_dir.join(CURATION_FILENAME)) {
        Ok(text) => match serde_json::from_str(&text) {
            Ok(doc) => doc,
            Err(_) => return,
        },
        Err(_) => return,
    };
    if payload.anchors.is_none() && existing.anchors.is_some() {
        payload.anchors = existing.anchors.clone();
    }
    for (name, prev) in &existing.states {
        if prev.frozen.is_some() {
            if let Some(slot) = payload.states.get_mut(name) {
                if slot.frozen.is_none() {
                    slot.frozen = prev.frozen.clone();
                }
            }
        }
    }
}

/// 쓰기 직전 세대 도장 — run_revision + 행별 revision + 새 앵커 지문.
/// 계산 불가(행 미추출)면 스탬프를 지운다 — 거짓 증명을 남기지 않는다.
fn stamp_doc(run_dir: &Path, run: &RunManifest, manifest: &FramesManifest, payload: &mut CurationDoc) {
    payload.run_revision = Some(run_revision(run_dir));
    for pick in payload.anchors.iter_mut().flat_map(|m| m.values_mut()) {
        pick.stale = false; // 파생 표식은 저장하지 않는다 — 게이트가 재판정
        pick.stale_reason = None;
        if pick.repin {
            pick.revision = None; // 명시 재지정 = 지금 세대로 새로 도장받는다
            pick.repin = false;
        }
        if pick.revision.is_none() {
            let rev = state_revision(run_dir, run, manifest, &pick.state).unwrap_or_default();
            pick.revision = if rev.is_empty() { None } else { Some(rev) }; // 행 미추출 — 거짓 증명 금지
        }
    }
    for (name, entry) in payload.states.iter_mut() {
        match state_revision(run_dir, run, manifest, name) {
            Some(rev) => entry.revision = rev,
            None => entry.revision.clear(),
        }
    }
}

/// 원자적 교체(temp + rename). 이 저장이 기존 파일의 행 엔트리나 앵커 지정을
/// 잃으면(페이로드에 없거나 세대 불일치) `curation.stale-<hash8>.json` 백업을
/// 남긴다 — autosave가 관측 가능한 사본 없이 선택을 영구 파괴하지 못한다.
/// **백업을 만드는 곳은 이 writer 하나뿐이다** — 조회 경로는 파일을 만지지
/// 않는다. 반환: 백업 파일명 (없으면 None).
pub fn save(
    run_dir: &Path,
    run: &RunManifest,
    manifest: &FramesManifest,
    payload: CurationDoc,
) -> Result<SaveOutcome, SaveError> {
    if payload.kind != CURATION_KIND {
        return Err(SaveError::rejected(format!(
            "payload is not a {CURATION_KIND} document"
        )));
    }
    validate_doc(&payload)?;
    // 409 계약: 저장 POST는 로드 시 받은 run_revision을 에코해야 한다 — 없거나
    // 현재와 다르면 조용한 덮어쓰기 대신 거부한다. run_revision은 프레임 세대의
    // 내용 지문이므로 재추출·재임포트가 세션 아래에서 일어났으면 반드시 갈린다.
    let current = run_revision(run_dir);
    if payload.run_revision.as_deref() != Some(current.as_str()) {
        return Err(SaveError::revision(format!(
            "curation is from a different run generation (the run changed under this session; reload the view)"
        )));
    }
    let target = run_dir.join(CURATION_FILENAME);
    let mut backup: Option<String> = None;
    if target.is_file() {
        let old_text = std::fs::read_to_string(&target)
            .map_err(|e| SaveError::io(format!("{CURATION_FILENAME}: {e}")))?;
        let old: CurationDoc = match serde_json::from_str(&old_text) {
            Ok(doc) => doc,
            Err(e) => return Err(SaveError::corrupt(format!(
                "existing {CURATION_FILENAME} is corrupt: {e}"
            ))),
        };
        // 앵커 소실 — direction이 새 문서에 아예 없으면 백업 (옮김은 소실 아니다).
        // payload.anchors == None은 이월되므로(건드리지 않음) 소실이 아니다.
        let anchor_lost = match (&old.anchors, &payload.anchors) {
            (Some(old_map), Some(new_map)) => {
                old_map.keys().any(|d| !new_map.contains_key(d))
            }
            _ => false,
        };
        if anchor_lost {
            backup = Some(backup_stale(run_dir, &old_text));
        }
        // 행 소실 — payload가 잃는 행, 또는 세대가 어긋나는 행. 같은 세대의
        // 정상 편집(스탬프 없는 레거시 항목 포함)은 호환 — 백업이 쌓이지 않는다.
        let same_generation = old.run_revision.as_deref() == Some(current.as_str());
        for (name, old_entry) in &old.states {
            let lost = match payload.states.get(name) {
                None => true,
                Some(new_entry) => match (&old_entry.revision, &new_entry.revision) {
                    (o, n) if !o.is_empty() && !n.is_empty() => !is_prefix(o, n),
                    // 레거시(스탬프 없는) 항목: 같은 런 세대의 정상 편집이면 호환
                    _ => !same_generation,
                },
            };
            if lost {
                backup = Some(backup_stale(run_dir, &old_text));
                break;
            }
        }
    }
    let mut out = payload;
    carry_engine_owned(run_dir, &mut out);
    stamp_doc(run_dir, run, manifest, &mut out);
    let text = serde_json::to_string_pretty(&out).map_err(|e| SaveError::io(e.to_string()))?;
    let tmp = target.with_extension("json.tmp");
    std::fs::write(&tmp, format!("{text}\n"))
        .map_err(|e| SaveError::io(format!("temp write: {e}")))?;
    std::fs::rename(&tmp, &target).map_err(|e| {
        let _ = std::fs::remove_file(&tmp);
        SaveError::io(format!("atomic replace: {e}"))
    })?;
    Ok(SaveOutcome { ok: true, backup })
}

/// 덮여 사라질 큐레이션 원문 보존 — **writer 전용**, 파일명이 내용 해시라 멱등.
fn backup_stale(run_dir: &Path, raw_text: &str) -> String {
    let digest = crate::unity_meta::fnv1a64(raw_text.as_bytes());
    let name = format!("curation.stale-{:08x}.json", (digest >> 32) as u32);
    let path = run_dir.join(&name);
    if !path.exists() {
        let _ = std::fs::write(&path, raw_text);
    }
    name
}

// ── 굽기 플랜 — compose는 selected만 읽는다(카드 노트 ⑦) ─────────────

#[derive(Debug, Clone, Serialize, PartialEq)]
pub struct StatePlan {
    pub state: String,
    /// 재생(굽기) 순서 — selected 진실. 복제 인스턴스 인덱스도 허용된다.
    pub instances: Vec<i64>,
    /// 인스턴스별 변형 — 항등은 생략(기록 최소화).
    pub transforms: BTreeMap<String, Transform>,
}

fn parse_index(v: &str) -> Option<i64> {
    v.parse::<i64>().ok()
}

/// 복제 {복제 인덱스: 원본} — 복제 인덱스는 물리 범위 밖, 원본은 범위 안.
pub fn state_clones(entry: &StateEntry, total: usize) -> BTreeMap<i64, i64> {
    let mut out = BTreeMap::new();
    for (k, v) in &entry.clones {
        if let (Some(ci), Some(src)) = (parse_index(k), parse_index(k).map(|_| *v)) {
            if ci >= total as i64 && (0..total as i64).contains(&src) {
                out.insert(ci, src);
            }
        }
    }
    out
}

/// 인스턴스 인덱스 → 실제 프레임 파일 인덱스 (복제면 원본 — rect 공유).
/// 파일을 여는 소비자(굽기·프레임 서빙)가 쓴다; 화면은 store의 clones 지도로
/// 같은 규칙을 미러한다.
#[allow(dead_code)]
pub fn source_frame_index(entry: &StateEntry, total: usize, index: i64) -> i64 {
    state_clones(entry, total).get(&index).copied().unwrap_or(index)
}

fn valid_indices(raw: &[i64], total: usize, extra: &BTreeMap<i64, i64>) -> Vec<i64> {
    let mut seen = std::collections::BTreeSet::new();
    raw.iter()
        .filter(|i| (**i >= 0 && **i < total as i64) || extra.contains_key(i))
        .filter(|i| seen.insert(**i))
        .copied()
        .collect()
}

/// 행의 굽기 플랜 — ordered selected(+변형). 선택 없음/사이드카 없음 =
/// 삭제되지 않은 전 프레임을 추출 순서로(명시적 기본값, 무음 폴백 아님).
pub fn state_plan(doc: Option<&CurationDoc>, manifest: &FramesManifest, state: &str) -> StatePlan {
    let total = frame_total(manifest, state);
    let default_order: Vec<i64> = (0..total as i64).collect();
    let entry = doc.and_then(|d| d.states.get(state));
    let Some(entry) = entry else {
        return StatePlan {
            state: state.to_string(),
            instances: default_order,
            transforms: BTreeMap::new(),
        };
    };
    let clones = state_clones(entry, total);
    let deleted: std::collections::BTreeSet<i64> =
        valid_indices(&entry.deleted, total, &clones).into_iter().collect();
    let default_visible: Vec<i64> =
        default_order.iter().copied().filter(|i| !deleted.contains(i)).collect();
    let mut ordered: Vec<i64> = if !entry.selected.is_empty() {
        valid_indices(&entry.selected, total, &clones)
            .into_iter()
            .filter(|i| !deleted.contains(i))
            .collect()
    } else {
        default_visible.clone()
    };
    if ordered.is_empty() {
        ordered = default_visible;
    }
    let mut transforms = BTreeMap::new();
    for (k, t) in &entry.transforms {
        if parse_index(k).is_some() && !is_identity_transform(t) {
            transforms.insert(k.clone(), t.clone());
        }
    }
    StatePlan { state: state.to_string(), instances: ordered, transforms }
}

// ── 앵커 해석 ─────────────────────────────────────────────────────────

#[derive(Debug, Clone, Serialize, PartialEq)]
pub struct AnchorResolution {
    pub direction: String,
    pub state: String,
    /// 재생 첫 인스턴스 — 인덱스 0이 아니다(앞 프레임 기각 시 0은 기각분).
    pub index: i64,
    /// "picked" | "default"
    pub source: String,
    #[serde(skip_serializing_if = "Option::is_none")]
    pub stale: Option<String>,
}

/// 방향 앵커 해석 — 지정이 있으면 그것, 없으면 앵커 행의 **큐레이션된 재생 첫
/// 인스턴스**(명시적 기본값). 낡은 핀은 표식을 유지해 fail-loud로 남는다.
pub fn resolve_anchor(
    run: &RunManifest,
    doc: Option<&CurationDoc>,
    manifest: &FramesManifest,
    direction: &str,
) -> Option<AnchorResolution> {
    let anchor_row = run.states.iter().find(|s| s.direction.as_deref() == Some(direction))?;
    if let Some(pick) = doc.and_then(|d| d.anchor_pick(direction)) {
        let stale = pick.stale.then(|| pick.stale_reason.clone().unwrap_or_default());
        return Some(AnchorResolution {
            direction: direction.to_string(),
            state: pick.state.clone(),
            index: pick.index,
            source: "picked".to_string(),
            stale,
        });
    }
    // 기본값: 앵커 행의 재생 첫 인스턴스 — 지정이 없는 방향의 명시적 기본이다.
    let plan = state_plan(doc, manifest, &anchor_row.name);
    plan.instances.first().map(|&first| AnchorResolution {
        direction: direction.to_string(),
        state: anchor_row.name.clone(),
        index: first,
        source: "default".to_string(),
        stale: None,
    })
}

// ── 굽기 도장 (미굽음 배지의 진실) ────────────────────────────────────

#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct BakeStamp {
    pub run_revision: String,
    #[serde(default)]
    pub baked_at: String,
}

pub fn read_bake_stamp(run_dir: &Path) -> Option<BakeStamp> {
    let text = std::fs::read_to_string(run_dir.join(BAKE_STAMP_FILENAME)).ok()?;
    serde_json::from_str(&text).ok()
}

/// 성공한 굽기 직후 호출 — 현재 세대로 도장. 미굽음 배지는 이 스탬프와 현재
/// run_revision(그리고 저장 이후 dirty)을 비교한다.
pub fn stamp_bake(run_dir: &Path) -> Result<BakeStamp, String> {
    let stamp = BakeStamp {
        run_revision: run_revision(run_dir),
        baked_at: std::time::SystemTime::now()
            .duration_since(UNIX_EPOCH)
            .map(|d| d.as_secs().to_string())
            .unwrap_or_default(),
    };
    let text = serde_json::to_string_pretty(&stamp).map_err(|e| e.to_string())?;
    std::fs::write(run_dir.join(BAKE_STAMP_FILENAME), text + "\n")
        .map_err(|e| format!("{BAKE_STAMP_FILENAME}: {e}"))?;
    Ok(stamp)
}

// ── in-flight 락 — Busy(503 계약)의 근원 ─────────────────────────────

/// 단일 작성자 락. 재추출(미래의 배치 파이프라인)이 이 락을 잡는 동안 저장은
/// Busy 표준형 {error, busy, progress}로 거부된다 — 빈 화면 대신 진행률.
/// corrupt(손상)와는 별도 코드로 구분된다(카드 노트 ④).
#[derive(Default)]
pub struct CurationManager {
    op_held: std::sync::atomic::AtomicBool,
}

impl CurationManager {
    pub fn try_begin_op(&self) -> bool {
        self.op_held
            .compare_exchange(false, true, std::sync::atomic::Ordering::SeqCst, std::sync::atomic::Ordering::SeqCst)
            .is_ok()
    }
    pub fn end_op(&self) {
        self.op_held.store(false, std::sync::atomic::Ordering::SeqCst);
    }
}

// ── 테스트 ───────────────────────────────────────────────────────────

#[cfg(test)]
mod tests {
    use super::*;

    fn write_png(path: &Path, w: u32, h: u32, rgba: [u8; 4]) {
        if let Some(parent) = path.parent() {
            std::fs::create_dir_all(parent).unwrap();
        }
        let mut img = image::RgbaImage::new(w, h);
        for p in img.pixels_mut() {
            *p = image::Rgba(rgba);
        }
        img.save(path).unwrap();
    }

    /// 표준 픽스처 런 — idle(4프레임, 원료 inputs/idle.png) + walk(4프레임,
    /// 원료 inputs/walk.png) + orig 쌍둥이.
    fn fixture_run(root: &Path) -> PathBuf {
        let run = root.join("run");
        let cell = (64u32, 64u32);
        for (state, color) in [("idle", [200u8, 40, 40, 255]), ("walk", [40u8, 40, 200, 255])] {
            for i in 0..4u32 {
                write_png(
                    &run.join(format!("frames/{state}/frame-{i}.png")),
                    cell.0,
                    cell.1,
                    [color[0] + i as u8, color[1], color[2], 255],
                );
                write_png(
                    &run.join(format!("frames/{state}/orig/frame-{i}.png")),
                    128,
                    128,
                    [color[0], color[1], color[2], 255],
                );
            }
            write_png(&run.join(format!("inputs/{state}.png")), 256, 256, color);
        }
        let run_json = serde_json::json!({
            "version": 1, "kind": RUN_KIND,
            "cell": {"width": 64, "height": 64},
            "base": null,
            "states": [
                {"name": "idle", "direction": "idle", "fps": 8,
                 "materials": [{"role": "prompt", "label": "potion idle"}],
                 "segments": [{"label": "primary", "start": 0, "frames": 4, "input": "inputs/idle.png"}]},
                {"name": "walk", "direction": "walk", "fps": 8,
                 "materials": [{"role": "prompt", "label": "potion walk"}],
                 "segments": [{"label": "primary", "start": 0, "frames": 4, "input": "inputs/walk.png"}]}
            ]
        });
        std::fs::create_dir_all(run.join("frames")).unwrap();
        std::fs::write(
            run.join(RUN_MANIFEST_FILENAME),
            serde_json::to_string_pretty(&run_json).unwrap(),
        )
        .unwrap();
        let manifest = serde_json::json!({
            "rows": [
                {"state": "idle", "files": [
                    "frames/idle/frame-0.png", "frames/idle/frame-1.png",
                    "frames/idle/frame-2.png", "frames/idle/frame-3.png"]},
                {"state": "walk", "files": [
                    "frames/walk/frame-0.png", "frames/walk/frame-1.png",
                    "frames/walk/frame-2.png", "frames/walk/frame-3.png"]}
            ]
        });
        std::fs::write(
            run.join(FRAMES_MANIFEST_REL),
            serde_json::to_string_pretty(&manifest).unwrap(),
        )
        .unwrap();
        run
    }

    fn load_pair(run: &Path) -> (RunManifest, FramesManifest) {
        (load_run(run).unwrap(), load_frames_manifest(run).unwrap())
    }

    fn doc_with_selection(run_revision: Option<&str>) -> CurationDoc {
        let mut doc = CurationDoc::default();
        doc.run_revision = run_revision.map(|s| s.to_string());
        let mut idle = StateEntry::default();
        idle.selected = vec![2, 0];
        idle.order = vec![2, 0, 1, 3];
        doc.states.insert("idle".into(), idle);
        let mut walk = StateEntry::default();
        walk.selected = vec![0, 1, 2, 3];
        doc.states.insert("walk".into(), walk);
        doc
    }

    // ── AC#1: 비파괴 사이드카 ────────────────────────────────────────

    /// AC#1 — 저장이 프레임 PNG를 재작성하지 않는다(비파괴 계약의 본질).
    #[test]
    fn save_is_non_destructive_to_frames() {
        let root = std::env::temp_dir().join(format!("asm-cur-nd-{}", std::process::id()));
        let run = fixture_run(&root);
        let (rm, fm) = load_pair(&run);
        let before = {
            let mut v = Vec::new();
            for s in ["idle", "walk"] {
                for i in 0..4 {
                    let p = run.join(format!("frames/{s}/frame-{i}.png"));
                    v.push(hex64(&std::fs::read(&p).unwrap()));
                }
            }
            v
        };
        let rev = run_revision(&run);
        let outcome = save(&run, &rm, &fm, doc_with_selection(Some(&rev))).unwrap();
        assert!(outcome.ok);
        assert!(outcome.backup.is_none(), "정상 저장에서 백업이 나면 안 된다");
        let mut after = Vec::new();
        for s in ["idle", "walk"] {
            for i in 0..4 {
                let p = run.join(format!("frames/{s}/frame-{i}.png"));
                after.push(hex64(&std::fs::read(&p).unwrap()));
            }
        }
        assert_eq!(before, after, "프레임 바이트가 저장으로 변했다 — 비파괴 계약 위반");
        assert!(run.join(CURATION_FILENAME).is_file());
        let (doc, report) = load_report(&run, &rm, &fm).unwrap();
        assert!(report.dropped.is_empty());
        let doc = doc.unwrap();
        assert_eq!(doc.states["idle"].selected, vec![2, 0]);
        std::fs::remove_dir_all(&root).ok();
    }

    /// AC#1 — selected(재생 순서·굽기 진실)와 order(표시 배열)는 분리되어
    /// 왕복 보존된다. 굽기 플랜은 selected 순서만 따른다.
    #[test]
    fn selected_and_order_are_separate_truths() {
        let root = std::env::temp_dir().join(format!("asm-cur-so-{}", std::process::id()));
        let run = fixture_run(&root);
        let (rm, fm) = load_pair(&run);
        let rev = run_revision(&run);
        save(&run, &rm, &fm, doc_with_selection(Some(&rev))).unwrap();
        let (doc, _) = load_report(&run, &rm, &fm).unwrap();
        let doc = doc.unwrap();
        assert_eq!(doc.states["idle"].selected, vec![2, 0]);
        assert_eq!(doc.states["idle"].order, vec![2, 0, 1, 3]);
        // 굽기는 selected 순서 — [2, 0]. order는 표시 전용이므로 굽기에 안 나온다.
        let plan = state_plan(Some(&doc), &fm, "idle");
        assert_eq!(plan.instances, vec![2, 0]);
        std::fs::remove_dir_all(&root).ok();
    }

    /// AC#1 — deleted는 보관함: 굽기 플랜과 기본 선택에서 제외된다.
    #[test]
    fn deleted_is_vault_excluded_from_bake() {
        let root = std::env::temp_dir().join(format!("asm-cur-del-{}", std::process::id()));
        let run = fixture_run(&root);
        let (rm, fm) = load_pair(&run);
        let mut doc = CurationDoc::default();
        doc.run_revision = Some(run_revision(&run));
        let mut e = StateEntry::default();
        e.deleted = vec![1];
        doc.states.insert("idle".into(), e);
        save(&run, &rm, &fm, doc).unwrap();
        let (doc, _) = load_report(&run, &rm, &fm).unwrap();
        let plan = state_plan(doc.as_ref(), &fm, "idle");
        assert_eq!(plan.instances, vec![0, 2, 3], "보관함은 굽기에서 제외된다");
        std::fs::remove_dir_all(&root).ok();
    }

    /// AC#1 — 복제는 원본 rect를 공유한다(텍스처 0 추가): instance 4는 파일을
    /// 원본 1에서 읽고, 변형은 복제 인덱스를 그대로 조회한다.
    #[test]
    fn clones_share_source_frame_no_extra_texture() {
        let root = std::env::temp_dir().join(format!("asm-cur-clone-{}", std::process::id()));
        let run = fixture_run(&root);
        let (rm, fm) = load_pair(&run);
        let mut doc = CurationDoc::default();
        doc.run_revision = Some(run_revision(&run));
        let mut e = StateEntry::default();
        e.selected = vec![0, 1, 4];
        e.order = vec![0, 1, 4, 2, 3];
        e.clones.insert("4".into(), 1);
        let mut t = Transform::identity();
        t.dx = 8.0;
        e.transforms.insert("4".into(), t);
        doc.states.insert("idle".into(), e);
        save(&run, &rm, &fm, doc).unwrap();
        let (doc, _) = load_report(&run, &rm, &fm).unwrap();
        let entry = doc.as_ref().unwrap().states.get("idle").unwrap();
        assert_eq!(source_frame_index(entry, 4, 4), 1, "복제 4의 파일 원본은 1");
        assert_eq!(source_frame_index(entry, 4, 0), 0);
        let plan = state_plan(doc.as_ref(), &fm, "idle");
        assert_eq!(plan.instances, vec![0, 1, 4]);
        assert!(plan.transforms.contains_key("4"), "변형은 인스턴스 인덱스 소유");
        assert!(!plan.transforms.contains_key("1"));
        std::fs::remove_dir_all(&root).ok();
    }

    /// 계약 ⑤ — 엔진 소유(frozen)는 뷰 payload에 없어도 이월된다.
    #[test]
    fn frozen_engine_field_is_carried_over() {
        let root = std::env::temp_dir().join(format!("asm-cur-frozen-{}", std::process::id()));
        let run = fixture_run(&root);
        let (rm, fm) = load_pair(&run);
        let rev = run_revision(&run);
        let mut first = doc_with_selection(Some(&rev));
        first.states.get_mut("idle").unwrap().frozen =
            Some(serde_json::json!({"locked": true}));
        save(&run, &rm, &fm, first).unwrap();
        // 두 번째 저장 — 뷰는 frozen을 모른다(payload에 없다).
        let second = doc_with_selection(Some(&rev));
        save(&run, &rm, &fm, second).unwrap();
        let text = std::fs::read_to_string(run.join(CURATION_FILENAME)).unwrap();
        assert!(
            text.contains("\"locked\""),
            "엔진 소유 frozen이 클라 저장으로 사라졌다 — 이월 계약 위반"
        );
        std::fs::remove_dir_all(&root).ok();
    }

    /// 계약 ⑮ — 범위 밖 변형은 클램프 없이 loud reject다.
    #[test]
    fn out_of_range_transform_is_loudly_rejected() {
        let root = std::env::temp_dir().join(format!("asm-cur-rej-{}", std::process::id()));
        let run = fixture_run(&root);
        let (rm, fm) = load_pair(&run);
        let mut doc = doc_with_selection(Some(&run_revision(&run)));
        let mut t = Transform::identity();
        t.scale = 0.0;
        doc.states.get_mut("idle").unwrap().transforms.insert("0".into(), t);
        let err = save(&run, &rm, &fm, doc).unwrap_err();
        assert_eq!(err.code, "rejected");
        assert!(!run.join(CURATION_FILENAME).is_file(), "거부된 저장이 파일을 남기면 안 된다");
        std::fs::remove_dir_all(&root).ok();
    }

    // ── AC#2: 세대 지문 2층 + 409 ───────────────────────────────────

    /// AC#2 — 재추출(같은 원료, 프레임 재작성) 후에도 선택이 유지된다:
    /// fast-path는 깨지지만 행 접두 구제가 해당 행을 살린다.
    #[test]
    fn reextract_same_inputs_keeps_selections() {
        let root = std::env::temp_dir().join(format!("asm-cur-re-{}", std::process::id()));
        let run = fixture_run(&root);
        let (rm, fm) = load_pair(&run);
        let rev_before = run_revision(&run);
        save(&run, &rm, &fm, doc_with_selection(Some(&rev_before))).unwrap();
        // 재추출 — 프레임을 다시 쓴다(mtime·내용 변화 → run_revision 변화).
        std::thread::sleep(std::time::Duration::from_millis(20));
        for i in 0..4u32 {
            write_png(
                &run.join(format!("frames/idle/frame-{i}.png")),
                64,
                64,
                [220, 40, 40 + i as u8, 255],
            );
            write_png(
                &run.join(format!("frames/walk/frame-{i}.png")),
                64,
                64,
                [40, 40, 220 + i as u8, 255],
            );
        }
        let rev_after = run_revision(&run);
        assert_ne!(rev_before, rev_after, "재추출이 run_revision을 바꾸지 않았다");
        let (doc, report) = load_report(&run, &rm, &fm).unwrap();
        assert!(
            report.dropped.is_empty(),
            "같은 원료의 재추출은 행을 드롭하면 안 된다: {:?}",
            report.dropped
        );
        let doc = doc.unwrap();
        assert_eq!(doc.states["idle"].selected, vec![2, 0], "재추출 후 선택 생존");
        // 재저장도 정상 — 에코는 현재 세대로.
        save(&run, &rm, &fm, doc_with_selection(Some(&rev_after))).unwrap();
        std::fs::remove_dir_all(&root).ok();
    }

    /// AC#2 — 원료 리롤은 **그 행만** 드롭하고, 다른 행의 선택은 살아남는다
    /// (한 행 재생성 → 다른 행 선택 생존 — 2층의 존재 이유).
    #[test]
    fn rerolled_input_drops_only_that_row() {
        let root = std::env::temp_dir().join(format!("asm-cur-rr-{}", std::process::id()));
        let run = fixture_run(&root);
        let (rm, fm) = load_pair(&run);
        let rev = run_revision(&run);
        save(&run, &rm, &fm, doc_with_selection(Some(&rev))).unwrap();
        // walk 원료만 리롤 + 그 행의 재추출 — 실제 파이프라인 순서다(리롤만으론
        // frames가 불변이라 fast-path가 통과한다; 재추출이 세대를 바꾼다).
        write_png(&run.join("inputs/walk.png"), 256, 256, [1, 2, 3, 255]);
        std::thread::sleep(std::time::Duration::from_millis(20));
        for i in 0..4usize {
            write_png(
                &run.join(format!("frames/walk/frame-{i}.png")),
                64,
                64,
                [50 + i as u8, 60, 70, 255],
            );
        }
        let (doc, report) = load_report(&run, &rm, &fm).unwrap();
        assert_eq!(report.dropped, vec!["walk"], "리롤된 행만 드롭된다");
        let doc = doc.unwrap();
        assert!(doc.states.contains_key("idle"), "다른 행의 선택은 생존");
        assert_eq!(doc.states["idle"].selected, vec![2, 0]);
        assert!(!doc.states.contains_key("walk"));
        // 드롭 판정은 파일 삭제가 아니다 — curation.json에는 walk가 그대로 있다.
        let on_disk = std::fs::read_to_string(run.join(CURATION_FILENAME)).unwrap();
        assert!(on_disk.contains("\"walk\""), "드롭 판정이 파일을 건드렸다");
        std::fs::remove_dir_all(&root).ok();
    }

    /// AC#2 — 409 계약: 낡은(또는 없는) run_revision 에코는 조용한 덮어쓰기가
    /// 아니라 Revision 오류다. 디스크는 바이트 그대로다.
    #[test]
    fn stale_echo_rejected_not_overwritten() {
        let root = std::env::temp_dir().join(format!("asm-cur-409-{}", std::process::id()));
        let run = fixture_run(&root);
        let (rm, fm) = load_pair(&run);
        // 기존 파일을 심는다 — 409 후 불변을 검증할 원문.
        let rev = run_revision(&run);
        save(&run, &rm, &fm, doc_with_selection(Some(&rev))).unwrap();
        let on_disk_before = std::fs::read(run.join(CURATION_FILENAME)).unwrap();
        // 세션이 낡은 세대를 에코하는 상황 — 재추출로 현재 세대가 바뒀다.
        std::thread::sleep(std::time::Duration::from_millis(20));
        write_png(&run.join("frames/idle/frame-0.png"), 64, 64, [9, 9, 9, 255]);
        let stale = doc_with_selection(Some(&rev)); // 낡은 에코
        let err = save(&run, &rm, &fm, stale).unwrap_err();
        assert_eq!(err.code, "revision", "409 계약: code=revision");
        assert!(err.error.contains("reload"), "409 안내는 reload를 말해야 한다");
        // 에코 누락도 같은 운명 — 증명 없는 저장은 없다.
        let echoless = doc_with_selection(None);
        let err = save(&run, &rm, &fm, echoless).unwrap_err();
        assert_eq!(err.code, "revision");
        let on_disk_after = std::fs::read(run.join(CURATION_FILENAME)).unwrap();
        assert_eq!(on_disk_before, on_disk_after, "거부된 저장이 디스크를 덮었다 — 조용한 덮어쓰기");
        std::fs::remove_dir_all(&root).ok();
    }

    /// 계약 ④ — busy(in-flight)와 corrupt(손상)는 구분된 코드다.
    #[test]
    fn busy_and_corrupt_are_distinct_codes() {
        let root = std::env::temp_dir().join(format!("asm-cur-busy-{}", std::process::id()));
        let run = fixture_run(&root);
        let (rm, fm) = load_pair(&run);
        let manager = CurationManager::default();
        assert!(manager.try_begin_op(), "첫 op은 락을 잡는다");
        // 락 보유 중인 저장 — Busy 표준형.
        let rev = run_revision(&run);
        let doc = doc_with_selection(Some(&rev));
        // save() 자체는 락을 모른다(명령 계층이 락한다) — 락 계약을 직접 본다.
        assert!(!manager.try_begin_op(), "in-flight 중 두 번째 op은 거부된다");
        manager.end_op();
        assert!(manager.try_begin_op());
        manager.end_op();
        // corrupt — 손상된 사이드카 로드는 별도 코드다.
        std::fs::write(run.join(CURATION_FILENAME), "{ not json").unwrap();
        let err = load_report(&run, &rm, &fm).unwrap_err();
        assert!(matches!(err, CurationError::Corrupt(_)), "손상은 Corrupt다: {err}");
        let _ = doc; // 계약 자료
        std::fs::remove_dir_all(&root).ok();
    }

    /// 계약 — 잃어버리는 저장(행 소실)은 curation.stale-<hash>.json 백업을
    /// 남긴다. autosave가 관측 가능한 사본 없이 선택을 파괴하지 못한다.
    #[test]
    fn losing_save_writes_stale_backup() {
        let root = std::env::temp_dir().join(format!("asm-cur-bak-{}", std::process::id()));
        let run = fixture_run(&root);
        let (rm, fm) = load_pair(&run);
        let rev = run_revision(&run);
        // 첫 저장 — idle·walk 모두 도장받는다.
        save(&run, &rm, &fm, doc_with_selection(Some(&rev))).unwrap();
        // 다음 저장에서 walk 행이 페이로드에서 사라진다 — 소실이므로 백업이 나야 한다.
        let mut second = CurationDoc::default();
        second.run_revision = Some(run_revision(&run));
        let mut idle = StateEntry::default();
        idle.selected = vec![2, 0];
        second.states.insert("idle".into(), idle);
        let outcome = save(&run, &rm, &fm, second).unwrap();
        let backup = outcome.backup.expect("행 소실 저장에 백업이 없다");
        assert!(backup.starts_with("curation.stale-"));
        assert!(run.join(&backup).is_file());
        let saved = std::fs::read_to_string(run.join(&backup)).unwrap();
        assert!(saved.contains("\"walk\""), "백업에 잃어버린 행이 있어야 한다");
        std::fs::remove_dir_all(&root).ok();
    }

    // ── 앵커 핀 ─────────────────────────────────────────────────────

    /// 계약 ⑭ — 앵커 기본값은 **재생 첫 인스턴스**(0 아님).
    #[test]
    fn anchor_default_is_play_head_not_zero() {
        let root = std::env::temp_dir().join(format!("asm-cur-anch-{}", std::process::id()));
        let run = fixture_run(&root);
        let (rm, fm) = load_pair(&run);
        let rev = run_revision(&run);
        save(&run, &rm, &fm, doc_with_selection(Some(&rev))).unwrap();
        let (doc, _) = load_report(&run, &rm, &fm).unwrap();
        let a = resolve_anchor(&rm, Some(&doc.as_ref().unwrap()), &fm, "idle").unwrap();
        assert_eq!(a.state, "idle");
        assert_eq!(a.index, 2, "기본 앵커는 재생 첫 인스턴스다 — index 0이 아니다");
        assert_eq!(a.source, "default");
        assert!(a.stale.is_none());
        std::fs::remove_dir_all(&root).ok();
    }

    /// 앵커 2계급 — 재생성(broken)과 증명 불가(pending)가 구분된다.
    #[test]
    fn anchor_stale_two_grades() {
        let root = std::env::temp_dir().join(format!("asm-cur-anch2-{}", std::process::id()));
        let run = fixture_run(&root);
        let (rm, fm) = load_pair(&run);
        let rev = run_revision(&run);
        let mut doc = doc_with_selection(Some(&rev));
        doc.anchors.get_or_insert_with(BTreeMap::new).insert(
            "idle".into(),
            AnchorPick {
                state: "idle".into(),
                index: 1,
                revision: Some(vec!["0000000000000000".into()]),
                stale: false,
                stale_reason: None,
                repin: false,
            },
        );
        save(&run, &rm, &fm, doc).unwrap();
        // broken — 원료 재생성으로 행 세대가 바뒀다.
        write_png(&run.join("inputs/idle.png"), 256, 256, [7, 8, 9, 255]);
        let (doc, report) = load_report(&run, &rm, &fm).unwrap();
        let pick = doc.as_ref().unwrap().anchor_pick("idle").unwrap();
        assert!(pick.stale);
        assert_eq!(pick.stale_reason.as_deref(), Some("regenerated"));
        assert!(report.anchors_stale.iter().any(|s| s.direction == "idle"
            && s.reason == "regenerated"));
        // pending — 행이 매니페스트에서 사라져 증명 자체가 불가다.
        let mut fm2 = fm.clone();
        fm2.rows.retain(|r| r.state != "idle");
        let (doc2, report2) = load_report(&run, &rm, &fm2).unwrap();
        let pick2 = doc2.as_ref().unwrap().anchor_pick("idle").unwrap();
        assert_eq!(pick2.stale_reason.as_deref(), Some("unverifiable"));
        assert!(report2.anchors_stale.iter().any(|s| s.reason == "unverifiable"));
        std::fs::remove_dir_all(&root).ok();
    }

    /// 계약 ⑤/⑭ — 낡은 핀의 지문은 이월되고(무관한 편집이 세탁 금지), 푸는
    /// 유일한 길은 명시 repin이다.
    #[test]
    fn repin_is_the_only_way_to_revalidate() {
        let root = std::env::temp_dir().join(format!("asm-cur-repin-{}", std::process::id()));
        let run = fixture_run(&root);
        let (rm, fm) = load_pair(&run);
        let rev = run_revision(&run);
        let mut doc = doc_with_selection(Some(&rev));
        doc.anchors.get_or_insert_with(BTreeMap::new).insert(
            "idle".into(),
            AnchorPick {
                state: "idle".into(),
                index: 1,
                revision: Some(vec!["ffffffffffffffff".into()]),
                stale: true,
                stale_reason: Some("regenerated".into()),
                repin: false,
            },
        );
        save(&run, &rm, &fm, doc).unwrap();
        let on_disk = std::fs::read_to_string(run.join(CURATION_FILENAME)).unwrap();
        let stamped: CurationDoc = serde_json::from_str(&on_disk).unwrap();
        let pick = stamped.anchor_pick("idle").unwrap();
        assert!(
            pick.revision.as_ref().map(|r| r == &vec!["ffffffffffffffff".to_string()]).unwrap_or(false),
            "stale 핀의 지문이 저장에서 세탁됐다 — 이월 계약 위반"
        );
        assert!(!pick.stale, "stale 표식은 파일에 쓰지 않는다 — 게이트가 재판정한다");
        // 명시 repin만이 새 지문을 받는다.
        let mut doc2 = doc_with_selection(Some(&rev));
        doc2.anchors.get_or_insert_with(BTreeMap::new).insert(
            "idle".into(),
            AnchorPick {
                state: "idle".into(),
                index: 1,
                revision: None,
                stale: true,
                stale_reason: None,
                repin: true,
            },
        );
        save(&run, &rm, &fm, doc2).unwrap();
        let on_disk2 = std::fs::read_to_string(run.join(CURATION_FILENAME)).unwrap();
        let stamped2: CurationDoc = serde_json::from_str(&on_disk2).unwrap();
        let pick2 = stamped2.anchor_pick("idle").unwrap();
        let cur = state_revision(&run, &rm, &fm, "idle").unwrap();
        assert_eq!(pick2.revision.as_ref(), Some(&cur), "repin이 현재 세대로 재도장했다");
        std::fs::remove_dir_all(&root).ok();
    }

    /// 행렬 단일 소스 — 골든 벡터. **src/state/geometry.ts의 GOLDEN_VECTORS와
    /// 같은 수치여야 한다** (프리뷰·굽기 갈림 방지 — 카드 노트 ⑥). cos(90°)는
    /// 1e-16급 오차라 ε=1e-9 비교 — 화면에서 무의미한 자릿수다.
    #[test]
    fn transform_matrix_golden_vectors_match_ts_mirror() {
        fn close4(a: (f64, f64, f64, f64), b: (f64, f64, f64, f64)) {
            let eps = 1e-9;
            assert!(
                (a.0 - b.0).abs() < eps
                    && (a.1 - b.1).abs() < eps
                    && (a.2 - b.2).abs() < eps
                    && (a.3 - b.3).abs() < eps,
                "golden vector mismatch: {a:?} vs {b:?}"
            );
        }
        let mut t = Transform::identity();
        close4(transform_matrix(&t), (1.0, 0.0, 0.0, 1.0));
        t.rotate = 90.0;
        close4(transform_matrix(&t), (0.0, 1.0, -1.0, 0.0));
        t.rotate = 0.0;
        t.scale = 2.0;
        close4(transform_matrix(&t), (2.0, 0.0, 0.0, 2.0));
        t.shx = 0.5;
        close4(transform_matrix(&t), (2.0, 1.0, 0.0, 2.0));
        t.shx = 0.0;
        t.flip_x = 1;
        close4(transform_matrix(&t), (-2.0, 0.0, 0.0, 2.0));
    }

    /// 표준 픽스처로 런 매니페스트가 kind를 검증한다 — 무음 폴백 금지.
    #[test]
    fn run_manifest_kind_is_validated() {
        let root = std::env::temp_dir().join(format!("asm-cur-kind-{}", std::process::id()));
        let run = fixture_run(&root);
        let bad = serde_json::json!({"version": 1, "kind": "other", "cell": {"width": 1, "height": 1}, "states": []});
        std::fs::write(run.join(RUN_MANIFEST_FILENAME), bad.to_string()).unwrap();
        let err = load_run(&run).unwrap_err();
        assert!(matches!(err, CurationError::InvalidRun(_)));
        std::fs::remove_dir_all(&root).ok();
    }

    /// 계약 ⑤ — 뷰가 모르는 저장(anchors=None)은 기존 지정을 이월한다.
    /// Some(빈 맵)은 명시 해제라 지운다 — None과 빈 맵은 다른 뜻이다.
    #[test]
    fn anchors_none_carries_but_empty_map_clears() {
        let root = std::env::temp_dir().join(format!("asm-cur-anc-{}", std::process::id()));
        let run = fixture_run(&root);
        let (rm, fm) = load_pair(&run);
        let rev = run_revision(&run);
        let mut first = doc_with_selection(Some(&rev));
        let map = first.anchors.get_or_insert_with(BTreeMap::new);
        map.insert(
            "idle".into(),
            AnchorPick {
                state: "idle".into(),
                index: 1,
                revision: None,
                stale: false,
                stale_reason: None,
                repin: false,
            },
        );
        save(&run, &rm, &fm, first).unwrap();
        // None payload — 지정을 모르는 writer다. 이월돼야 한다.
        let mut none_payload = doc_with_selection(Some(&rev));
        none_payload.anchors = None;
        save(&run, &rm, &fm, none_payload).unwrap();
        let on_disk: CurationDoc =
            serde_json::from_str(&std::fs::read_to_string(run.join(CURATION_FILENAME)).unwrap())
                .unwrap();
        assert!(
            on_disk.anchor_pick("idle").is_some(),
            "anchors=None 저장이 기존 지정을 지웠다 — 이월 계약 위반"
        );
        // Some(빈 맵) payload — 해제 의도다. 지워야 한다.
        let mut clear_payload = doc_with_selection(Some(&rev));
        clear_payload.anchors = Some(BTreeMap::new());
        save(&run, &rm, &fm, clear_payload).unwrap();
        let on_disk2: CurationDoc =
            serde_json::from_str(&std::fs::read_to_string(run.join(CURATION_FILENAME)).unwrap())
                .unwrap();
        assert!(
            on_disk2.anchor_pick("idle").is_none(),
            "Some(빈 맵)은 해제 의도다 — 지정이 남아 있으면 안 된다"
        );
        std::fs::remove_dir_all(&root).ok();
    }
}
