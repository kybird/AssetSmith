---
tags: [index]

# Wiki Index

이 프로젝트의 구조화된 지식 베이스입니다. `docs/raw/` 로그에서 추출한 핵심 개념과 패턴을 정리했습니다.

---

## Concepts

| 개념 | 설명 | 별칭 |
|------|------|------|
| [[anchor-architecture]] | 마스터 스틸 한 장을 신원 앵커 원본으로 두고 방향·걷기 단계가 2단계 앵커를 참조해 그리는 설계. 참조 경로는 2026-12-12 폐기되어 신원 이식이 필요할 때만 참조한다 | 앵커 아키텍처, 2단계 앵커, 신원 앵커, t3_master_still_ref, T3 참조 img2img |
| [[assetsmith-m1]] | M0 인프라·M1 생성 파이프라인 허브 — M0 실측 수치와 M1 구성 요소(템플릿 엔진·ComfyUI 클라이언트·재시도)의 상세 페이지 연결 | assetsmith-m0 |
| [[assetsmith-m2]] | M2 후처리 4단계와 품질 게이트, Unity 납품이 확립한 파이프라인 순서의 허브 | M2 후처리 파이프라인, 후처리 4단계 |
| [[bash-pipestatus]] | 셸 검증 신호의 함정 — 파이프 종료코드 위장, JSON grep 무음 실패, 백틱 명령 치환, ugrep 래퍼 경로와 한글 깨짐 | bash-pipestatus, PIPESTATUS 패턴, 셸 검증 신호 |
| [[candidate-license-vram-matrix]] | 모델·LoRA 후보 12종의 16GB 적재·라이선스·해상도·토큰 비교표, 후보별 프레임 간 신원 공급원, 걸러진 후보와 문서 간 상충 | 모델 LoRA 후보 비교표, 16GB 적재 축, 라이선스 매트릭스 |
| [[character-sheet-quality]] | AI 스프라이트 품질 기준 — 시트 통생성 성공 사례 부재, 3D 실루엣 잠금 사례와 Rangy.ai 실패 정량, slynyrd 체크리스트, HD 청키 판정 축 | AI 스프라이트 품질 기준, HD 청키, slynyrd 체크리스트 |
| [[chroma-key-unmix]] | 크로마키 3패스 배경 제거의 정수 산술 계약과 생성 배경이 분기표를 벗어날 때 드러나는 한계 | 크로마키 3패스, chroma 3-pass, 매트 크로마 엔진 |
| [[comfyui-api]] | ComfyUI HTTP 엔드포인트별 계약 — prompt 400은 node_errors 본문, history는 콜론 뒤 공백 JSON, view는 subfolder 필수 | comfyui-upload-image, parse-json-not-grep |
| [[comfyui-view-subfolder]] | ComfyUI /view는 subfolder를 빼면 404가 아니라 빈 200(0바이트)을 준다 — filename_prefix의 assetsmith/템플릿명 규약과 수신 경로 | comfyui-view-without-subfolder, filename-prefix-subfolder |
| [[comfyui-ws-sid-routing]] | ComfyUI WebSocket 진행 이벤트는 페이로드가 아니라 소켓(sid)으로 라우팅된다 — client_id 조건부 대조, 노드 캐시로 progress 0개인 정상 완료 | comfyui-node-cache, conditional-payload-field-check |
| [[computer-use]] | 컴퓨터 사용 도구로 Tauri 앱을 돌릴 때의 레시피와 측정 착시 — 요소 종류, 스크롤, 선택란, 새로고침, 좁은 손잡이, 축소 캡처 | 컴퓨터 사용 도구, computer use 레시피, 앱 자동 조작 |
| [[controlnet-sdxl-graph]] | SDXL 포즈 ControlNet(xinsir openpose)의 ComfyUI 그래프 — 로더 출력은 CONTROL_NET뿐, KSampler model은 체크포인트 직결 | ControlNet SDXL 그래프, xinsir openpose SDXL, DiffControlNetLoader 배선, 포즈 ControlNet |
| [[curation-sidecar]] | 큐레이션 사이드카의 소유권 계약과 입력 기반 2층 세대 지문 | 큐레이션 사이드카, curation.json, 세대 지문 2층 |
| [[dwpose-stylized-characters]] | DWPose 관절 검출이 스타일화 캐릭터(갑옷·픽셀 인물·크로마 그린 배경)에서 어긋나는 지점과 우회. 사람 검출기는 건너뛰고(bbox None) 걷기 셀은 흰 배경으로 합성한다 | DWPose 스타일화 캐릭터, DWPreprocessor 검출 한계, 뼈대 검출, bbox_detector None |
| [[generation-queue]] | 생성 큐 매니저 — GPU 열거 기반 인스턴스 배분(none·single·multi), queued만 우선순위 변경, SQLite 복원, 배치 30건 무인 실증 126s | run_queue, QueueStore, plan_instances |
| [[identity-drift]] | 프레임 간 신원(생김새) 이동 — 연쇄 편집은 5턴부터 열화하므로 매 프레임 원본 1장과 스켈레톤을 병렬 참조한다 | 신원 이동, 신원 표류, identity drift, 프레임 간 일관성, 연쇄 편집 열화 |
| [[inspect-score-separation]] | 게이트의 측정(Inspect)과 판정(Score)을 분리하는 계약 — 판정을 낮춰도 측정 기록은 남는다 | inspect/score 분리, 측정 판정 분리, INSPECT SCORE |
| [[k-centroid]] | 픽셀 스냅·k-centroid 축소·행 공유 팔레트·1px 아웃라인의 Rust 포팅 결정론 계약 | 픽셀 스냅, 팔레트 락, 1px 아웃라인, pixel_snap_report |
| [[kenney-assets]] | Kenney All-in-1 소재 색인(FTS5·role/style/size 결정론 파생)의 실측 분포와 채택 복사 계약 | kenney-index, Kenney 인덱서, kenney_indexer, Kenney 채택, Kenney 소재 검색 |
| [[local-only-constraint]] | 외부 API 금지·전부 로컬 16GB 확정 규칙 — 클라우드 생성 서비스는 후보가 아니라 제외 항목이고 새 노드·가중치는 사용자 확인 범위다 | 외부 API 금지, 전부 로컬, 로컬 16GB 제약 |
| [[lora-4walk]] | 4walk LoRA(svntax_dev)의 설계 사양과 klein 4B base 전용 조건, 16GB 실측, T5 시트 통생성 결과, 현재 파이프라인에서의 위치 | 4walk LoRA, 4-Walk Small, FLUX.2 klein 4B, pixel-art-xl |
| [[matte-flood-limits]] | HD 시트의 색 유사성 홍수 매트가 냉회색 피사체를 먹는 지점과 실측으로 뽑은 처방 수치 | 색 유사성 홍수 매트, 가장자리 홍수 매트, remove_background_flood |
| [[model-selection]] | 캐릭터 시트 품질 모델 선정 — 사용자 방향 전환(2026-12-12), 칸 점유율 실험, HD 청키 기준 상위 3안·실험 순서(조사 시점 채택 0), 그 뒤 hassaku 전환 | 캐릭터 시트 모델 선정, HD 청키 기준, 칸 점유율 실험 |
| [[original-preservation]] | 원본은 크게 보존하고 가공은 전부 내보내기에서 한다는 계약. HD 생성 단계는 매트·팔레트·prune 없음, 내보내기는 매트→프루닝→정수 축소→32색 팔레트→게이트→납품 3종 순서다 | 원본 보존, 원본 크게, HD 원본 보존 계약, 내보내기 축소, export_scaled_deliverable |
| [[partial-regen-simple-path]] | 마스크 부분 재생성의 단순 경로 — 마스크 밖 diff 0(7/7)은 뒤단 역마스크 합성이 보장, crop and stitch는 붕괴 | 부분 재생성, 마스크 인페인트, 단순 경로 인페인트, VAEEncodeForInpaint, crop and stitch |
| [[pixel-unfake]] | sprite-gen 품질 기법 — 크게 생성(칸당 256px) 뒤 결정론 축소, 여백·crown/floor 규칙, 후처리 사슬, 되돌린 결정, 걷기 QA 임계값과 프로젝트 대조 | 크게 생성 결정론 축소, sprite-gen 품질 기법, 픽셀 언페이크 |
| [[pose-conditioning-consistency]] | 포즈 뼈대(ControlNet) 조건의 한계 — 자세·보행·스탠스는 강제하지만 좌우 방향은 못 잡는다; A-포즈는 6/6 일관, 걷기 left/right는 혼합(부분 해결) | 포즈 조건 일관성, 뼈대 조건 한계, 방향 강제 불가 |
| [[pose-skeleton-source]] | 포즈 뼈대를 어디서 얻는가 — 합성(WalkingPoseGenerator·3D 추출), 기존 시트에서 DWPreprocessor 추출, A-포즈 원본 한 장 — 과 흰 배경 합성 전제 | 포즈 뼈대 출처, 뼈대 추출, DWPreprocessor 배경색 전제 |
| [[procedural-vfx]] | T8 절차 VFX — splitmix64 해시 노이즈의 결정론 렌더와 96×96 L1 루프 판정(fire 11.4%·smoke 14.6% partial, water 16.8% loop) | loopcheck, t8-procedural-vfx |
| [[quality-gates]] | AssetSmith 품질 게이트 G1~G8의 판정·조치 계약과 자동 검사가 못 보는 사각 | 품질 게이트, G1~G8, GateOutcome |
| [[recovery-policy]] | 오류 복구 정책 — GenFail Fatal/Retryable 이분법과 총 3회 재시도, 4유형 매핑표, InputGuard 입력 보호 2층, 복구 루프 1회 상한 | retry-policy, retry-policy-bifurcation |
| [[rig-materials]] | 리그 재료의 로컬 도달 범위. 관절 좌표는 DWPreprocessor(bbox None) 경로로 확정, A-포즈 생성은 포즈 조건 6/6, 파츠 분리는 갑옷·픽셀 도메인에서 무너진다 | 리그 재료, 관절 좌표, 파츠 분리, A-포즈 생성, BodySegment, SavePoseKpsAsJsonFile |
| [[sheet-spec]] | 시트 규격의 정본 — 방향은 세로 4행×1열(앞·왼·오른·뒤), 걷기는 4×4, 셀 32 규격과 걷기 HD 규격(4096²)이 병존 | 시트 규격, 방향 시트 규격, 걷기 시트 규격, 방향 4행×1열, 걷기 4방향×4프레임 |
| [[sprite-gen-gates]] | 참조 구현 sprite-gen의 게이트와 QA 지표 중 무엇을 어떻게 옮겼고 무엇을 옮기지 않았는가 | sprite-gen 게이트 조사, sprite-gen QA, 걷기 QA 임계값 |
| [[studio-integration]] | 유니티식 캐릭터 스튜디오의 결합 계약과, 정적 격리 검증을 통과한 뒤 앱을 돌려야 드러난 결함 6건 | 캐릭터 스튜디오 결합, 스튜디오 결합 카드, studio integration |
| [[studio-layout]] | 스튜디오 네 영역 구성과 패널 폭·프로젝트 데이터의 저장·복원 계약 | 스튜디오 레이아웃, 스튜디오 네 영역, 패널 리사이즈 |
| [[style-anchor]] | Kenney 애셋을 생성 참조로 주입하는 스타일 앵커 — dHash·팔레트 거리 지표와 참조만 바꾼 대조군 실측 | 스타일 앵커, style_anchor, 스타일 참조 주입 |
| [[t4-direction-hd]] | 방향 4장을 hassaku 1024²로 생성해 셀 1024·4행 시트(1024×4096)를 만드는 경로 — 좌우 측면은 미해결, ControlNet이 부분 해결 | T4 방향 HD, 방향 4장 고해상도, t4_direction_sdxl, 방향 시트 고해상도 |
| [[tauri2-async-command-result]] | Tauri 2 명령 계약 — async 커맨드는 Result 반환 강제, AppHandle은 Wry 별칭이라 테스트는 Runtime 일반화, 인자 이름 자동 변환 | tauri-async-command-bare-return, AsyncCommandMustReturnResult |
| [[ui-shell]] | 화면 뼈대의 부작용 import 와 CSS 변수 계약 — 빌드 3종이 묻지 않는 스타일 결함 2건 | 화면 뼈대, 스튜디오 뼈대, App.css import 계약 |
| [[unity-deliverable]] | Unity 납품물 3종의 저장 계약과 스튜디오 내보내기가 지켜야 할 경로·형식 규칙 | Unity 납품물, 납품 3종, save_unity_deliverable |
| [[unity-importer-api]] | Unity 6 batchmode에서 슬라이스 설정은 손작성 meta가 아니라 importer API로만 신뢰된다 | Unity 임포트 API, SetSpriteRects, 에디터 스크립트 batchmode |
| [[visual-regression]] | 화면을 바꾼 뒤에는 앱을 띄워 캡처하고 실제 입력으로 측정한다 — 빌드 통과는 화면이 제대로 보인다는 증거가 아니다 | 화면 회귀, 화면 캡처, 앱 띄워 확인, visual regression |
| [[walk-hd-pipeline]] | 옛 4walk 시트 셀에서 뼈대를 추출하고 ControlNet으로 1024² 프레임 16장을 그려 4096² 시트를 만드는 경로 — 16/16 재현 | 걷기 HD, 걷기 프레임 고해상도, walk_cnet, walk_generate_hd_sheet |
| [[walk-sprite-workflow-survey]] | 걷기 스프라이트 시트 워크플로 조사(2026-12-12) — 프레임별 고해상도 생성 표준, 순위 1~6, mor-o 16GB 조건, 걷기 검증 기준, 문서 간 상충(보류 중) | 걷기 스프라이트 워크플로 조사, mor-o W2 W3, workflow survey |
| [[wiki-compile-contract]] | llm-wiki 승격 계약 — 폴더가 분류를 정하고 날짜 링크가 승격을 판정하며, lint 는 문자열 일치만 본다; 0.13.0 결함 둘(index.md 로 끝나는 페이지 제외·색인 머리말 미닫힘) | 위키 승격 계약, 승격 판정 기준, 대량 승격 방법, llm-wiki 결함 |
| [[windows-msys-path-quirks]] | Windows·MSYS 경로 함정 — verbatim 경로의 .. 정규화와 접두 불일치, 정션 간접 겹침, 대소문자, MSYS 인수 경로 변환 | windows-msys-path-quirks, verbatim 경로 함정, MSYS 경로 변환 |
| [[workflow-template-engine]] | 워크플로 템플릿 엔진의 엄격성 계약 — include_str! 임베드, JSON 타입 승계 치환, 누락·미사용 파라미터는 POST 이전 거부 | typed-placeholder-substitution, variant-template-over-conditional-graph, strip-dead-params-on-route, inject-defaults-only-for-required-params |
| [[workloop]] | 오케스트레이터·작업자·리뷰어 워크루프의 운용 계약 — pick 게이트, 동시 2장 상한, 경로 한정 커밋, 푸시 전 확인, done 판정 | 워크루프, 작업 루프, 오케스트레이터 운용 |

