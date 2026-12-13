---
status: active
description: "프레임 간 신원(생김새) 이동 — 연쇄 편집은 5턴부터 열화하므로 매 프레임 원본 1장과 스켈레톤을 병렬 참조한다"
tags: [concept, identity, consistency, qwen-image-edit, lora, palette]
aliases: [신원 이동, 신원 표류, identity drift, 프레임 간 일관성, 연쇄 편집 열화]
created: 2026-12-13
confidence: 3
---
# 신원 이동 — 프레임 간 일관성의 원인과 대응

프레임마다 캐릭터 생김새가 달라지는 현상이다. 문헌 결론은 연쇄 편집(출력을 다시 입력)이 5턴부터 열화하므로 매 프레임 "원본 캐릭터 1장 + 프레임별 스켈레톤"을 병렬 참조하는 것이다. 우리 실측은 걷기 HD 1차 육안 16프레임 유지와 인페인트 마스크 밖 비트 단위 보존 두 가지뿐이고, 연구 순위 1~3위는 전부 첫 실험 설계까지만이다.

## First Principles
- 연쇄하지 않는다 — 매 프레임을 원본 1장에서 병렬로 파생한다(Case 55·81).
- 얼굴과 전신은 도구를 분담한다 — PuLID=얼굴 신원, IP-Adapter=전신·의상(Case 79).
- 색 표류는 팔레트 양자화 1회로 고정한다 — 가장 저렴하게 고정할 수 있는 표류다(Case 79).
- 원본 픽셀은 뒤단 합성으로 지킨다 — 마스크 밖 diff 0(Case 81).

## Details
### 원인 — 연쇄 편집 열화(Case 55, 문헌)
- Qwen-Image issue #200: "starts to show strong noise and degradation from around the 5th round" — 2509에서 더 심하고 미해결.
- FreqEdit(arXiv 2512.01755): FLUX.1 Kontext와 Qwen-Image 모두 ~5턴까지 안정, 10턴 이상 급격 실패, 변형은 3번째 편집부터도 나타난다. 근본 원인은 고주파 정보 점진 손실 — 모델이 "정준 표현(정면 포즈, 평균적 얼굴)"으로 회귀한다.
- klein 4B 공식 LoRA 학습 스펙(BFL docs): 12GB+ VRAM·1500–3000스텝·LR 8e-5~1e-4. 유사도 변동성은 크고 걷기 프레임 시퀀스 직접 실증은 확인 못했다.
- 아키텍처 원칙: 캐릭터 1장을 잘 만들고 나머지 프레임은 전부 그 한 장에서 파생한다.

### 역할 분담과 대응(Case 79, 문헌)
- 정석은 PuLID(얼굴) + IPAdapter+ClipVision(의상/몸) 조합. SDXL이 성숙도 최고, Flux 계열 전신 어댑터는 부실. 의상·실루엣 유지 성공률 정량 데이터는 확인 못함.
- 포즈 변화 시 실루엣엔 OpenPose/Depth 병행이 필요해 편집 모델 단독 채택은 부적합.
- 공통 권고: 최종 프레임은 팔레트 양자화 1회로 통일한다.

### 연구 순위 1~3위 — 전부 첫 실험 설계까지만(Case 79)
| 순위 | 경로 | 첫 실험 요지 |
|---|---|---|
| 1 | Qwen-Image-Edit(2509/2511) 원본+스켈레톤 병렬 포즈 이관 | 공식 `image_qwen_image_edit_2509` 템플릿, Q4_K_M GGUF, 걷기 8프레임 OpenPose |
| 2 | Wan2.2 Animate 걷기 영상 → 8프레임 선별 → 수복 | Kijai WanVideoWrapper, Q4/Q5 GGUF, 480–720p, 81프레임 1회 생성 |
| 3 | klein 4B 캐릭터 LoRA(ai-toolkit) + OpenPose | `flux2_klein_4b`, 30–40장, LR 1e-4, rank 16, 1500–3000스텝 |

- Action taken 없음 — 1~3위 전부 미검증. 1위의 순위 근거는 품질이 아니라 스켈레톤 네이티브 입력·16GB GGUF 확인·프레임당 수 분이다(같은 문서 §3은 포즈 이관 품질은 Kontext가 Qwen 2509보다 우위라고 적었다).
- 리스크: 2위는 프레임 간 색/디테일 떨림, 3위는 유사도 변동성·걷기 실증 부재.
- 문서 간 상충(어느 것도 우리 실측이 아니다): 2511 우선 권고인데 첫 실험 템플릿은 2509이고 2511의 16GB 직행은 막힌다고 적혔다. Qwen-Edit이 "20B라 Q4 이하 품질 저하"인데 첫 실험은 Q4_K_M이다. Wan2.2 I2V 14B의 16GB 수치도 문서마다 다르다.
- 외부 API 금지는 확정 규칙이다 — 1~3위 전부 로컬 모델(GGUF/FP8)이고 상용 파이프라인은 절차만 차용 대상이다.

### 우리 실측(Case 81·88)
- 걷기 HD 1차 접촉 인쇄: 신원(은백 갑옷·붉은 깃털 투구) 16프레임 전부 유지. 판정은 육안이고 left/right 판정은 1차 시트 한 번 — 반복 실험은 하지 않았다.
- 걷기 HD는 매 프레임을 승인 본 참조(`master-reference.png`) + 프레임별 뼈대로 그린다([[walk-hd-pipeline]]).
- 부분 재생성: 마스크 밖 `max_diff_outside = 0`(7/7) — 모든 실행이 승인본 원본 + 마스크에서 시작해 연쇄 편집이 없다([[partial-regen-simple-path]]).
- 정정: Case 55의 Confidence 5/5는 문헌·웹 조사라 Case 79에서 3/5로 낮춰 적었다. LoRA 학습·Qwen-Edit 이관의 실측은 없다.

## Related
- [[pose-conditioning-consistency]] — 뼈대 조건의 일관성.
- [[walk-sprite-workflow-survey]] — 워크플로 조사(순위 전부 미검증).
- [[partial-regen-simple-path]] — 연쇄 없는 부분 재생성.
- [[character-sheet-quality]] — 캐릭터 시트 품질 기준.
- [[anchor-architecture]] — 기본 한 장에서 파생하는 구조.
- [[walk-hd-pipeline]] — 승인 본 참조 + 프레임별 뼈대 구조의 실측.
- [[local-only-constraint]] — 1~3위 전부 로컬 모델.

## Grounding (References)
- [[2026-12-12]] — Case 55 (인용할 해시 없음)
- [[2026-12-13]] — Case 79, 81, 88 · hash:6cd82ca, hash:a8d09e2
