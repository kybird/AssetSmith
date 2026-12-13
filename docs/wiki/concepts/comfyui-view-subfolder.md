---
status: active
description: "ComfyUI /view는 subfolder를 빼면 404가 아니라 빈 200(0바이트)을 준다 — filename_prefix의 assetsmith/템플릿명 규약과 수신 경로"
tags: [concept, comfyui, api]
aliases: [comfyui-view-without-subfolder, filename-prefix-subfolder]
created: 2026-12-13
confidence: 5
---

# ComfyUI /view subfolder 계약

SaveImage의 filename_prefix에 디렉터리를 쓰면 출력에 subfolder가 붙고, /view는 그 subfolder를 빼면 빈 응답(0바이트)을 준다. M1 템플릿은 filename_prefix "assetsmith/<템플릿명>" 규약으로 이를 규격화했다.

## First Principles

- 실패가 침묵형(빈 200)이다 — 404가 아니라 파일 크기로만 감지된다.
- 수신 경로는 outputs 이미지 항목의 subfolder를 그대로 쿼리에 전달한다.

## Details

- 발생(Case 3): filename_prefix에 디렉터리("assetsmith/m0-test")를 쓰면 outputs 이미지 항목에 `"subfolder": "assetsmith"`가 붙는다. `GET /view?filename=...&type=output` 에서 subfolder를 빼면 본체가 아닌 빈 응답(0바이트) — 404 아님.
- 증상: `/tmp/e2e-result.png 0바이트, 생성물은 ComfyUI/output/assetsmith/e2e-test_00001_.png(1.2MB)에 존재`
- 영향 범위: 앱의 수신 경로(Rust comfy.rs generate)는 subfolder를 img JSON에서 읽어 쿼리에 전달하므로 정상 — 헤드리스 검증 스크립트에서만 누락됨. curl -s로는 파일 크기로만 감지 가능.
- 종결(Case 8): 템플릿이 subfolder 규약을 filename_prefix 리터럴로 규격화 — "assetsmith/t1-icon", "assetsmith/t3-master". history `t1-icon_00001_.png`(2.07MB)·`t3-master_00001_.png`(1.27MB) success/completed, output/assetsmith/ subfolder 규약대로 착지.
- 수신: img JSON의 subfolder를 읽어 /view에 전달(기존 코드 그대로 정상).
- 미검증: 검증 스크립트 수정은 Case 3 시점에 수정 예약으로 남았고, 완료 기록은 근거 Case에 없다.

## Related

- [[comfyui-api]] — /view를 포함한 엔드포인트별 계약
- [[assetsmith-m1]] — filename_prefix 규약을 지킨 T1/T3 실증
- [[workflow-template-engine]] — filename_prefix 리터럴을 든 템플릿

## Grounding (References)

- [[2026-12-10]] — Case 3, 8 · hash:ff8df83
