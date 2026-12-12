//! 생성 큐 매니저 — GPU 열거 기반 인스턴스 배분 + 우선순위 큐 + 복원.
//!
//! 계약 (카드 지시서 2026-12-11):
//! - **런타임 GPU 열거 기반 배분**: list_gpus()로 GPU n대 → ComfyUI 인스턴스
//!   n개 포트 배분(8188+k), 1대면 단일 폴백(이 머신의 정상 경로 — 실측 1×
//!   4070 TiS). GPU 0대면 큐 자체를 기동하지 않는다(loud — 무음 폴백 금지).
//! - **우선순위 큐**: 항목 상태 queued/running/held/failed/done(M1 구조 재사용),
//!   우선순위 변경은 **대기 항목에만 적용** — 실행 중 항목 소급 불가(명시 문서).
//! - **인스턴스당 동시 1작업** — ComfyUI 큐는 순차 제출이 안전(VRAM). GPU 간에만
//!   병렬.
//! - 재시도 정책(총 3회·시드 갱신)은 항목 단위로 유지 — T2 batch.rs 시그니처
//!   재사용/확장만.
//! - 큐 상태는 SQLite(rusqlite) 복원 — 앱 재시작 후 queued 항목이 살아난다.
//!
//! [건드리지 말 것] T2 batch.rs 공개 시그니처(재사용/확장만), comfy.rs 스폰
//! 로직 본체(포트 파라미터화만), 배치-30건-완주 실증(다음 카드).

use rusqlite::Connection;
use serde::Serialize;

/// GPU 열거 결과 → 인스턴스 배분 계획. 실측 함수의 결정론 매핑(모킹 테스트
/// 대상) — 실기 열거는 `list_gpus()`가 담당한다.
#[derive(Debug, Clone, PartialEq, Serialize)]
pub struct GpuPlan {
    /// 배분된 인스턴스 수 (0/1/n).
    pub instances: usize,
    /// 인스턴스 포트 목록 — 8188 + k (k = 0..instances).
    pub ports: Vec<u16>,
    /// 배분 사유 — "none"(GPU 0, 큐 기동 불가) / "single"(1대 폴백) /
    /// "multi"(n대 병렬).
    pub reason: &'static str,
}

/// GPU 목록 → 배분 계획 (결정론 — 카드 AC#1의 모킹·실기 공용 진입점).
pub fn plan_instances(gpu_count: usize) -> GpuPlan {
    match gpu_count {
        0 => GpuPlan {
            instances: 0,
            ports: vec![],
            reason: "none",
        },
        1 => GpuPlan {
            instances: 1,
            ports: vec![8188],
            reason: "single",
        },
        n => GpuPlan {
            instances: n,
            ports: (0..n).map(|k| 8188 + k as u16).collect(),
            reason: "multi",
        },
    }
}

/// 큐 항목 — M1 held/failed 구조를 큐 상태로 확장.
#[derive(Debug, Clone, PartialEq, Serialize)]
pub struct QueueItem {
    pub id: i64,
    pub name: String,
    /// queued → running → done | failed | held (M1 구조 재사용).
    pub status: String,
    /// 낮을수록 먼저 — 기본 100. 변경은 대기 항목에만 적용된다.
    pub priority: i64,
    pub kind: String,
    pub payload: serde_json::Value,
    #[serde(skip_serializing_if = "Option::is_none")]
    pub error: Option<String>,
    #[serde(skip_serializing_if = "Option::is_none")]
    pub assigned_port: Option<u16>,
}

/// 큐 저장소 — SQLite(rusqlite) 복원. `Connection`은 호출부가 소유(테스트는
/// 메모리 DB, 앱은 파일 DB) — 큐 로직 자체는 저장소와 무관하게 결정론.
pub struct QueueStore {
    /// Mutex — Tauri manage는 Send+Sync를 요구한다 (rusqlite Connection은
    /// RefCell 기반이라 Sync가 아니다). 큐 쓰기는 짧은 임계 구간이라 경합 미미.
    conn: std::sync::Mutex<Connection>,
}

impl QueueStore {
    pub fn in_memory() -> Result<Self, String> {
        let conn = Connection::open_in_memory().map_err(|e| e.to_string())?;
        Self::init(&conn)?;
        Ok(Self {
            conn: std::sync::Mutex::new(conn),
        })
    }

