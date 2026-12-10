---
title: klein 4B 확보와 16GB 실측
status: done
ordinal: 6000
created: 2026-12-10
milestone: M1 생성 파이프라인
---

## Goal
<!-- kanban:goal:begin -->
klein 4B를 확보하고 16GB VRAM 가동 한계를 측정한다
<!-- kanban:goal:end -->

## Acceptance Criteria
<!-- kanban:ac:begin -->
- [x] #1 모델 확보 후 샘플 생성 성공
- [x] #2 VRAM 사용량과 생성 속도 수치를 기록한다
<!-- kanban:ac:end -->

## Plan

## Notes

## Handoff
- 2026-12-11T00:11+09:00 — QUESTION: 완료보고: klein 4B 확보+실측 완료(코드 무변경 카드) / 확보(AC#1): Comfy-Org/Flux-2-Klein-4B(apache-2.0, 무게이트 resolve 200) split_files 3종 다운로드 — flux-2-klein-4b.safetensors 7,751,105,712B(diffusion_models) · qwen_3_4b.safetensors 8,044,982,048B(text_encoders) · flux2-vae.safetensors 336,211,292B(vae) — 전부 목표 크기 정확 + safetensors 헤더 검증(149/398/251 tensors). 사전 조사: ComfyUI 0.24.0 런타임 소스 grep으로 Flux2·klein_te(qwen3_4b) 네이티브 지원 확인 → 커스텀 노드 0개(R4 준수, 설치 전 handoff 불요), 공식 워크플로 템플릿에서 레시피 추출(distilled: CFGGuider 1.0 · Flux2Scheduler 4steps · euler · 1024²; base: cfg5·20steps) / 실측(AC#2, 1024² 텍스트투이미지, nvidia-smi -l 1 별도 프로세스 174샘플): **VRAM 피크 15,744MiB / 16,384MiB = 96%** (baseline 2,037MiB, TE 인코딩 후 오프로드 관측 15.6→13.5GB) · **cold 170.54s**(같은 워크플로 선행런 93.49s — 디스크 캐시 상태 차이, 범위 기록) · **warm 2.82s**(모델 상주 4-step) · 산출 assetsmith/klein-measure_00001_.png(1.6MB)·_00002_(1.45MB) — 로드 증거: Requested to load Flux2TEModel_·Flux2·AutoencoderKL / OOM 없음 → R2 폴백(FP8·순차로드) 불요. 단 피크 96% 타이트 — 고해상도·배치·다중 레퍼런스 시 FP4 TE(3.85GB, Ada 호환성 확인 필요) 또는 --lowvram 검토 여지 / 회귀: klein 파일 존재 하 SDXL 경로 라이브 전통과(t1 LoRA·t3·t3_ref node_errors {} + WS 진행률 success 일치) CARGO_EXIT=0, 단위 25 passed · 부산물 버그 기록(raw Case 18): ComfyUI /history JSON은 "completed": true(콜론 뒤 공백) — grep ':true' 패턴이 3세션 연속 무음 실패, 이번 wall_ms 왜곡으로 발각, ': *true' 수정 + JSON 판정은 파서 사용 규칙화 / T4/T5 템플릿은 건드리지 않음(M3 소관) / 커밋: 0e1cc36(카드+원시로그 Case 17·18)

## Result
- 2026-12-11T00:12+09:00 — 리뷰어 재검증 통과. 코드 무변경 확인: 0e1cc36은 카드+raw 로그+compile-state만(src 터치 없음). 물증 대조(디스크 실측): flux-2-klein-4b.safetensors 7,751,105,712B·qwen_3_4b.safetensors 8,044,982,048B·flux2-vae.safetensors 336,211,292B — 3종 전부 바이트 단위 일치(raw Case 17 헤더 검증 149/398/251 tensors 기록과 정합), klein-measure_00001_.png 1,600,365B·_00002_.png 1,448,494B 실물 존재. 측정 방법론 소견: nvidia-smi -l 1 별도 프로세스 174샘플(≈174초)은 cold 170.54s 창을 커버하는 타당한 샘플링, cold 170.54s/선행 93.49s/warm 2.82s 3구분과 원인(디스크 캐시 상태)을 범위로 정직 기록, TE 오프로드 관측(15.6→13.5GB)은 ComfyUI 메모리 관리 정상 동작 묘사, 피크 15,744MiB/16,384MiB=96%를 'OOM 없어 R2 폴백 불요'와 동시에 '타이트'로 해석한 것은 보수적으로 올바른 판정 — 고해상도·배치 시 FP4 TE/--lowvram 검토 여지 기록은 R2 리스크 원본 데이터로 유용. 1초 해상도 샘플링의 미세 스파크 놓침 가능성은 있으나 VRAM 워크로드 특성상 피크 근사로 유효. Case 18 소견: verbatim 대조 증거(grep -o로 'completed": true, 공백 확인, :true=0 vs ': true'=1)로 grep 무음 실패 원인 확정 — 리터럴 ':true'가 ': true'에 매칭 불가는 문법상 자명, 라이브 불요. 제품 코드 영향 없음 확인: comfy.rs history 폴링은 처음부터 reqwest .json::<serde_json::Value>()+pointer(/status/completed) 구조적 파싱 — 버그는 셸 측정 스크립트 한정. 네이티브 지원 선확인(supported_models.py grep, 커스텀 노드 0개=R4 준수)도 절차 준수. 회귀: cargo test 재실행 25 passed/0 failed/2 ignored EXIT=0.
