//! 오류 복구 정책 — 기존 분기(GenFail·GateAction·curation stale·매트 폴백)를
//! 하나의 정책 계층으로 통합한다.
//!
//! 계약 (카드 지시서 2026-12-12):
//! - **오류 유형 → 조치 통합 매핑표**: ① 자동 재시도(Transient) ② 자동 폴백
//!   (조치 기록 보존 — 조용한 폴백 금지) ③ held 보류(사람 판단 필요) ④ 실패
//!   확정(Fatal).
//! - **입력 보호 계약**: 복구 루프가 읽는 모든 입력의 sha256 지문 선행, 출력과
//!   겹치면 생성 전 거절(자기 복제 방지), 심링크 추적.
//! - **자동 복구 루프**: 게이트 Warn+Regenerate → 자동 재생성 1회(상한) —
//!   사용자 개입 없이 흐르는 조치는 전부 기록에 남긴다.
//!
//! [경계] M1 재시도 정책 본체·게이트 규칙·매트 규칙 불변 — 정책 매핑·복구
//! 루프 계층만 신규. T2~T8 항목 단위 재시도와 정합(중복 구현 금지).

// 파이프라인 통합 카드(후속)가 이 모듈의 pub API를 소비한다 — 그때까지
// 라이브러리 빌드에서 dead_code로 뜬다 (게이트 패턴과 동일).
#![allow(dead_code)]
#![allow(unused_variables)]

use serde::Serialize;
use std::collections::BTreeMap;
use std::path::{Path, PathBuf};

// ── 복구 조치 ─────────────────────────────────────────────────────────

/// 복구 조치 4유형 (카드 지시서 ①~④).
#[derive(Debug, Clone, PartialEq, Eq, Serialize)]
pub enum RecoveryAction {
    /// ① 자동 재시도 — Transient 오류(M1 Retryable·시드 갱신).
    Retry,
    /// ② 자동 폴백 — 예: 매트 마젠타 폴백. 조치 기록 보존(조용한 폴백 금지).
    Fallback { reason: String },
    /// ③ held 보류 — 사람 판단 필요(M1 held 구조 재사용).
    Hold { reason: String },
    /// ④ 실패 확정 — Fatal·제출 전 거부류.
    Fail { reason: String },
    /// 게이트 Warn+Regenerate — 자동 재생성 1회(상한).
    Regenerate { attempt: u8 },
}

impl RecoveryAction {
    pub fn as_str(&self) -> &'static str {
        match self {
            RecoveryAction::Retry => "retry",
            RecoveryAction::Fallback { .. } => "fallback",
            RecoveryAction::Hold { .. } => "hold",
            RecoveryAction::Fail { .. } => "fail",
            RecoveryAction::Regenerate { .. } => "regenerate",
        }
    }
    /// 사람 판단이 필요한 조치인가.
    pub fn requires_human(&self) -> bool {
        matches!(self, RecoveryAction::Hold { .. })
    }
}

/// 복구 판정 결과 — 매핑표의 출력.
#[derive(Debug, Clone, Serialize)]
pub struct RecoveryDecision {
    pub action: RecoveryAction,
    pub error_type: String,
    pub reason: String,
    /// 자동 조치 여부 — true면 사용자 개입 없이 흐른다(단 기록 보존).
    pub automatic: bool,
}

/// 오류 신호 → 복구 조치 통합 매핑표.
///
/// 기존 분기 소스:
/// - GenFail::Fatal → Fail (④)
/// - GenFail::Retryable → Retry (①)
/// - GateAction::Regenerate + Warn → Regenerate (자동 재생성 1회 상한)
/// - GateAction::Hold / Named → Hold (③)
/// - 매트 폴백(keyed_px=0 + selection="material_preference_safe") → Fallback (②)
/// - curation dropped → Hold (사람 재선택 필요)
pub fn map_error_to_action(
    error_type: &str,
    message: &str,
    regenerate_attempt: u8,
) -> RecoveryDecision {
    let decision = |action: RecoveryAction, automatic: bool, reason: String| RecoveryDecision {
        action,
        error_type: error_type.to_string(),
        reason,
        automatic,
    };
    match error_type {
        // ① Transient — M1 Retryable·시드 갱신 (자동 재시도).
        "transient" | "retryable" => decision(RecoveryAction::Retry, true, message.to_string()),
        // ② 자동 폴백 — 조치 기록 보존 (조용한 폴백 금지).
        "matte_fallback" => decision(
            RecoveryAction::Fallback {
                reason: format!("매트 폴백 적용 — {message}"),
            },
            true,
            format!("매트 폴백 적용 — {message}"),
        ),
        // 게이트 Warn + Regenerate — 1회 상한.
        "gate_warn" | "gate_regen" => {
            if regenerate_attempt < 1 {
                decision(RecoveryAction::Regenerate { attempt: regenerate_attempt }, true, message.to_string())
            } else {
                // 상한 초과 → 보류 (사람 판단).
                decision(
                    RecoveryAction::Hold {
                        reason: format!(
                            "재생성 상한 초과({regenerate_attempt}회) — {message}"
                        ),
                    },
                    false,
                    format!("재생성 상한 초과({regenerate_attempt}회) — {message}"),
                )
            }
        }
        // curation dropped → Hold (사람이 재선택해야 함).
        "curation_dropped" => decision(
            RecoveryAction::Hold {
                reason: format!("큐레이션 세대 불일치 — 재선택 필요: {message}"),
            },
            false,
            format!("큐레이션 세대 불일치 — 재선택 필요: {message}"),
        ),
        // ③ 사람 판단 필요.
        "content_contaminated" | "style_unresolved" => decision(
            RecoveryAction::Hold {
                reason: format!("사람 판단 필요: {message}"),
            },
            false,
            format!("사람 판단 필요: {message}"),
        ),
        // ④ 실패 확정.
        "fatal" | "pre_submission" | "missing_param" => decision(
            RecoveryAction::Fail {
                reason: format!("확정 실패: {message}"),
            },
            false,
            format!("확정 실패: {message}"),
        ),
        // 미지정 — 보류 (조용한 통과 금지).
        other => decision(
            RecoveryAction::Hold {
                reason: format!("미지정 오류 유형 '{other}' — 보류 (조용한 통과 금지): {message}"),
            },
            false,
            format!("미지정 오류 유형 '{other}' — 보류 (조용한 통과 금지): {message}"),
        ),
    }
}

