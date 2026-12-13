---
status: active
description: "M0 인프라·M1 생성 파이프라인 허브 — M0 실측 수치와 M1 구성 요소(템플릿 엔진·ComfyUI 클라이언트·재시도)의 상세 페이지 연결"
tags: [concept, assetsmith, milestone, m1]
aliases: [assetsmith-m0]
created: 2026-12-13
confidence: 5
---

# AssetSmith M1 생성 파이프라인

M0 완료기준(앱 실행 → 준비 완료 → SDXL 1장 생성·표시)을 실증한 뒤, M1에서 템플릿 엔진·ComfyUI 수신·WS 진행·재시도 정책·T1/T3·레퍼런스 img2img·모델 확보를 얹었다. 2-GPU 전제는 이 머신에서 1-GPU로 동작한다.

## First Principles

- 전부 로컬: ComfyUI는 앱과 동일 명령줄로 헤드리스 기동된다(ComfyUI-Easy-Install).
- 워크플로는 코드가 아니라 JSON 템플릿이다 — M1 계획 §4.1 템플릿 8종이 곧 늘어난다.
- 결함은 제출 전에 거부한다 — render()·ckpt 검사는 POST 이전, 실행 실패만 재시도한다.
- GPU 대수는 가정하지 않고 열거한다.

## Details

**M0 실측 (Case 4)**
- 앱 실행: assetsmith.exe 런칭 (tauri dev, 첫 빌드 1m46s). ComfyUI 기동: 앱 동일 명령줄 헤드리스 8초 READY.
- 생성: 제출 node_errors {} → ~15s 완료 → 1.2MB PNG. 첫 생성은 모델 로드 포함 수십 초, 이후 ~15s.
- 조건: 1024², 20 steps, euler, sage attention, 4070 Ti SUPER 16GB.

**M1 구성 요소**

| 요소 | 확립된 것 | 실측 | 상세 |
|---|---|---|---|
| 템플릿 엔진 | include_str! 컴파일 타임 임베드, `{{name}}` 타입 승계 치환, 미사용 파라미터 거부 | JSON 파일 추가만으로 확장 | [[workflow-template-engine]] |
| 기본값 주입 | required_params 교집합에만 주입 | T3 전면 실패 사전 차단 | [[workflow-template-engine]] |
| T1/T3 실증 | node_errors 없이 수락, output/assetsmith/ subfolder 규약 착지 | 단위 10 passed·라이브 1 passed·PNG 4종 | [[comfyui-view-subfolder]] |
| WS 진행 | sid 소켓 라우팅 신뢰, kind 화이트리스트 5종 | 캐시 재생 0.01s·progress 0개 | [[comfyui-ws-sid-routing]] |
| 재시도 정책 | Fatal 즉시 / Retryable 총 3회·시드 갱신 | taskkill 라이브 86s 만에 held | [[recovery-policy]] |
| 레퍼런스 img2img | t3_master_still_ref 변주, /upload/image | denoise 0.55·status success | [[workflow-template-engine]] |

**모델 확보 (Case 13, 17)**
- pixel-art-xl LoRA: `https://huggingface.co/nerijs/pixel-art-xl/resolve/main/pixel-art-xl.safetensors` — 302 → 서명 CDN, 무토큰 200 OK, 170,543,052 bytes(CivitAI v1.1과 동일 크기). 첫 8바이트 헤더 길이(311,840)로 JSON 헤더를 파싱해 tensor 2,166개가 전부 lora 키임을 확인. T1 템플릿 LoraLoader 체인에 `{{lora_name}}`으로 주입, 기본값 `pixel-art-xl.safetensors`.
- klein 4B: diffusion 7,751,105,712B + TE qwen_3_4b 8,044,982,048B + VAE 336,211,292B, 커스텀 노드 0개(R4 준수). VRAM 피크 15,744 MiB / 16,384 MiB(96%), cold 170.54s(같은 워크플로 선행 런 93.49s), warm 2.82s(wall 3.4s), baseline idle 2,037 MiB. 피크 96%는 타이트 — 1024² 초과·배치·레퍼런스 다중 입력은 FP8 TE 또는 --lowvram 검토 대상.
- 회귀: klein 파일 존재 하 SDXL 경로 라이브 전통과(t1 LoRA·t3·t3_ref 전부 node_errors {} 수락 + WS 진행률 success 일치).
- 범위: M1 마지막 멤버는 재시도 정책 — 실행 실패만 대상, 게이트 실패 재시도는 M2(게이트 미존재).

## Related

- [[workflow-template-engine]] — 템플릿 엔진·T1/T3·레퍼런스 img2img
- [[comfyui-api]] — ComfyUI 클라이언트 HTTP 계약
- [[comfyui-view-subfolder]] — filename_prefix subfolder 규약 수신
- [[comfyui-ws-sid-routing]] — WS 진행
- [[recovery-policy]] — 재시도 정책
- [[anchor-architecture]] — 마스터 스틸이 T4/T5 앵커 원본
- [[lora-4walk]] — klein 기반 T4/T5 확장(본 페이지 근거 밖)
- [[assetsmith-m2]] — 게이트 실패 재시도는 M2 소관

## Grounding (References)

- [[2026-12-10]] — Case 4, 5, 8, 10, 13, 14, 15, 17, 19 · hash:ff8df83, hash:6df3d27, hash:a005e7e, hash:39c50ae, hash:0e1cc36