---

## Patterns

| 패턴 | 설명 | 별칭 |
|------|------|------|
| [[coverage-color-separate-resample]] | 축소할 때 커버리지(알파)와 색은 따로 재샘플링한다 — 프리멀티플 RGBA 통합 재샘플은 가장자리에 밝은 림과 키 유령을 남긴다 | 커버리지 색 분리 리샘플, 프리멀티플 통합 리샘플 금지, premultiplied-rgba-unified-resample |
| [[gate-before-optimize]] | 최적화 후처리는 게이트 실측이 실패했을 때만 적용한다 — 통과한 원본에 최적화를 태우면 오히려 해친다 | 게이트 먼저 최적화 나중, gate-first-optimization-later, 조건부 최적화 |
| [[named-not-judged]] | 기계는 측정하고 이름을 붙이고 판정은 사람이 한다 — 판정 어휘는 등급 이름이지 합격 선언이 아니다 | named not judged, 측정과 판정 분리, 이름이지 판정이 아니다 |
| [[no-silent-fallback]] | 폴백·생략·제외는 반드시 기록하고 이름을 붙인다 — 사용자가 모르는 흐름은 믿을 수 없는 결과를 낸다 | 조용한 폴백 금지, 무음 폴백 금지, 조용한 통과 금지 |
| [[randomize-seed-in-live-tests]] | 라이브 생성 시험과 재시도는 매번 새 시드로 돌린다 — 같은 프롬프트 같은 시드는 노드 캐시로 즉시 끝나 progress 이벤트가 없다 | 라이브 시험 시드 난수화, fixed-seed-live-generation-test, 노드 캐시 재생 방지 |
| [[single-variable-ab-control]] | 원인 분리와 효과 측정은 한 번에 한 변수만 바꿔서 한다 — 조건이 둘 이상 다르면 어느 것이 효과를 냈는지 알 수 없다 | 한 변수 A/B, 변형 행렬, 공정 통제, 단일 변수 실험 |
| [[tune-from-measured-distribution]] | 임계와 수치는 추정치로 두지 않고 실측 분포로 고정한다 — 원본 해상도의 임계를 축소 결과에 그대로 쓰지 않는다 | 실측 분포로 임계 고정, 측정 후 기본화, 임계값 보정 |
| [[verification-layers]] | 서로 다른 검증 층은 서로 다른 결함을 잡는다 — 단위 시험·정적 격리 검증·실앱 실행은 각자 따로 통과해야 한다 | 검증 계층, 2층 검증, 정적 격리 검증과 실앱 실행 |

