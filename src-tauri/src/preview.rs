//! 미리보기 — image_preview·save_result (설계 §6·§11, 카드 2026-12-12).
//!
//! 경로 문자열만 보이던 곳에 실제 그림이 보이게 하는 두 명령의 본체. 명령 래퍼는
//! lib.rs가 담당하고 이 모듈은 순수 로직(디렉터리 주입 — 테스트가 전역 상태 없이
//! 돈다, t5의 `_in` 계열과 동일 관습)을 담당한다.
//!
//! ## image_preview 계약
//! - **형식 화이트리스트는 확장자가 아니라 내용으로 판정한다** — with_guessed_format
//!   이 감지한 실제 형식이 png·jpg·webp일 때만 연다. .png로 위장한 텍스트·gif는
//!   사람 말 오류로 거절된다.
//! - 긴 변을 `max_edge`(기본 512, 상한 4096) 이하로 축소한 PNG data_url +
//!   width·height를 돌려준다. **축소 전용** — 원본이 더 작으면 절대 확대하지 않는다.
//! - 디코드 메모리 상한(image `Limits`) — 압축 폭탄(수백 MB로 부풀던 이미지)이
//!   UI를 느리게 하지 못하게 한다.
//! - **읽기 전용** — 디스크에 아무것도 쓰지 않으므로 InputGuard(입력 지문·출력
//!   겹침 검사, recovery.rs)가 적용될 자리가 없다.
//!
//! ## save_result 계약
//! - `data:image/png;base64,` 접두 검증·제거 → base64 디코드 → PNG 시그니처 확인 →
//!   `<app_data_dir>/작업/<kind>/<label>-<시각>.png` 저장 → `{path}` 반환.
//! - **같은 이름 절대 미덮어쓰기** — `create_new(true)` 원자 기록으로 존재 검사와
//!   기록 사이의 경쟁에서도 덮어쓰기가 구조적으로 못 일어난다. 겹치면 밀리초
//!   시각 뒤에 연번(`-1`, `-2`, … 상한 999)을 붙인다.
//! - kind 화이트리스트(경로 탈출 방지 — kind가 경로 컴포넌트가 되므로 목록 밖은
//!   loud reject), label 살균(파일명 안전 문자만 — 나머지 `_` 치환, 길이 상한).
//! - 입력이 파일이 아니라 메모리 data URL이고 출력 루트가 앱 데이터 폴더로
//!   강제되므로 사용자 입력 파일과 겹칠(정션 착지 포함) 경로가 없다 — InputGuard
//!   계약(recovery.rs)은 이 명령에 해당 없다. 다른 로컬 입력을 읽는 변형이 오면
//!   그때 InputGuard를 붙인다(t4/t5/adopt가 하는 방식).
//!
//! [경계] 생성 파이프라인·게이트·기존 명령 시그니처 불변. capabilities·
//! tauri.conf 권한 추가 없음 — 파일 자산 프로토콜·fs 플러그인을 쓰지 않는다
//! (설계 §6 "보는 것이 쓰이는 것이다").

use base64::Engine;
use std::path::Path;

/// 긴 변 기본값 — 설계 §6 "긴 변 기본 512px".
pub(crate) const DEFAULT_MAX_EDGE: u32 = 512;
/// 긴 변 상한 — 이 이상 요청은 클램프하지 않고 loud reject (기존 셀 크기 계약과 동일).
/// 4096 = HD 방향 시트(1024×4096, 카드 '방향 4장 고해상도' 2026-12-12)의 긴 변.
/// 승인본 미리보기는 뷰포트 재생·Unity 내보내기의 **자르기 소스**라 시트 원본
/// 해상도 그대로 로드돼야 한다 — 축소되면 frameRect 좌표가 어긋난다.
pub(crate) const MAX_EDGE_CAP: u32 = 4096;
/// save_result가 받는 종류 화이트리스트 — kind로 경로를 조립하므로 목록 밖은
/// 전부 거절한다 (`..`·절대경로·임의 하위폴더가 경로 조립에 못 들어간다).
pub(crate) const RESULT_KINDS: [&str; 7] = [
    "character_master",
    "character_directions",
    "character_walk",
    "icon",
    "tileset",
    "texture",
    "vfx",
];
/// label 길이 상한(문자 수) — 파일명·화면 폭 폭주 방지.
pub(crate) const LABEL_MAX_CHARS: usize = 64;
/// 디코드 메모리 상한 — 디코더가 할당할 수 있는 총 바이트. 128MB면 ~12500² RGBA
/// 수준까지 허용한다(생성 원본 1024~2048px 대비 충분히 넉넉, 폭탄은 걸린다).
const DECODE_MAX_ALLOC: u64 = 128 * 1024 * 1024;
/// 디코드 한 변 상한 — 비정상 종횡비(1px × 10억px류) 방어.
const DECODE_MAX_DIM: u32 = 16384;
/// 연번 상한 — 같은 밀리초에 1000번 저장은 비정상 사용이다 (무한 루프 방어).
const SEQ_MAX: u32 = 999;

/// image_preview 본체 — lib.rs 명령 래퍼가 소비한다.
pub fn image_preview_data(path: &str, max_edge: Option<u32>) -> Result<serde_json::Value, String> {
    let path = path.trim();
    if path.is_empty() {
        return Err("미리볼 파일 경로가 비어 있다 — 파일을 먼저 고르시오".into());
    }
    let max_edge = max_edge.unwrap_or(DEFAULT_MAX_EDGE);
    if max_edge == 0 || max_edge > MAX_EDGE_CAP {
        return Err(format!(
            "max_edge {max_edge}는 범위 밖이다 — 1~{MAX_EDGE_CAP} (loud reject, 클램프 금지)"
        ));
    }
    let p = Path::new(path);
    if !p.is_file() {
        return Err(format!("파일이 없다: {path} — 경로를 확인하시오"));
    }
    let mut opened = image::ImageReader::open(p)
        .map_err(|e| format!("이 파일을 열 수 없다: {path} — {e}"))?
        .with_guessed_format()
        .map_err(|e| format!("이 파일을 열 수 없다: {path} — {e}"))?;
    // 형식 화이트리스트 — 내용으로 판정 (확장자 위장은 여기서 걸린다).
    let detected = opened.format();
    match detected {
        Some(image::ImageFormat::Png | image::ImageFormat::Jpeg | image::ImageFormat::WebP) => {}
        other => {
            let seen = other
                .map(|f| format!("{f:?}"))
                .unwrap_or_else(|| "알 수 없음".to_string());
            return Err(format!(
                "이 파일을 열 수 없다: {path} — png·jpg·webp만 미리보기를 지원한다 (감지된 형식: {seen})"
            ));
        }
    }
    // 디코드 메모리 상한 — Limits는 non_exhaustive라 구조식 생성이 못 되고
    // default 뒤 필드 변경으로 건다. `limits()`는 유닛 반환 — 문장 호출.
    let mut limits = image::Limits::default();
    limits.max_image_width = Some(DECODE_MAX_DIM);
    limits.max_image_height = Some(DECODE_MAX_DIM);
    limits.max_alloc = Some(DECODE_MAX_ALLOC);
    opened.limits(limits); // 유닛 반환 — 문장 호출 (&mut self)
    let img = opened.decode().map_err(|e| {
        format!("이 파일을 열 수 없다: {path} — 이미지가 아니거나 손상됐다 ({e})")
    })?;
    // 축소 전용 — 긴 변만 max_edge 이하로. 더 작은 원본은 그대로(확대 금지).
    let out = if img.width().max(img.height()) > max_edge {
        img.resize(max_edge, max_edge, image::imageops::FilterType::Lanczos3)
    } else {
        img
    };
    let (w, h) = (out.width(), out.height());
    let mut png: Vec<u8> = Vec::new();
    out.write_to(&mut std::io::Cursor::new(&mut png), image::ImageFormat::Png)
        .map_err(|e| format!("미리보기 PNG 인코딩 실패: {e}"))?;
    Ok(serde_json::json!({
        "data_url": format!(
            "data:image/png;base64,{}",
            base64::engine::general_purpose::STANDARD.encode(&png)
        ),
        "width": w,
        "height": h,
    }))
}

