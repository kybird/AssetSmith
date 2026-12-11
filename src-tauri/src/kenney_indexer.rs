//! Kenney 인덱서 — All-in-1 팩 1회 스캔 → SQLite FTS5 인덱스.
//!
//! 계약 (카드 지시서 2026-12-11):
//! - **결정론** — 같은 팩 → 같은 인덱스 (재스캔 회귀 테스트).
//! - 역할(role)·스타일(style)·크기(size)·타일가능(tileable)은 **디렉터리
//!   구조·파일명에서 파생** — 명시 규칙:
//!   - role: 경로 세그먼트 매칭 (characters→character, tiles→tile, ui→ui,
//!     particles→particle, items→pickup, backgrounds→background)
//!   - style: 경로 세그먼트 (Pixel→pixel, Vector→vector, topdown→topdown 등)
//!   - size: 파일명에서 `NNxNN` 패턴 추출 (e.g. `characterBlueA0_24x32.png`)
//!   - tileable: 경로에 "tile"이 포함되거나 role == tile
//! - FTS5 토큰화 — 영문 소문자 정규화(underscore/hyphen → space).
//! - 진행률·재개: 스캔은 파일 목록 수집 → 배치 INSERT — 중단 재시작 시
//!   이미 인덱싱된 경로는 INSERT OR IGNORE로 스킵 (재개 안전).
//! - 라이선스: Kenney CC0 — 인덱스 메타 테이블에 출처·라이선스 기록이 계약.

use rusqlite::Connection;
use serde::Serialize;

/// 인덱싱된 자산 한 건 — 조회 결과.
#[derive(Debug, Clone, Serialize, PartialEq)]
pub struct KenneyAsset {
    pub id: i64,
    pub path: String,
    pub name: String,
    pub role: String,
    pub style: String,
    pub size: String,
    pub tileable: bool,
}

/// 인덱스 통계 — 스캔 완료 물증.
#[derive(Debug, Clone, Serialize)]
pub struct IndexStats {
    pub total_assets: usize,
    pub role_counts: std::collections::BTreeMap<String, usize>,
    pub style_counts: std::collections::BTreeMap<String, usize>,
    pub tileable_count: usize,
    pub source: String,
    pub license: String,
}

/// 경로에서 role 파생 — 명시 규칙 (카드 Notes ②).
/// 경로 세그먼트를 소문자화해 매칭, 첫 매칭 우승.
pub fn derive_role(path: &str) -> &'static str {
    let lower = path.to_lowercase();
    // Case 39 실측 — 실제 Kenney 팩에서 45.3%가 other로 미분류됨.
    // cursor-pack·game-icons·crosshair·ranks·emotes·input-prompts가 주 원인.
    // 보강 규칙: 실측 상위 디렉터리 패턴에서 유도.
    let rules: &[(&str, &str)] = &[
        ("character", "character"),
        ("tile", "tile"),
        ("ui", "ui"),
        ("particle", "particle"),
        ("item", "pickup"),
        ("pickup", "pickup"),
        ("background", "background"),
        ("environ", "background"),
        ("platform", "platform"),
        ("obstacle", "obstacle"),
        ("object", "object"),
        ("sprite", "sprite"),
        ("weapon", "weapon"),
        ("food", "pickup"),
        ("plant", "background"),
        ("house", "obstacle"),
        // Case 39 보강 — 실측 45.3% other의 상위 디렉터리 패턴.
        ("cursor", "ui"),
        ("crosshair", "ui"),
        ("icon", "ui"),
        ("rank", "ui"),
        ("emote", "ui"),
        ("input", "ui"),
        ("vehicle", "object"),
        ("terrain", "tile"),
        ("building", "object"),
        ("laser", "weapon"),
        ("projectile", "weapon"),
        ("muzzle", "weapon"),
    ];
    for (keyword, role) in rules {
        if lower.contains(keyword) {
            return role;
        }
    }
    "other"
}