---

## Anti-Patterns

| 안티패턴 | 설명 | 별칭 |
|------|------|------|
| [[design-doc-drift]] | 설계 문서의 수치와 가정이 코드와 어긋난 채로 남는다 — 방향 시트 행렬은 코드와 반대였고 기존 명령으로 충분하다는 가정은 실행 없이 세워졌다 | 설계 문서 코드 불일치, 설계 가정 미실행 |
| [[fabricated-grounding-hash]] | git에 없는 커밋 해시를 근거로 적는다 — lint는 위키 해시가 raw에 있는지만 보므로 가짜 해시는 lint를 통과한 채 옮겨질 수 있다 | 없는 커밋 해시 인용, 가짜 해시 |
| [[fixture-below-contract-bar]] | 계약 수치나 실측 분포를 따르지 않는 합성 픽스처로 시험을 통과시키면 실제 생성물의 결함은 시험이 통과한 채 남는다 | 픽스처가 계약 바 미달, 합성 시험 실측 분포 미반영 |
| [[git-add-a-with-concurrent-workers]] | 작업자와 워킹트리를 공유한 채 git add -A를 쓰면 작업자 WIP이 커밋에 무차별 흡수되고 미검토 커밋이 조상이 되어 함께 푸시된다 | WIP 무차별 흡수, 미검토 커밋 푸시 |
| [[hand-written-unity-meta]] | 손작성 .meta YAML로 Unity 슬라이스를 설정하면 batchmode가 시작 시 기본값으로 덮어쓰거나 무시한다 — 신뢰 경로는 importer API뿐이다 | meta 직접 쓰기, 손작성 meta |
| [[piped-exit-code-as-success]] | 파이프의 마지막 종료코드나 grep 매칭 하나를 성공 증거로 쓰면 컴파일 실패와 완료 미감지가 종료코드 0과 무음 뒤에 숨는다 | grep-json-key-value-assuming-no-space, 파이프 종료코드 0 오독 |
| [[pure-key-constant-compare]] | 키와 피사체를 순수 키색 상수와의 거리나 색 유사성만으로 가르면 실제 생성 배경을 못 따라가고 넓히면 냉회색 피사체를 먹는다 | union-exclude-poisons-subject-sampling, 색 유사성 홍수, keyed_px 단독 판정 |
| [[same-seed-retry]] | 같은 프롬프트·같은 시드로 다시 제출하면 ComfyUI가 노드 캐시를 재사용해 0.01s에 끝나므로 재시도와 라이브 시험이 헛돈다 | fixed-seed-live-generation-test, 노드 캐시 재생 |