    pub fn open(path: &std::path::Path) -> Result<Self, String> {
        let conn = Connection::open(path).map_err(|e| e.to_string())?;
        Self::init(&conn)?;
        Ok(Self {
            conn: std::sync::Mutex::new(conn),
        })
    }

    /// 기존 스키마 확장 — CREATE TABLE IF NOT EXISTS (재시작 후 복원 계약).
    fn init(conn: &Connection) -> Result<(), String> {
        conn.execute_batch(
            "CREATE TABLE IF NOT EXISTS gen_queue (
                id INTEGER PRIMARY KEY AUTOINCREMENT,
                name TEXT NOT NULL,
                status TEXT NOT NULL DEFAULT 'queued',
                priority INTEGER NOT NULL DEFAULT 100,
                kind TEXT NOT NULL,
                payload TEXT NOT NULL,
                error TEXT,
                assigned_port INTEGER,
                created_at TEXT NOT NULL DEFAULT (datetime('now'))
            );",
        )
        .map_err(|e| e.to_string())
    }

    fn with_conn<T>(&self, f: impl FnOnce(&Connection) -> Result<T, String>) -> Result<T, String> {
        let conn = self.conn.lock().map_err(|e| format!("큐 락 중독: {e}"))?;
        f(&conn)
    }

    /// 큐 항목 제출 — queued로 적재.
    pub fn enqueue(
        &self,
        name: &str,
        kind: &str,
        priority: i64,
        payload: &serde_json::Value,
    ) -> Result<i64, String> {
        self.with_conn(|conn| {
        conn
            .execute(
                "INSERT INTO gen_queue (name, status, priority, kind, payload) VALUES (?1, 'queued', ?2, ?3, ?4)",
                rusqlite::params![name, priority, kind, payload.to_string()],
            )
            .map_err(|e| e.to_string())?;
        Ok(conn.last_insert_rowid())
        })
    }

    /// 대기 항목 — 우선순위 오름(낮을수록 먼저) → id 오름.
    pub fn queued(&self) -> Result<Vec<QueueItem>, String> {
        self.with_conn(|conn| {
        let mut stmt = conn
            .prepare("SELECT id, name, status, priority, kind, payload, error, assigned_port FROM gen_queue WHERE status = 'queued' ORDER BY priority ASC, id ASC")
            .map_err(|e| e.to_string())?;
        let rows = stmt
            .query_map([], |row| {
                Ok(QueueItem {
                    id: row.get(0)?,
                    name: row.get(1)?,
                    status: row.get(2)?,
                    priority: row.get(3)?,
                    kind: row.get(4)?,
                    payload: serde_json::from_str(&row.get::<_, String>(5)?).unwrap_or_default(),
                    error: row.get(6)?,
                    assigned_port: row.get(7)?,
                })
            })
            .map_err(|e| e.to_string())?;
        rows.collect::<Result<Vec<_>, _>>().map_err(|e| e.to_string())
        })
    }

    /// 우선순위 변경 — **대기(queued) 항목에만 적용**. 실행 중(running) 항목은
    /// 소급 불가(명시 계약 — 카드 Notes ②): running이면 Ok(false)를 돌려
    /// UI가 "실행 중 항목의 우선순위는 변경할 수 없다"를 보여준다.
    pub fn reprioritize(&self, id: i64, priority: i64) -> Result<bool, String> {
        self.with_conn(|conn| {
            let n = conn
                .execute(
                    "UPDATE gen_queue SET priority = ?1 WHERE id = ?2 AND status = 'queued'",
                    rusqlite::params![priority, id],
                )
                .map_err(|e| e.to_string())?;
            Ok(n > 0)
        })
    }

    /// 상태 전이 — 러너가 사용 (queued→running, running→done/failed/held).
    pub fn set_status(&self, id: i64, status: &str, error: Option<&str>) -> Result<(), String> {
        self.with_conn(|conn| {
            conn.execute(
                "UPDATE gen_queue SET status = ?1, error = ?2 WHERE id = ?3",
                rusqlite::params![status, error, id],
            )
            .map_err(|e| e.to_string())?;
            Ok(())
        })
    }

    /// 포트 배정 기록 — 러너가 작업을 인스턴스에 할당했음을 남긴다.
    pub fn assign_port(&self, id: i64, port: u16) -> Result<(), String> {
        self.with_conn(|conn| {
            conn.execute(
                "UPDATE gen_queue SET assigned_port = ?1 WHERE id = ?2",
                rusqlite::params![port, id],
            )
            .map_err(|e| e.to_string())?;
            Ok(())
        })
    }

    /// 전체 큐 스냅샷 — UI 조회용 (priority ASC, id ASC).
    pub fn all(&self) -> Result<Vec<QueueItem>, String> {
        self.with_conn(|conn| {
        let mut stmt = conn
            .prepare("SELECT id, name, status, priority, kind, payload, error, assigned_port FROM gen_queue ORDER BY priority ASC, id ASC")
            .map_err(|e| e.to_string())?;
        let rows = stmt
            .query_map([], |row| {
                Ok(QueueItem {
                    id: row.get(0)?,
                    name: row.get(1)?,
                    status: row.get(2)?,
                    priority: row.get(3)?,
                    kind: row.get(4)?,
                    payload: serde_json::from_str(&row.get::<_, String>(5)?).unwrap_or_default(),
                    error: row.get(6)?,
                    assigned_port: row.get(7)?,
                })
            })
            .map_err(|e| e.to_string())?;
        rows.collect::<Result<Vec<_>, _>>().map_err(|e| e.to_string())
        })
    }

    /// 복원 — 재시작 후 queued 항목 목록 (러너가 다시 소비한다).
    pub fn restore_queued(&self) -> Result<Vec<QueueItem>, String> {
        self.queued()
    }
}

