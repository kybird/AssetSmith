---
status: active
description: "생성 큐 매니저 — GPU 열거 기반 인스턴스 배분(none·single·multi), queued만 우선순위 변경, SQLite 복원, 배치 30건 무인 실증 126s"
tags: [concept, queue, gpu, batch]
aliases: [run_queue, QueueStore, plan_instances]
created: 2026-12-13
confidence: 5
---

# 생성 큐 매니저

T2 run_batch의 생성기 주입 구조를 큐 소비자로 일반화한 매니저(queue.rs) — `run_queue(store, plan, worker)`에 worker를 넣으면 큐가 된다. GPU 열거로 인스턴스를 배분하고 대기 항목만 우선순위를 바꾸며 SQLite에서 대기 항목을 복원한다. 실기 1× 4070 Ti SUPER → single·8188.

## First Principles

- 배분은 런타임 계약이다 — 환경 가정이 아니라 GPU 열거로 정한다.
- 실행 중 항목은 소급하지 않는다 — 이미 포트에 제출된 작업은 회수 불가.
- 무인 완주의 기준은 전부 종결+상태 기록이다 — "전부 성공"이 아니다.

## Details

**GPU 배분 (Case 36)**

| GPU 수 | 배분 | 포트 | 기타 |
|---|---|---|---|
| 0대 | none | 비움 | 드레인 loud 에러 "GPU 0대" |
| 1대 | single | 8188 | 실기 4070 Ti SUPER |
| n대 | multi | 8188+k 연속 | 라운드로빈 `ports[i % len]` |

- 2-GPU 모킹에서 6작업이 두 포트에 라운드로빈 분산 단언. 실기 `list_gpus()` → 1× "NVIDIA GeForce RTX 4070 Ti SUPER" → single·8188 단일 폴백(`queue::live_tests::live_machine_gpu_plan_is_single`).
- 인스턴스당 동시 1작업 — GPU 간 병렬만, 포트 내 순차(VRAM 안전). 배분 사유 3종(none/single/multi)은 UI 칩이 그대로 보여준다.
- 저장: rusqlite 0.32 bundled(외부 sqlite3.dll 불필요), Connection을 Mutex로 감싸 Send+Sync(Tauri manage 계약) — QueueStore가 `Mutex<Connection>`이라 큐 쓰기는 짧은 임계 구간.

**우선순위와 복원 (Case 36)**
- queued 항목 reprioritize → 대기 순서 재배치. running 항목은 Ok(false) — failed/done도 거부.
- SQLite 파일 DB 재오픈 → queued 2항목 복원·우선순위 순서 유지.
- 검증: 7 queue 테스트 + 1 live(실기) 전부 통과.

**배치 30건 무인 실증 (Case 37)**
- 30건 전부 종결 — done 28 · failed 2(주입) · 총 소요 126s · 평균 4.2s/항목(SDXL 512²·20steps). 중간 스냅샷 20회(진행 중 list — done/failed/queued 카운트).
- 실패 주입: doomed-7·doomed-19 — ckpt_name을 nonexistent-model로 설정 → GenFail::Fatal(`checkpoint not found`) → 즉시 failed+이유(제출 전 거부). 조용한 누락 없이 이유가 기록됨.
- 산출: 성공 28장(icon-00~icon-29 중 doomed 제외) 각 397KB~562KB.
- 재시도: M1 run_with_retry(총 3회·시드 갱신)가 ComfyManager::generate 내부에서 항목별 작동 — Fatal은 즉시, Retryable은 시드 갱신 재시도.
- 4.2s는 512²이기 때문 — T1 아이콘은 1024² 표준, 1024²이면 항목당 ~15~20s 예상.
- 한계: 드레인은 전체 순차 await — n-GPU 진병렬은 미구현(큐 매니저가 라운드로빈 배분까지만). 1-GPU 순차가 정상 경로(모델 로드 n배 VRAM 방지).
- 상충: Case 37은 `2대면 run_queue 라운드로빈이 이미 분산하므로 시간 절반 예상`이라고도 적었다 — 예상이며 실증은 1-GPU뿐(어느 쪽이 실제 동작인지 미검증).
- 기록 상충: 같은 Case의 Evidence는 `PNG 산출 30장(icon-00~icon-29 중 doomed-7/doomed-19 제외)`, Results는 성공 28장 — 원문 정정은 없다.

## Related

- [[comfyui-api]] — 큐가 호출하는 ComfyUI HTTP 계약
- [[recovery-policy]] — 항목별 run_with_retry(Fatal 즉시·Retryable 재시도)
- [[procedural-vfx]] — 같은 날짜 로그의 인접 카드(T8)
- [[assetsmith-m1]] — T2 run_batch 생성기 주입 구조

## Grounding (References)

- [[2026-12-11]] — Case 36, 37 · hash:56f8b8c, hash:8744fc1
