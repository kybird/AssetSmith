//! Kenney 채택 → 출력 복사 + manifest (계획 §4.5 — M4 완료기준 갭 해소).
//!
//! 기존 `kenney_indexer::adopt_assets`는 경로 반환만 했다("복사는 이후 파이프라인
//! 소관"). 이 모듈이 그 복사 단계를 담당한다. 인덱서·검색·컨택트시트는 재사용만 —
//! 파생 규칙은 건드리지 않는다.
//!
//! ## 충돌 정책 (조용한 덮어쓰기 금지 — 명시적 결정)
//! 대상 파일이 이미 존재할 때:
//! - 내용 동일(sha256 일치) → **idempotent 스킵** (`disposition: "unchanged"`).
//!   같은 파일 재채택은 오류가 아니라 멱등 동작이어야 한다(재실행 안전).
//! - 내용 다름 → **loud reject, 배치 전체 사전 거절**. 덮어쓰기도 접미사 변경도
//!   하지 않는다. 접미사 변경(blah-a-2.obj)은 참조 상대경로(obj→mtllib, mtl→
//!   map_Kd)를 깨뜨린다 — 그래서 거절이 정답이다.
//!
//! ## 참조 에셋 규칙 (kenney_packs/extracted 실구조 기반 — 2026-12-12 실측)
//! 실측: 확장자 분포 png 58022 · svg 5994 · fbx 4790 · glb 4782 · obj 4768 ·
//! mtl 4768 … **.gltf 0건 · .bin 0건** — glTF는 전부 self-contained .glb
//! (버퍼·텍스처 내장, 외부 참조 없음). "GLTF format" 디렉터리조차 내용물은 .glb
//! 다(furniture-kit/nature-kit/racing-kit/space-kit 실측). 따라서:
//! - `.glb` → 참조 없음 (self-contained)
//! - `.gltf` → JSON `buffers[].uri` + `images[].uri` 해석(data: URI 스킵) —
//!   실트리에는 없지만 미래 대비 규칙
//! - `.obj` → `mtllib <file>` 라인 → 같은 디렉터리 .mtl (실측: obj:mtl = 4768:4768 = 1:1)
//! - `.mtl` → `map_* <path>` 라인 → 상대경로 텍스처 (실측: `map_Kd Textures/colormap.png`)
//! - 체인은 obj→mtl→텍스처 2단 재귀, 순환 방지 visited 집합.
//!
//! ## 경로 순회 방지
//! 채택 경로(및 참조 에셋)는 canonicalize 후 팩 루트 안에 있어야 한다.
//! `..` 컴포넌트는 명시 거절(명확한 오류 메시지), 심링크로 루트 밖을 가리켜도
//! canonicalize 비교로 잡힌다.
//!
//! ## 복사 검증
//! dest 재독해 바이트 수 일치 + sha256 일치 단언(recovery::sha256_hex 재사용).
//!
//! ## manifest
//! `<out_root>/kenney_manifest.jsonl` — JSONL 어펜드(읽기-수정-쓰기 경쟁 없음).
//! 진짜 복사가 검증된 뒤에만 기록한다. 필드: file(출력 루트 상대)·source(원본
//! 절대)·pack·origin(kenney.nl)·license(CC0 — kenney_meta 계약 동일)·bytes·
//! sha256·role(primary|reference)·disposition(copied|unchanged)·adopted_at.

use std::collections::BTreeSet;
use std::path::{Component, Path, PathBuf};

/// 채택된 파일 1건의 기록.
#[derive(Debug, Clone, serde::Serialize)]
pub struct AdoptedFile {
    /// 출력 루트 기준 상대경로 (예: `kenney/blaster-kit/Models/OBJ format/blaster-a.obj`).
    pub file: String,
    /// 원본 절대경로 (팩 루트 안, canonicalize 해소됨).
    pub source: String,
    /// 팩 디렉터리명 (예: `blaster-kit`).
    pub pack: String,
    /// primary = 사용자가 선택한 파일, reference = 참조 추적으로 따라온 파일.
    pub role: &'static str,
    /// copied = 이번에 새로 복사, unchanged = 이미 동일 내용으로 존재(멱등 스킵).
    pub disposition: &'static str,
    pub bytes: u64,
    pub sha256: String,
}

