---
status: active
description: "외부 API 금지·전부 로컬 16GB 확정 규칙 — 클라우드 생성 서비스는 후보가 아니라 제외 항목이고 새 노드·가중치는 사용자 확인 범위다"
tags: [concept, constraint, local, comfyui]
aliases: [외부 API 금지, 전부 로컬, 로컬 16GB 제약]
confidence: 3
created: 2026-12-13
---
# local-only-constraint
이 프로젝트의 확정 규칙(사용자 제약): 외부 API 금지, 전부 로컬 16GB. 클라우드 생성 서비스는 후보가 아니라 제외 항목이며, 조사 문서의 유료 API 사례는 방법론 참조일 뿐 재현 결과가 아니다.

## First Principles
- 생성은 로컬 ComfyUI + 로컬 모델 파일로만 한다 — 걷기 HD·부분 재생성·리그 재료·리깅 A-포즈 실증 전부 외부 API 0건(Case 81·82·83·88).
- 제약 위반 워크플로는 '후보'로 두지 않는다 — 참고만, 후보가 아니다(Case 87).
- 새 ComfyUI 노드 설치·새 가중치 다운로드는 사용자 확인 범위다 — 승인 뒤 받는다(Case 81·82·83).
- 외부 API 전용 도구에서 이식하는 것은 절차뿐이다 — 프롬프트 문법·후처리·QA 지표(Case 84).

## Details
**제외 항목 — 클라우드 생성 서비스**
- comfy_api_nodes(Recraft·Stability): 부분 재생성 실증에서 전부 사용하지 않았다(Case 81).
- Comfy Hub "Sprite Sheet Generator"(Nano Banana Pro = Gemini API 클라우드 생성)·PixelLab(클라우드 유료) — 제외(Case 80). comfy.org Hub의 "character turnaround"(Nano Banana Pro·Google API 기반)·Retro Diffusion `rd-animation`(유료 앱/API) — 참고만(Case 87).
- blubs-pixel-nodepack(MiniMax H3 외부 API)·Comfy Hub "Single Image to Animated Sprite Sheet"(Nano Banana 2 Comfy Cloud 유료 API) — 탈락, 외부 API 후보 2건(Case 86).
- 외부 API 기반 워크플로(Nano Banana Pro류)는 전부 배제(Case 54). 로컬 재현은 사실상 rd-flow-64·Retro Diffusion 계열이 가장 근접(Case 80).

**유료 사례 = 방법론 참조**
- sprite-gen(D:\Project\sprite-gen, v4.4.0)의 생성 백엔드는 외부 API 전용(로컬 Diffusion 지원 없음) — 이식 대상은 프롬프트 문법·후처리·QA 지표뿐이다(Case 84).
- 조사 문서의 VRAM·시간 수치는 전부 문헌 — 1~6순위 전부 미검증, 실측처럼 인용하지 않는다(Case 87).

**HuggingFace = 메타데이터 조회(다운로드는 승인 뒤)**
- HuggingFace API는 메타데이터 조회만(Case 82). ControlNet 후보도 HF 메타데이터 조회만, 다운로드 0건 — 문서 시점 전부 미검증(Case 81).

**사용자 확인 범위 — 노드·가중치**
- 승인분 3개 다운로드 완료: yolox_l.onnx 216,746,733B · dw-ll_ucoco_384.onnx 134,399,116B(yzd-v/DWPose = apache-2.0) · deeplabv3p-resnet50-human.onnx 47,210,581B(CC0-1.0)(Case 82).
- 미승인·미다운로드: sam3.pt 3,450,062,241B(other·Meta gated). 경로 B(WanAnimatePreprocess)·경로 C(SCAIL-Pose NLF 3D) 가중치 미승인, SAM3_Detect 미승인, easy humanSegmentation은 첫 실행 자동 다운로드라 실행 안 함(Case 82). SAM3는 사용자에게 다시 묻는 항목.
- ControlNet 후보는 ~2.5GB급 — 문서는 한 종류씩 승인을 권한다(Case 81). xinsir 포즈 ControlNet 1개(2,502,139,104B·apache-2.0)는 사용자 승인 뒤 받았다(Case 83).
- 부분 재생성: ComfyUI v0.24.0 + comfyui-inpaint-cropandstitch — 새 노드 설치·새 가중치 다운로드 0건(Case 81).

**로컬로 성립한 실증**
- 부분 재생성 단순 경로: 마스크 밖 `max_diff_outside = 0, mean_diff_outside = 0.0` 7/7회, 첫 실행(체크포인트 로드) 56.3s(Case 81).
- 리그 재료: 관절 좌표 DWPreprocessor 일러스트 18/18 2.1s, 포즈 1장 2.0~4.2s·파츠 7그룹 2.1~4.0s(전부 CPU)(Case 82).
- 리깅 A-포즈: 새 가중치 없이 로컬 Illustrious 체크포인트(hassakuXLIllustrious_v30) — 프롬프트만 832×1216·steps 28·cfg 6.0, 포즈 조건 비교 포함 12/12 성공(Case 83).
- 걷기 HD: hassaku + xinsir ControlNet, 로컬 ComfyUI만 — 16/16, 총 255s(Case 88).

## Related
- [[candidate-license-vram-matrix]] — 외부 API 제외 뒤 남은 로컬 후보의 라이선스·VRAM 축
- [[model-selection]] — 로컬 16GB에서 캐릭터 시트 모델을 고르는 결정
- [[walk-sprite-workflow-survey]] — 외부 API 워크플로를 빼고 남은 걷기 경로 순위
- [[rig-materials]] — 승인 가중치 3종으로 돌린 관절·파츠 실증
- [[controlnet-sdxl-graph]] — 승인받은 xinsir ControlNet의 그래프 배선

## Grounding (References)
- [[2026-12-12]] — Case 54
- [[2026-12-13]] — Case 78, 80, 81, 82, 83, 84, 86, 87, 88 · hash:6cd82ca, hash:8197a6f, hash:a8d09e2