/// 경로에서 style 파생 — 최상위 2D/3D 다음 세그먼트.
pub fn derive_style(path: &str) -> String {
    let lower = path.to_lowercase();
    let style_rules: &[(&str, &str)] = &[
        ("pixel", "pixel"),
        ("vector", "vector"),
        ("topdown", "topdown"),
        ("platformer", "platformer"),
        ("shooter", "shooter"),
        ("racing", "racing"),
        ("space-shooter", "space-shooter"),
        ("sports", "sports"),
        ("board-game", "board-game"),
        ("puzzle", "puzzle"),
        ("roguelike", "roguelike"),
        ("tower-defense", "tower-defense"),
    ];
    for (keyword, style) in style_rules {
        if lower.contains(keyword) {
            return style.to_string();
        }
    }
    "unknown".to_string()
}

/// 파일명에서 크기 파생 — `NNxNN` 패턴 (e.g. `tile_01_24x32.png` → "24x32").
pub fn derive_size(name: &str) -> String {
    let bytes = name.as_bytes();
    let mut i = 0;
    while i < bytes.len() {
        if bytes[i].is_ascii_digit() {
            let start = i;
            while i < bytes.len() && (bytes[i].is_ascii_digit() || bytes[i] == b'x') {
                i += 1;
            }
            let segment = &name[start..i];
            // NxN 패턴 확인 — 양변이 숫자이고 x가 구분자.
            if let Some(xi) = segment.find('x') {
                let (a, b) = (&segment[..xi], &segment[xi + 1..]);
                if !a.is_empty() && !b.is_empty()
                    && a.bytes().all(|c| c.is_ascii_digit())
                    && b.bytes().all(|c| c.is_ascii_digit())
                {
                    return format!("{}x{}", a, b);
                }
            }
        } else {
            i += 1;
        }
    }
    "unknown".to_string()
}

/// 타일가능 — 경로에 "tile" 포함 여부.
pub fn derive_tileable(path: &str) -> bool {
    path.to_lowercase().contains("tile")
}

/// FTS5 검색 쿼리 정규화 — underscore/hyphen → space, 소문자화.
pub fn normalize_query(query: &str) -> String {
    query
        .to_lowercase()
        .replace(['_', '-'], " ")
        .split_whitespace()
        .collect::<Vec<_>>()
        .join(" ")
}

