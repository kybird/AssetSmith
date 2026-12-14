// 방법 카탈로그 — 만드는 방법별 카드 내용 (설계 §5).
//
// **사실 출처 규칙**: 요약·잘하는 것·한계는 template.rs 명령 주석·docs/raw
// Case 기록에서만 가져오고, 근거를 각 항목 주석에 남긴다. 과장 금지.
//
// sample: 해당 방법으로 실제 생성한 결과 1장(긴 변 512px 이하). 파일이 없으면
// null — 화면에는 '예시 준비 중'으로 보인다. seed는 재현 가능하도록 기록.

// 예시 이미지 — 파일이 없는 방법은 null(화면에 '예시 준비 중'). 정적 import을
// 쓰지 않는 이유: 파일 하나가 없어도 빌드가 깨지지 않게 하기 위함.
const sampleFiles = import.meta.glob<string>(
  "../assets/method-samples/*.png",
  { eager: true, query: "?url", import: "default" },
);

function sampleUrl(id: string): string | null {
  const key = `../assets/method-samples/${id}.png`;
  return sampleFiles[key] ?? null;
}

export type ScreenId = "icons" | "character" | "tiles" | "textures" | "vfx";

export type Method = {
  id: string;
  screen: ScreenId;
  step: string;
  /** 실제로 호출되는 백엔드 명령 — 무결성 시험이 이 이름을 검증한다. */
  command: string;
  summary: string;
  how: string;
  goodFor: string[];
  limits: string[];
  needs: string;
  sample: string | null;
  sampleSeed: number | null;
  /** 이 방법의 기본 생성 해상도 — 설정 화면이 보여주고 사용자가 덮어쓴다.
   *  null = 해상도 개념이 없는 방법(절차 VFX). 출처: 각 명령의 실제 파라미터. */
  defaultDims: { width: number; height: number } | null;
};