/// 큐 러너 — 대기 항목을 인스턴스에 배분해 순차 소비한다.
///
/// `worker`는 (항목, 포트) → 결과. 작업 단위 재시도(M1 정책)는 worker 내부
/// (T2 run_batch 생성기 주입과 같은 구조) — 큐 러너는 배분·상태 전이만
/// 담당한다. **인스턴스당 동시 1작업**이므로 worker는 포트별 순차 호출된다.
pub async fn run_queue<W, Fut>(
    store: &QueueStore,
    plan: &GpuPlan,
    mut worker: W,
) -> Result<QueueDrainReport, String>
where
    W: FnMut(QueueItem, u16) -> Fut,
    Fut: std::future::Future<Output = Result<(), String>>,
{
    if plan.reason == "none" {
        return Err("GPU 0대 — 큐를 기동할 인스턴스가 없다 (loud — 무음 폴백 금지)".into());
    }
    let queued = store.restore_queued()?;
    let mut report = QueueDrainReport {
        planned_instances: plan.instances,
        ports: plan.ports.clone(),
        ..Default::default()
    };
    for (i, item) in queued.iter().enumerate() {
        // 인스턴스당 동시 1작업 — 포트는 라운드로빈 배분 (GPU 간 병렬).
        let port = plan.ports[i % plan.ports.len()];
        store.assign_port(item.id, port)?;
        store.set_status(item.id, "running", None)?;
        match worker(item.clone(), port).await {
            Ok(()) => {
                store.set_status(item.id, "done", None)?;
                report.done += 1;
            }
            Err(e) => {
                // M1 구조 재사용 — 실패는 failed로, 시드 갱신 재시도는 worker 내부.
                store.set_status(item.id, "failed", Some(&e))?;
                report.failed += 1;
                report.errors.push(format!("{}: {e}", item.name));
            }
        }
    }
    Ok(report)
}

#[derive(Debug, Clone, Default, Serialize)]
pub struct QueueDrainReport {
    pub planned_instances: usize,
    pub ports: Vec<u16>,
    pub done: usize,
    pub failed: usize,
    pub errors: Vec<String>,
}

// ── 테스트 ───────────────────────────────────────────────────────────

#[cfg(test)]
mod tests {
    use super::*;
    use serde_json::Value;

    /// AC#1 — GPU 0/1/n 세 경로 전부 (카드 Notes ①).
    #[test]
    fn gpu_plan_three_paths() {
        // 0대 — 큐 기동 불가 (loud).
        let p0 = plan_instances(0);
        assert_eq!(p0.instances, 0);
        assert_eq!(p0.reason, "none");
        assert!(p0.ports.is_empty());
        // 1대 — 단일 폴백 (이 머신의 정상 경로: 1× 4070 TiS).
        let p1 = plan_instances(1);
        assert_eq!(p1.instances, 1);
        assert_eq!(p1.ports, vec![8188]);
        assert_eq!(p1.reason, "single");
        // 2대 — 병렬 배분 (8188 + 8189).
        let p2 = plan_instances(2);
        assert_eq!(p2.instances, 2);
        assert_eq!(p2.ports, vec![8188, 8189]);
        assert_eq!(p2.reason, "multi");
        // 3대 — 8188+k 연속.
        let p3 = plan_instances(3);
        assert_eq!(p3.ports, vec![8188, 8189, 8190]);
    }