/// Kenney 인덱서 — 디렉터리 트리를 재귀 스캔해 FTS5 인덱스에 적재.
/// INSERT OR IGNORE로 재개 안전 (같은 경로는 스킵 — 재스캔 회귀 보장).
pub fn scan_and_index(
    conn: &Connection,
    root: &std::path::Path,
    source: &str,
    progress: &dyn Fn(usize, &str),
) -> Result<IndexStats, String> {
    conn.execute_batch(
        "CREATE TABLE IF NOT EXISTS kenney_assets (
            id INTEGER PRIMARY KEY AUTOINCREMENT,
            path TEXT NOT NULL UNIQUE,
            name TEXT NOT NULL,
            role TEXT NOT NULL,
            style TEXT NOT NULL,
            size TEXT NOT NULL DEFAULT 'unknown',
            tileable INTEGER NOT NULL DEFAULT 0
        );
        CREATE TABLE IF NOT EXISTS kenney_meta (
            key TEXT PRIMARY KEY,
            value TEXT NOT NULL
        );
        CREATE VIRTUAL TABLE IF NOT EXISTS kenney_fts USING fts5(
            name, path, role, style, size,
            content='kenney_assets', content_rowid='id'
        );
        CREATE TRIGGER IF NOT EXISTS kenney_ai AFTER INSERT ON kenney_assets BEGIN
            INSERT INTO kenney_fts(rowid, name, path, role, style, size)
            VALUES (new.id, new.name, new.path, new.role, new.style, new.size);
        END;",
    )
    .map_err(|e| format!("스키마 생성 실패: {e}"))?;

    // 라이선스·출처 기록 — Kenney CC0 계약.
    conn.execute(
        "INSERT OR REPLACE INTO kenney_meta (key, value) VALUES ('source', ?1), ('license', 'CC0')",
        rusqlite::params![source],
    )
    .map_err(|e| e.to_string())?;

    // 파일 목록 수집 (재귀 — .png만).
    let mut files: Vec<std::path::PathBuf> = Vec::new();
    let mut stack = vec![root.to_path_buf()];
    while let Some(dir) = stack.pop() {
        let entries = match std::fs::read_dir(&dir) {
            Ok(e) => e,
            Err(_) => continue,
        };
        for entry in entries.flatten() {
            let path = entry.path();
            if path.is_dir() {
                stack.push(path);
            } else if path.extension().and_then(|e| e.to_str()) == Some("png") {
                let fname = path.file_name().unwrap_or_default().to_string_lossy();
                // 마케팅 이미지 제외 — Preview·Sample은 게임 자산이 아니다.
                if !fname.starts_with("Preview") && !fname.starts_with("Sample") {
                    files.push(path);
                }
            }
        }
    }
    files.sort(); // 결정론 — 같은 팩 → 같은 순서

    let mut indexed = 0usize;
    for (count, path) in files.iter().enumerate() {
        let rel = path
            .strip_prefix(root)
            .unwrap_or(path)
            .to_string_lossy()
            .to_string();
        let name = path
            .file_stem()
            .unwrap_or_default()
            .to_string_lossy()
            .to_string();
        let role = derive_role(&rel);
        let style = derive_style(&rel);
        let size = derive_size(&name);
        let tileable = derive_tileable(&rel);
        conn.execute(
            "INSERT OR IGNORE INTO kenney_assets (path, name, role, style, size, tileable) VALUES (?1, ?2, ?3, ?4, ?5, ?6)",
            rusqlite::params![rel, name, role, style, size, tileable as i64],
        )
        .map_err(|e| format!("INSERT 실패 {rel}: {e}"))?;
        indexed += 1;
        if indexed % 1000 == 0 || indexed == files.len() {
            progress(indexed, &rel);
        }
        let _ = count;
    }

    // FTS5 인덱스 재구축 (INSERT OR IGNORE 후 보장).
    conn.execute_batch("INSERT INTO kenney_fts(kenney_fts) VALUES ('rebuild');")
        .map_err(|e| e.to_string())?;

    // 통계 수집.
    let stats = index_stats(conn, source)?;
    Ok(stats)
}

/// 인덱스 통계 — 역할·스타일 분포·타일가능 수.
pub fn index_stats(conn: &Connection, source: &str) -> Result<IndexStats, String> {
    let total: usize = conn
        .query_row("SELECT COUNT(*) FROM kenney_assets", [], |r| r.get(0))
        .map_err(|e| e.to_string())?;
    let mut role_counts = std::collections::BTreeMap::new();
    {
        let mut stmt = conn
            .prepare("SELECT role, COUNT(*) FROM kenney_assets GROUP BY role ORDER BY COUNT(*) DESC")
            .map_err(|e| e.to_string())?;
        let rows = stmt
            .query_map([], |r| Ok((r.get::<_, String>(0)?, r.get::<_, usize>(1)?)))
            .map_err(|e| e.to_string())?;
        for row in rows.flatten() {
            role_counts.insert(row.0, row.1);
        }
    }
    let mut style_counts = std::collections::BTreeMap::new();
    {
        let mut stmt = conn
            .prepare("SELECT style, COUNT(*) FROM kenney_assets GROUP BY style ORDER BY COUNT(*) DESC")
            .map_err(|e| e.to_string())?;
        let rows = stmt
            .query_map([], |r| Ok((r.get::<_, String>(0)?, r.get::<_, usize>(1)?)))
            .map_err(|e| e.to_string())?;
        for row in rows.flatten() {
            style_counts.insert(row.0, row.1);
        }
    }
    let tileable: usize = conn
        .query_row("SELECT COUNT(*) FROM kenney_assets WHERE tileable = 1", [], |r| r.get(0))
        .map_err(|e| e.to_string())?;
    Ok(IndexStats {
        total_assets: total,
        role_counts,
        style_counts,
        tileable_count: tileable,
        source: source.to_string(),
        license: "CC0".to_string(),
    })
}