/// label 살균 — 파일명 안전 문자만 남긴다. 허용: ASCII 영숫자·한글 완성형
/// (U+AC00–U+D7A3)·`-`·`_`·`.`. 나머지(경로 분리자·제어문자·따옴표 포함)는 전부
/// `_` 치환 — label로는 절대 경로 탈출이 못 한다. 길이 상한 64자(초과 절단),
/// 끝의 점·공백은 제거(Windows가 무시·문제를 일으키는 트레일링). 살균 뒤 빈
/// label은 "result" 폴백.
pub(crate) fn sanitize_label(label: &str) -> String {
    let mut out: String = label
        .trim()
        .chars()
        .take(LABEL_MAX_CHARS)
        .map(|c| {
            let safe = c.is_ascii_alphanumeric()
                || matches!(c, '-' | '_' | '.')
                || ('\u{AC00}'..='\u{D7A3}').contains(&c);
            if safe { c } else { '_' }
        })
        .collect();
    while out.ends_with('.') || out.ends_with(' ') {
        out.pop();
    }
    if out.is_empty() {
        out = "result".to_string();
    }
    out
}

/// save_result 본체 — 루트를 주입받는다(테스트 격리·app_data_dir 통일 계약).
/// lib.rs 명령 래퍼가 `kenney_indexer::app_data_dir()`을 넣는다.
pub fn save_result_into(
    root: &Path,
    data_url: &str,
    kind: &str,
    label: &str,
) -> Result<serde_json::Value, String> {
    let kind = kind.trim();
    if !RESULT_KINDS.contains(&kind) {
        return Err(format!(
            "모르는 결과 종류 '{kind}' — {} 중 하나다 (loud reject)",
            RESULT_KINDS.join("|")
        ));
    }
    const PNG_PREFIX: &str = "data:image/png;base64,";
    let body = data_url
        .trim()
        .strip_prefix(PNG_PREFIX)
        .ok_or_else(|| {
            format!(
                "결과는 {PNG_PREFIX} 형태의 data URL이어야 한다 — 접두가 다른 입력은 저장하지 않는다 (loud reject)"
            )
        })?;
    if body.is_empty() {
        return Err("data URL 본문이 비어 있다 — 저장할 PNG가 없다".into());
    }
    let bytes = base64::engine::general_purpose::STANDARD
        .decode(body.as_bytes())
        .map_err(|e| format!("PNG base64 디코딩 실패: {e}"))?;
    // PNG 시그니처 확인 — 접두는 png인데 본문이 다른 형식인 위장 입력 차단.
    if !bytes.starts_with(&[0x89, b'P', b'N', b'G', 0x0D, 0x0A, 0x1A, 0x0A]) {
        return Err(
            "본문이 PNG가 아니다 — data:image/png 접두와 실제 내용이 일치해야 한다 (loud reject)"
                .into(),
        );
    }
    let label = sanitize_label(label);
    let dir = root.join("작업").join(kind);
    std::fs::create_dir_all(&dir)
        .map_err(|e| format!("작업 폴더 생성 실패 {}: {e}", dir.display()))?;
    let millis = std::time::SystemTime::now()
        .duration_since(std::time::UNIX_EPOCH)
        .map(|d| d.as_millis())
        .unwrap_or(0);
    // 원자 기록 — create_new(true)는 이미 있으면 AlreadyExists로 실패하므로
    // 존재 검사→기록 사이 경쟁에서도 덮어쓰기가 구조적으로 못 일어난다.
    let mut seq = 0u32;
    loop {
        let candidate = if seq == 0 {
            dir.join(format!("{label}-{millis}.png"))
        } else {
            dir.join(format!("{label}-{millis}-{seq}.png"))
        };
        let mut file = match std::fs::OpenOptions::new()
            .write(true)
            .create_new(true)
            .open(&candidate)
        {
            Ok(f) => f,
            Err(e) if e.kind() == std::io::ErrorKind::AlreadyExists => {
                seq += 1;
                if seq > SEQ_MAX {
                    return Err(format!(
                        "저장 연번 상한({SEQ_MAX}) 초과 — 같은 이름이 {SEQ_MAX}개는 비정상이다: {label}"
                    ));
                }
                continue;
            }
            Err(e) => return Err(format!("PNG 저장 실패 {}: {e}", candidate.display())),
        };
        use std::io::Write;
        file.write_all(&bytes)
            .map_err(|e| format!("PNG 저장 실패 {}: {e}", candidate.display()))?;
        return Ok(serde_json::json!({
            "path": candidate.display().to_string(),
        }));
    }
}

// ── 승인본 PNG 봉투 ('승인본 PNG 봉투 — parameters 청크 기록' 카드) ─────────────
//
// 보존 정책(승인본만 파일)이 적용된 뒤 승인본은 '다운로드만으로 완전 복원'이
// 가능해야 한다(조사: docs/reference/research/2026-12-14-oss-generation-frontend
// -survey.md — InvokeAI·A1111 은 생성 설정을 PNG 텍스트 청크에 심는다).
//
// 계약:
// - 청크 2개를 iTXt(UTF-8)로 기록한다 — tEXt 는 latin-1 이라 한글 설명문을 못
//   넣는다(카드 Notes). 키워드는 A1111 호환('parameters')과 내부('assetsmith').
// - 픽셀 보존: image 크레이트로 디코드→RGBA→png 크레이트 재인코딩(시각 동일,
//   압축 파라미터만 다를 수 있다 — 픽셀은 동일).
// - 저장 계약(경로·파일명·create_new 원자 기록) 불변 — 기록 뒤 같은 경로에 청크
//   추가분만 덮어쓴다. meta 가 없으면 청크 없이 기존 계약 그대로(옛 호출부 호환).
/// A1111 호환 infotext 한 줄 — prompt → Negative prompt → Seed·Size·Clip·Reference.
fn parameters_infotext(meta_json: &str, w: u32, h: u32) -> String {
    let meta: serde_json::Value =
        serde_json::from_str(meta_json).unwrap_or(serde_json::Value::Null);
    // 값 추출 — 문자열은 그대로, 숫자(seed 등)는 JSON 표기 그대로(to_string).
    let get = |k: &str| match meta.get(k) {
        Some(serde_json::Value::String(s)) => s.clone(),
        Some(other) if !other.is_null() => other.to_string(),
        _ => String::new(),
    };
    let mut lines = vec![get("prompt")];
    let negative = get("negative");
    if !negative.is_empty() {
        lines.push(format!("Negative prompt: {negative}"));
    }
    lines.push(format!(
        "Seed: {}, Size: {}x{}, Clip: {}, Reference: {}",
        get("seed"),
        w,
        h,
        get("clip"),
        get("referencePath"),
    ));
    lines.join("\n")
}

