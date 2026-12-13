---
status: active
description: "파이프의 마지막 종료코드나 grep 매칭 하나를 성공 증거로 쓰면 컴파일 실패와 완료 미감지가 종료코드 0과 무음 뒤에 숨는다"
tags: [anti-pattern, bash, verification, comfyui]
aliases: [grep-json-key-value-assuming-no-space, 파이프 종료코드 0 오독]
created: 2026-12-13
confidence: 5
---
# 파이프의 마지막 종료코드를 성공 증거로 쓴다
셸 파이프는 마지막 명령의 종료코드만 돌려주므로, 관심 명령의 실패가 tail·grep 뒤에서 0이나 무음으로 위장된다.

## Failure Mode
- **cargo 실패가 exit 0으로 보고됐다**(12-10 Case 1): `cargo check 2>&1 | tail -20` 형태에서 셸 파이프의 종료코드는 마지막 명령(tail) 것 — cargo 실패가 삼켜짐. run_in_background 통지는 파이프 최종 exit만 본다.
- 증상: ``error: could not compile `assetsmith` (lib) due to 3 previous errors.``
- 같은 로그의 통지는 ``Background command "Type-check Rust backend with cargo" completed (exit code 0)`` — 본문에는 컴파일 실패가 있는데 통지는 exit 0이었다.
- "exit 0" 통지를 성공으로 오독해 1차 수정을 지연시켰다.
- **/history JSON을 grep으로 판정해 영구 미매칭**(12-10 Case 18): `grep -c '"completed":true'` = 0, `'"completed": true'` = 1 — ComfyUI /history는 콜론 뒤 공백이 있는 JSON 직렬화다.
- 증상: `(무음 — 스크립트가 '"completed":true' grep으로 완료를 감지 못해 300초 풀 대기)`
- 같은 패턴이 3세션(템플릿 엔진·T3·klein)에 걸쳐 재사용됐다 — 실패가 조용히 폴링 타임아웃 뒤로 숨었고 wall_ms 왜곡으로 발각됐다.
- **검사 식이 대상 형식을 덮지 않으면 실패를 못 본다**(12-13 Case 89): raw의 `hash:` 토큰 검사 식이 `hash:` 뒤 공백을 놓쳐 40건만 검사하고 끝날 뻔했다.

## Prevention Checklist
- 관심 명령의 종료코드를 명시 출력한다 — `cargo check --message-format short 2>&1 | tail -15; echo "CARGO_EXIT=${PIPESTATUS[0]}"`. 백그라운드 검증 커맨드는 이 패턴 필수(12-10 Case 1).
- 셸에서 JSON 상태 판정 금지 — 완료 판정은 grep이 아니라 json 파서로 한다(12-10 Case 18). 임시 패턴은 `'"completed": *true'`.
- 검증 식에는 실패 예시를 넣어 식 자체를 먼저 시험한다(12-13 Case 89).

## Related
- [[bash-pipestatus]] · [[verification-layers]] · [[comfyui-api]] · [[no-silent-fallback]]

## Grounding (References)
- [[2026-12-10]] — Case 1, 18 · hash:39c50ae
- [[2026-12-13]] — Case 89 · hash:a8d09e2