export const METHODS: Method[] = [
  {
    id: "icon-single",
    screen: "icons",
    step: "단일",
    command: "comfy_generate(t1_icon)",
    summary: "아이콘 한 장을 만든다",
    how: "텍스트와 참조 이미지로 1024² 한 장을 그리고 배경을 지운 뒤 아이콘 크기로 줄인다.",
    goodFor: [
      "게임 아이콘 한 장이 필요할 때 — 정사각 1장 결과",
      // 출처: template.rs "T1 — 아이콘 단건 (SDXL+pixel-art-xl, 정사각 1장)"
    ],
    limits: [
      "초록 계열 의상·소품은 배경 제거가 일부 남을 수 있다",
      // 출처: Case 31 — 크로마 매트 한계(녹색 의상 회피 지시)
    ],
    needs: "없음 — 바로 만들 수 있다",
    defaultDims: { width: 1024, height: 1024 },
    sample: sampleUrl("icon-single"),
    sampleSeed: 4201,
  },
  {
    id: "icon-batch",
    screen: "icons",
    step: "배치",
    command: "batch_generate_icons",
    summary: "목록으로 여러 아이콘을 한 번에 만든다",
    how: "이름·프롬프트 목록을 순서대로 만들고, 배경 제거·크기 조절 후 한 시트로 모아 낸다.",
    goodFor: [
      "여러 아이콘을 목록으로 한 번에 — 항목별 성공·실패가 기록된다",
      "성공한 아이콘만 시트에 모인다",
      // 출처: batch.rs 명령 주석 "아이콘 순차 생성 → 항목별 후처리 → 2^n 그리드
      // 조립 → 납품물 3종. 실패 아이콘은 시트에서 제외되고 이유가 남는다"
    ],
    limits: [
      "아이콘 크기는 16 또는 32만 지원",
      // 출처: batch.rs check_cell_fit — 프리셋 밖은 loud 실패
    ],
    needs: "없음 — 바로 만들 수 있다",
    defaultDims: { width: 1024, height: 1024 },
    sample: sampleUrl("icon-batch"),
    sampleSeed: 4202,
  },
  {
    id: "character-still",
    screen: "character",
    step: "① 기본 한 장",
    command: "comfy_generate(t3_master_still)",
    summary: "캐릭터 기준이 될 한 장을 만든다",
    how: "텍스트로 세로 한 장을 만든다. 참조 이미지를 넣으면 자동으로 참조 방식으로 바뀌어 생김새를 고정한다.",
    goodFor: [
      "뒤의 방향·걷기 단계가 모두 이 한 장을 보고 그린다 — 캐릭터 기준",
      "참조 이미지로 기존 캐릭터 생김새를 고정",
      // 출처: template.rs T3 주석 "승인 단계용 원본" + T3 변주 img2img 자동 전환
    ],
    limits: [
      "참조를 비우면 프롬프트만으로 그려진다 — 생김새가 매번 달라진다",
      // 출처: comfy_generate — reference_image 유무로 방식 자동 전환
    ],
    needs: "없음 — 바로 만들 수 있다",
    defaultDims: { width: 832, height: 1216 },
    sample: sampleUrl("character-still"),
    sampleSeed: 4203,
  },
  {
    id: "character-directions",
    screen: "character",
    step: "② 방향",
    command: "t4_generate_sheet",
    summary: "앞·왼·오·뒤 4방향 정지 컷을 만든다",
    how: "승인한 기본 한 장을 1단계 참조로 앵커를 만들고, 그 앵커를 다시 참조해 4방향을 기본 한 장과 같은 1024² 정사각으로 각각 그려 원본 그대로 4행 시트로 모은다.",
    goodFor: [
      "각 방향이 기본 한 장과 같은 해상도라 디테일이 살아 있다 — 승인 시트는 가공 없는 생성 원본이다",
      // 출처: t4.rs 2단계 앵커 주석 + 카드 '방향 4장 고해상도'(2026-12-12) —
      // 1024² 정사각 방향별 생성(셀 1024·시트 1024×4096) + 3차 라이브 실측 판정
      // 전환 2026-12-12(HD 매트·프루닝 제외 — 원본 보존)
    ],
    limits: [
      "기본 한 장(① 단계)이 먼저 필요하다",
      "승인 시트는 원본 그대로다 — 배경(초록 화면)·구석의 작은 유령 그림·색 통일·윤곽·게임 크기 축소는 내보내기 축소 단계에서 한 번에 적용된다",
      // 출처: 카드 '방향 4장 고해상도' 지시서("축소는 다음 카드 '내보내기 축소
      // 규격' 몫") + 3차 라이브 실측 판정 전환(매트·프루닝 이관 — 원본 최대 보존)
      // + Case 31 — 크로마 매트 한계
    ],
    needs: "없음 — 바로 만들 수 있다 (기본 한 장만 먼저)",
    defaultDims: { width: 1024, height: 1024 },
    sample: sampleUrl("character-directions"),
    sampleSeed: 4204,
  },
  {
    id: "character-walk",
    screen: "character",
    step: "③ 걷기",
    command: "walk_generate_hd_sheet",
    summary: "4방향×4프레임 걷기 시트를 프레임마다 크게 그려 만든다",
    how: "걷기 동작의 뼈대를 잡아 16프레임을 한 장씩 1024² 크기로 그려 4×4 시트로 모은다. 각 프레임은 기본 한 장(① 승인본)을 함께 참조해 생김새를 유지한다.",
    goodFor: [
      "프레임이 1024² 고해상도 — 게임 크기로 줄여도 디테일이 살아 있다",
      "프레임별 성공·실패가 낱낱이 기록된다",
      // 출처: what-is-implemented.md 대조표(2026-12-13) "walk_generate_hd_sheet —
      // 1024² 프레임 16장 → 4096² 시트(4walk 생성은 폴백으로 존치)" + CharacterStudio
      // WalkHdWire 주석 "프레임별 상태·뼈대 잉크(‰)가 전부 남는다(조용한 누락 금지)"
    ],
    limits: [
      "프레임 16장을 한 장씩 그려 몇 분 소요된다",
      "왼쪽·오른쪽 방향은 어긋나 섞일 수 있다 — 포즈는 자세를 고정하지만 방향까지는 못 한다",
      "기본 한 장(① 단계)이 먼저 필요하다",
      // 출처: Case 88 실측(255s/16프레임 · "left/right 행은 측면·3/4·뒷면 혼합" ·
      // "포즈 뼈대는 자세·보행을 강제하지만 방향까지는 못 한다") + CharacterStudio
      // masterStillPath 빈값 검사 "걷기 HD는 기본 승인본이 필요하다"
    ],
    needs: "없음 — 바로 만들 수 있다 (기본 한 장만 먼저)",
    defaultDims: { width: 1024, height: 1024 },
    sample: sampleUrl("character-walk"),
    sampleSeed: 4205,
  },
  {
    id: "tiles-single",
    screen: "tiles",
    step: "단일",
    command: "t6_generate_tileset",
    summary: "이어지는 타일셋을 만든다",
    how: "텍스트로 큰 타일 한 장을 만들고, 가장자리를 서로 이어 붙여 반복 가능하게 만든 뒤 47종 타일로 파생해 시트로 모은다.",
    goodFor: [
      "지형 반복 타일 — 이음새 검사 결과가 함께 표시된다",
      "47종 표준 타일 파생",
      // 출처: tile.rs "오프셋 블렌드(시밀러 노드 부재 — Case 33)" + "blob 47 파생"
    ],
    limits: [
      "고주파(잔잔한 질감이 많은) 타일은 이음새 등급이 참고용까지 떨어질 수 있다",
      // 출처: Case 33 — seed B 고주파 한계, t7.rs 주석 "고주파 텍스처의 Warn은
      // 알려진 한계(Case 33 seed B)"
    ],
    needs: "없음 — 바로 만들 수 있다",
    defaultDims: { width: 1024, height: 1024 },
    sample: sampleUrl("tiles-single"),
    sampleSeed: 4206,
  },
  {
    id: "texture-single",
    screen: "textures",
    step: "단일",
    command: "t7_generate_texture",
    summary: "반복되는 텍스처 한 장을 만든다",
    how: "텍스트로 512 또는 1024 정사각을 만들고 가장자리를 이어 붙여 반복 가능하게 만든다. 배경 제거는 하지 않는다.",
    goodFor: [
      "바닥·벽 질감 한 장 — 512 또는 1024만 선택",
      "이음새 검사 결과가 기록된다",
      // 출처: t7.rs "출력 2^n 강제 — 512/1024 외 요청은 loud reject" + "G8 Pass 또는
      // Warn 기록 — AC 물증"
    ],
    limits: [
      "512·1024 외 크기는 거절된다 (조용한 리사이즈 없음)",
      "고주파 질감은 이음새 등급이 참고용까지 떨어질 수 있다",
      // 출처: t7.rs loud reject + Case 33
    ],
    needs: "없음 — 바로 만들 수 있다",
    defaultDims: { width: 512, height: 512 },
    sample: sampleUrl("texture-single"),
    sampleSeed: 4207,
  },
  {
    id: "vfx-single",
    screen: "vfx",
    step: "단일",
    command: "t8_generate_vfx",
    summary: "불·연기·물 같은 효과 애니메이션을 만든다",
    how: "절차 방식으로 프레임들을 계산해 만든다 — 생성 모델을 쓰지 않아 같은 시드면 같은 결과가 나온다. 시트와 움직이는 PNG를 함께 준다.",
    goodFor: [
      "불·연기·물 효과 — 같은 시드로 같은 결과(재현)",
      "생성 모델 없이도 만들 수 있다",
      // 출처: vfx.rs "절차 방식... splitmix64 해시, value_noise" + "APNG(png set_animated)"
    ],
    limits: [
      "종류는 불·연기·물 중 하나",
      "생성 모델을 쓰지 않으므로 자유로운 그림 스타일은 제한",
      // 출처: lib.rs t8 명령 "fire|smoke|water 중 하나다 (loud reject)"
    ],
    needs: "없음 — ComfyUI를 켜지 않아도 만들 수 있다",
    defaultDims: null,
    sample: sampleUrl("vfx-single"),
    sampleSeed: 4208,
  },
];

/// 화면별 방법 목록 — 각 화면 위에 카드로 나열된다 (설계 §5).
export function methodsForScreen(screen: ScreenId): Method[] {
  return METHODS.filter((m) => m.screen === screen);
}

/// 명령이 실제 존재하는지 검증용 — 백엔드 invoke 이름 목록.
/// t5_generate_walksheet 는 백엔드 폴백으로 존재한다 — 화면이 부르는 건 아니다
/// (what-is-implemented.md 2026-12-13: "프론트는 걷기 HD 본대만 안다").
export const KNOWN_COMMANDS = [
  "comfy_generate",
  "batch_generate_icons",
  "t4_generate_sheet",
  "t4_direction_single",
  "t5_generate_walksheet",
  "walk_generate_hd_sheet",
  "t6_generate_tileset",
  "t7_generate_texture",
  "t8_generate_vfx",
] as const;