/// 승인본 PNG 에 iTXt 청크 2개('parameters'·'assetsmith')를 얹어 되돌린다.
/// 순수 변환 — 파일 읽기·쓰기는 호출부(save_result 래퍼)가 담당한다.
pub fn write_approval_png_chunks(
    png_bytes: &[u8],
    meta_json: &str,
) -> Result<Vec<u8>, String> {
    use png::Encoder;
    let img = image::load_from_memory(png_bytes)
        .map_err(|e| format!("승인본 PNG 디코딩 실패: {e}"))?;
    let rgba = img.to_rgba8();
    let (w, h) = (rgba.width(), rgba.height());
    let parameters_line = parameters_infotext(meta_json, w, h);
    let mut out = Vec::new();
    {
        // 싱크를 참조로 받는다 — finish() 는 () 를 돌려주지만 커서 뒤의 out 에
        // 완성된 PNG 가 남는다(png 0.18 Writer 는 into_inner 가 없다).
        let mut encoder = Encoder::new(std::io::Cursor::new(&mut out), w, h);
        encoder.set_color(png::ColorType::Rgba);
        encoder.set_depth(png::BitDepth::Eight);
        // iTXt(UTF-8) — 한글 프롬프트 안전 (tEXt latin-1 한계 회피, 카드 Notes).
        encoder
            .add_itxt_chunk("parameters".to_string(), parameters_line)
            .map_err(|e| format!("parameters 청크 기록 실패: {e}"))?;
        encoder
            .add_itxt_chunk("assetsmith".to_string(), meta_json.to_string())
            .map_err(|e| format!("assetsmith 청크 기록 실패: {e}"))?;
        let mut writer = encoder
            .write_header()
            .map_err(|e| format!("PNG 헤더 기록 실패: {e}"))?;
        writer
            .write_image_data(&rgba)
            .map_err(|e| format!("PNG 데이터 기록 실패: {e}"))?;
        writer.finish().map_err(|e| format!("PNG 마무리 실패: {e}"))?;
    }
    Ok(out)
}

/// save_result + 승인 봉투 — 기존 저장 계약(경로·파일명·create_new 원자 기록)
/// 불변, 승인 저장(마지막 단계)에서만 meta_json 을 받아 iTXt 청크를 얹는다.
pub fn save_result_with_meta_into(
    root: &Path,
    data_url: &str,
    kind: &str,
    label: &str,
    meta_json: Option<&str>,
) -> Result<serde_json::Value, String> {
    let r = save_result_into(root, data_url, kind, label)?;
    if let Some(meta) = meta_json {
        let path = r["path"]
            .as_str()
            .ok_or("저장 경로가 없다 (No Silent Fallback)")?;
        let bytes = std::fs::read(path).map_err(|e| format!("승인본 읽기 실패: {e}"))?;
        let with_chunks = write_approval_png_chunks(&bytes, meta)?;
        std::fs::write(path, &with_chunks)
            .map_err(|e| format!("승인본 청크 기록 실패: {e}"))?;
    }
    Ok(r)
}
// ── 보존함 목록 ('보존함 목록 — 저장 그림 열거 invoke' 카드) ──────────────────
//
// 보존 정책(2026-12-14 — '생성 후보 저장 중단' 카드)이 적용된 뒤 작업 폴더에는
// **승인본만** 남는다. 보존함 = 승인 이력 브라우저의 뒷단: 작업/<kind>/ 폴더의
// 저장 그림을 기본 메타(경로·종류·라벨·수정 시각·크기)와 함께 최신순으로 열거한다.
// (조사 근거: docs/reference/research/2026-12-14-oss-generation-frontend-survey.md
// — A1111 의 파일 우선 인덱스 패턴. 사이드카 계약이 이미 있어 파일 열거+기본 메타
// 가 충분하다 — DB 행은 만들지 않는다.)
//
// 계약:
// - 루트는 주입(app_data_dir — preview 모듈 관습), **존재하지 않는 폴더·빈 결과는
//   오류가 아니라 빈 목록**(AC #2 — 부재는 상태다).
// - kind 는 save_result 의 RESULT_KINDS 화이트리스트만 훑는다(kind 로 경로를
//   조립하므로 목록 밖 폴더는 열거 대상이 아니다 — 경로 탈출 방지와 같은 근거).
// - 파일은 .png 만(저장 계약이 만드는 유일한 확장자), mtime 최신순, 상한 후
//   절단(최신 우선).
// - 라벨은 파일명 접두어만: 저장 이름 규약(`<label>-<밀리초>[-연번]`)의 꼬리
//   숫자 런을 벗기고 남는 접두어. 문자열 연산만 — 한글 라벨(작업\character_master
//   \기본-*.png)도 유니코드 안전(카드 지시서).
// - 기존 저장 계약(save_result 경로·이름 규칙)·이미지 변환 invoke 불변 — 읽기만
//   추가된다. 기존 파일(과거 생성 후보 포함)은 삭제하지 않는다(사용자 데이터).

/// 열거 상한 — 카드 예시값(500). 초과 시 mtime 최신 우선으로 절단한다.
pub(crate) const LIST_SAVED_CAP: usize = 500;

/// 보존함 항목 — 저장 그림 한 장의 기본 메타.
#[derive(serde::Serialize, Debug, PartialEq)]
pub struct SavedImageEntry {
    pub path: String,
    /// 폴더명 = save_result kind(character_master·character_walk·icon…).
    pub kind: String,
    /// 파일명 접두어(저장 이름 규약의 시각·연번 꼬리 제거).
    pub label: String,
    /// 수정 시각 — 유닛스 밀리초(메타를 못 읽으면 0).
    pub mtime_ms: u128,
    /// 파일 크기(바이트).
    pub size: u64,
}

/// 파일명 접두어 — 저장 이름 규약(`<label>-<밀리초>[-연번]`)의 꼬리 숫자 런을
/// 벗긴 접두어. 숫자 런이 없는 이름(수동 복사본 등)은 스템 전체가 라벨이다.
fn label_prefix(stem: &str) -> String {
    // 저장 이름 규약의 꼬리는 최대 두 런이다: [-연번][-밀리초] — 뒤에서부터
    // 숫자 런→'-' 를 두 번 벗기면 접두어(라벨)가 남는다. 라벨 안의 하이픈은
    // 남는다(꼬리가 아니라 접두어의 일부).
    let mut cur = stem.to_string();
    for _ in 0..2 {
        let stripped = cur.trim_end_matches(|c: char| c.is_ascii_digit());
        let stripped = stripped.strip_suffix('-').unwrap_or(stripped);
        if stripped.is_empty() || stripped == cur {
            break;
        }
        cur = stripped.to_string();
    }
    if cur.is_empty() {
        stem.to_string()
    } else {
        cur
    }
}

fn entry_mtime_ms(path: &Path) -> u128 {
    path.metadata()
        .and_then(|m| m.modified())
        .ok()
        .and_then(|t| t.duration_since(std::time::UNIX_EPOCH).ok())
        .map(|d| d.as_millis())
        .unwrap_or(0)
}

/// 작업 폴더의 저장 그림 열거 본체 — lib.rs 명령 래퍼가 소비한다(디렉터리 주입 —
/// preview 모듈 관습). kind 폴더 순서는 RESULT_KINDS 순, 파일은 mtime 최신순 정렬
/// 후 limit 으로 절단한다(최신 우선 — AC #1).
pub fn list_saved_images_into(root: &Path, limit: usize) -> Result<Vec<SavedImageEntry>, String> {
    let work = root.join("작업");
    let mut collected: Vec<SavedImageEntry> = Vec::new();
    for kind in RESULT_KINDS {
        let dir = work.join(kind);
        let read = match std::fs::read_dir(&dir) {
            Ok(read) => read,
            // 부재·읽기 실패 폴더는 건너뛴다 — 부재는 상태다, 오류가 아니다(AC #2).
            Err(_) => continue,
        };
        for entry in read.flatten() {
            let path = entry.path();
            let ok_ext = path
                .extension()
                .and_then(|e| e.to_str())
                .is_some_and(|e| e.eq_ignore_ascii_case("png"));
            if !ok_ext || !path.is_file() {
                continue;
            }
            let meta = match path.metadata() {
                Ok(m) => m,
                Err(_) => continue,
            };
            let stem = path
                .file_stem()
                .map(|s| s.to_string_lossy().to_string())
                .unwrap_or_default();
            collected.push(SavedImageEntry {
                path: path.display().to_string(),
                kind: (*kind).to_string(),
                label: label_prefix(&stem),
                mtime_ms: entry_mtime_ms(&path),
                size: meta.len(),
            });
        }
    }
    // mtime 최신순 — 같은 밀리초면 경로 역순으로 재현 가능한 순서를 유지한다.
    collected.sort_by(|a, b| b.mtime_ms.cmp(&a.mtime_ms).then(b.path.cmp(&a.path)));
    collected.truncate(limit);
    Ok(collected)
}