// ── 입력 보호 계약 ────────────────────────────────────────────────────

/// 경로 비교 정규화 — verbatim 접두(`\\?\`) 제거 + Windows 대소문자 통일.
///
/// (1) 접두: canonicalize 성공 결과는 verbatim(`\\?\C:\...`)인데 폴백 원문 경로는
/// 평문이라, starts_with 접두 비교가 접두 불일치로 **항상 실패했다**(출력이
/// 아직 없어 canonicalize가 폴백하는 실사 공통 상황에서 겹침 검사가 조용히
/// 통과 — Case 47, 구멍 테스트 케이스 2가 발견). 접두를 벗겨 비교한다.
///
/// (2) 대소문자(Windows만): Windows 경로는 대소문자 비구분 FS다 — 비교만
/// 소문자로 통일한다. **거짓 음성(같은 파일 다른 표기 놓침)이 사라지고,
/// 거짓 양성은 생기지 않는다** — 대소문자만 다른 두 경로는 Windows에서
/// 같은 파일이므로 병합이 옳다. unix는 대소문자 구분 FS라 접지 않는다
/// (결정: 비교 전용 소문자화 — 표시·저장 경로는 원문 유지).
fn normalize_for_compare(p: &Path) -> PathBuf {
    let s = p.to_string_lossy();
    let plain = if let Some(rest) = s.strip_prefix(r"\\?\UNC\") {
        format!(r"\\{rest}")
    } else {
        s.strip_prefix(r"\\?\").unwrap_or(&s).to_string()
    };
    #[cfg(windows)]
    let plain = plain.to_lowercase();
    PathBuf::from(plain)
}

/// 겹침 판정 공유 — 3분기(동일·출력이 입력 내부·입력을 포함) 중 걸리는 사유.
fn overlap_reason(resolved_out: &Path, input_n: &Path) -> Option<String> {
    if input_n == resolved_out {
        return Some("입력과 겹친다 — 자기 복제 방지".into());
    }
    // 출력이 입력의 하위 디렉터리인 경우도 겹침.
    if resolved_out.starts_with(input_n) {
        return Some("입력 디렉터리 내부에 있다 — 자기 복제 방지".into());
    }
    // 입력이 출력의 하위 디렉터리인 경우(출력 디렉터리가 입력을 포함).
    if input_n.starts_with(resolved_out) {
        return Some("입력 파일을 포함한다 — 자기 복제 방지".into());
    }
    None
}

/// 복구 루프 입력 보호 — sha256 지문 선행 + 출력 겹침 거절 (조사 E 계약).
///
/// 복구 루프가 읽는 모든 입력(심링크 추적 포함)의 sha256을 먼저 찍고,
/// 출력 경로가 입력 경로와 겹치면 **생성 전 거절**(자기 복제 방지).
pub struct InputGuard {
    /// 경로 → sha256 hex.
    fingerprints: BTreeMap<PathBuf, String>,
    /// 지문 기록 시 실제 읽은 경로 (심링크 해소 후).
    resolved_paths: Vec<PathBuf>,
}

impl InputGuard {
    pub fn new() -> Self {
        Self {
            fingerprints: BTreeMap::new(),
            resolved_paths: Vec::new(),
        }
    }

    /// sha256 지문 선행 — 입력 파일(심링크 추적)의 해시를 기록한다.
    /// 심링크는 `canonicalize`로 해소한 실제 경로를 별도 기록한다.
    pub fn fingerprint(&mut self, path: &Path) -> Result<String, String> {
        // 심링크 추적 — canonicalize로 실제 경로 해소.
        let resolved = path
            .canonicalize()
            .map_err(|e| format!("입력 경로 해소 실패 {path:?}: {e}"))?;
        let bytes = std::fs::read(&resolved)
            .map_err(|e| format!("입력 파일 읽기 실패 {resolved:?}: {e}"))?;
        let hash = sha256_hex(&bytes);
        self.fingerprints.insert(path.to_path_buf(), hash.clone());
        self.resolved_paths.push(resolved);
        Ok(hash)
    }

    /// 복수 입력 일괄 지문.
    pub fn fingerprint_all(&mut self, paths: &[PathBuf]) -> Result<Vec<String>, String> {
        paths.iter().map(|p| self.fingerprint(p)).collect()
    }

    /// 출력 겹침 거절 — 출력 경로가 입력 경로(심링크 해소 포함)와 겹치면
    /// **생성 전 거절**(자기 복제 방지 — 조사 E 계약).
    pub fn check_output_overlap(&self, output: &Path) -> Result<(), String> {
        let resolved_out = normalize_for_compare(
            &output
                .canonicalize()
                .unwrap_or_else(|_| output.to_path_buf()),
        );
        for input in &self.resolved_paths {
            let input_n = normalize_for_compare(input);
            if let Some(reason) = overlap_reason(&resolved_out, &input_n) {
                return Err(format!(
                    "출력 {output:?} — {reason} (입력 {input:?}, 생성 전 거절)"
                ));
            }
        }
        Ok(())
    }

    /// 출력 기록 직후 재검증 — **정션 경유 간접 겹침**의 마지막 방어선.
    ///
    /// 생성 전 비교([check_output_overlap])는 원문 경로만 본다: 출력 경로가
    /// 나중에 정션을 경유해 입력과 같은 실경로로 이어지는 간접 겹침은 원문
    /// 비교로 못 잡는다. 기록 직후 canonicalize하면 정션·심링크가 해소된
    /// 실경로가 드러나므로 같은 3분기 비교로 잡는다.
    ///
    /// 호출 계약: 딜리버러블 기록 직후 호출. Err이면 **호출자가 이번에 쓴
    /// 출력만 되돌린다** — 입력 파일은 절대 지우지 않는다(지문으로 무결성
    /// 재확인 가능). 찾은 겹침은 조용히 넘기지 않고 보고한다.
    pub fn verify_output_after_write(&self, output: &Path) -> Result<(), String> {
        let resolved = output.canonicalize().map_err(|e| {
            format!(
                "재검증 대상 출력이 없다 — 기록 직후 호출 계약 위반: {output:?}: {e}"
            )
        })?;
        let resolved_out = normalize_for_compare(&resolved);
        for input in &self.resolved_paths {
            let input_n = normalize_for_compare(input);
            if let Some(reason) = overlap_reason(&resolved_out, &input_n) {
                return Err(format!(
                    "출력 {output:?}(실경로 {resolved:?}) — {reason} (입력 {input:?}, 기록 후 재검증)"
                ));
            }
        }
        Ok(())
    }

    /// 이번에 쓴 출력을 되돌린다 — **입력 보호 우선**: 삭제 대상의 실경로가
    /// 지문 입력과 같으면(정션 경유 착지 등) 절대 지우지 않고 남긴다.
    /// 실제 제거한 파일 목록을 돌려준다(보고용 — 조용한 롤백 금지는 호출자 몫).
    pub fn rollback_written_outputs(&self, written: &[PathBuf]) -> Vec<PathBuf> {
        let mut removed = Vec::new();
        for w in written {
            let w_canon = normalize_for_compare(
                &w.canonicalize().unwrap_or_else(|_| w.to_path_buf()),
            );
            let aliases_input = self
                .resolved_paths
                .iter()
                .any(|i| normalize_for_compare(i) == w_canon);
            if aliases_input {
                continue; // 입력 파일 절대 미삭제 — loud 보고는 호출자가 한다.
            }
            if std::fs::remove_file(w).is_ok() {
                removed.push(w.to_path_buf());
            }
        }
        removed
    }

    /// 지문 대조 — 복구 루프 실행 전 입력이 변경됐는지 확인.
    /// 변경됐으면 Err (복구 루프가 stale 입력을 읽는 것 방지).
    pub fn verify_unchanged(&self) -> Result<(), String> {
        for (path, expected) in &self.fingerprints {
            let resolved = path
                .canonicalize()
                .map_err(|e| format!("재검증 경로 해소 실패 {path:?}: {e}"))?;
            let bytes = std::fs::read(&resolved)
                .map_err(|e| format!("재검증 읽기 실패 {resolved:?}: {e}"))?;
            let current = sha256_hex(&bytes);
            if current != *expected {
                return Err(format!(
                    "입력 {path:?}이 지문 기록 후 변경됐다 — stale 입력으로 복구 루프 실행 금지"
                ));
            }
        }
        Ok(())
    }

    /// 기록된 지문 수.
    pub fn fingerprint_count(&self) -> usize {
        self.fingerprints.len()
    }
}

/// SHA-256 hex (의존 추가 없이 — 간이 구현).
/// cargo 트리에 sha2가 없으므로 `image` 크레이트의 내부 해시 대신
/// 직접 구현한다 (64바이트 블록 순환 — FIPS 180-4).
pub fn sha256_hex(data: &[u8]) -> String {
    let digest = sha256(data);
    digest.iter().map(|b| format!("{b:02x}")).collect()
}

/// SHA-256 — FIPS 180-4 간이 구현 (외부 의존 추가 없음).
fn sha256(data: &[u8]) -> [u8; 32] {
    // 초기 해시값 (FIPS 180-4 §6.2.2)
    let mut h: [u32; 8] = [
        0x6a09e667, 0xbb67ae85, 0x3c6ef372, 0xa54ff53a, 0x510e527f, 0x9b05688c,
        0x1f83d9ab, 0x5be0cd19,
    ];
    const K: [u32; 64] = [
        0x428a2f98, 0x71374491, 0xb5c0fbcf, 0xe9b5dba5, 0x3956c25b, 0x59f111f1,
        0x923f82a4, 0xab1c5ed5, 0xd807aa98, 0x12835b01, 0x243185be, 0x550c7dc3,
        0x72be5d74, 0x80deb1fe, 0x9bdc06a7, 0xc19bf174, 0xe49b69c1, 0xefbe4786,
        0x0fc19dc6, 0x240ca1cc, 0x2de92c6f, 0x4a7484aa, 0x5cb0a9dc, 0x76f988da,
        0x983e5152, 0xa831c66d, 0xb00327c8, 0xbf597fc7, 0xc6e00bf3, 0xd5a79147,
        0x06ca6351, 0x14292967, 0x27b70a85, 0x2e1b2138, 0x4d2c6dfc, 0x53380d13,
        0x650a7354, 0x766a0abb, 0x81c2c92e, 0x92722c85, 0xa2bfe8a1, 0xa81a664b,
        0xc24b8b70, 0xc76c51a3, 0xd192e819, 0xd6990624, 0xf40e3585, 0x106aa070,
        0x19a4c116, 0x1e376c08, 0x2748774c, 0x34b0bcb5, 0x391c0cb3, 0x4ed8aa4a,
        0x5b9cca4f, 0x682e6ff3, 0x748f82ee, 0x78a5636f, 0x84c87814, 0x8cc70208,
        0x90befffa, 0xa4506ceb, 0xbef9a3f7, 0xc67178f2,
    ];

    // 메시지 패딩.
    let bit_len = (data.len() as u64) * 8;
    let mut padded = data.to_vec();
    padded.push(0x80);
    while padded.len() % 64 != 56 {
        padded.push(0);
    }
    padded.extend_from_slice(&bit_len.to_be_bytes());

    // 블록 처리.
    for chunk in padded.chunks(64) {
        let mut w = [0u32; 64];
        for i in 0..16 {
            w[i] = u32::from_be_bytes([
                chunk[i * 4],
                chunk[i * 4 + 1],
                chunk[i * 4 + 2],
                chunk[i * 4 + 3],
            ]);
        }
        for i in 16..64 {
            let s0 = w[i - 15].rotate_right(7) ^ w[i - 15].rotate_right(18) ^ (w[i - 15] >> 3);
            let s1 = w[i - 2].rotate_right(17) ^ w[i - 2].rotate_right(19) ^ (w[i - 2] >> 10);
            w[i] = w[i - 16]
                .wrapping_add(s0)
                .wrapping_add(w[i - 7])
                .wrapping_add(s1);
        }
        let (mut a, mut b, mut c, mut d, mut e, mut f, mut g, mut hh) =
            (h[0], h[1], h[2], h[3], h[4], h[5], h[6], h[7]);
        for i in 0..64 {
            let s1 = e.rotate_right(6) ^ e.rotate_right(11) ^ e.rotate_right(25);
            let ch = (e & f) ^ ((!e) & g);
            let t1 = hh
                .wrapping_add(s1)
                .wrapping_add(ch)
                .wrapping_add(K[i])
                .wrapping_add(w[i]);
            let s0 = a.rotate_right(2) ^ a.rotate_right(13) ^ a.rotate_right(22);
            let maj = (a & b) ^ (a & c) ^ (b & c);
            let t2 = s0.wrapping_add(maj);
            hh = g;
            g = f;
            f = e;
            e = d.wrapping_add(t1);
            d = c;
            c = b;
            b = a;
            a = t1.wrapping_add(t2);
        }
        h[0] = h[0].wrapping_add(a);
        h[1] = h[1].wrapping_add(b);
        h[2] = h[2].wrapping_add(c);
        h[3] = h[3].wrapping_add(d);
        h[4] = h[4].wrapping_add(e);
        h[5] = h[5].wrapping_add(f);
        h[6] = h[6].wrapping_add(g);
        h[7] = h[7].wrapping_add(hh);
    }

    let mut out = [0u8; 32];
    for (i, v) in h.iter().enumerate() {
        out[i * 4..i * 4 + 4].copy_from_slice(&v.to_be_bytes());
    }
    out
}

// ── 자동 복구 루프 ────────────────────────────────────────────────────

/// 복구 루프 결과.
#[derive(Debug, Clone, Serialize)]
pub struct RecoveryLoopReport {
    pub attempts: usize,
    pub max_regen: u8,
    pub decisions: Vec<RecoveryDecision>,
    pub final_status: String,
    /// 자동 조치 기록 — 사용자 개입 없이 흐른 조치 전부 (조용한 폴백 금지).
    pub action_log: Vec<String>,
}

/// 게이트 Warn + Regenerate → 자동 재생성 1회(상한) 복구 루프.
///
/// `render`는 재생성 클로저(주입 — T2~T8 파이프라인 연결). 게이트 판정이
/// Warn+Regenerate면 1회 재생성 후 재판정. 재판정에서도 Warn이면 보류(Hold).
/// 사용자 개입 없이 흐른 조치는 `action_log`에 전부 기록된다.
pub fn recovery_loop(
    initial_rgba: &[u8],
    w: usize,
    h: usize,
    policy: &crate::gates::GatePolicy,
    max_regen: u8,
    render: &dyn Fn(Vec<u8>, u8) -> (Vec<u8>, crate::gates::GateOutcome),
) -> RecoveryLoopReport {
    let mut decisions = Vec::new();
    let mut action_log = Vec::new();
    let mut current = initial_rgba.to_vec();
    let mut attempt = 0u8;

    loop {
        let (new_rgba, outcome) = render(current.clone(), attempt);
        current = new_rgba;
        let detail = &outcome.detail;
        let verdict_str = match &outcome.verdict {
            crate::gates::GateVerdict::Pass => "pass",
            crate::gates::GateVerdict::Warn => "warn",
            crate::gates::GateVerdict::Named { .. } => "named",
            crate::gates::GateVerdict::Fail => "fail",
        };
        action_log.push(format!(
            "시도 {attempt}: {verdict_str} — {detail}"
        ));
        // Pass — 판정이 통과했으면 Regenerate action이 있어도 종료.
        if matches!(outcome.verdict, crate::gates::GateVerdict::Pass) {
            action_log.push(format!("시도 {attempt}: pass — 루프 종료"));
            break;
        }
        let is_regen = matches!(
            outcome.action,
            Some(crate::gates::GateAction::Regenerate)
        );
        if is_regen && attempt < max_regen {
            // Warn + Regenerate + 상한 미도달 — 자동 재생성.
            let d = map_error_to_action("gate_regen", detail, attempt);
            decisions.push(d.clone());
            action_log.push(format!(
                "자동 재생성 ({}) — {}",
                d.action.as_str(),
                d.reason
            ));
            attempt += 1;
            continue;
        }
        if is_regen {
            // 상한 도달 — 보류 (사람 판단: 여전히 품질 미달).
            let d = map_error_to_action("gate_regen", detail, attempt);
            decisions.push(d.clone());
            action_log.push(format!(
                "재생성 상한 도달({attempt}회) — 보류: {}",
                d.reason
            ));
            return RecoveryLoopReport {
                attempts: attempt as usize,
                max_regen,
                decisions,
                final_status: "held".into(),
                action_log,
            };
        }
        // Regenerate 이외의 조치 — 루프 종료.
        if outcome.action.is_some() {
            let d = map_error_to_action("gate_action", detail, attempt);
            decisions.push(d.clone());
            action_log.push(format!("조치 적용: {}", d.reason));
        }
        break;
    }

    let final_status = if current.len() == w * h * 4 {
        "done".to_string()
    } else {
        "unknown".to_string()
    };
    RecoveryLoopReport {
        attempts: attempt as usize,
        max_regen,
        decisions,
        final_status,
        action_log,
    }
}

// ── 테스트 ───────────────────────────────────────────────────────────

#[cfg(test)]
mod tests {
    use super::*;
    use crate::gates::{GateAction, GateOutcome, GatePolicy, GateVerdict};

    /// ① Transient → Retry (자동 재시도).
    #[test]
    fn transient_maps_to_retry() {
        let d = map_error_to_action("transient", "전송 실패 — 시드 갱신 재시도", 0);
        assert_eq!(d.action, RecoveryAction::Retry);
        assert!(d.automatic);
    }

    /// ② 매트 폴백 → Fallback (조치 기록 보존 — 조용한 폴백 금지).
    #[test]
    fn matte_fallback_maps_to_fallback_with_log() {
        let d = map_error_to_action("matte_fallback", "painted-key 검출 실패 — 마젠타 폴백", 0);
        assert!(
            matches!(d.action, RecoveryAction::Fallback { .. }),
            "매트 폴백은 Fallback이다"
        );
        assert!(d.automatic, "자동 폴백은 기록 보존하며 자동 흐른다");
        assert!(
            d.action.as_str() == "fallback",
            "조치 기록 보존 — as_str로 추적 가능"
        );
    }

    /// ③ content_contaminated → Hold (사람 판단 필요).
    #[test]
    fn content_contamination_maps_to_hold() {
        let d = map_error_to_action("content_contaminated", "dHash ≥75% — 앵커 복제 의심", 0);
        assert!(matches!(d.action, RecoveryAction::Hold { .. }));
        assert!(!d.automatic, "오염은 사람 판단 필요 — 자동 흐름 금지");
    }

    /// ④ Fatal → Fail (확정 실패).
    #[test]
    fn fatal_maps_to_fail() {
        let d = map_error_to_action("fatal", "checkpoint not found", 0);
        assert!(matches!(d.action, RecoveryAction::Fail { .. }));
        assert!(!d.automatic);
    }

    /// 미지정 오류 유형 → Hold (조용한 통과 금지).
    #[test]
    fn unknown_error_type_maps_to_hold() {
        let d = map_error_to_action("unknown_kind", "some error", 0);
        assert!(matches!(d.action, RecoveryAction::Hold { .. }));
        assert!(d.reason.contains("미지정"));
    }

    /// 게이트 Warn+Regenerate 1회 상한 — 상한 초과 시 Hold.
    #[test]
    fn gate_regen_exceeds_limit_maps_to_hold() {
        let d = map_error_to_action("gate_regen", "여전히 warn", 1);
        assert!(matches!(d.action, RecoveryAction::Hold { .. }));
    }

    /// 입력 보호 — sha256 지문 기록 (결정론: 같은 입력 → 같은 지문).
    #[test]
    fn input_fingerprint_is_deterministic() {
        let dir = std::env::temp_dir().join(format!("asm-rec-{}", std::process::id()));
        std::fs::create_dir_all(&dir).unwrap();
        let f = dir.join("input.png");
        std::fs::write(&f, b"test data for sha256").unwrap();
        let mut guard = InputGuard::new();
        let h1 = guard.fingerprint(&f).unwrap();
        let h2 = guard.fingerprint(&f).unwrap();
        assert_eq!(h1, h2, "같은 입력 → 같은 sha256");
        assert_eq!(h1.len(), 64, "sha256 hex = 64자");
        std::fs::remove_dir_all(&dir).ok();
    }

    /// 입력 보호 — 출력 겹침 거절 (자기 복제 방지).
    #[test]
    fn output_overlap_is_rejected() {
        let dir = std::env::temp_dir().join(format!("asm-rec-ol-{}", std::process::id()));
        std::fs::create_dir_all(&dir).unwrap();
        let input = dir.join("input.png");
        std::fs::write(&input, b"data").unwrap();
        let mut guard = InputGuard::new();
        guard.fingerprint(&input).unwrap();

        // 출력 = 입력 파일 그 자체 → 거절.
        let err = guard.check_output_overlap(&input).unwrap_err();
        assert!(err.contains("자기 복제 방지"), "{err}");

        // 출력 = 다른 파일 → 허용.
        let other = dir.join("output.png");
        assert!(guard.check_output_overlap(&other).is_ok());
        std::fs::remove_dir_all(&dir).ok();
    }

    /// 심링크 추적 — 심링크 경로와 실제 경로가 같은 파일임을 해소.
    #[cfg(unix)]
    #[test]
    fn symlink_is_resolved() {
        use std::os::unix::fs::symlink;
        let dir = std::env::temp_dir().join(format!("asm-rec-sy-{}", std::process::id()));
        std::fs::create_dir_all(&dir).unwrap();
        let real = dir.join("real.png");
        std::fs::write(&real, b"real content").unwrap();
        let link = dir.join("link.png");
        symlink(&real, &link).unwrap();
        let mut guard = InputGuard::new();
        let h_real = guard.fingerprint(&real).unwrap();
        let h_link = guard.fingerprint(&link).unwrap();
        assert_eq!(h_real, h_link, "심링크와 실제 파일은 같은 지문");
        std::fs::remove_dir_all(&dir).ok();
    }

    /// sha256 — 알려진 테스트 벡터 (FIPS 180-4: "abc" → ba7816bf...).
    #[test]
    fn sha256_known_vector() {
        let h = sha256_hex(b"abc");
        assert_eq!(
            h,
            "ba7816bf8f01cfea414140de5dae2223b00361a396177a9cb410ff61f20015ad"
        );
    }

    /// sha256 — 빈 입력 표준 벡터 (FIPS 180-4: "" → e3b0c4...).
    /// 패딩 경로의 최소 케이스 — 길이 0에서도 64바이트 다이제스트가 나와야 한다.
    #[test]
    fn sha256_empty_string_vector() {
        assert_eq!(
            sha256_hex(b""),
            "e3b0c44298fc1c149afbf4c8996fb92427ae41e4649b934ca495991b7852b855"
        );
    }

    /// 정션 추적 (Windows) — 심링크 테스트의 Windows 대응.
    /// Windows 정션은 디렉터리만 가리키므로 실 파일을 디렉터리 아래 두고
    /// 같은 파일을 경로 두 가지로 지문 찍는다 — canonicalize가 정션을
    /// 해소하지 못하면 두 지문이 갈린다.
    #[cfg(windows)]
    #[test]
    fn junction_is_resolved() {
        // 정션 생성은 mklink /J — 권한 불필요(symlink_dir은 개발자 모드·관리자
        // 권한을 요구해 일반 기기에서 os error 1314로 불안정하다).
        let dir = std::env::temp_dir().join(format!("asm-rec-jn-{}", std::process::id()));
        std::fs::create_dir_all(&dir).unwrap();
        let real_dir = dir.join("real");
        std::fs::create_dir_all(&real_dir).unwrap();
        std::fs::write(real_dir.join("file.png"), b"junction content").unwrap();
        let link = dir.join("link");
        let out = std::process::Command::new("cmd")
            .args([
                "/C",
                "mklink",
                "/J",
                &format!("\\\\?\\{}", link.display()),
                &format!("\\\\?\\{}", real_dir.display()),
            ])
            .output()
            .expect("mklink 실행");
        assert!(
            out.status.success(),
            "정션 생성 실패: {}",
            String::from_utf8_lossy(&out.stderr)
        );
        let mut guard = InputGuard::new();
        let h_real = guard.fingerprint(&real_dir.join("file.png")).unwrap();
        let h_link = guard.fingerprint(&link.join("file.png")).unwrap();
        assert_eq!(h_real, h_link, "정션 경로와 실제 경로는 같은 지문");
        std::fs::remove_dir_all(&dir).ok();
    }

    /// 출력 겹침 — 하위 디렉터리 2케이스:
    /// (1) 출력 디렉터리가 입력 파일을 포함 → 거절,
    /// (2) 출력 경로가 입력 파일 경로의 하위(파일을 디렉터리처럼 쓰는 이상 경로)
    ///     → 거절. 형제 경로는 여전히 허용.
    #[test]
    fn output_overlap_subdir_cases() {
        let dir = std::env::temp_dir().join(format!("asm-rec-sd-{}", std::process::id()));
        let nested = dir.join("nested");
        std::fs::create_dir_all(&nested).unwrap();
        let input = nested.join("in.png");
        std::fs::write(&input, b"nested data").unwrap();
        // 케이스 2용 접두 파일 — 루트 바로 아래.
        let flat_input = dir.join("in.png");
        std::fs::write(&flat_input, b"flat data").unwrap();
        let mut guard = InputGuard::new();
        guard.fingerprint(&input).unwrap();
        guard.fingerprint(&flat_input).unwrap();

        // 케이스 1 — 출력 디렉터리(dir/nested)가 입력 파일을 포함 → 거절.
        let err = guard
            .check_output_overlap(&nested)
            .expect_err("입력을 포함하는 출력 디렉터리는 거절");
        assert!(err.contains("포함"), "{err}");

        // 형제 디렉터리 출력은 허용 — 정상 경로가 오경보하지 않는다.
        let sibling = dir.join("other").join("out.png");
        assert!(guard.check_output_overlap(&sibling).is_ok());

        // 케이스 2 — 출력 경로가 입력 파일 경로의 하위 → 거절. 출력이 아직
        // 존재하지 않아 canonicalize가 폴백하는 상황(verbatim 입력 vs 평문
        // 출력 접두 불일치 — Case 47 수정 전엔 조용히 통과했다).
        let under_file = flat_input.join("inner").join("out.png");
        let err2 = guard
            .check_output_overlap(&under_file)
            .expect_err("입력 파일 경로 아래 출력은 거절");
        assert!(err2.contains("내부"), "{err2}");

        // 대소문자(Windows) — 같은 파일 다른 표기는 Windows에서 같은 경로다.
        // 접지 않으면 폴백 비교에서 거짓 음성(놓침)이 생긴다 (카드 ③ 결정).
        #[cfg(windows)]
        {
            let case_variant = dir.join("IN.PNG").join("inner").join("out.png");
            let err3 = guard
                .check_output_overlap(&case_variant)
                .expect_err("대소문자만 다른 입력 경로 아래 출력도 거절");
            assert!(err3.contains("내부"), "{err3}");
        }

        std::fs::remove_dir_all(&dir).ok();
    }

    /// 정션 경유 간접 겹침(Windows) — 생성 전 원문 비교로 못 잡는 케이스.
    /// 출력 경로가 정션을 통해 입력과 같은 실경로로 이어지면 기록 직후
    /// 재검증(verify_output_after_write)이 canonicalize로 잡는다.
    #[cfg(windows)]
    #[test]
    fn junction_indirect_overlap_caught_after_write() {
        let dir = std::env::temp_dir().join(format!("asm-rec-jio-{}", std::process::id()));
        let real = dir.join("real");
        std::fs::create_dir_all(&real).unwrap();
        let input = real.join("in.png");
        std::fs::write(&input, b"precious input").unwrap();
        let mut guard = InputGuard::new();
        let input_hash = guard.fingerprint(&input).unwrap();

        // 생성 전 — 정션이 아직 없으니 원문 비교로는 깨끗하다(간접 겹침의 함정).
        let outj = dir.join("outj");
        assert!(guard.check_output_overlap(&outj).is_ok());

        // 정션 설치 — 출력 디렉터리가 입력 폴더를 가리킨다.
        let out = std::process::Command::new("cmd")
            .args([
                "/C",
                "mklink",
                "/J",
                &format!("\\\\?\\{}", outj.display()),
                &format!("\\\\?\\{}", real.display()),
            ])
            .output()
            .expect("mklink 실행");
        assert!(out.status.success(), "정션 생성 실패: {}", String::from_utf8_lossy(&out.stderr));

        // 케이스 1 — 출력이 정션을 통해 입력 파일 자체에 착지 → 자기 복제 거절.
        let err = guard
            .verify_output_after_write(&outj.join("in.png"))
            .expect_err("정션 경유 자기 복제는 기록 직후 잡혀야 한다");
        assert!(err.contains("기록 후 재검증"), "{err}");

        // 케이스 2 — 출력 디렉터리가 입력을 포함하는 실경로 → 거절.
        let err2 = guard
            .verify_output_after_write(&outj)
            .expect_err("정션 경유 입력 포함 디렉터리도 잡혀야 한다");
        assert!(err2.contains("포함"), "{err2}");

        // 롤백 계약 — 되돌리는 대상은 이번에 쓴 출력뿐. 입력은 절대 지우지 않는다:
        // Err 수순 후 출력 제거 → 입력은 지문 그대로 살아있다.
        // (테스트에선 정션이 출력이었으므로 rmdir로 정션만 제거 — 대상 내용물 무손상)
        let rm = std::process::Command::new("cmd")
            .args(["/C", "rmdir", &format!("\\\\?\\{}", outj.display())])
            .output()
            .expect("rmdir 실행");
        assert!(rm.status.success(), "정션 제거 실패: {}", String::from_utf8_lossy(&rm.stderr));
        assert!(!outj.exists(), "정션만 제거됐다");
        assert!(input.exists(), "입력 파일은 절대 지워지지 않는다");
        assert_eq!(
            guard.fingerprint(&input).unwrap(),
            input_hash,
            "입력 무결성 유지"
        );
        std::fs::remove_dir_all(&dir).ok();
    }

    /// 재검증 기본 — 겹침 없는 정상 출력은 Ok, 없는 출력은 계약 위반 loud.
    #[test]
    fn verify_after_write_normal_and_missing() {
        let dir = std::env::temp_dir().join(format!("asm-rec-va-{}", std::process::id()));
        std::fs::create_dir_all(&dir).unwrap();
        let input = dir.join("in.png");
        std::fs::write(&input, b"data").unwrap();
        let mut guard = InputGuard::new();
        guard.fingerprint(&input).unwrap();

        let output = dir.join("out").join("result.png");
        std::fs::create_dir_all(output.parent().unwrap()).unwrap();
        std::fs::write(&output, b"generated").unwrap();
        assert!(guard.verify_output_after_write(&output).is_ok());

        // 기록 직후 호출 계약 — 없는 경로는 loud(호출 순서 실수를 잡는다).
        let missing = dir.join("out").join("never-written.png");
        let err = guard.verify_output_after_write(&missing).unwrap_err();
        assert!(err.contains("기록 직후 호출 계약"), "{err}");
        std::fs::remove_dir_all(&dir).ok();
    }

    /// 복구 루프 — Regenerate 1회 상한: 첫 Warn → 재생성 → Pass.
    #[test]
    fn recovery_loop_regen_then_pass() {
        let policy = GatePolicy { strict: false };
        let render = |_rgba: Vec<u8>, attempt: u8| -> (Vec<u8>, GateOutcome) {
            let (verdict, detail) = if attempt == 0 {
                (GateVerdict::Warn, "G8 Warn — 1회 재생성 후 재판정".to_string())
            } else {
                (GateVerdict::Pass, "G8 Pass — 품질 달성".to_string())
            };
            (
                vec![255u8; 32 * 32 * 4],
                GateOutcome {
                    gate: crate::gates::GateId::G8Tile,
                    verdict,
                    action: Some(GateAction::Regenerate),
                    detail,
                },
            )
        };
        let report = recovery_loop(&[], 32, 32, &policy, 1, &render);
        assert_eq!(report.final_status, "done");
        assert!(report.action_log.len() >= 2, "자동 조치 기록 보존");
        assert_eq!(report.attempts, 1, "재생성 1회");
    }

    /// 복구 루프 — Regenerate 상한 초과 → held (사람 판단).
    #[test]
    fn recovery_loop_regen_limit_holds() {
        let policy = GatePolicy { strict: false };
        let render = |_rgba: Vec<u8>, _attempt: u8| -> (Vec<u8>, GateOutcome) {
            (
                vec![255u8; 32 * 32 * 4],
                GateOutcome {
                    gate: crate::gates::GateId::G8Tile,
                    verdict: GateVerdict::Warn,
                    action: Some(GateAction::Regenerate),
                    detail: "여전히 warn — 상한 초과 예상".into(),
                },
            )
        };
        let report = recovery_loop(&[], 32, 32, &policy, 1, &render);
        assert_eq!(report.final_status, "held", "상한 초과 → 보류");
        assert!(
            report.action_log.iter().any(|l| l.contains("보류")),
            "보류 기록이 action_log에 남는다"
        );
    }
}