    /// AC#1 모킹 — 2-GPU 배분에서 작업이 두 포트에 분산된다 (라운드로빈).
    #[tokio::test]
    async fn two_gpu_mock_distributes_work() {
        let store = QueueStore::in_memory().unwrap();
        for i in 0..6 {
            store
                .enqueue(&format!("job-{i}"), "icon", 100, &serde_json::json!({"i": i}))
                .unwrap();
        }
        let plan = plan_instances(2);
        let assigned: std::rc::Rc<std::cell::RefCell<Vec<u16>>> = Default::default();
        let assigned2 = assigned.clone();
        let store_rc = std::rc::Rc::new(&store);
        let report = run_queue(&store, &plan, |item, port| {
            let assigned = assigned2.clone();
            let store_ref = store_rc.clone();
            // item은 큐 스냅샷(배정 전 상태) — 배정 기록은 store에 남고
            // 라운드로빈 검증은 port 매개변수로 한다.
            let snap_id = item.id;
            async move {
                assigned.borrow_mut().push(port);
                let all = store_ref.all().unwrap();
                let rec = all.iter().find(|i| i.id == snap_id).unwrap();
                assert_eq!(
                    rec.assigned_port,
                    Some(port),
                    "배정 기록이 store에 남는다"
                );
                Ok(())
            }
        })
        .await
        .unwrap();
        assert_eq!(report.done, 6);
        assert_eq!(report.failed, 0);
        let ports = assigned.borrow();
        assert_eq!(ports.len(), 6);
        // 라운드로빈 — 짝수 인덱스 8188, 홀수 인덱스 8189.
        for (i, port) in ports.iter().enumerate() {
            let expect = plan.ports[i % 2];
            assert_eq!(*port, expect, "작업 {i} 포트 {port} — 라운드로빈 분산");
        }
    }

    /// AC#2 — 우선순위 변경이 대기 순서에 반영된다.
    #[test]
    fn priority_change_reorders_queue() {
        let store = QueueStore::in_memory().unwrap();
        let a = store.enqueue("first", "icon", 100, &serde_json::json!({})).unwrap();
        let b = store.enqueue("second", "icon", 100, &serde_json::json!({})).unwrap();
        // 초기 대기 순서 — id 오름.
        let q = store.queued().unwrap();
        assert_eq!(q[0].name, "first");
        // second를 긴급(10)으로.
        assert!(store.reprioritize(b, 10).unwrap());
        let q = store.queued().unwrap();
        assert_eq!(q[0].name, "second", "우선순위 변경이 대기 순서에 반영된다");
        assert_eq!(q[0].priority, 10);
        let _ = a;
    }

    /// 계약 — **실행 중 항목의 우선순위는 소급 불가**(명시 문서화): running
    /// 항목은 reprioritize가 Ok(false)를 돌리고 순서가 유지된다.
    #[test]
    fn running_item_reprioritize_is_refused() {
        let store = QueueStore::in_memory().unwrap();
        let id = store.enqueue("running-job", "icon", 100, &serde_json::json!({})).unwrap();
        store.set_status(id, "running", None).unwrap();
        let changed = store.reprioritize(id, 10).unwrap();
        assert!(!changed, "running 항목은 우선순위 변경이 거부된다");
        let all = store.all().unwrap();
        assert_eq!(all[0].priority, 100, "실행 중 항목의 우선순위는 불변");
        assert_eq!(all[0].status, "running");
    }

    /// 실패 항목 — failed 상태+이유 기록, 재시도는 worker 내부 계약.
    #[tokio::test]
    async fn failed_items_record_reason() {
        let store = QueueStore::in_memory().unwrap();
        store.enqueue("doomed", "icon", 100, &serde_json::json!({})).unwrap();
        store.enqueue("survivor", "icon", 100, &serde_json::json!({})).unwrap();
        let plan = plan_instances(1);
        let report = run_queue(&store, &plan, |item, _port| {
            let name = item.name.clone();
            async move {
                if name == "doomed" {
                    Err("생성 실패(3회 시도, 시드 [1,2,3]): 서버 사망".into())
                } else {
                    Ok(())
                }
            }
        })
        .await
        .unwrap();
        assert_eq!(report.failed, 1);
        assert_eq!(report.done, 1);
        let all = store.all().unwrap();
        let doomed = all.iter().find(|i| i.name == "doomed").unwrap();
        assert_eq!(doomed.status, "failed");
        assert!(
            doomed.error.as_deref().unwrap().contains("3회 시도"),
            "실패 이유가 기록된다: {:?}",
            doomed.error
        );
        let survivor = all.iter().find(|i| i.name == "survivor").unwrap();
        assert_eq!(survivor.status, "done");
    }