/// save_unity_deliverable 본체 — Unity 납품 3종(시트·meta·manifest)을 한 묶음으로
/// 기록한다 (재작업 5건: 시트 PNG만 따로 저장하고 meta·manifest를 버리던 흐름을
/// 대체한다 — Unity 에서 시트 자르기·PPU·피벗이 든 .meta가 핵심 납품물이다).
///
/// - **실제 기록은 기존 [crate::unity_meta::write_deliverable] 재사용** — 새 기록
///   로직은 두지 않는다. write_deliverable 이 `<base>/curated/` 아래 sheet.png·
///   sheet.png.meta·manifest.json 세 파일을 쓰는 계약을 그대로 얻는다(파생 캐시
///   `cache/` 밑으로의 납품 거절도 포함). `layout` 은 이미 조립된 문자열의
///   통과(pass-through) 자리라 최소값을 채운다 — 기록에 쓰이지 않는다.
/// - base: `target_dir`가 빈 문자열·공백이 아니면 `<target_dir>/<label>`, 그 외에는
///   save_result_into 의 이름 규칙(`<root>/작업/<kind>/<label>-<밀리초>`).
/// - 검증은 save_result_into 와 같은 수준: kind 화이트리스트·PNG base64 디코딩
///   (data URL 접두는 있어도 없어도 받는다 — unity_generate_deliverable 결과는
///   접두 없는 본문)·PNG 시그니처(내용 판정)·빈 입력 loud reject.
/// - label 은 폴더명으로 쓰이므로 sanitize_label 로 살균한다 — `\ / : * ? " < > |`
///   등 파일명에 못 쓰는 문자는 전부 `_`.
pub fn save_unity_deliverable_into(
    root: &Path,
    target_dir: Option<&str>,
    kind: &str,
    label: &str,
    sheet_png_base64: &str,
    sheet_meta_yaml: &str,
    manifest_json: &str,
) -> Result<serde_json::Value, String> {
    let kind = kind.trim();
    if !RESULT_KINDS.contains(&kind) {
        return Err(format!(
            "모르는 결과 종류 '{kind}' — {} 중 하나다 (loud reject)",
            RESULT_KINDS.join("|")
        ));
    }
    const PNG_PREFIX: &str = "data:image/png;base64,";
    let body = sheet_png_base64.trim();
    let body = body.strip_prefix(PNG_PREFIX).unwrap_or(body);
    if body.is_empty() {
        return Err("시트 PNG 본문이 비어 있다 — 저장할 납품물이 없다 (loud reject)".into());
    }
    let bytes = base64::engine::general_purpose::STANDARD
        .decode(body.as_bytes())
        .map_err(|e| format!("시트 PNG base64 디코딩 실패: {e}"))?;
    // PNG 시그니처 확인 — 접두·확장자가 아니라 내용으로 판정 (save_result_into 동일).
    if !bytes.starts_with(&[0x89, b'P', b'N', b'G', 0x0D, 0x0A, 0x1A, 0x0A]) {
        return Err(
            "본문이 PNG가 아니다 — 시트는 실제 PNG 내용이어야 한다 (loud reject)".into(),
        );
    }
    if sheet_meta_yaml.trim().is_empty() || manifest_json.trim().is_empty() {
        return Err("meta·manifest가 비어 있다 — 납품 3종은 한 묶음이어야 한다 (loud reject)".into());
    }
    let label = sanitize_label(label);
    let base = match target_dir.map(str::trim).filter(|s| !s.is_empty()) {
        Some(dir) => {
            // 출력 폴더는 절대 경로만 — 상대 경로는 프로세스 작업 폴더 기준으로 풀려
            // 엉뚱한 곳(소스 트리 등)에 납품 폴더를 만든다. 폴더 대화상자는 절대 경로를
            // 돌려주므로 막히는 입력은 직접 쓴 상대 경로뿐이다.
            let dir_path = Path::new(dir);
            if !dir_path.is_absolute() {
                return Err(format!(
                    "출력 폴더는 절대 경로여야 한다 — '{dir}' 는 상대 경로다"
                ));
            }
            dir_path.join(&label)
        }
        None => {
            let dir = root.join("작업").join(kind);
            std::fs::create_dir_all(&dir)
                .map_err(|e| format!("작업 폴더 생성 실패 {}: {e}", dir.display()))?;
            let millis = std::time::SystemTime::now()
                .duration_since(std::time::UNIX_EPOCH)
                .map(|d| d.as_millis())
                .unwrap_or(0);
            dir.join(format!("{label}-{millis}"))
        }
    };
    let deliverable = crate::unity_meta::UnityDeliverable {
        sheet_png: bytes,
        sheet_meta_yaml: sheet_meta_yaml.to_string(),
        manifest_json: manifest_json.to_string(),
        layout: crate::unity_meta::SheetLayout {
            sheet_width: 0,
            sheet_height: 0,
            cell_width: 0,
            cell_height: 0,
            cols: 0,
            rows: 0,
            cells: Vec::new(),
            cell_states: Vec::new(),
            states: Vec::new(),
        },
    };
    let dir = crate::unity_meta::write_deliverable(&base, &deliverable, None)?;
    let bytes_total =
        deliverable.sheet_png.len() as u64 + deliverable.sheet_meta_yaml.len() as u64 + deliverable.manifest_json.len() as u64;
    Ok(serde_json::json!({
        "dir": dir.display().to_string(),
        "files": ["sheet.png", "sheet.png.meta", "manifest.json"],
        "bytes": bytes_total,
    }))
}

// ── 테스트 ───────────────────────────────────────────────────────────

#[cfg(test)]
mod tests {
    use super::*;
    use base64::Engine;
    use std::path::PathBuf;

    /// 임시 디렉터리 헬퍼 — 테스트만 임시 디렉터리에서 실행(안전 규칙, adopt.rs 동일).
    fn tempdir(tag: &str) -> PathBuf {
        let base = std::env::temp_dir().join(format!(
            "preview-test-{tag}-{}",
            std::time::SystemTime::now()
                .duration_since(std::time::UNIX_EPOCH)
                .unwrap()
                .as_nanos()
        ));
        std::fs::create_dir_all(&base).unwrap();
        base
    }

    /// 작은 PNG 작성 — lib.rs write_sample_png와 동일 방식(단색 RGBA).
    fn write_png(path: &Path, w: u32, h: u32, rgba: [u8; 4]) {
        let mut img = image::RgbaImage::new(w, h);
        for p in img.pixels_mut() {
            *p = image::Rgba(rgba);
        }
        img.save(path).unwrap();
    }

    /// 메모리에서 작은 PNG data_url 만들기 — save_result 입력 픽스처.
    /// 열거 시험용 — 작업/<kind>/<이름>.png 를 쓰고 수정 시각을 지정한다.
    fn seed_saved_png(root: &Path, kind: &str, name: &str, at_ms: u64) -> PathBuf {
        let dir = root.join("작업").join(kind);
        std::fs::create_dir_all(&dir).unwrap();
        let path = dir.join(name);
        std::fs::write(&path, b"png bytes").unwrap();
        let file = std::fs::OpenOptions::new()
            .write(true)
            .open(&path)
            .unwrap();
        let at = std::time::SystemTime::UNIX_EPOCH
            + std::time::Duration::from_millis(at_ms);
        file.set_modified(at).unwrap();
        path
    }

