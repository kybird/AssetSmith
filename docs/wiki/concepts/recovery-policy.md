---
status: active
description: "오류 복구 정책 — GenFail Fatal/Retryable 이분법과 총 3회 재시도, 4유형 매핑표, InputGuard 입력 보호 2층, 복구 루프 1회 상한"
tags: [concept, recovery, retry, input-guard]
aliases: [retry-policy, retry-policy-bifurcation]
created: 2026-12-13
confidence: 5
---

# 오류 복구 정책 (recovery)

생성 실패는 제출 전 거부(Fatal)와 런타임 실패(Retryable)로 이분하고, 흩어진 오류 분기는 4유형 매핑표 하나로 통합한다. 모든 자동 조치는 action_log에 남고 조용한 폴백은 없다.

## First Principles

- 결정론 실패는 재시도해도 같다 — Fatal은 즉시 끝내고, 시드 갱신 재시도는 런타임 실패만.
- 재시도에 상한이 있다 — 초과 시 구조화 보류(held)와 시드 이력을 반환한다.
- 미지정 유형은 Hold — 조용한 통과 금지.
- 입력은 절대 지우지 않는다 — 쓰기 전 원문 비교, 쓴 뒤 실경로 재검증 2층.

## Details

**실패 이분법과 재시도 (Case 19)**
- `GenFail::Fatal`(제출 전 거부 — render·ckpt/LoRA 부재·레퍼런스 파일 부재·POST 4xx 그래프 기각·완료됐는데 산출 없음) vs `GenFail::Retryable`(전송·5xx·execution_error·600s 타임아웃·서버 사망).
- 루프: `run_with_retry(initial_seed, MAX_RETRIES=2, attempt_fn)` — 시도 1 + 재시도 2 = 총 3회. 초과 시 `GenerationError{status:"held", kind:"retryable_exhausted", attempts, last_error, seeds:[시도별 전체], message}`.
- 시드: 재시도마다 nanotime 신규 시드로 params 교체 — 재현성은 깨지지만 seeds 벡터가 시도 이력 전체를 evidence로 보관. 검증은 단위 4건(2회 재시도 성공·보류 evidence·Fatal 즉시·Fatal 중단) + 라이브 kill 시나리오 — 시드 3개 전부 상이.
- 사망 조기 감지: history 폴링 연속 전송 실패 20회(1.5s 캐던스 ~30s)면 600s deadline을 기다리지 않고 Retryable 반환.
- 증상(라이브 kill): `attempt 1 classified Retryable: history poll: 20 consecutive failures` → `held after 3 attempts — last_error=POST /prompt failed: … ComfyUI running?` — 86s 만에 held.
- 격리: WS 구독 태스크는 시도마다 spawn/abort, 시도별 client_id 신규 발급, 앱측 영속 상태 없음. 서버측 output은 우리 손 밖.
- 기각: /interrupt로 좀비 작업 정리(pid 지정 불가 — 타 세션 작업을 죽일 위험), 600s 풀대기 후 재시도.
- 정정: Case 19 본문 1항은 Fatal을 '즉시 hold'로 적었으나 같은 Case의 Decision Code 주석은 `// GenFail::Fatal → status "failed" 즉시 / Retryable 초과 → status "held" + seeds evidence` — 어느 쪽이 우선인지는 미검증, 코드 주석을 따라 적었다.

**4유형 매핑표와 복구 루프 (Case 44)**

| 유형 | 조치 | 비고 |
|---|---|---|
| transient | Retry | |
| matte_fallback | Fallback | 기록 보존 |
| content_contaminated | Hold | 사람 판단 |
| fatal | Fail | 확정 |
| 미지정 | Hold | 조용한 통과 금지 |