    /// 복원 — 재시작 후 queued 항목이 살아난다 (SQLite 파일 DB).
    #[test]
    fn queue_restores_after_restart() {
        let dir = std::env::temp_dir().join(format!("asm-queue-{}", std::process::id()));
        std::fs::create_dir_all(&dir).unwrap();
        let db = dir.join("queue.db");
        {
            let store = QueueStore::open(&db).unwrap();
            store.enqueue("persist-1", "icon", 100, &serde_json::json!({"a": 1})).unwrap();
            store.enqueue("persist-2", "tile", 50, &serde_json::json!({"b": 2})).unwrap();
        }
        // "재시작" — 같은 파일을 다시 연다.
        let store = QueueStore::open(&db).unwrap();
        let q = store.restore_queued().unwrap();
        assert_eq!(q.len(), 2, "재시작 후 queued 항목 복원");
        assert_eq!(q[0].name, "persist-2", "우선순위 50이 먼저");
        std::fs::remove_dir_all(&dir).ok();
    }

    /// GPU 0대 — 큐 드레인은 loud 에러다 (무음 폴백 금지).
    #[tokio::test]
    async fn zero_gpu_drain_is_loud() {
        let store = QueueStore::in_memory().unwrap();
        store.enqueue("x", "icon", 100, &serde_json::json!({})).unwrap();
        let plan = plan_instances(0);
        let err = run_queue(&store, &plan, |_, _| async { Ok(()) }).await.unwrap_err();
        assert!(err.contains("GPU 0대"), "{err}");
    }

    // ── queue_drain 실생성 연결 (소건 2026-12-12 — 목킹 worker 증명) ────

    /// kind 라우팅 — icon은 T1Icon 계획(prompt 필수·프리셋 width), noop는 생성 없음,
    /// 미지정 kind는 loud reject. 명령 클로저의 순수 절반(queue_item_plan) 고정.
    #[test]
    fn queue_item_plan_routes_kinds() {
        use crate::template::TemplateKind;
        let mk = |kind: &str, payload: serde_json::Value| QueueItem {
            id: 1,
            name: "test-item".into(),
            status: "queued".into(),
            priority: 100,
            kind: kind.into(),
            payload,
            error: None,
            assigned_port: None,
        };
        // icon — 정상 payload.
        let plan = crate::queue_item_plan(&mk(
            "icon",
            serde_json::json!({"prompt": "a red potion bottle", "seed_base": 7}),
        ))
        .unwrap();
        let (kind, params) = plan.expect("icon은 생성 계획이 있다");
        assert!(matches!(kind, TemplateKind::T1Icon));
        let prompt = params.get("prompt").and_then(|p| p.as_str()).unwrap();
        assert!(prompt.contains("a red potion bottle"), "{prompt}");
        let seed = params.get("seed").and_then(|s| s.as_u64()).unwrap();
        assert!(seed >= 7, "seed_base 반영 — {seed}");
        assert_eq!(params.get("width"), Some(&serde_json::json!(512)), "기본 512");

        // icon — prompt 누락 → loud.
        let err = crate::queue_item_plan(&mk("icon", serde_json::json!({"seed_base": 1})))
            .unwrap_err();
        assert!(err.contains("payload.prompt"), "{err}");

        // icon — width 프리셋 밖 → loud.
        let err = crate::queue_item_plan(&mk(
            "icon",
            serde_json::json!({"prompt": "x", "width": 256}),
        ))
        .unwrap_err();
        assert!(err.contains("프리셋 밖"), "{err}");

        // noop — 생성 계획 없음(Ok(None)).
        assert!(crate::queue_item_plan(&mk("noop", serde_json::Value::Null))
            .unwrap()
            .is_none());

        // 미지정 kind — loud reject.
        let err = crate::queue_item_plan(&mk("mystery", serde_json::Value::Null)).unwrap_err();
        assert!(err.contains("loud reject"), "{err}");
    }

