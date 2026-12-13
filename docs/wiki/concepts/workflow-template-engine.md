---
status: active
description: "워크플로 템플릿 엔진의 엄격성 계약 — include_str! 임베드, JSON 타입 승계 치환, 누락·미사용 파라미터는 POST 이전 거부"
tags: [concept, comfyui, template, m1]
aliases: [typed-placeholder-substitution, variant-template-over-conditional-graph, strip-dead-params-on-route, inject-defaults-only-for-required-params]
created: 2026-12-13
confidence: 4
---

# 워크플로 템플릿 엔진

T1/T3 워크플로 JSON을 `src-tauri/templates/`에 두고 `include_str!`로 바이너리에 임베드하며, `{{name}}` 치환이 파라미터의 JSON 타입을 승계한다. 누락·null·미사용 파라미터는 POST 이전 순수 함수 render()에서 Err — 거부가 항상 제출 전에 일어난다.

## First Principles

- render()는 POST 이전 순수 함수다 — 그래프 결함은 ComfyUI까지 가지 않고 제출 전에 거부된다.
- 미사용 파라미터는 오타로 간주해 거부한다 — 기본값 주입도 같은 계약을 지난다(교집합만).
- 조건부 그래프 대신 변주 템플릿 — 엔진은 그래프를 편집하지 않는다.

## Details

**임베드와 치환 (Case 5)**
- `pub const T1_JSON: &str = include_str!("../templates/t1_icon.json");` — 컴파일 타임 임베드라 dev/prod 모두 경로 문제가 없다.
- 값 전체가 플레이스홀더 하나면 파라미터의 JSON 타입을 그대로 승계(seed/width/height는 숫자 유지), 문자열 중간에 끼어 있으면 텍스트 보간.
- 기각: tauri.conf.json resources 번들+런타임 경로 로딩(리소스 경로 해석·배포 설정이 따로 필요), Rust json! 매크로 유지(템플릿 추가마다 재컴파일·코드 수정). 되돌림 가능성 High — resources 방식으로 옮겨도 render() 시그니처 불변.

**엄격성 계약 (Case 14, 42)**
- 누락·null 파라미터, 템플릿이 참조하지 않는 미사용 파라미터는 render()에서 Err.
- 잠재 버그: LoRA 기본값(lora_name 등 3종)을 모든 생성에 무조건 주입하면 T3에서 `template t3_master_still: parameters not used by template: lora_name, …` — 모든 T3 생성이 실패했을 것.
- 수정: 주입 계층이 `template::required_params(kind.json())`로 요구 집합을 인트로스펙션해 교집합에만 주입 — 템플릿이 늘어도 주입 계층 무변경. 테스트 `t3_rejects_lora_params_it_does_not_reference`.
- 라이브 실측: t1은 lora·width·height 필요, t3_ref는 denoise·reference_image 필요 — 라우팅을 틀리면 1.58s 만에 pre-submission rejection(실측 3회).

**변주 템플릿 — 레퍼런스 img2img (Case 15)**
- `t3_master_still`(텍스트 전용, 기존 무변경) + `t3_master_still_ref`(img2img: LoadImage→VAEEncode→KSampler, denoise 플레이스홀더 기본 0.55). 엔진 무변경 — 텍스트 변주에 reference_image를 주면 unused 거부, ref 변주에 빠뜨리면 missing 거부.
- 죽은 파라미터: img2img 변주는 latent 크기를 레퍼런스에서 가져온다 — 항상 전송되는 width/height는 라우팅 계층이 `map.remove("width");`·`map.remove("height");`로 제거해야 한다. 테스트 `t3_ref_rejects_dimensions_it_cannot_use`.
- 업로드명: 업로드 응답 name은 subfolder 접두 규약(`loadimage_name`)으로 합성 — `t3_master_still_ref accepted` 라이브 실증, history `node 3 denoise: 0.55`.
- 출력 크기는 참조를 따른다 — 32² 참조라 t3_ref가 32² 출력(Case 42). UI 갤러리(templates_list)는 user_facing() 2종만 — 변주는 자동 라우팅 대상.

**재시도와 만나는 지점 (Case 19)**
- render 거부·ckpt/LoRA 부재·레퍼런스 파일 부재·POST 4xx 그래프 기각은 `GenFail::Fatal`(제출 전 거부) — 재시도 없이 즉시 끝난다. 런타임 실패만 nanotime 신규 시드로 params 교체 후 재시도.

현재 템플릿 파일(근거 Case에 이름이 나온 것만): t1_icon.json, t3_master_still.json, t3_master_still_ref.json.

## Related

- [[comfyui-api]] — render()가 통과한 그래프가 POST /prompt로 간다
- [[assetsmith-m1]] — 템플릿 엔진을 얹은 M1 파이프라인
- [[no-silent-fallback]] — 누락·null·미사용은 Err, 조용한 기본값 없음
- [[anchor-architecture]] — 마스터 스틸은 T4/T5 신원 앵커 원본
- [[recovery-policy]] — render 거부는 GenFail::Fatal

## Grounding (References)

- [[2026-12-10]] — Case 5, 14, 15, 19 · hash:ff8df83, hash:6df3d27, hash:a005e7e, hash:0e1cc36
- [[2026-12-11]] — Case 42 · hash:4b5382e