- decision 클로저는 reason을 별도 매개변수로 받아야 분기별 상세 이유가 반영된다(message만 쓰면 상세 이유 무시).
- 복구 루프: 게이트 Warn+Regenerate → 자동 재생성 1회 상한 → 초과 시 Hold. action_log에 전 조치 기록. Pass 판정이면 Regenerate action이 있어도 루프 종료.
- 규모: recovery.rs 11 테스트(4유형 분기 + 입력 보호 + 복구 루프) + 라이브 1-GPU 폴백 단언 — 4유형 분기·복구 루프는 결정론 테스트로 확인됐고 입력 보호는 아래 정정대로 범위가 좁혀졌다.

**입력 보호 InputGuard (Case 44 → 47 → 49)**
- InputGuard — sha256 지문 선행(심링크 canonicalize 해소), 출력 겹침 거절(파일·디렉터리 양방향), 재검증(stale 입력 감지). SHA-256은 FIPS 180-4 직접 구현(외부 의존 추가 없음).
- 정정: Case 44의 '4유형 분기 + 입력 보호 + 복구 루프 전부 결정론 테스트로 검증'은 Case 47이 범위를 좁힘 — Windows에서 verbatim 경로와 평문 경로의 starts_with/== 비교는 접두 컴포넌트(Prefix::VerbatimDisk vs Prefix::Disk)가 달라 항상 false라, 출력이 아직 없어 canonicalize가 폴백하는 상황(생성 전 출력 — 실사 공통)에서 겹침 검사 3분기가 전부 무력화했다. Case 47은 이전 카드(Case 45)의 실측과 동일 뿌리로 적는다.
- 증상: `thread 'recovery::tests::output_overlap_subdir_cases' panicked at src\recovery.rs:645:14:` — `입력 파일 경로 아래 출력은 거절: ()` (거절해야 할 상황에 Ok). 수정 후 recovery 15 passed.
- 수정(47): `normalize_for_compare` — 비교 전 양변에서 verbatim 접두를 제거해 평문으로 통일, 3분기(equality·output-in-input·input-in-output)를 모두 정규화 경로로 비교. 오류 메시지는 원문 경로 유지.
- 2층(49): `verify_output_after_write` — 기록 직후 canonicalize로 실경로를 얻어 같은 3분기 비교. Err이면 호출자가 이번에 쓴 출력만 되돌린다(입력 절대 미삭제). 없는 출력은 "기록 직후 호출 계약 위반" loud.
- 대소문자(49): `normalize_for_compare`에 Windows 전용 소문자화 — 영향 방향은 거짓 음성(같은 파일 다른 표기를 놓쳐 자기 복제 허용)이지 거짓 양성이 아니다.
- 정션 실측(49): mklink /J 설치 전 Ok → 설치 후 `verify_output_after_write(outj/in.png)` Err("기록 후 재검증") — recovery 16 passed, 전체 191 passed.
- 연결 완료(Case 49 Update): 기록 지점 3곳 — `unity_meta::write_deliverable(base, d, guard: Option<&InputGuard>)`(T4·T5는 마스터 스틸 지문으로 Some, T2·T6는 None), adopt.rs(소스 전부 지문 → 복사+바이트 검증 뒤 dest 재검증), `write_t7_texture_files`(T7은 None).
- 롤백 한계(Update): 정션 착지 시 기록이 입력 파일을 덮어썼고 삭제만으로는 내용이 돌아오지 않는다 → 사전 스냅샷 복원(write_deliverable 3파일·t7 1파일: 기록 전 바이트 저장, 실패 시 원본 복원·신규는 제거). 196 passed.

## Related

- [[quality-gates]] — 복구 루프는 게이트 Warn+Regenerate에서 돈다
- [[no-silent-fallback]] — 모든 자동 조치는 action_log에 기명
- [[named-not-judged]] — Case 19·44가 패턴으로 거론
- [[same-seed-retry]] — 재시도마다 새 시드인 이유
- [[windows-msys-path-quirks]] — verbatim 경로·대소문자 접기의 배경
- [[assetsmith-m1]] — run_with_retry를 얹은 M1 파이프라인

## Grounding (References)

- [[2026-12-10]] — Case 19 · hash:0e1cc36
- [[2026-12-12]] — Case 44, 47, 49 · 45는 교차 참조