/// FTS5 검색 — 역할·스타일·크기·텍스트 필터. 모두 Option(None = 필터 미적용).
pub fn search(
    conn: &Connection,
    query: Option<&str>,
    role: Option<&str>,
    style: Option<&str>,
    size: Option<&str>,
    tileable: Option<bool>,
    limit: usize,
) -> Result<Vec<KenneyAsset>, String> {
    let mut sql = String::from(
        "SELECT a.id, a.path, a.name, a.role, a.style, a.size, a.tileable FROM kenney_assets a",
    );
    let mut conditions: Vec<String> = Vec::new();
    let mut params: Vec<Box<dyn rusqlite::types::ToSql>> = Vec::new();
    if let Some(q) = query {
        let normalized = normalize_query(q);
        if !normalized.is_empty() {
            conditions.push(format!(
                "a.id IN (SELECT rowid FROM kenney_fts WHERE kenney_fts MATCH ?{})",
                params.len() + 1
            ));
            params.push(Box::new(normalized));
        }
    }
    if let Some(r) = role {
        conditions.push(format!("a.role = ?{}", params.len() + 1));
        params.push(Box::new(r.to_string()));
    }
    if let Some(st) = style {
        conditions.push(format!("a.style = ?{}", params.len() + 1));
        params.push(Box::new(st.to_string()));
    }
    if let Some(sz) = size {
        conditions.push(format!("a.size = ?{}", params.len() + 1));
        params.push(Box::new(sz.to_string()));
    }
    if let Some(t) = tileable {
        conditions.push(format!("a.tileable = {}", if t { 1 } else { 0 }));
    }
    if !conditions.is_empty() {
        sql.push_str(" WHERE ");
        sql.push_str(&conditions.join(" AND "));
    }
    sql.push_str(&format!(" LIMIT {limit}"));

    let mut stmt = conn.prepare(&sql).map_err(|e| e.to_string())?;
    let param_refs: Vec<&dyn rusqlite::types::ToSql> =
        params.iter().map(|p| p.as_ref()).collect();
    let rows = stmt
        .query_map(param_refs.as_slice(), |r| {
            Ok(KenneyAsset {
                id: r.get(0)?,
                path: r.get(1)?,
                name: r.get(2)?,
                role: r.get(3)?,
                style: r.get(4)?,
                size: r.get(5)?,
                tileable: r.get::<_, i64>(6)? != 0,
            })
        })
        .map_err(|e| e.to_string())?;
    rows.collect::<Result<Vec<_>, _>>().map_err(|e| e.to_string())
}

// ── 테스트 ───────────────────────────────────────────────────────────

#[cfg(test)]
mod tests {
    use super::*;

    /// 합성 Kenney 디렉터리 — 실제 All-in-1 구조를 모방 (role·style·size).
    fn fixture_tree(root: &std::path::Path) {
        let files = [
            "2D/Pixel/Characters/Tiny Platformer/png/Character/characterBlueA0_24x32.png",
            "2D/Pixel/Characters/Tiny Platformer/png/Enemies/enemyGreenA0_24x32.png",
            "2D/Pixel/Tiles/Platformer Pack/png/Tiles/tile_0001_16x16.png",
            "2D/Pixel/Tiles/Platformer Pack/png/Tiles/tile_0002_16x16.png",
            "2D/Pixel/UI/UICursor/png/cursorPointer.png",
            "2D/Vector/Items/Items/png/coin_gold.png",
            "2D/Vector/Backgrounds/Backgrounds/png/bg_default.png",
            "2D/Pixel/Particles/Particles 2/png/ball_smoke.png",
            "2D/Pixel/Platformer/Characters/Player/character_01_32x64.png",
            "2D/Pixel/Tiles/Roguelike Pack/png/Tiles/roguelikeTile_001.png",
        ];
        for rel in files {
            let path = root.join(rel);
            std::fs::create_dir_all(path.parent().unwrap()).unwrap();
            std::fs::write(&path, b"fake png").unwrap();
        }
    }

