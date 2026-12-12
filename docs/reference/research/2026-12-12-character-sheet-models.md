# 조사 — 픽셀아트 캐릭터 시트용 로컬 모델 (2026-12-12)

> 조사 방법: 웹(Civitai·HF·커뮤니티). 기준 화풍(knight.png)을 직접 열어 확인: 고해상 캔버스 위 **대형 청키 픽셀 블록 + 플랫 음영 + 깨끗한 실루엣**의 chibi 기사.
> "HD 청키 스타일"이 후보 판정의 핵심 축. 갤러리 열람 10건은 브라우저로 실제 이미지를 봤다(명시), 나머지는 문서·메타데이터만 확인했다.
> 하드 제약: 외부 API 금지·로컬 16GB. 보존 사유: 사용자 지시(2026-12-12). 원문은 에이전트 보고 그대로.

## 1. SDXL 픽셀아트 체크포인트·머지

| 이름 | 출처 | 용량/VRAM | 라이선스 | 갤러리 판정 | pixel-art-xl 대비 |
|---|---|---|---|---|---|
| **MiaoMiao Pixel** (Illustrious V-Pred 1.1) | [Civitai 1180112](https://civitai.com/models/1180112) | 6.46GB fp16 / 최소 2.5GB | **RentCivit만 — 상업 이미지 판매 허용 안 됨** | **직접 확인**: 진짜 청키 픽셀 + 디테일한 아니메 픽셀 일러스트, 품질 최상. 17.2k 다운로드 | 단일 캐릭터 화질은 확실히 상회하나 라이선스 제약 |
| PixelWave 최신판 | [Civitai 141592](https://civitai.com/models/141592) | schnell04 fp8 11GB / 1.5GB~ | schnell04=Apache 2.0, Turbo REBORN은 상업 불가 | **직접 확인**: 이름과 달리 **픽셀아트 모델 아님** — 네온 크리처·사진写实 일반 미학 파인튠. FLUX 라인은 schnell 04(Apache)가 최신, SDXL 09/10/11 병행 | 해당 없음(제외 권고) |
| Pixel Art Diffusion XL (Yamer) | [Civitai 277680](https://civitai.com/models/277680) | 6.8GB | RentCivit만 | 문서만. 2024년산, dl 35.7k로 최다 | pixel-art-xl과 동률 추정, 우위 근거 없음 |
| Pixel Alchemy (="Pixel Alchemist") | [Civitai 469255](https://civitai.com/models/469255) | 6.8GB | Image+RentCivit | 문서만. SDXL, dl 11.3k | 근거 부족 |
| All in one Pixel Model | [Civitai 34](https://civitai.com/models/34) | 2GB (SD1.5) | 상업 전면 허용 | 문서만. SD 1.5 시대산 | HD 청키 스타일에 구조적으로 열위 |
| **versusePIXEL** | — | — | — | **확인 못함** — Civitai API(`query=versus`, `pixel`)·웹검색 모두 부재. 이름이 잘못 기억됐을 가능성 | — |

## 2. 캐릭터 시트/턴어라운드 LoRA

| 이름 | 출처 | 용량 | 라이선스 | 갤러리 판정 |
|---|---|---|---|---|
| **news_v_com Game Character Sprites** (Illustrious) | [Civitai 1936887](https://civitai.com/models/1936887) | 217MB | **상업 전면 허용** | **직접 확인**: 청키 픽셀 그대로, 방향별(앞/옆/뒤) 그리드 시트, 흰 배경, 정렬 양호. 리뷰 520개 100% 긍정. 트리거 `pixel_character_sprite, sprite sheet, multiple views, from side, from behind` |
| **zukemax CharSheet/Turnaround Gen** (Illustrious) | [Civitai 2925755](https://civitai.com/models/2925755) | 162MB | 상업 전면 허용 | **직접 확인**: 정면/측면/후면 일관성 최상급, 흰 배경, 의상·색 유지. 단 **스무스 아니메 화풍(비픽셀)** — 후처리 픽셀화용. `charsheet` 트리거, 강도 0.5~1.0 |
| emon112 RPG Character Sprite | [Civitai 1397312](https://civitai.com/models/1397312) | 88MB(Anima) | **Anima판 = CircleStone 비상업**(직접 확인), RentCivit만 | **직접 확인**(워크플로 썸네일): 3×4 그리드 앞/옆/뒤 시트 양호, 투명배경 프롬프트 |
| TR character sheet | [Civitai 1340645](https://civitai.com/models/1340645) | 49MB | 상업 허용 | 문서만. dl 5.3k |
| Pony CharTurn | [Civitai 692970](https://civitai.com/models/692970) | 163MB | 상업 허용 | 문서만. dl 2.5k |

## 3. klein 4B/9B 계열

| 이름 | 출처 | 용량 | 라이선스 | 갤러리 판정 |
|---|---|---|---|---|
| **FLUX.2-klein-4B 베이스** | [HF black-forest-labs](https://huggingface.co/black-forest-labs/FLUX.2-klein-4B) | 7.76GB / bf16 16GB 내 여유, 4스텝 | **Apache 2.0, gated 없음** | (베이스) |
| **Limbicnation/pixel-art-lora** | [HF](https://huggingface.co/Limbicnation/pixel-art-lora) | 325MB | Apache 2.0, CC0 학습데이터 | **직접 확인**: 오크·드래곤 청키 픽셀 스프라이트, **진짜 투명 RGBA**, 실루엣 깨끗. 14.2k 다운/월. 단일 스프라이트 전용, 512×512 |
| fal/flux-2-klein-4b-spritesheet-lora | [HF](https://huggingface.co/fal/flux-2-klein-4b-spritesheet-lora) | 76MB | Apache 2.0 | **직접 확인**: 2×2 그리드(아이소 좌우/측면/탑다운) 구조 일관성 우수하나 **오브젝트(차량) 학습, 빨간 배경 고정, 스무스 스타일**. 캐릭터는 미검증 |
| svntax_dev 4-Walk Small | [Civitai 2356302](https://civitai.com/models/2356302) | 88MB | 상업 전면 허용 | **직접 확인**: 빨간 깃털 기사 포함 4×4 방향별 시트, 정렬 우수. **klein 4B base 필수(distilled는 픽셀 붕괴)**. 512→128 다운(4px 블록) — 논리해상 32×32라 HD 청키와 불일치 |
| koute High-Res (klein 9B) | [Civitai 2606611](https://civitai.com/models/2606611) | 260MB | **FLUX Non-Commercial v2.1 + 9B는 HF gated** | **직접 확인**: 4px 미세픽셀(스무스하게 보임) — 목표의 대형 블록과 반대 방향. 제작자 스스로 V0 불만족 |

## 4. 일반 명성 모델 + 픽셀화 후처리

- **Illustrious-XL v2.0** ([HF OnomaAIResearch](https://huggingface.co/OnomaAIResearch/Illustrious-XL-v2.0), 6.94GB): **creativeml-openrail-m = 상업 가능**. v1.1은 `other`(비상업 계열)라 v2.0을 쓸 것. zukemax/news_v_com LoRA 조합의 기반.
- NoobAI-XL은 HF 라이선스 `other` — 상업 전 확인 필요(문서만 확인).
- 조합 사례: zukemax가 "Illustrious/NoobAI 전반에서 작동" 명시. 후처리는 k-centroid/nearest 축소가 정석(svntax 문서에서도 k-centroid 권장을 직접 확인).

## 5. 기타

- **Z-Image Turbo** ([HF Tongyi-MAI](https://huggingface.co/Tongyi-MAI/Z-Image-Turbo), Apache 2.0, bf16 32.9GB/fp8 ~13GB, 16GB VRAM): tarn59 Pixel Art LoRA([Civitai 1770073](https://civitai.com/models/1770073), 162MB, 상업 허용) — **직접 확인: 갤러리가 사실상 스무스 일러스트, 픽셀 효과 약함**. 시트 구조화 LoRA 부재로 열위.
- **Chroma1-Radiance** ([HF lodestones](https://huggingface.co/lodestones/Chroma1-Radiance), Apache 2.0): 픽셀공간 무VAE·알파 잠재력 있으나 연구 프로토타입(다운로드 0, 실험 워크플로 단계) — 실용성 미확인(문서만).
- **rd-flow-64** ([HF Retro-Diffusion](https://huggingface.co/Retro-Diffusion/rd-flow-64), 542MB, 2GB GPU): 네이티브 64×64+진짜 알파+팔레트 제한. 라이선스: **모델은 비상업, 출력물은 상업 자유**(직접 확인). 64×64 논리해상이라 HD 청키 룩과 불일치(문서 기반 평가).
- **Qwen-Image-2512** ([HF Qwen](https://huggingface.co/Qwen/Qwen-Image-2512), Apache 2.0, bf16 57.7GB): 그리드 아티팩트·픽셀 LoRA "fat pixels" 불일치가 Reddit 다수 스레드로 재확인됨. 16GB에선 양자화 필수 — 배제 권고.

## 결론

**상위 3 추천**
1. **FLUX.2-klein-4B + Limbicnation/pixel-art-lora** — Apache 2.0 완전 상업, 토큰 불필요, 8.1GB, 4스텝 고속, 유일한 진짜 투명배경 RGBA(직접 확인). 기존 SDXL+pixel-art-xl 대비 배경 처리·픽셀 정합성·속도 개선이 확실. 시트는 프롬프트 시도 + fal LoRA 교차 실험.
2. **Illustrious-XL v2.0 + news_v_com pixel_character_sprite** — 직접 확인된 갤러리가 목표 화풍(고해상 청키+다방향 시트+흰 배경)에 가장 근접, 상업 허용, 7.2GB. 리뷰 신뢰도 최고.
3. **Illustrious-XL v2.0 + zukemax charsheet → 픽셀화 후처리(k-centroid/nearest)** — 다방향 일관성이 구조적으로 최강(직접 확인). 캐릭터 자유도 최고, 픽셀 스타일은 후처리가 담당하는 2단 파이프라인. 2번과 베이스 공유 시 추가 162MB.

**직접 돌려야 아는 것**: (1) klein 4B가 "front/side/back views" 프롬프트로 시트를 뽑는지, 알파 가장자리 잔여물, `chibi` 트리거 시 knight.png 스타일 근접도 (2) news_v_com의 프레임 정렬률(행별 캐릭터 높이 일치)과 해상도별 블록 크기 제어 (3) zukemax 출력을 k-centroid 축소했을 때 청키 균일성·팔레트 정리 필요성.

**다운로드 합계**: 1안 8.2GB, 2안 7.2GB, 3안(+0.16GB). 셋 전부 ≈ 15.5GB.

**Civitai 토큰 필요(따로 표기)**: 2·3안의 LoRA(news_v_com, zukemax, emon112, svntax)와 MiaoMiao Pixel은 Civitai 전용 = **계정·토큰 필요**. 1안(klein 4B, Limbicnation, fal)은 HF라 **토큰 불필요** — HF 우선 원칙과 맞물려 1안이 최우선 검증 대상. Illustrious 베이스는 HF에서 토큰 없이 가능하나 LoRA 취득에만 토큰이 든다.
