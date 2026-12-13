---
status: active
description: "AI 스프라이트 품질 기준 — 시트 통생성 성공 사례 부재, 3D 실루엣 잠금 사례와 Rangy.ai 실패 정량, slynyrd 체크리스트, HD 청키 판정 축"
tags: [concept, quality, character-sheet, pixel-art]
aliases: [AI 스프라이트 품질 기준, HD 청키, slynyrd 체크리스트]
confidence: 3
created: 2026-12-13
---
# character-sheet-quality
"시트 통생성"으로 게임급 걷기 시트를 만든 사례는 커뮤니티 전체에서 이미지 증거가 없고, 유일한 강한 사례는 더 좋은 모델이 아니라 분업(3D 블록아웃 잠금 → 포즈별 리페인트 → 결정론 후처리)으로 성공했다 — 전부 웹 조사라 직접 실행 실측이 아니다. 프로젝트의 모델 판정 축은 기준 화풍 knight.png에서 확인한 "HD 청키 스타일"이다.

## First Principles
- 생성은 룩에만, 정합성은 결정론에 — "모델을 바꾸는 것보다 절차를 바꾸는 게 본질"(Case 56).
- "pixel art is a constraint, not a style" — 프롬프트로 격자·팔레트를 강요할 수 없다(Case 56).
- 확산 모델은 프레임마다 이미지를 재해석한다 — 진짜 픽셀 애니메이션은 "움직이는 부분만 손대고 나머지는 미수정"인데 통생성에는 그 불변성이 없다(Case 85).
- 유료 API 사례·도구는 방법론 참조일 뿐 재현 결과가 아니다 — 이 프로젝트는 외부 API 금지·전부 로컬이 확정 규칙이다(Case 85).

## Details
**성공 사례**(Case 56·85)
- "시트 통생성"으로 게임급 걷기 시트를 달성한 사례는 이미지 증거가 없음 — 반복 실패와 동일한 결과.
- 유일한 강한 사례(r/aigamedev, 2026-12-09, 게임 출시·GIF 공개): "Every AI tool I tried could make one beautiful sprite. The moment I asked for a walk cycle, the fur 'boiled' — each frame reinvented the shading, the lantern drifted, the legs changed length."
- 파이프라인: Blender 3D 블록아웃으로 실루엣·타이밍 잠금 → 승인된 스프라이트를 스타일 참조로 포즈별 리페인트 → 3D 실루엣 스냅·40색 팔레트 강제·프레임 간 색 홀드. 플리커 지표 0.69 → 0.36 = 수작업급(0.36 이하 = 수작업급).
- 한계: 한 방향만 완성, 2픽셀 미만 디테일은 후처리에서 소멸 — 외부 평가는 혼재("the warping is still apparent... it definitely reads as AI generated"). 이미지 생성은 유료 API — 완전 로컬 16GB 확증 사례 없음.
- 중간 확실도: Autosprite는 유료인 데다 수작업 보정이 필요(DCW-labs 보고). Sprite Fusion 전용 픽셀 모델은 훈련 중·가중치 비공개. "90% 일관성" 주장은 ChatGPT 이미지 기반으로 걷기 시트 증거가 약하다. AI 걷기 시트를 게임에 넣었다는 이미지 증거와 함께 devlog는 발견 못함.
- 상충: Case 56은 유료 도구 우위 절차 네 가지가 "전부 로컬 무료로 재현 가능"이라 적었으나 문서 §3은 셋만 재현 가능(②팔레트 고정 제외).
- 주의: 후처리가 결과의 80%라는 인용의 괄호 글자가 Case마다 달라 어느 쪽이 원문인지 미확인 — 인용하지 않고 뜻만 적는다(Case 85 비고).

**실패 정량**(Case 56·85)
- Rangy.ai: 32×32·12색 요청 → 44,725 고유색, 가상 픽셀 폭 26~32px 요동, 격자 준수율 2%, 안티에일리어싱 4.5%. 결론 "Generate for the look, convert for the format, and draw by hand for anything small or animated."
- HN: "These are not pixel art because they don't use a regular pixel grid... style is inconsistent."
- 원인: 윤곽 요동·클러스터 이동·비례 호흡이 'boiling'로 관측된다.