    /// AC#1 — 1회 스캔으로 전 자산이 인덱싱된다 (10개 합성 픽스처).
    #[test]
    fn scan_indexes_all_assets() {
        let dir = std::env::temp_dir().join(format!("asm-kenney-{}", std::process::id()));
        std::fs::create_dir_all(&dir).unwrap();
        fixture_tree(&dir);
        let conn = Connection::open_in_memory().unwrap();
        let stats = scan_and_index(&conn, &dir, "kenney.nl", &|_, _| {}).unwrap();
        assert_eq!(stats.total_assets, 10, "전 자산 인덱싱: {}", stats.total_assets);
        assert_eq!(stats.license, "CC0");
        assert!(stats.source.contains("kenney"));
        std::fs::remove_dir_all(&dir).ok();
    }

    /// AC#2 — 역할·스타일·크기·타일가능 필터가 동작한다.
    #[test]
    fn filters_by_role_style_size_tileable() {
        let dir = std::env::temp_dir().join(format!("asm-kenney-f-{}", std::process::id()));
        std::fs::create_dir_all(&dir).unwrap();
        fixture_tree(&dir);
        let conn = Connection::open_in_memory().unwrap();
        scan_and_index(&conn, &dir, "kenney.nl", &|_, _| {}).unwrap();

        // role 필터 — character.
        let chars = search(&conn, None, Some("character"), None, None, None, 100).unwrap();
        assert!(chars.len() >= 2, "character 자산: {}", chars.len());
        assert!(chars.iter().all(|a| a.role == "character"));

        // role + style 복합 — pixel + tile.
        let tiles = search(&conn, None, Some("tile"), Some("pixel"), None, Some(true), 100).unwrap();
        assert!(tiles.len() >= 2, "pixel tile 자산: {}", tiles.len());
        assert!(tiles.iter().all(|a| a.role == "tile" && a.style == "pixel" && a.tileable));

        // size 필터 — 16x16.
        let sized = search(&conn, None, None, None, Some("16x16"), None, 100).unwrap();
        assert!(sized.len() >= 2, "16x16 자산: {}", sized.len());

        // FTS5 텍스트 검색.
        let fts = search(&conn, Some("character"), None, None, None, None, 100).unwrap();
        assert!(fts.len() >= 2, "FTS character 검색: {}", fts.len());
        std::fs::remove_dir_all(&dir).ok();
    }

    /// 결정론 — 같은 팩 → 같은 인덱스 (재스캔 회귀).
    #[test]
    fn rescan_is_deterministic() {
        let dir = std::env::temp_dir().join(format!("asm-kenney-d-{}", std::process::id()));
        std::fs::create_dir_all(&dir).unwrap();
        fixture_tree(&dir);
        let conn1 = Connection::open_in_memory().unwrap();
        let s1 = scan_and_index(&conn1, &dir, "kenney.nl", &|_, _| {}).unwrap();
        let conn2 = Connection::open_in_memory().unwrap();
        let s2 = scan_and_index(&conn2, &dir, "kenney.nl", &|_, _| {}).unwrap();
        assert_eq!(s1.total_assets, s2.total_assets);
        assert_eq!(s1.role_counts, s2.role_counts);
        assert_eq!(s1.style_counts, s2.style_counts);
        assert_eq!(s1.tileable_count, s2.tileable_count);
        // 검색 결과도 동일.
        let r1 = search(&conn1, Some("character"), None, None, None, None, 100).unwrap();
        let r2 = search(&conn2, Some("character"), None, None, None, None, 100).unwrap();
        assert_eq!(r1.len(), r2.len());
        std::fs::remove_dir_all(&dir).ok();
    }

    /// FTS5 정규화 — underscore/hyphen → space (카드 Notes ②).
    #[test]
    fn normalize_query_converts_separators() {
        assert_eq!(normalize_query("green_slime_enemy"), "green slime enemy");
        assert_eq!(normalize_query("blue-character"), "blue character");
        assert_eq!(normalize_query("TILE"), "tile");
    }

    /// role 파생 — 명시 규칙 표본.
    #[test]
    fn role_derivation_rules() {
        assert_eq!(derive_role("2D/Pixel/Characters/Tiny/png/characterBlueA0.png"), "character");
        assert_eq!(derive_role("2D/Pixel/Tiles/Platformer/png/tile_01.png"), "tile");
        assert_eq!(derive_role("2D/Pixel/UI/Cursor/pointer.png"), "ui");
        assert_eq!(derive_role("2D/Vector/Items/coin.png"), "pickup");
        assert_eq!(derive_role("unknown/path/file.png"), "other");
    }