    fn png_data_url(w: u32, h: u32) -> String {
        let mut img = image::RgbaImage::new(w, h);
        for (i, p) in img.pixels_mut().enumerate() {
            *p = image::Rgba([(i % 256) as u8, 128, 64, 255]);
        }
        let mut buf: Vec<u8> = Vec::new();
        img.write_to(&mut std::io::Cursor::new(&mut buf), image::ImageFormat::Png)
            .unwrap();
        format!(
            "data:image/png;base64,{}",
            base64::engine::general_purpose::STANDARD.encode(&buf)
        )
    }

    // ── image_preview ────────────────────────────────────────────────

    /// AC#1 — 축소: 긴 변이 max_edge 이하로 줄고 종횡비가 보존된다.
    #[test]
    fn preview_downscales_long_edge_under_max() {
        let dir = tempdir("down");
        let f = dir.join("big.png");
        write_png(&f, 1024, 512, [200, 40, 40, 255]);
        let r = image_preview_data(f.to_str().unwrap(), Some(256)).unwrap();
        assert_eq!(r["width"], 256, "{r}");
        assert_eq!(r["height"], 128, "{r}");
        let url = r["data_url"].as_str().unwrap();
        assert!(url.starts_with("data:image/png;base64,"), "{url}");
        // 본문이 실제 PNG인지 — 접두 제거 뒤 시그니처 확인.
        let body = base64::engine::general_purpose::STANDARD
            .decode(url.split(',').nth(1).unwrap())
            .unwrap();
        assert!(body.starts_with(&[0x89, b'P', b'N', b'G', 0x0D, 0x0A, 0x1A, 0x0A]));
        std::fs::remove_dir_all(&dir).ok();
    }

    /// 축소 전용 — 원본이 max_edge보다 작으면 확대하지 않는다.
    #[test]
    fn preview_never_enlarges_small_image() {
        let dir = tempdir("nogrow");
        let f = dir.join("small.png");
        write_png(&f, 64, 32, [40, 40, 200, 255]);
        let r = image_preview_data(f.to_str().unwrap(), Some(512)).unwrap();
        assert_eq!(r["width"], 64, "{r}");
        assert_eq!(r["height"], 32, "{r}");
        std::fs::remove_dir_all(&dir).ok();
    }

    /// 기본값 — max_edge 생략 시 512로 축소한다 (카드: 기본 512).
    #[test]
    fn preview_default_max_edge_is_512() {
        let dir = tempdir("defedge");
        let f = dir.join("mid.png");
        write_png(&f, 1024, 1024, [10, 200, 10, 255]);
        let r = image_preview_data(f.to_str().unwrap(), None).unwrap();
        assert_eq!(r["width"], 512, "{r}");
        assert_eq!(r["height"], 512, "{r}");
        std::fs::remove_dir_all(&dir).ok();
    }

    /// MAX_EDGE_CAP=4096 고정 — HD 방향 시트(1024×4096, 카드 '방향 4장
    /// 고해상도')의 1:1 로드 계약. 승인본 미리보기는 뷰포트 재생·Unity 내보내기의
    /// **자르기 소스**라 시트 원본 해상도가 보존돼야 한다 — 긴 변 3000은 상한
    /// 4096 안이라 축소 없이 그대로 돌아온다. (뮤테이션 방어: 상한을 2048으로
    /// 되돌리면 Some(4096) 요청이 loud reject로 실패해 이 단언이 잡는다.)
    #[test]
    fn preview_allows_max_edge_4096_without_downscale() {
        let dir = tempdir("cap4096");
        let f = dir.join("hd-sheet.png");
        write_png(&f, 100, 3000, [90, 90, 220, 255]);
        let r = image_preview_data(f.to_str().unwrap(), Some(4096)).unwrap();
        assert_eq!(r["width"], 100, "{r}");
        assert_eq!(r["height"], 3000, "긴 변 3000 ≤ 상한 4096 — 축소 없이 1:1: {r}");
        std::fs::remove_dir_all(&dir).ok();
    }

    /// jpg도 연다 — 화이트리스트 형식 3종 중 jpeg (확장자가 아니라 내용 판정).
    #[test]
    fn preview_accepts_jpeg_content() {
        let dir = tempdir("jpeg");
        let f = dir.join("photo.png"); // 확장자 위장 — 내용이 jpeg면 연다
        // JPEG는 알파가 없다 — RGB 픽스처.
        let mut img = image::RgbImage::new(400, 200);
        for p in img.pixels_mut() {
            *p = image::Rgb([255, 210, 0]);
        }
        img.save_with_format(&f, image::ImageFormat::Jpeg).unwrap();
        let r = image_preview_data(f.to_str().unwrap(), Some(100)).unwrap();
        assert_eq!(r["width"], 100, "{r}");
        assert_eq!(r["height"], 50, "{r}");
        std::fs::remove_dir_all(&dir).ok();
    }

    /// webp도 연다 — 화이트리스트 형식 3종 중 webp.
    #[test]
    fn preview_accepts_webp_content() {
        let dir = tempdir("webp");
        let f = dir.join("still.webp");
        let mut img = image::RgbaImage::new(300, 300);
        for p in img.pixels_mut() {
            *p = image::Rgba([0, 255, 255, 255]);
        }
        img.save_with_format(&f, image::ImageFormat::WebP).unwrap();
        let r = image_preview_data(f.to_str().unwrap(), Some(150)).unwrap();
        assert_eq!(r["width"], 150, "{r}");
        assert_eq!(r["height"], 150, "{r}");
        std::fs::remove_dir_all(&dir).ok();
    }

    /// AC#2 — 없는 파일은 사람 말 오류.
    #[test]
    fn preview_missing_file_is_human_error() {
        let dir = tempdir("missing");
        let f = dir.join("없는-파일.png");
        let err = image_preview_data(f.to_str().unwrap(), None).unwrap_err();
        assert!(err.contains("파일이 없다"), "{err}");
        assert!(err.contains("없는-파일.png"), "{err}");
        // 빈 경로·범위 밖 max_edge도 loud.
        assert!(image_preview_data("   ", None).unwrap_err().contains("비어 있다"));
        let e0 = image_preview_data("/x.png", Some(0)).unwrap_err();
        assert!(e0.contains("범위 밖"), "{e0}");
        let e4097 = image_preview_data("/x.png", Some(4097)).unwrap_err();
        assert!(e4097.contains("범위 밖"), "{e4097}");
        std::fs::remove_dir_all(&dir).ok();
    }

    /// AC#2 — 텍스트 파일(.png 위장)은 사람 말 오류.
    #[test]
    fn preview_text_file_is_human_error() {
        let dir = tempdir("text");
        let f = dir.join("fake.png");
        std::fs::write(&f, "이것은 이미지가 아니라 텍스트다\n".repeat(10)).unwrap();
        let err = image_preview_data(f.to_str().unwrap(), None).unwrap_err();
        assert!(err.contains("이 파일을 열 수 없다"), "{err}");
        std::fs::remove_dir_all(&dir).ok();
    }

    /// 화이트리스트 밖 형식 — 정상 이미지여도 gif는 거절한다 (png·jpg·webp만).
    #[test]
    fn preview_rejects_non_whitelisted_format() {
        let dir = tempdir("gif");
        let f = dir.join("classic.gif");
        // 정통 1×1 GIF (GIF89a, 2색 GCT, GCE, LZW 데이터) — image가 Gif로 디코드한다.
        std::fs::write(&f, [
            b'G', b'I', b'F', b'8', b'9', b'a', 0x01, 0x00, 0x01, 0x00, 0x80, 0x00, 0x00,
            0x00, 0x00, 0x00, 0xFF, 0xFF, 0xFF, 0x21, 0xF9, 0x04, 0x01, 0x00, 0x00, 0x00,
            0x00, 0x2C, 0x00, 0x00, 0x00, 0x00, 0x01, 0x00, 0x01, 0x00, 0x00, 0x02, 0x02,
            0x44, 0x01, 0x00, 0x3B,
        ])
        .unwrap();
        let err = image_preview_data(f.to_str().unwrap(), None).unwrap_err();
        assert!(
            err.contains("png·jpg·webp만"),
            "gif는 화이트리스트 밖이어야 한다: {err}"
        );
        std::fs::remove_dir_all(&dir).ok();
    }