**유료 도구 역설계**(Case 85)
- PixelLab = 키프레임 freeze → 나머지 프레임 생성/inpainting(1·3·4 고정, 2만 inpaint)+fixed head, 16~256px 캔버스. 로컬 재현 가능부는 freeze+inpaint 루프와 스켈레톤≈OpenPose/ControlNet, 불가부는 전용 모델.
- Retro Diffusion = 캐릭터 레퍼런스 재사용+팔레트 잠금+"animates on the pixel grid itself", 4/8방향, $0.05/이미지. 공개 가중치 rd-flow-64(271M·64×64 전용·ComfyUI 노드 제공)는 애니메이션 미지원·모델 비상업(생성 이미지는 상업 가능). rd-animation 공개 가중치는 HF 조직 페이지에 없음.

**체크리스트·대안 접근**(Case 56·85)
- slynyrd 체크리스트 8항목(프레임 8 최적, 4키프레임 contact-down-passing-up, 머리 높이 삼각파, 팔-다리 역스윙, 플리커 ≤0.36, 공유 팔레트 40색 내외 등) → 자동 채점 게이트로 이식 가능. 프레임 4는 최소·단독 부족, 6이 절충. 보행 속도-애니 속도 불일치 시 skating.
- (a) 고해상도→결정론 픽셀화(k-centroid, pixel-art-xl 8x NN·8bitdiffuser 8x·Flux.2 Klein pixel LoRA 4x 표기)는 격자·팔레트 문제를 해결 — 그러나 얼굴·손·가는 선이 소멸, 32px 이하는 "needs redrawing rather than converting" → 후처리 단계로 필수, 단독으로는 부족.
- (b) 3D→렌더→픽셀화(Mesh2Sprite v2.5·PixelOver 3D·Pixelize3D)가 가장 강한 결정론적 일관성 증거군 — 한계는 3D 렌더 특유의 뭉툭한 실루엣("pixel movement/flicker issue was pretty distracting").
- 달성 사례 공통점 5개: ①움직임·정렬은 3D/스켈레톤 ②스타일 레퍼런스로 포즈별 재생성 ③모든 프레임을 한 시트에 ④팔레트 강제·격자 스냅·자동 기각이 결과의 80% ⑤프레임 간 불변 픽셀을 지표로 측정.
- 최종 판정: 3D→픽셀화(PixelOver·Mesh2Sprite식, 전 단계 16GB 가능·품질 증거 가장 강함)에 slynyrd 체크리스트 8항 자동 채점 게이트 결합. 문서는 판정만 — 채택·기각 결정 없음. 근접 로컬 경로(①3D/믹사모 실루엣 고정 → ②로컬 이미지 모델 리페인트 → ③결정론 후처리)는 raw에 프로젝트 실행 기록이 없다.

**판정 축·상충**
- "HD 청키 스타일"(Case 78): 기준 화풍 knight.png를 직접 열어 확인 — 고해상 캔버스 위 대형 청키 픽셀 블록 + 플랫 음영 + 깨끗한 실루엣의 chibi 기사.
- "모든 프레임을 한 시트에"는 3D 블록아웃으로 포즈를 잠근 뒤의 이야기 — 프레임별 단독 고해상도 생성(12-12 Case 54·프로젝트 걷기 HD)과 표면상 반대지만 조건이 다르다(단일 프롬프트 시트 통생성이 아니다, Case 85 비고).
- 프레임 수: sprite-gen(생성 신뢰성)은 4·6 상한·9·12 금지 vs slynyrd(장인 기준) 8 최적·4 최소 — 프로젝트 걷기는 행당 4프레임(Case 85 비고).

## Related
- [[pixel-unfake]] — 크게 생성 뒤 결정론 축소·팔레트 강제의 구체 규칙
- [[model-selection]] — HD 청키 축으로 후보를 고르는 결정
- [[candidate-license-vram-matrix]] — rd-flow-64 등 로컬 후보의 라이선스
- [[walk-sprite-workflow-survey]] — 3D/스켈레톤 정렬 경로의 순위 조사
- [[identity-drift]] — 프레임 간 재해석(boiling)의 원인
- [[quality-gates]] — 체크리스트 8항을 게이트로 옮기는 착지점

## Grounding (References)
- [[2026-12-12]] — Case 56
- [[2026-12-13]] — Case 78, 85 · hash:a8d09e2