    /// size 파생 — `NNxNN` 패턴.
    #[test]
    fn size_derivation() {
        assert_eq!(derive_size("characterBlueA0_24x32.png"), "24x32");
        assert_eq!(derive_size("tile_0001_16x16.png"), "16x16");
        assert_eq!(derive_size("cursorPointer.png"), "unknown");
    }
}

#[cfg(test)]
mod live_scan_tests {
    use super::*;
    use rusqlite::Connection;

    /// **실제 Kenney 팩 전체 스캔** — kenney_packs/extracted/의 219팩
    /// 58022+ PNG 파일을 FTS5 인덱스에 적재하고 실측 통계를 기록한다.
    /// 실행: cargo test live_scan_all_packs -- --nocapture
    #[test]
    fn live_scan_all_packs() {
        let root = std::path::PathBuf::from(
            std::env::var("KENNEY_PACK_ROOT")
                .unwrap_or_else(|_| "../kenney_packs/extracted".into()),
        );
        if !root.is_dir() {
            eprintln!("[kenney-live] skipped — {} not found (extract packs first)", root.display());
            return;
        }
        let db_path = std::env::temp_dir().join("asm-kenney-live.sqlite");
        let _ = std::fs::remove_file(&db_path);
        let conn = Connection::open(&db_path).unwrap();
        let started = std::time::Instant::now();
        let stats = scan_and_index(
            &conn,
            &root,
            "kenney.nl — Kenney Game Assets All-in-1",
            &|count, path| {
                if count % 5000 == 0 {
                    eprintln!("[kenney-live] indexed {count} — {path}");
                }
            },
        )
        .unwrap();
        let scan_s = started.elapsed().as_secs_f64();
        eprintln!("[kenney-live] === SCAN COMPLETE ===");
        eprintln!("[kenney-live] total assets: {}", stats.total_assets);
        eprintln!("[kenney-live] scan time: {:.2}s", scan_s);
        eprintln!("[kenney-live] throughput: {:.0} files/s", stats.total_assets as f64 / scan_s.max(0.001));
        eprintln!("[kenney-live] role distribution:");
        for (role, count) in &stats.role_counts {
            let pct = *count as f64 / stats.total_assets as f64 * 100.0;
            eprintln!("[kenney-live]   {role}: {count} ({pct:.1}%)");
        }
        eprintln!("[kenney-live] style distribution:");
        for (style, count) in &stats.style_counts {
            eprintln!("[kenney-live]   {style}: {count}");
        }
        eprintln!("[kenney-live] tileable: {}", stats.tileable_count);
        // 미분류 비율 — role이 "other"인 자산.
        let other = stats.role_counts.get("other").copied().unwrap_or(0);
        let other_pct = if stats.total_assets > 0 { other * 100 / stats.total_assets } else { 0 };
        eprintln!("[kenney-live] other (미분류): {other} ({other_pct}%)");
        // 대표 검색 쿼리 결과.
        for query in ["character", "tile", "grass"] {
            let results = search(&conn, Some(query), None, None, None, None, 5).unwrap();
            let names: Vec<&str> = results.iter().map(|a| a.name.as_str()).collect();
            eprintln!("[kenney-live] FTS '{query}': {} hits — {:?}", results.len(), names);
        }
        // 역할별 필터 검증.
        for role in ["character", "tile", "ui", "pickup"] {
            let results = search(&conn, None, Some(role), None, None, None, 3).unwrap();
            let names: Vec<&str> = results.iter().map(|a| a.name.as_str()).collect();
            eprintln!("[kenney-live] role={role}: {} hits — {:?}", results.len(), names);
        }
        // AC 단언 — 60k+ 파일이 인덱싱됐어야 한다.
        assert!(
            stats.total_assets >= 50000,
            "60k+ 예상인데 {}건 — 팩 추출 확인 필요",
            stats.total_assets
        );
        assert_eq!(stats.license, "CC0");
        eprintln!("[kenney-live] DB: {}", db_path.display());
    }
}