    // ── save_result ──────────────────────────────────────────────────

    /// AC#3 — 저장: 작업/<kind>/ 아래 PNG로 저장되고 경로를 돌려준다.
    #[test]
    fn save_result_writes_png_under_kind_dir() {
        let root = tempdir("save");
        let url = png_data_url(48, 16);
        let r = save_result_into(&root, &url, "icon", "red potion").unwrap();
        let path = r["path"].as_str().unwrap();
        let p = Path::new(path);
        assert!(p.is_file(), "{path}");
        assert_eq!(p.parent().unwrap(), root.join("작업").join("icon"), "{path}");
        let name = p.file_name().unwrap().to_string_lossy().to_string();
        assert!(name.starts_with("red_potion-"), "공백은 _ 치환: {name}");
        assert!(name.ends_with(".png"), "{name}");
        std::fs::remove_dir_all(&root).ok();
    }

    /// AC#3 — 같은 이름 절대 미덮어쓰기: 두 번 저장하면 두 파일이 모두 살아있다.
    #[test]
    fn save_result_never_overwrites() {
        let root = tempdir("nukill");
        let url1 = png_data_url(8, 8);
        let url2 = png_data_url(16, 16);
        let r1 = save_result_into(&root, &url1, "tileset", "grass").unwrap();
        let r2 = save_result_into(&root, &url2, "tileset", "grass").unwrap();
        let p1 = r1["path"].as_str().unwrap();
        let p2 = r2["path"].as_str().unwrap();
        assert_ne!(p1, p2, "같은 label이면 연번으로 구분 — {p1} vs {p2}");
        // 첫 파일은 첫 내용 그대로 — 덮어써지지 않았다.
        let first_body = base64::engine::general_purpose::STANDARD
            .decode(url1.split(',').nth(1).unwrap())
            .unwrap();
        assert_eq!(std::fs::read(p1).unwrap(), first_body, "첫 파일 무손상");
        assert!(Path::new(p2).is_file());
        std::fs::remove_dir_all(&root).ok();
    }

    /// kind 화이트리스트 밖은 loud reject — 목록 밖·경로 조립 시도 모두.
    #[test]
    fn save_result_rejects_unknown_kind() {
        let root = tempdir("kind");
        let url = png_data_url(4, 4);
        let e = save_result_into(&root, &url, "enemy", "goblin").unwrap_err();
        assert!(e.contains("loud reject"), "{e}");
        // kind로 경로 탈출 시도 — ".."·슬래시가 섞인 kind는 목록에 없으므로 거절.
        let e2 = save_result_into(&root, &url, "icon/../evil", "x").unwrap_err();
        assert!(e2.contains("loud reject"), "{e2}");
        // 접두 검증 — png 접두가 아닌 data URL은 거절.
        let e3 = save_result_into(&root, "data:image/jpeg;base64,AAAA", "icon", "x").unwrap_err();
        assert!(e3.contains("data:image/png;base64,"), "{e3}");
        // PNG 시그니처 위장 — 접두는 png인데 본문은 PNG가 아님.
        let fake = format!(
            "data:image/png;base64,{}",
            base64::engine::general_purpose::STANDARD.encode(b"not-a-png")
        );
        let e4 = save_result_into(&root, &fake, "icon", "x").unwrap_err();
        assert!(e4.contains("PNG가 아니다"), "{e4}");
        std::fs::remove_dir_all(&root).ok();
    }

    /// label 살균 — 분리자·따옴표·한글 유지·빈 폴백. 저장물은 kind 폴더를 못 벗어난다.
    #[test]
    fn save_result_sanitizes_label_and_blocks_traversal() {
        let root = tempdir("label");
        let url = png_data_url(4, 4);
        // 경로 탈출 시도 label — ".."·슬래시는 전부 치환되어 kind 폴더 안에 착지한다.
        let r = save_result_into(&root, &url, "vfx", "../../evil").unwrap();
        let p = Path::new(r["path"].as_str().unwrap());
        assert_eq!(
            p.parent().unwrap(),
            root.join("작업").join("vfx"),
            "탈출 label도 kind 폴더 안에: {r}"
        );
        let name = p.file_name().unwrap().to_string_lossy().to_string();
        assert!(
            name.chars().all(|c| c.is_ascii_alphanumeric() || matches!(c, '-' | '_' | '.') || ('\u{AC00}'..='\u{D7A3}').contains(&c)),
            "파일명 안전 문자만: {name}"
        );
        // 점은 허용 문자(버전 라벨 "v1.2" 보호) — 슬래시만 _ 치환된다.
        // 부모 단언이 이미 통과했으므로 ".."이 섞여도 단일 파일명일 뿐, 탈출 없다.
        assert!(name.starts_with(".._.._evil-"), "분리자는 _ 치환: {name}");
        // 한글 label은 보존된다.
        let r2 = save_result_into(&root, &url, "icon", "물약").unwrap();
        let name2 = Path::new(r2["path"].as_str().unwrap())
            .file_name()
            .unwrap()
            .to_string_lossy()
            .to_string();
        assert!(name2.starts_with("물약-"), "한글 유지: {name2}");
        // 전부 점이면 끝 점 제거 뒤 빈 것과 같아 "result" 폴백 — 빈 파일명 방지.
        let r3 = save_result_into(&root, &url, "texture", "..").unwrap();
        let name3 = Path::new(r3["path"].as_str().unwrap())
            .file_name()
            .unwrap()
            .to_string_lossy()
            .to_string();
        assert!(name3.starts_with("result-"), "빈 폴백: {name3}");
        // 위험 문자만의 label은 _ 치환으로 살아남는다(빈 폴백이 아님).
        let r3b = save_result_into(&root, &url, "texture", "///").unwrap();
        let name3b = Path::new(r3b["path"].as_str().unwrap())
            .file_name()
            .unwrap()
            .to_string_lossy()
            .to_string();
        assert!(name3b.starts_with("___-"), "위험 문자는 _ 치환: {name3b}");
        // 길이 상한 — 100자 label은 64자로 절단.
        let long = "a".repeat(100);
        let r4 = save_result_into(&root, &url, "character_master", &long).unwrap();
        let name4 = Path::new(r4["path"].as_str().unwrap())
            .file_stem()
            .unwrap()
            .to_string_lossy()
            .to_string();
        assert!(name4.len() <= format!("a").repeat(64).len() + "-9999999999999".len(), "{name4}");
        std::fs::remove_dir_all(&root).ok();
    }

    // ── save_unity_deliverable (재작업 5건 — 납품 3종 저장) ──────────

    /// raw base64 PNG 픽스처 — data URL 접두 없는 본문(unity_generate_deliverable
    /// 결과와 같은 모양).
    fn png_base64(w: u32, h: u32) -> String {
        let url = png_data_url(w, h);
        url.split(',').nth(1).unwrap().to_string()
    }