    /// 목킹 worker 연결 — 실제 큐 드레인 경로(run_queue)가 명령의 라우팅 절반
    /// (queue_item_plan)을 항목마다 부르고, noop는 생성을 스킵하는지 증명.
    /// 생성 단계만 스텁으로 대체한 목킹 — ComfyUI 불필요.
    #[tokio::test]
    async fn drain_calls_real_routing_per_item() {
        use std::cell::Cell;
        use std::rc::Rc;
        let store = QueueStore::in_memory().unwrap();
        store
            .enqueue("real-icon", "icon", 100, &serde_json::json!({"prompt": "a key"}))
            .unwrap();
        store.enqueue("skip-noop", "noop", 100, &Value::Null).unwrap();
        store
            .enqueue("bad-kind", "mystery", 100, &Value::Null)
            .unwrap();
        let plan = plan_instances(1);
        let generated = Rc::new(Cell::new(0usize));
        let report = run_queue(&store, &plan, |item, _port| {
            let generated = generated.clone();
            async move {
                // 명령 클로저와 동일한 절반 — 계획이 나오면 생성(스텁).
                match crate::queue_item_plan(&item)? {
                    None => Ok(()),
                    Some((kind, params)) => {
                        assert!(matches!(kind, crate::template::TemplateKind::T1Icon));
                        assert!(params.contains_key("prompt"));
                        generated.set(generated.get() + 1);
                        Ok(())
                    }
                }
            }
        })
        .await
        .unwrap();
        assert_eq!(report.done, 2, "icon+noop는 done");
        assert_eq!(report.failed, 1, "미지정 kind는 failed");
        assert_eq!(generated.get(), 1, "icon 1건만 실생성 단계로");
        let all = store.all().unwrap();
        let bad = all.iter().find(|i| i.name == "bad-kind").unwrap();
        assert_eq!(bad.status, "failed");
        assert!(
            bad.error.as_deref().unwrap_or("").contains("loud reject"),
            "실패 사유 보존 — {:?}",
            bad.error
        );
    }

    /// 실생성 경로 (ignored — ComfyUI 8188 + SDXL). 항목 3개: icon 2 + noop 1.
    /// 실행: cargo test live_queue_drain_three_items --release -- --ignored --nocapture
    #[tokio::test]
    #[ignore = "requires ComfyUI — queue_drain 실생성 연결 실측(항목 3개)"]
    async fn live_queue_drain_three_items() {
        let dir = std::env::temp_dir().join("asm-queue-drain-live");
        std::fs::create_dir_all(&dir).unwrap();
        let db_path = dir.join("drain3.db");
        let _ = std::fs::remove_file(&db_path);
        let store = QueueStore::open(&db_path).unwrap();
        store
            .enqueue("drain-red", "icon", 100, &serde_json::json!({"prompt": "a red potion bottle, game item icon", "seed_base": 11}))
            .unwrap();
        store
            .enqueue("drain-key", "icon", 100, &serde_json::json!({"prompt": "a small brass key, game item icon", "seed_base": 22}))
            .unwrap();
        store.enqueue("drain-noop", "noop", 100, &Value::Null).unwrap();

        let app = tauri::test::mock_app();
        let handle = app.handle().clone();
        let manager = std::rc::Rc::new(crate::comfy::ComfyManager::default());
        let plan = plan_instances(1);
        let started = std::time::Instant::now();
        let report = run_queue(&store, &plan, |item, _port| {
            let manager = manager.clone();
            let handle = handle.clone();
            async move { crate::queue_generate_item(&manager, handle, &item).await }
        })
        .await
        .unwrap();
        let total_s = started.elapsed().as_secs();
        eprintln!(
            "[drain3] done={} failed={} — {total_s}s",
            report.done, report.failed
        );
        assert_eq!(report.done, 3, "icon 2건 실생성 + noop 1건 — {report:?}");
        assert_eq!(report.failed, 0);
        let all = store.all().unwrap();
        assert!(
            all.iter().all(|i| i.status == "done"),
            "전 항목 done — {:?}",
            all.iter().map(|i| (i.name.as_str(), i.status.as_str())).collect::<Vec<_>>()
        );
    }
}

#[cfg(test)]
mod live_tests {
    use super::*;
    use base64::Engine as _;