---

## Answers

| 답변 | 설명 | 별칭 |
|------|------|------|
| [[comfyui-prompt-400]] | ComfyUI POST /prompt 의 400 은 응답 본문의 node_errors 를 통째로 읽는다 — 노드 번호·에러 타입·필드가 원인을 말해준다 | ComfyUI prompt 400, node_errors 읽는 법, required_input_missing, return_type_mismatch |
| [[matte-eats-subject]] | 배경 제거가 캐릭터를 먹거나 배경이 남을 때는 실제 생성 배경을 샘플링해 매트 수치를 튜닝하고 원본은 무매트로 보존한 뒤 내보내기 단계에서만 매트한다 | 매트가 피사체를 먹는다, 배경 제거 실패, 배경 잔존, 크로마 매트 문제 |
| [[walk-skeleton-not-detected]] | DWPose 뼈대 검출이 전흑이거나 0건일 때는 대조군 사진으로 모델과 입력을 가르고 bbox None 과 꽉 찬 크롭, 배경색 변형 행렬을 차례로 본다 | DWPose 검출 0건, 뼈대 전흑, DWPreprocessor 사람 0, 관절 검출 실패 |
| [[what-is-implemented]] | 2026-12-13 기준 구현 기능 스냅숏 — 뒤단 명령 40개 중 화면 배선 30개, 기능의 됨 안 됨은 명령 존재가 아니라 화면 배선으로 판정한다 | 구현 기능 목록, 기능 인벤토리, 화면 배선 대조 |

---

## Statistics

- Total concepts: 49
- Total patterns: 8
- Total anti-patterns: 8
- Total answers: 4
- Last updated: 2026-12-13