    /// 저장 — 지정 출력 폴더: `<target>/<label>/curated/` 에 3종이 쓰이고
    /// dir·files·bytes 로 돌아온다. 내용 일치까지 단언한다.
    #[test]
    fn unity_deliverable_writes_three_files_into_target_curated() {
        let root = tempdir("unity-target");
        let target = root.join("out");
        let png = png_base64(32, 16);
        let meta = "meta: yaml-content";
        let manifest = r#"{"a":1}"#;
        let r = save_unity_deliverable_into(
            &root,
            Some(target.to_str().unwrap()),
            "character_walk",
            "기사-걷기",
            &png,
            meta,
            manifest,
        )
        .unwrap();
        let dir = PathBuf::from(r["dir"].as_str().unwrap());
        assert_eq!(dir, target.join("기사-걷기").join("curated"), "{r}");
        let files = r["files"].as_array().unwrap();
        assert_eq!(files.len(), 3, "{r}");
        let png_bytes = base64::engine::general_purpose::STANDARD
            .decode(png.as_bytes())
            .unwrap();
        assert_eq!(std::fs::read(dir.join("sheet.png")).unwrap(), png_bytes);
        assert_eq!(
            std::fs::read_to_string(dir.join("sheet.png.meta")).unwrap(),
            meta
        );
        assert_eq!(
            std::fs::read_to_string(dir.join("manifest.json")).unwrap(),
            manifest
        );
        assert_eq!(
            r["bytes"].as_u64().unwrap() as usize,
            png_bytes.len() + meta.len() + manifest.len(),
            "bytes는 3파일 합계다: {r}"
        );
        std::fs::remove_dir_all(&root).ok();
    }

    /// 저장 — 출력 폴더 미지정(빈 문자열·공백 포함): save_result_into 의 이름
    /// 규칙(작업/<kind>/<label>-<밀리초>)을 따른다.
    #[test]
    fn unity_deliverable_default_naming_follows_save_result_rule() {
        let root = tempdir("unity-default");
        for empty in [None, Some(""), Some("   ")] {
            let r = save_unity_deliverable_into(
                &root,
                empty,
                "character_master",
                "물약",
                &png_base64(8, 8),
                "m",
                "{}",
            )
            .unwrap();
            let dir = PathBuf::from(r["dir"].as_str().unwrap());
            let bundle = dir.parent().unwrap(); // <label>-<밀리초>
            assert_eq!(
                bundle.parent().unwrap(),
                root.join("작업").join("character_master"),
                "{r}"
            );
            assert!(
                bundle
                    .file_name()
                    .unwrap()
                    .to_string_lossy()
                    .starts_with("물약-"),
                "기본 이름 규칙 <label>-<밀리초>: {r}"
            );
            for name in ["sheet.png", "sheet.png.meta", "manifest.json"] {
                assert!(dir.join(name).is_file(), "{name} — {r}");
            }
        }
        std::fs::remove_dir_all(&root).ok();
    }

    /// 잘못된 입력 loud reject — 빈 PNG·base64 아님·PNG 서명 위장·모르는 kind·
    /// 위험 문자 label 살균. save_result_into 와 같은 수준의 검증.
    #[test]
    fn unity_deliverable_rejects_bad_input_like_save_result() {
        let root = tempdir("unity-reject");
        let target = root.join("out");
        // 빈 본문.
        let e = save_unity_deliverable_into(&root, Some(target.to_str().unwrap()), "icon", "x", "   ", "m", "{}").unwrap_err();
        assert!(e.contains("비어"), "{e}");
        // base64가 아닌 본문.
        let e = save_unity_deliverable_into(&root, Some(target.to_str().unwrap()), "icon", "x", "not-base64!!", "m", "{}").unwrap_err();
        assert!(e.contains("디코딩"), "{e}");
        // PNG 서명 위장 — 접두가 붙어도 본문이 PNG가 아니면 거절.
        let fake = format!(
            "data:image/png;base64,{}",
            base64::engine::general_purpose::STANDARD.encode(b"not-a-png")
        );
        let e = save_unity_deliverable_into(&root, Some(target.to_str().unwrap()), "icon", "x", &fake, "m", "{}").unwrap_err();
        assert!(e.contains("PNG가 아니다"), "{e}");
        // 모르는 kind — kind가 경로 컴포넌트가 되므로 목록 밖은 거절.
        let e = save_unity_deliverable_into(&root, Some(target.to_str().unwrap()), "enemy", "x", &png_base64(4, 4), "m", "{}").unwrap_err();
        assert!(e.contains("loud reject"), "{e}");
        // 위험 문자 label — 폴더명으로 쓰이므로 살균된다(탈출 없음).
        let r = save_unity_deliverable_into(
            &root,
            Some(target.to_str().unwrap()),
            "icon",
            r#"a/b:c*?"<>|"#,
            &png_base64(4, 4),
            "m",
            "{}",
        )
        .unwrap();
        let dir = PathBuf::from(r["dir"].as_str().unwrap());
        assert_eq!(
            dir.parent().unwrap().file_name().unwrap().to_string_lossy(),
            "a_b_c______",
            "위험 문자는 _ 치환: {r}"
        );
        std::fs::remove_dir_all(&root).ok();
    }