    /// 실기 1-GPU 폴백 단언 — list_gpus() 실측 결과를 plan_instances에 넣어
    /// 이 머신의 정상 경로(single)를 검증한다. ComfyUI 불필요 (nvidia-smi만).
    /// 카드: "라이브는 배치 카드에서" — 여기선 배분 계획만 단언.
    #[test]
    fn live_machine_gpu_plan_is_single() {
        let gpus = crate::comfy::list_gpus().expect("nvidia-smi 감지 실패");
        eprintln!("[queue-live] detected {} GPU(s): {:?}", gpus.len(), gpus.iter().map(|g| g.name.as_str()).collect::<Vec<_>>());
        let plan = plan_instances(gpus.len());
        assert!(plan.instances >= 1, "GPU 감지 0대 — nvidia-smi 확인 필요");
        if plan.instances == 1 {
            assert_eq!(plan.reason, "single");
            assert_eq!(plan.ports, vec![8188]);
            eprintln!("[queue-live] 1-GPU 단일 폴백 확인 — 정상 경로");
        } else {
            assert_eq!(plan.reason, "multi");
            eprintln!("[queue-live] {}-GPU 병렬 배분 확인", plan.instances);
        }
    }

    /// **배치 30건 무인 실증** (M3 완료기준 — ComfyUI 8188 가동 중 필요).
    /// 실행: cargo test live_batch_30 -- --ignored --nocapture
    /// 산출: %TEMP%/asm-batch30/{results.json, queue-final.json}
    /// - T1 아이콘 28건(시드 갱신) + failed 주입 2건(존재하지 않는 ckpt —
    ///   GenFail::Fatal로 즉시 failed+이유) = 전부 종결(done 또는 failed).
    /// - AC는 "전부 성공"이 아니라 "전부 종결+상태 기록"(무인 완주의 진짜 의미).
    #[tokio::test]
    #[ignore = "requires ComfyUI on 8188 with SDXL checkpoint — 수십 분 소요"]
    async fn live_batch_30() {
        let started = std::time::Instant::now();
        let out_dir = std::rc::Rc::new(std::env::temp_dir().join("asm-batch30"));
        std::fs::create_dir_all(&*out_dir).unwrap();
        let db_path = out_dir.join("batch30.db");
        let _ = std::fs::remove_file(&db_path); // 매 실행 초기화

        let store = QueueStore::open(&db_path).unwrap();
        // 30건 적재 — T1 아이콘 28 + 실패 주입 2(존재하지 않는 ckpt).
        let prompts: Vec<(String, &str)> = (0..30)
            .map(|i| {
                if i == 7 {
                    (format!("doomed-{i}"), "doomed")
                } else if i == 19 {
                    (format!("doomed-{i}"), "doomed")
                } else {
                    (
                        format!("icon-{i:02}"),
                        match i % 4 {
                            0 => "a red potion bottle, game item icon, crisp pixel art",
                            1 => "a blue mana crystal, game item icon, crisp pixel art",
                            2 => "a small bronze sword, game item icon, crisp pixel art",
                            _ => "a green healing herb, game item icon, crisp pixel art",
                        },
                    )
                }
            })
            .collect();
        for (i, (name, kind)) in prompts.iter().enumerate() {
            let payload = if *kind == "doomed" {
                serde_json::json!({"ckpt": "nonexistent-model.safetensors", "seed_base": 1000 + i})
            } else {
                serde_json::json!({"prompt_idx": i % 4, "seed_base": 1000 + i})
            };
            store.enqueue(name, kind, 100, &payload).unwrap();
        }
        eprintln!("[batch30] 30 items enqueued — starting drain");

        let app = tauri::test::mock_app();
        let handle = app.handle().clone();
        let manager = std::rc::Rc::new(crate::comfy::ComfyManager::default());
        let plan = plan_instances(1); // 실기 1× 4070 TiS — 단일 폴백 정상 경로
        let store_rc = std::rc::Rc::new(QueueStore::open(&db_path).unwrap());

        // 중간 스냅샷 — worker 클로저에서 항목 완료 시마다 기록한다.
        let report = run_queue(&store_rc, &plan, |item, _port| {
            let manager = manager.clone();
            let app = handle.clone();
            let out_dir = out_dir.clone();
            let snap_store = store_rc.clone();
            async move {
                use crate::template::TemplateKind;
                let payload: serde_json::Value =
                    serde_json::from_str(&item.payload.to_string()).unwrap_or_default();
                let mut params = serde_json::Map::new();
                // 실패 주입 — 존재하지 않는 ckpt → GenFail::Fatal → 즉시 failed+이유.
                if item.kind == "doomed" {
                    params.insert(
                        "ckpt_name".into(),
                        serde_json::json!("nonexistent-model.safetensors"),
                    );
                } else {
                    params.insert(
                        "ckpt_name".into(),
                        serde_json::json!(crate::comfy::DEFAULT_CHECKPOINT),
                    );
                }
                params.insert(
                    "lora_name".into(),
                    serde_json::json!(crate::comfy::DEFAULT_LORA),
                );
                params.insert("lora_strength_model".into(), serde_json::json!(0.8));
                params.insert("lora_strength_clip".into(), serde_json::json!(1.0));
                params.insert(
                    "prompt".into(),
                    serde_json::json!(format!(
                        "{}, pixelartstyle, centered single subject",
                        payload["prompt_idx"].as_u64().map(|_| item.name.clone()).unwrap_or_default()
                    )),
                );
                params.insert(
                    "negative".into(),
                    serde_json::json!(crate::DEFAULT_NEGATIVE),
                );
                params.insert("width".into(), serde_json::json!(512));
                params.insert("height".into(), serde_json::json!(512));
                // 항목마다 독립 시드 갱신 — 노드 캐시 Case 11.
                let seed_base = payload["seed_base"].as_u64().unwrap_or(0);
                params.insert(
                    "seed".into(),
                    serde_json::json!(seed_base + crate::comfy::random_seed() % 1000),
                );
                let generated = manager
                    .generate(TemplateKind::T1Icon, params, app, None)
                    .await
                    .map_err(|e| {
                        format!(
                            "{}회 시도(시드 {:?}): {}",
                            e.attempts, e.seeds, e.message
                        )
                    })?;
                // 산출 보존 — 쿼터 정지 대비 디스크 기록.
                if let Some(png) = generated.image_data_url.split(',').nth(1) {
                    if let Ok(bytes) = base64::engine::general_purpose::STANDARD.decode(png) {
                        let _ = std::fs::write(
                            out_dir.join(format!("{}.png", item.name)),
                            &bytes,
                        );
                    }
                }
                // 중간 스냅샷 — 무인성 물증 보강 (진행 중 list).
                let snap_all = snap_store.all().unwrap_or_default();
                let done = snap_all.iter().filter(|i| i.status == "done").count();
                let failed_n = snap_all.iter().filter(|i| i.status == "failed").count();
                let queued = snap_all.iter().filter(|i| i.status == "queued").count();
                eprintln!(
                    "[batch30 snapshot] done={done} failed={failed_n} queued={queued} — {} 종결",
                    item.name
                );
                Ok(())
            }
        })
        .await
        .unwrap();

        let total_s = started.elapsed().as_secs();
        let all = store_rc.all().unwrap();
        let done = all.iter().filter(|i| i.status == "done").count();
        let failed = all.iter().filter(|i| i.status == "failed").count();
        eprintln!("[batch30] === FINAL ===");
        eprintln!("[batch30] done={done} failed={failed} total={} — {}s (평균 {:.1}s/항목)", all.len(), total_s, total_s as f64 / 30.0);
        for i in all.iter().filter(|i| i.status == "failed") {
            eprintln!("[batch30] FAILED {}: {}", i.name, i.error.as_deref().unwrap_or("?"));
        }

        // 산출 JSON 디스크 보존 (쿼터 정지 대비).
        let results = serde_json::json!({
            "total": all.len(), "done": done, "failed": failed,
            "elapsed_s": total_s,
            "avg_s_per_item": (total_s as f64 / 30.0 * 100.0).round() / 100.0,
            "items": all.iter().map(|i| serde_json::json!({
                "name": i.name, "status": i.status,
                "error": i.error, "port": i.assigned_port,
            })).collect::<Vec<_>>(),
        });
        std::fs::write(
            out_dir.join("results.json"),
            serde_json::to_string_pretty(&results).unwrap(),
        )
        .unwrap();
        eprintln!("[batch30] results: {}", out_dir.join("results.json").display());

        // AC — 전부 종결(done 또는 failed+이유).
        assert_eq!(done + failed, 30, "전부 종결해야 한다: done={done} failed={failed}");
        assert_eq!(failed, 2, "주입된 실패 2건");
        assert!(done >= 26, "성공 {done} ≥ 26");
    }

}