/// 채택 배치 결과.
#[derive(Debug, serde::Serialize)]
pub struct AdoptReport {
    pub files: Vec<AdoptedFile>,
    /// manifest 절대경로.
    pub manifest_path: String,
    /// 이번 배치에서 실제로 새로 기록한 바이트 수(unchanged 제외).
    pub copied_bytes: u64,
    pub out_root: String,
}

/// `..` 컴포넌트 포함 여부 — 명시 거절용.
/// Windows verbatim 경로(`\\?\`, canonicalize 반환값)는 컴포넌트 파서가 `..`를
/// 특수 취급하지 않아 ParentDir로 잡히지 않는다(실측 — 검사가 새어나가
/// canonicalize의 "파일 없음" 오류로 가던 버그). 접두를 벗긴 문자열로 재파싱해
/// 검사한다 — 사용자 입력·참조 경로 양쪽 다 잡힌다.
fn has_parent_dir(p: &Path) -> bool {
    let s = p.to_string_lossy();
    let stripped = s.strip_prefix(r"\\?\UNC\").map(|r| format!(r"\\{r}"));
    let plain = stripped
        .as_deref()
        .or(s.strip_prefix(r"\\?\"))
        .unwrap_or(&s);
    Path::new(plain)
        .components()
        .any(|c| matches!(c, Component::ParentDir))
}

/// 사용자 표시용 경로 — Windows verbatim 접두(`\\?\`) 제거.
fn display_path(p: &Path) -> String {
    let s = p.to_string_lossy();
    if let Some(rest) = s.strip_prefix(r"\\?\UNC\") {
        return format!(r"\\{rest}");
    }
    s.strip_prefix(r"\\?\")
        .unwrap_or(&s)
        .to_string()
        .replace('\\', "/")
}

/// 경로가 루트 안에 있는지 — canonicalize 비교 (심링크 탈출까지 잡음).
fn ensure_inside(path: &Path, root_canon: &Path, label: &str) -> Result<PathBuf, String> {
    if has_parent_dir(path) {
        return Err(format!(
            "경로 순회 거절({label}): '..' 컴포넌트 포함 — {path:?}"
        ));
    }
    let resolved = path
        .canonicalize()
        .map_err(|e| format!("경로 해소 실패({label}): {path:?}: {e}"))?;
    if !resolved.starts_with(root_canon) {
        return Err(format!(
            "경로 순회 거절({label}): 인덱스(팩) 루트 밖 — {path:?} → {resolved:?}"
        ));
    }
    Ok(resolved)
}

/// .mtl 텍스처 참조 파싱 — `map_Kd Textures/colormap.png` 류.
/// 옵션 토큰(`-s 1 1 1` 등)이 있으면 마지막 토큰이 파일명이다.
fn mtl_texture_refs(text: &str) -> Vec<String> {
    let mut out = Vec::new();
    for line in text.lines() {
        let t = line.trim();
        let is_map = t.starts_with("map_")
            || t.starts_with("bump ")
            || t.starts_with("disp ")
            || t.starts_with("refl ");
        if !is_map {
            continue;
        }
        if let Some(name) = t.split_whitespace().last() {
            // data: URI 등 규칙 밖은 스킵.
            if !name.is_empty() && !name.starts_with("data:") {
                out.push(name.to_string());
            }
        }
    }
    out
}

/// .obj의 mtllib 참조 — `mtllib blaster-a.mtl`.
fn obj_mtllib(text: &str) -> Option<String> {
    for line in text.lines() {
        let t = line.trim();
        if let Some(rest) = t.strip_prefix("mtllib") {
            let name = rest.trim().split_whitespace().last().unwrap_or("");
            if !name.is_empty() {
                return Some(name.to_string());
            }
        }
    }
    None
}

/// .gltf(JSON)의 외부 참조 — buffers[].uri + images[].uri (data: URI 스키ップ).
fn gltf_external_refs(text: &str) -> Vec<String> {
    let mut out = Vec::new();
    if let Ok(v) = serde_json::from_str::<serde_json::Value>(text) {
        for key in ["buffers", "images"] {
            if let Some(arr) = v.get(key).and_then(|x| x.as_array()) {
                for item in arr {
                    if let Some(uri) = item.get("uri").and_then(|u| u.as_str()) {
                        if !uri.starts_with("data:") {
                            out.push(uri.to_string());
                        }
                    }
                }
            }
        }
    }
    out
}

/// 참조 에셋 규칙 — 파일 1건이 직접 참조하는 파일들(1단).
fn direct_references(path: &Path) -> Result<Vec<PathBuf>, String> {
    let ext = path
        .extension()
        .and_then(|e| e.to_str())
        .map(|s| s.to_ascii_lowercase())
        .unwrap_or_default();
    match ext.as_str() {
        "glb" => Ok(Vec::new()), // self-contained — 실측: .bin 0건
        "gltf" => {
            let text = std::fs::read_to_string(path)
                .map_err(|e| format!("gltf 읽기 실패 {path:?}: {e}"))?;
            let dir = path.parent().unwrap_or(Path::new("."));
            Ok(gltf_external_refs(&text)
                .into_iter()
                .map(|u| dir.join(u))
                .collect())
        }
        "obj" => {
            let text = std::fs::read_to_string(path)
                .map_err(|e| format!("obj 읽기 실패 {path:?}: {e}"))?;
            let dir = path.parent().unwrap_or(Path::new("."));
            // mtllib 우선, 없으면 같은 스텝 .mtl 관습 (Kenney는 항상 mtllib 기록).
            let mtl = obj_mtllib(&text)
                .map(|n| dir.join(n))
                .unwrap_or_else(|| {
                    let stem = path
                        .file_stem()
                        .map(|s| s.to_string_lossy().to_string())
                        .unwrap_or_default();
                    dir.join(format!("{stem}.mtl"))
                });
            Ok(vec![mtl])
        }
        "mtl" => {
            let text = std::fs::read_to_string(path)
                .map_err(|e| format!("mtl 읽기 실패 {path:?}: {e}"))?;
            let dir = path.parent().unwrap_or(Path::new("."));
            Ok(mtl_texture_refs(&text)
                .into_iter()
                .map(|u| dir.join(u))
                .collect())
        }
        _ => Ok(Vec::new()), // png·fbx·dae 등 — 참조 규칙 없음(문서화됨)
    }
}

/// 참조 체인 전개 — obj→mtl→텍스처 2단, 순환 방지. 존재하지 않는 참조는 무시
/// 하지 않고 오류로 보고한다(참조가 깨진 채택은 반쪽짜리 산출물).
fn collect_references(
    primary_canon: &Path,
    root_canon: &Path,
    visited: &mut BTreeSet<PathBuf>,
) -> Result<Vec<PathBuf>, String> {
    let mut refs = Vec::new();
    for r in direct_references(primary_canon)? {
        // 존재하지 않는 참조 후보(대소문자 차이 등)는 canonicalize 실패로 잡힘.
        if has_parent_dir(&r) {
            return Err(format!("참조 경로 순회 거절: '..' 포함 — {r:?}"));
        }
        if !r.exists() {
            return Err(format!("참조 에셋 없음: {r:?} (obj→mtllib/mtl→map_* 규칙으로 추적됨)"));
        }
        let canon = ensure_inside(&r, root_canon, "참조")?;
        if visited.insert(canon.clone()) {
            // mtl이 참조하는 텍스처까지 2단 재귀 (텍스처는 규칙상 leaf).
            let mut sub = collect_references(&canon, root_canon, visited)?;
            refs.append(&mut sub);
            refs.push(canon);
        }
    }
    Ok(refs)
}

/// 파일 복사 + 검증 — 바이트 수·sha256 일치 단언.
fn copy_verified(src: &Path, dst: &Path) -> Result<(u64, String), String> {
    let src_bytes = std::fs::read(src).map_err(|e| format!("원본 읽기 실패 {src:?}: {e}"))?;
    if let Some(parent) = dst.parent() {
        std::fs::create_dir_all(parent).map_err(|e| format!("출력 디렉터리 생성 실패 {parent:?}: {e}"))?;
    }
    std::fs::write(dst, &src_bytes).map_err(|e| format!("복사 실패 {dst:?}: {e}"))?;
    let dst_bytes = std::fs::read(dst).map_err(|e| format!("복사본 재독 실패 {dst:?}: {e}"))?;
    if dst_bytes.len() != src_bytes.len() {
        return Err(format!(
            "복사 검증 실패(바이트 수): {src:?} {} ≠ {dst:?} {}",
            src_bytes.len(),
            dst_bytes.len()
        ));
    }
    let sum = crate::recovery::sha256_hex(&src_bytes);
    let dst_sum = crate::recovery::sha256_hex(&dst_bytes);
    if sum != dst_sum {
        return Err(format!("복사 검증 실패(sha256 불일치): {dst:?}"));
    }
    Ok((src_bytes.len() as u64, sum))
}

/// 채택 배치 — 사전 검증(순회·존재·충돌) → 복사+검증 → manifest 기록.
///
/// 충돌은 복사 전 전부 검사한다(사전 거절 — 반쪽짜리 배치 방지). manifest는
/// 전 파일 검증 후 어펜드한다.
pub fn adopt(
    rel_paths: &[String],
    pack_root: &Path,
    out_root: &Path,
) -> Result<AdoptReport, String> {
    if rel_paths.is_empty() {
        return Err("선택한 자산이 없다 (loud reject)".into());
    }
    if has_parent_dir(pack_root) {
        return Err(format!("경로 순회 거절(pack_root): '..' 포함 — {pack_root:?}"));
    }
    let pack_canon = pack_root
        .canonicalize()
        .map_err(|e| format!("팩 루트 해소 실패 {pack_root:?}: {e}"))?;
    let pack_name = pack_canon
        .file_name()
        .map(|n| n.to_string_lossy().to_string())
        .unwrap_or_else(|| "pack".into());

    // ── 수집: primary + 참조 체인 ──────────────────────────────────────
    #[derive(Debug)]
    struct Planned {
        source_canon: PathBuf,
        dest: PathBuf, // out_root 기준 상대
        role: &'static str,
    }
    let mut planned: Vec<Planned> = Vec::new();
    let mut seen: BTreeSet<PathBuf> = BTreeSet::new();

    for rel in rel_paths {
        let raw = PathBuf::from(rel);
        // ".."는 원문 문자열에서 조기 검사 — verbatim 베이스에 붙인 join이
        // ".."를 정규화해버리므로(실측) join 뒤에서는 이미 흔적이 없다.
        if has_parent_dir(&raw) {
            return Err(format!("경로 순회 거절(채택): '..' 컴포넌트 포함 — {rel:?}"));
        }
        let canon = ensure_inside(&pack_canon.join(&raw), &pack_canon, "채택")?;
        if !canon.is_file() {
            return Err(format!("채택 대상이 파일이 아님: {rel:?}"));
        }
        let rel_in_pack = canon
            .strip_prefix(&pack_canon)
            .map_err(|e| format!("상대경로 산출 실패 {canon:?}: {e}"))?
            .to_string_lossy()
            .to_string();
        if seen.insert(canon.clone()) {
            planned.push(Planned {
                source_canon: canon.clone(),
                dest: PathBuf::from("kenney").join(&rel_in_pack),
                role: "primary",
            });
            let mut visited = BTreeSet::new();
            visited.insert(canon.clone());
            for r in collect_references(&canon, &pack_canon, &mut visited)? {
                let r_rel = r
                    .strip_prefix(&pack_canon)
                    .map_err(|e| format!("상대경로 산출 실패 {r:?}: {e}"))?
                    .to_string_lossy()
                    .to_string();
                if seen.insert(r.clone()) {
                    planned.push(Planned {
                        source_canon: r,
                        dest: PathBuf::from("kenney").join(&r_rel),
                        role: "reference",
                    });
                }
            }
        }
    }

    // ── 사전 충돌 검사 (loud — 조용한 덮어쓰기 금지) ────────────────────
    std::fs::create_dir_all(out_root)
        .map_err(|e| format!("출력 루트 생성 실패 {out_root:?}: {e}"))?;
    let mut hash_cache: std::collections::HashMap<PathBuf, String> = std::collections::HashMap::new();
    for p in &planned {
        let dst = out_root.join(&p.dest);
        if dst.exists() {
            if !dst.is_file() {
                return Err(format!(
                    "충돌(loud reject): 대상이 디렉터리다 — {dst:?}. 조용한 덮어쓰기는 없다."
                ));
            }
            let src_sum = if let Some(s) = hash_cache.get(&p.source_canon) {
                s.clone()
            } else {
                let b = std::fs::read(&p.source_canon)
                    .map_err(|e| format!("원본 읽기 실패 {p:?}: {e}"))?;
                let s = crate::recovery::sha256_hex(&b);
                hash_cache.insert(p.source_canon.clone(), s.clone());
                s
            };
            let dst_bytes =
                std::fs::read(&dst).map_err(|e| format!("기존 파일 읽기 실패 {dst:?}: {e}"))?;
            if crate::recovery::sha256_hex(&dst_bytes) != src_sum {
                return Err(format!(
                    "충돌(loud reject): 같은 이름 다른 내용 — {dst:?}. \
                     정책: 동일 내용은 멱등 스킵, 다른 내용은 거절(덮어쓰기·접미사 변경 없음 — \
                     참조 상대경로 보호). 다른 출력 루트를 쓰거나 기존 파일을 먼저 치우시오."
                ));
            }
        }
    }

    // ── 복사 + 검증 + 기록 직후 재검증 ─────────────────────────────────
    // 입력 지문 — 소스 파일 전부. 기록 직후 재검증(정션 경유 간접 겹침 —
    // 소건 재작업 2026-12-12 연결)이 이 지문들과 dest 실경로를 대조한다.
    let mut guard = crate::recovery::InputGuard::new();
    for p in &planned {
        guard
            .fingerprint(&p.source_canon)
            .map_err(|e| format!("소스 지문 실패 {}: {e}", p.source_canon.display()))?;
    }

    let mut files: Vec<AdoptedFile> = Vec::new();
    let mut copied_bytes = 0u64;
    let mut written_dsts: Vec<PathBuf> = Vec::new();
    for p in &planned {
        let dst = out_root.join(&p.dest);
        let disposition = if dst.exists() { "unchanged" } else { "copied" };
        let (bytes, sum) = copy_verified(&p.source_canon, &dst)?;
        written_dsts.push(dst);
        if disposition == "copied" {
            copied_bytes += bytes;
        }
        files.push(AdoptedFile {
            file: p.dest.to_string_lossy().replace('\\', "/"),
            source: display_path(&p.source_canon),
            pack: pack_name.clone(),
            role: p.role,
            disposition,
            bytes,
            sha256: sum,
        });
    }

    // 기록 직후 재검증 — dest 실경로가 소스(입력) 지문 경로와 겹치면
    // (out_root가 정션으로 팩 안을 가리키는 등) 이번 배치 기록을 되돌리고
    // loud 실패한다. 되돌릴 때 소스와 동일 실경로는 절대 미삭제(입력 보호 우선).
    for dst in &written_dsts {
        if let Err(e) = guard.verify_output_after_write(dst) {
            let removed = guard.rollback_written_outputs(&written_dsts);
            return Err(format!(
                "채택 기록 후 겹침 재검증 실패 — 기록 롤백({}파일 제거, 소스 미삭제): {e}",
                removed.len()
            ));
        }
    }

    // ── manifest 기록 (검증된 뒤에만) ──────────────────────────────────
    let adopted_at = std::time::SystemTime::now()
        .duration_since(std::time::UNIX_EPOCH)
        .map(|d| d.as_secs())
        .unwrap_or(0);
    let manifest_path = out_root.join("kenney_manifest.jsonl");
    use std::io::Write;
    let mut mf = std::fs::OpenOptions::new()
        .create(true)
        .append(true)
        .open(&manifest_path)
        .map_err(|e| format!("manifest 열기 실패 {manifest_path:?}: {e}"))?;
    for f in &files {
        let line = serde_json::json!({
            "file": f.file,
            "source": f.source,
            "pack": f.pack,
            "origin": "kenney.nl",
            "license": "CC0",
            "bytes": f.bytes,
            "sha256": f.sha256,
            "role": f.role,
            "disposition": f.disposition,
            "adopted_at_epoch": adopted_at,
        });
        writeln!(mf, "{line}").map_err(|e| format!("manifest 기록 실패: {e}"))?;
    }

    Ok(AdoptReport {
        files,
        manifest_path: manifest_path.to_string_lossy().replace('\\', "/"),
        copied_bytes,
        out_root: out_root.to_string_lossy().replace('\\', "/"),
    })
}

#[cfg(test)]
mod tests {
    use super::*;

    /// 임시 디렉터리 헬퍼 — 테스트만 임시 디렉터리에서 실행(안전 규칙).
    fn tempdir(tag: &str) -> PathBuf {
        let base = std::env::temp_dir().join(format!(
            "adopt-test-{tag}-{}",
            std::time::SystemTime::now()
                .duration_since(std::time::UNIX_EPOCH)
                .unwrap()
                .as_nanos()
        ));
        std::fs::create_dir_all(&base).unwrap();
        base
    }

    /// 실구조 재현: blaster-kit/Models/OBJ format/{blaster-a.obj, .mtl, Textures/colormap.png}
    fn build_obj_pack(root: &Path) -> PathBuf {
        let dir = root.join("blaster-kit/Models/OBJ format");
        std::fs::create_dir_all(dir.join("Textures")).unwrap();
        std::fs::write(dir.join("blaster-a.obj"), "# Kenney\n\nmtllib blaster-a.mtl\n\nv 0 0 0\n").unwrap();
        std::fs::write(
            dir.join("blaster-a.mtl"),
            "newmtl colormap\nKd 1 1 1\nmap_Kd Textures/colormap.png\n",
        )
        .unwrap();
        std::fs::write(dir.join("Textures/colormap.png"), b"PNGDATA-colormap").unwrap();
        dir
    }

    #[test]
    fn reference_chain_obj_mtl_texture() {
        let root = tempdir("chain");
        let dir = build_obj_pack(&root);
        let mut visited = BTreeSet::new();
        let obj = dir.join("blaster-a.obj");
        visited.insert(obj.canonicalize().unwrap());
        let refs = collect_references(&obj.canonicalize().unwrap(), &root.canonicalize().unwrap(), &mut visited)
            .unwrap();
        let names: Vec<String> = refs
            .iter()
            .map(|p| p.file_name().unwrap().to_string_lossy().to_string())
            .collect();
        assert!(names.contains(&"blaster-a.mtl".to_string()), "{names:?}");
        assert!(names.contains(&"colormap.png".to_string()), "{names:?}");
        assert_eq!(refs.len(), 2, "obj→mtl→텍스처 체인: {names:?}");
        std::fs::remove_dir_all(&root).unwrap();
    }

    #[test]
    fn glb_has_no_external_references() {
        let root = tempdir("glb");
        let dir = root.join("p/GLB format");
        std::fs::create_dir_all(&dir).unwrap();
        std::fs::write(dir.join("idle.glb"), b"glTF-binary-fake").unwrap();
        assert!(direct_references(&dir.join("idle.glb")).unwrap().is_empty());
        std::fs::remove_dir_all(&root).unwrap();
    }

    #[test]
    fn gltf_json_uri_refs_with_data_uri_skip() {
        let root = tempdir("gltf");
        let dir = root.join("p");
        std::fs::create_dir_all(&dir).unwrap();
        std::fs::write(
            dir.join("m.gltf"),
            r#"{"buffers":[{"uri":"m.bin"},{"byteLength":4}],"images":[{"uri":"tex/albedo.png"},{"uri":"data:image/png;base64,AAA"}]}"#,
        )
        .unwrap();
        std::fs::create_dir_all(dir.join("tex")).unwrap();
        std::fs::write(dir.join("m.bin"), b"BIN").unwrap();
        std::fs::write(dir.join("tex/albedo.png"), b"IMG").unwrap();
        let refs = direct_references(&dir.join("m.gltf")).unwrap();
        assert_eq!(refs.len(), 2, "data: URI는 스킵 — {refs:?}");
        std::fs::remove_dir_all(&root).unwrap();
    }

    #[test]
    fn mtl_parser_takes_last_token_as_filename() {
        let refs = mtl_texture_refs(
            "newmtl m\nmap_Kd -s 1 1 1 Textures/a.png\nmap_bump Textures/b.png\nKd 1 1 1\n",
        );
        assert_eq!(refs, vec!["Textures/a.png", "Textures/b.png"]);
    }

    #[test]
    fn adopt_copies_and_manifest_records() {
        let root = tempdir("adopt");
        let pack = build_obj_pack(&root);
        let out = root.join("out");
        let report = adopt(
            &["Models/OBJ format/blaster-a.obj".to_string()],
            &pack.parent().unwrap().parent().unwrap(), // blaster-kit
            &out,
        )
        .unwrap();
        // 3건: obj(primary) + mtl + 텍스처(reference) — 참조 상대경로 유지.
        assert_eq!(report.files.len(), 3, "{:?}", report.files);
        // dest = <out_root>/kenney/<팩루트 상대경로> — packRoot가 팩 1개면 팩명은
        // 없다(모듈 문서 규칙). packRoot=extracted 전체면 rel에 팩명이 이미 있다.
        let obj = out.join("kenney/Models/OBJ format/blaster-a.obj");
        let mtl = out.join("kenney/Models/OBJ format/blaster-a.mtl");
        let tex = out.join("kenney/Models/OBJ format/Textures/colormap.png");
        assert!(obj.is_file() && mtl.is_file() && tex.is_file());
        // 복사 검증 — 바이트 수 일치 단언이 통과했다는 것 자체가 AC. 내용도 확인.
        assert_eq!(std::fs::read(&tex).unwrap(), b"PNGDATA-colormap");
        // manifest: kenney.nl · CC0 · 원본 경로.
        let mf = std::fs::read_to_string(out.join("kenney_manifest.jsonl")).unwrap();
        assert_eq!(mf.lines().count(), 3);
        assert!(mf.contains("\"origin\":\"kenney.nl\""));
        assert!(mf.contains("\"license\":\"CC0\""));
        assert!(mf.contains("blaster-a.obj"));
        assert!(mf.contains("\"role\":\"reference\""));
        std::fs::remove_dir_all(&root).unwrap();
    }

    #[test]
    fn readopt_same_content_is_idempotent_not_overwrite() {
        let root = tempdir("idem");
        let pack = build_obj_pack(&root);
        let out = root.join("out");
        let args = ["Models/OBJ format/blaster-a.obj".to_string()];
        adopt(&args, &pack.parent().unwrap().parent().unwrap(), &out).unwrap();
        let again = adopt(&args, &pack.parent().unwrap().parent().unwrap(), &out).unwrap();
        assert!(again
            .files
            .iter()
            .all(|f| f.disposition == "unchanged"), "재채택은 멱등 스킵 — {:?}", again.files);
        assert_eq!(again.copied_bytes, 0);
        // manifest는 배치마다 어펜드 — 3+3 줄.
        let mf = std::fs::read_to_string(out.join("kenney_manifest.jsonl")).unwrap();
        assert_eq!(mf.lines().count(), 6);
        std::fs::remove_dir_all(&root).unwrap();
    }

    #[test]
    fn collision_different_content_loud_rejects_before_copy() {
        let root = tempdir("coll");
        let pack = build_obj_pack(&root);
        let out = root.join("out");
        std::fs::create_dir_all(out.join("kenney/Models/OBJ format")).unwrap();
        // 같은 이름 다른 내용의 기존 파일.
        std::fs::write(out.join("kenney/Models/OBJ format/blaster-a.obj"), b"different").unwrap();
        let err = adopt(
            &["Models/OBJ format/blaster-a.obj".to_string()],
            &pack.parent().unwrap().parent().unwrap(),
            &out,
        )
        .unwrap_err();
        assert!(err.contains("충돌"), "{err}");
        // 사전 거절 — 기존 파일이 변경되지 않았다(조용한 덮어쓰기 금지).
        assert_eq!(
            std::fs::read(out.join("kenney/Models/OBJ format/blaster-a.obj")).unwrap(),
            b"different"
        );
        std::fs::remove_dir_all(&root).unwrap();
    }

    #[test]
    fn traversal_rejected_parent_component() {
        let root = tempdir("trav1");
        let pack = build_obj_pack(&root);
        let out = root.join("out");
        let err = adopt(
            &["../outside.png".to_string()],
            &pack.parent().unwrap().parent().unwrap(),
            &out,
        )
        .unwrap_err();
        assert!(err.contains("경로 순회"), "{err}");
        std::fs::remove_dir_all(&root).unwrap();
    }

    #[test]
    fn traversal_rejected_absolute_outside_root() {
        let root = tempdir("trav2");
        let pack = build_obj_pack(&root);
        let out = root.join("out");
        let outside = root.join("outside.png");
        std::fs::write(&outside, b"x").unwrap();
        let err = adopt(
            &[outside.to_string_lossy().to_string()],
            &pack.parent().unwrap().parent().unwrap(),
            &out,
        )
        .unwrap_err();
        assert!(err.contains("경로 순회"), "{err}");
        std::fs::remove_dir_all(&root).unwrap();
    }

    #[test]
    fn missing_reference_is_loud_error() {
        let root = tempdir("missref");
        let dir = root.join("p/OBJ format");
        std::fs::create_dir_all(&dir).unwrap();
        // mtllib가 가리키는 mtl이 없다 — 반쪽짜리 산출물 방지 위해 거절.
        std::fs::write(dir.join("x.obj"), "mtllib missing.mtl\nv 0 0 0\n").unwrap();
        let mut visited = BTreeSet::new();
        let obj = dir.join("x.obj").canonicalize().unwrap();
        visited.insert(obj.clone());
        let err = collect_references(&obj, &root.canonicalize().unwrap(), &mut visited).unwrap_err();
        assert!(err.contains("참조 에셋 없음"), "{err}");
        std::fs::remove_dir_all(&root).unwrap();
    }

    #[test]
    fn empty_selection_loud_reject() {
        let root = tempdir("empty");
        let err = adopt(&[], &root.join("p"), &root.join("out")).unwrap_err();
        assert!(err.contains("loud reject"), "{err}");
        std::fs::remove_dir_all(&root).unwrap();
    }

    /// Windows 정션 탈출 — 팩 루트 안 정션이 루트 밖을 가리키는 채택은
    /// canonicalize+starts_with 강제점에서 거절된다 (경로 순회의 Windows
    /// 실형태 — '..' 문자열 없이도 탈출은 차단된다).
    #[cfg(windows)]
    #[test]
    fn junction_escape_from_pack_root_is_rejected() {
        let root = tempdir("jesc");
        // 팩 루트: root/pack (빈 팩 — 정션만 담는다).
        let pack = root.join("pack");
        std::fs::create_dir_all(&pack).unwrap();
        // 루트 밖 비밀 파일.
        let outside = root.join("outside");
        std::fs::create_dir_all(&outside).unwrap();
        std::fs::write(outside.join("evil.png"), b"escaped").unwrap();
        // 팩 안 정션 → 밖.
        let jlink = pack.join("jlink");
        let out = std::process::Command::new("cmd")
            .args([
                "/C",
                "mklink",
                "/J",
                &format!("\\\\?\\{}", jlink.display()),
                &format!("\\\\?\\{}", outside.display()),
            ])
            .output()
            .expect("mklink 실행");
        assert!(
            out.status.success(),
            "정션 생성 실패: {}",
            String::from_utf8_lossy(&out.stderr)
        );
        // 채택 경로 "jlink/evil.png" — '..' 없음 → 원문 검사는 통과, 강제점이 잡는다.
        let err = adopt(
            &["jlink/evil.png".to_string()],
            &pack,
            &root.join("out"),
        )
        .unwrap_err();
        assert!(err.contains("경로 순회"), "{err}");
        std::fs::remove_dir_all(&root).unwrap();
    }

    /// 정션 경유 간접 겹침 — out_root 안 정션이 팩(소스) 위로 착지하는 채택은
    /// 기록 직후 재검증에서 loud 거절되고 소스는 무사하다 (소건 재작업 2026-12-12
    /// 실기록 지점 연결 — adopt 진입점 경유).
    #[cfg(windows)]
    #[test]
    fn adopt_junction_landing_on_source_is_rejected_after_write() {
        let root = tempdir("jland");
        let pack = build_obj_pack(&root); // root/blaster-kit/...
        let out_root = root.join("out");
        // 정션 — out_root/kenney → 팩 자신. dest가 소스 위에 착지한다.
        let jlink = out_root.join("kenney");
        std::fs::create_dir_all(&out_root).unwrap();
        let out = std::process::Command::new("cmd")
            .args([
                "/C",
                "mklink",
                "/J",
                &format!("\\\\?\\{}", jlink.display()),
                &format!("\\\\?\\{}", pack.display()),
            ])
            .output()
            .expect("mklink 실행");
        assert!(out.status.success(), "정션 실패: {}", String::from_utf8_lossy(&out.stderr));

        // build_obj_pack은 "Models/OBJ format" 디렉터리를 돌려준다 — 그 자체가
        // 팩 루트다 (다른 테스트들의 parent().parent()와 동일 정합).
        let err = adopt(&["blaster-a.obj".to_string()], &pack, &out_root).unwrap_err();
        assert!(
            err.contains("기록 후 겹침 재검증 실패"),
            "정션 착지 채택은 loud 거절 — {err}"
        );
        // 소스 무사 — 내용 동일 복사라 바이트 보존(지문 재확인).
        let src = pack.join("blaster-a.obj");
        assert!(src.is_file());
        // 뒷정리 — rmdir로 정션만 제거.
        let rm = std::process::Command::new("cmd")
            .args(["/C", "rmdir", &format!("\\\\?\\{}", jlink.display())])
            .output()
            .expect("rmdir 실행");
        assert!(rm.status.success());
        assert!(!jlink.exists());
        std::fs::remove_dir_all(&root).unwrap();
    }

}