    /// 상대 경로 target_dir 은 거절한다 — 프로세스 작업 폴더 기준으로 풀려 엉뚱한
    /// 곳에 납품 폴더가 생기는 일을 막는다(출력 폴더는 절대 경로만).
    #[test]
    fn unity_deliverable_rejects_relative_target_dir() {
        let root = tempdir("unity-relative");
        let e = save_unity_deliverable_into(&root, Some("assets/out"), "icon", "x", &png_base64(4, 4), "m", "{}").unwrap_err();
        assert!(e.contains("절대 경로"), "{e}");
        let e = save_unity_deliverable_into(&root, Some(r#"..\out"#), "icon", "x", &png_base64(4, 4), "m", "{}").unwrap_err();
        assert!(e.contains("절대 경로"), "{e}");
        // 거절했으니 작업 폴더 밖으로는 아무것도 쓰지 않았다.
        assert!(!root.join("out").exists());
        std::fs::remove_dir_all(&root).ok();
    }

    // ── 승인본 PNG 봉투 ('승인본 PNG 봉투 — parameters 청크 기록' 카드) ──────────

    /// png_data_url 로 만든 실제 PNG 바이트 — 봉투 시험의 입력.
    fn png_bytes(w: u32, h: u32) -> Vec<u8> {
        let mut img = image::RgbaImage::new(w, h);
        for (i, p) in img.pixels_mut().enumerate() {
            *p = image::Rgba([(i % 256) as u8, 90, 60, 255]);
        }
        let mut buf: Vec<u8> = Vec::new();
        img.write_to(&mut std::io::Cursor::new(&mut buf), image::ImageFormat::Png)
            .unwrap();
        buf
    }

    #[test]
    fn envelope_round_trips_korean_prompt_and_metadata() {
        // 한글 프롬프트 — iTXt(UTF-8) 라운드트립 증명 (tEXt latin-1 한계 회피).
        let meta = r#"{"version":2,"clip":"character_master","prompt":"은빛 갑옷의 기사","negative":"blurry","seed":4821,"referencePath":"D:/기사/ref.png","characterName":"기사"}"#;
        let out = write_approval_png_chunks(&png_bytes(1024, 1024), meta).unwrap();
        // 픽셀 보존 — 재인코딩 후에도 1024² PNG 다.
        let img = image::load_from_memory(&out).unwrap();
        assert_eq!((img.width(), img.height()), (1024, 1024));

        let decoder = png::Decoder::new(std::io::Cursor::new(&out));
        let mut reader = decoder.read_info().unwrap();
        let info = reader.info();
        // 'parameters' iTXt — 한글 프롬프트·Seed·Size·Clip·Reference 가 한 줄에.
        let parameters = info
            .utf8_text
            .iter()
            .find(|t| t.keyword == "parameters")
            .expect("parameters 청크가 있어야 한다");
        assert!(parameters.get_text().unwrap().contains("은빛 갑옷의 기사"), "한글 프롬프트: {}", parameters.get_text().unwrap());
        assert!(parameters.get_text().unwrap().contains("Negative prompt: blurry"));
        assert!(parameters.get_text().unwrap().contains("Seed: 4821"));
        assert!(parameters.get_text().unwrap().contains("Size: 1024x1024"));
        assert!(parameters.get_text().unwrap().contains("Clip: character_master"));
        assert!(parameters.get_text().unwrap().contains("D:/기사/ref.png"));
        // 'assetsmith' iTXt — 내부 JSON 봉투(참조 경로·방법 포함, AC #2).
        let assetsmith = info
            .utf8_text
            .iter()
            .find(|t| t.keyword == "assetsmith")
            .expect("assetsmith 청크가 있어야 한다");
        let env: serde_json::Value = serde_json::from_str(&assetsmith.get_text().unwrap()).unwrap();
        assert_eq!(env["version"], 2);
        assert_eq!(env["clip"], "character_master"); // 방법(납품 종류) 포함
        assert_eq!(env["referencePath"], "D:/기사/ref.png"); // 참조 경로 포함
        assert_eq!(env["prompt"], "은빛 갑옷의 기사");
    }

    #[test]
    fn envelope_survives_save_result_with_meta() {
        // save_result_with_meta_into — 기존 저장 계약(경로·파일명·kind 폴더) 불변
        // + 봉투 청크만 추가 (AC #1·#2 통합).
        let root = tempdir("envelope-save");
        let meta = r#"{"version":2,"clip":"character_master","prompt":"a knight","negative":"","seed":7,"referencePath":"","characterName":"기사"}"#;
        let r = save_result_with_meta_into(
            &root,
            &png_data_url(32, 32),
            "character_master",
            "기본",
            Some(meta),
        )
        .unwrap();
        let path = r["path"].as_str().unwrap();
        assert!(Path::new(path).parent().unwrap()
            == root.join("작업").join("character_master"), "경로 계약 불변: {path}");
        let bytes = std::fs::read(path).unwrap();
        let decoder = png::Decoder::new(std::io::Cursor::new(&bytes));
        let reader = decoder.read_info().unwrap();
        let info = reader.info();
        let parameters = info
            .utf8_text
            .iter()
            .find(|t| t.keyword == "parameters")
            .expect("parameters 청크");
        assert!(parameters.get_text().unwrap().contains("a knight"));
        assert!(parameters.get_text().unwrap().contains("Seed: 7"));
        let assetsmith = info.utf8_text.iter().find(|t| t.keyword == "assetsmith").expect("assetsmith");
        // text 접근은 get_text() (iTXt 압축·UTF-8 디코딩)
        let env: serde_json::Value = serde_json::from_str(&assetsmith.get_text().unwrap()).unwrap();
        assert_eq!(env["clip"], "character_master");
        std::fs::remove_dir_all(&root).ok();
    }

    #[test]
    fn envelope_without_meta_keeps_legacy_contract() {
        // meta 없는 호출부(옛 흐름) — 청크 없이 기존 계약 그대로다.
        let root = tempdir("envelope-none");
        let r = save_result_with_meta_into(&root, &png_data_url(32, 32), "icon", "red", None).unwrap();
        let bytes = std::fs::read(r["path"].as_str().unwrap()).unwrap();
        let decoder = png::Decoder::new(std::io::Cursor::new(&bytes));
        let reader = decoder.read_info().unwrap();
        assert!(reader.info().utf8_text.is_empty(), "청크가 없어야 한다");
        std::fs::remove_dir_all(&root).ok();
    }

    // ── 보존함 목록 ('보존함 목록 — 저장 그림 열거 invoke' 카드) ──────────────────

    #[test]
    fn lists_saved_images_newest_first_with_metadata() {
        let root = tempdir("vault-order");
        // 옛 것부터 기록 — mtime 은 지정값으로 굳힌다(빠른 디스크 정렬 불신).
        seed_saved_png(&root, "character_master", "기본-100.png", 1_000);
        seed_saved_png(&root, "icon", "red_potion-300.png", 3_000);
        seed_saved_png(&root, "character_master", "기본-200.png", 2_000);
        let list = list_saved_images_into(&root, 500).unwrap();
        assert_eq!(list.len(), 3, "세 장 모두 열거된다");
        // 최신순 (AC #1) — icon(3000) → 기본-200(2000) → 기본-100(1000).
        assert_eq!(list[0].kind, "icon");
        assert_eq!(list[0].label, "red_potion");
        assert_eq!(list[1].kind, "character_master");
        assert_eq!(list[1].label, "기본"); // 한글 라벨 — 접두어 파싱 유니코드 안전
        assert_eq!(list[2].label, "기본");
        // 메타 — 경로·mtime·size.
        assert!(list[0].path.contains("작업").then_some(()).is_some() || list[0].path.contains("작업"));
        assert!(list[0].path.ends_with("red_potion-300.png"));
        assert_eq!(list[0].mtime_ms, 3_000);
        assert_eq!(list[2].mtime_ms, 1_000);
        assert!(list[0].size > 0);
        std::fs::remove_dir_all(&root).ok();
    }

    #[test]
    fn lists_skip_missing_dirs_and_non_png_files() {
        // 부재 폴더 — 작업/ 자체가 없어도 빈 목록(오류 아니다, AC #2).
        let empty_root = tempdir("vault-empty");
        let none = list_saved_images_into(&empty_root, 500).unwrap();
        assert!(none.is_empty());
        std::fs::remove_dir_all(&empty_root).ok();

        let root = tempdir("vault-skip");
        // 작업 폴더는 있지만 비었다 — 빈 목록(AC #2).
        std::fs::create_dir_all(root.join("작업").join("character_master")).unwrap();
        let empty = list_saved_images_into(&root, 500).unwrap();
        assert!(empty.is_empty());

        // 목록 밖 폴더·비-png 파일·폴더 엔트리는 열거하지 않는다.
        seed_saved_png(&root, "character_master", "기본-500.png", 5_000);
        std::fs::create_dir_all(root.join("누구나")).unwrap();
        std::fs::write(root.join("누구나").join("x.png"), b"x").unwrap();
        std::fs::write(root.join("작업").join("character_master").join("노트.txt"), b"t")
            .unwrap();
        std::fs::write(
            root.join("작업")
                .join("character_master")
                .join("대문자.PNG"),
            b"p",
        )
        .unwrap(); // 확장자 대소문자 무시 — png 다
        let list = list_saved_images_into(&root, 500).unwrap();
        assert_eq!(list.len(), 2, "기본-500 + 대문자.PNG 만: {list:?}");
        assert!(list.iter().all(|e| e.kind == "character_master"));
        std::fs::remove_dir_all(&root).ok();
    }

    #[test]
    fn limit_keeps_newest_first() {
        let root = tempdir("vault-cap");
        seed_saved_png(&root, "icon", "a-1.png", 1_000);
        seed_saved_png(&root, "icon", "b-2.png", 2_000);
        seed_saved_png(&root, "icon", "c-3.png", 3_000);
        let list = list_saved_images_into(&root, 2).unwrap();
        assert_eq!(list.len(), 2);
        assert_eq!(list[0].label, "c"); // 최신 우선 절단 (카드: 초과 시 최신 우선)
        assert_eq!(list[1].label, "b");
        std::fs::remove_dir_all(&root).ok();
    }

    #[test]
    fn label_prefix_keeps_hyphenated_labels_and_handles_bare_stems() {
        assert_eq!(label_prefix("기본-1700000000000"), "기본");
        assert_eq!(label_prefix("red_potion-1700000000000-3"), "red_potion"); // 연번
        assert_eq!(label_prefix("a-b-1700000000000"), "a-b"); // 라벨 안 하이픈 보존
        assert_eq!(label_prefix("memo"), "memo"); // 규약 꼬리가 없는 수동 복사본
        assert_eq!(label_prefix("1700000000000"), "1700000000000"); // 접두어가 없는 이름 — 전체 보존
    }
}
