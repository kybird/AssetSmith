# 조사 — AI 스프라이트 성공 사례와 품질 기준 (2026-12-12)

> 조사 방법: 웹(reddit·itch.io·Hacker News·유료 도구 공개 문서·slynyrd·lospec). 이미지/영상 증거 기준 판정.
> 하드 제약: 외부 API 금지·로컬 16GB. 보존 사유: 사용자 지시(2026-12-12). 원문은 에이전트 보고 그대로.

## 판정 요약

**"시트 통생성(단일 프롬프트로 8프레임 시트)"이 게임에 쓸 수 있는 결과를 낸 사례는 확인하지 못했다.** 이미지 증거를 갖춘 유일한 성공 사례는 **"3D로 실루엣·타이밍을 잠그고, 이미지 모델로 포즈별 리페인트, 결론적 후처리(팔레트 강제·격자 스냅·프레임 자동 기각)"로 80%를 해결한 하이브리드**였다. 다만 이 사례조차 이미지 생성에 유료 API를 쓴다고 작성자가 밝혀, **"완전 로컬(16GB)"로 확증된 걷기 시트 사례는 확인 못함**이다. 가장 근접한 로컬 경로는 ①3D/믹사모 실루엣 고정 → ②로컬 이미지 모델 리페인트 → ③결정론 후처리이며, 전 단계가 16GB에서 실행 가능한 도구들로 구성된다.

## 1. 성공 사례 (이미지/영상 증거 기준)

**유일한 강한 사례 — r/aigamedev, 2026-12-09.** [AI can draw one great sprite. Getting 8 frames that don't flicker was the real problem.](https://www.reddit.com/r/aigamedev/comments/1ygmdlr/ai_can_draw_one_great_sprite_getting_8_frames) (GIF 2종 공개, 게임 구글플레이 무료 출시). 사용 모델은 비공개(확인 못함). 작성자 서술: "Every AI tool I tried could make one beautiful sprite. The moment I asked for a walk cycle, the fur 'boiled' — each frame reinvented the shading, the lantern drifted, the legs changed length." 파이프라인: Claude가 Blender에 3D 블록아웃·포징(실루엣·타이밍 잠금) → 이미지 모델이 "승인된 인게임 스프라이트를 스타일 레퍼런스로" 포즈별 리페인트, **모든 포즈를 한 시트에 넣어 생성**(모델이 한 번에 보면 디자인이 일관 유지됨) → 자체 스크립트로 3D 실루엣에 스냅, 몬스터당 40색 팔레트 강제, 프레임 간 색 '홀드'. 정지 부위의 색 변화 픽셀 비율을 픽커 지표로 측정해 **0.69→0.36, 게임 내 수작업 스프라이트와 동급**. 한계 자진 보고: 한 방향만 완성, 2픽셀 미만 디테일은 후처리에서 소멸. 주의: 이미지 생성 비용이 "already quite high"라 유료 API 사용 정황 — 로컬 재현성은 미검증. 외부 평가도 혼재: 한 커멘터는 "the warping is still apparent... it definitely reads as AI generated"라고 평가.

**중간 확실도 사례.** 같은 스레드에서 DCW-labs가 유료 Autosprite를 쓰되 수작업 보정 필요하다고 보고([autosprite.io](https://www.autosprite.io)); HugoDzz는 전용 픽셀 모델(Sprite Fusion)을 훈련 중이나 **가중치 비공개·진행 중**([Phaser 보도](https://phaser.io/news/2026/08/sprite-fusion-tilemap-editor-phaser), [HF 프로필에 모델 없음](https://huggingface.co/HugoDzz)). r/aigamedev의 "90% 일관성" 주장은 ChatGPT 이미지 기반이며 걷기 시트 전체 품질 증거는 약함([스레드](https://www.reddit.com/r/aigamedev/comments/1wv3c0h/what_are_you_guys_using_to_make_consistent)). itch.io devlog에서 이미지 증거와 함께 "AI 생성 걷기 시트를 게임에 넣었다"고 확정할 만한 글은 발견 못함.

## 2. 실패·한계 보고와 원인

- **[r/aigamedev "Why is maintaining consistency across frames still so difficult?"](https://www.reddit.com/r/aigamedev/comments/1wy5plm/why_is_maintaining_consistency_across_frames)**, **["ai SUCKS at adding animations to sprite sheets"](https://www.reddit.com/r/aigamedev/comments/1oitqju/ai_sucks_at_adding_animations_to_sprite_sheets)**(원문 열람 실패, 검색 요약 기준 낮은 확실도 — 대안으로 "영상 생성 후 프레임 추출" 제시).
- **정량 측정 사례** — [Rangy.ai 에세이](https://rangy.ai/blog/ai-pixel-art): 32×32·12색을 요청한 결과 **44,725개 고유색**, 가상 픽셀 폭 26~32px 요동, **격자 준수율 2%**, 안티에일리어싱 4.5%. "pixel art is a constraint, not a style" — 프롬프트로 격자·팔레트 제약은 안 통한다는 실측. 결론: "Generate for the look, convert for the format, and draw by hand for anything small or animated."
- **[r/roguelikedev (2023)](https://www.reddit.com/r/roguelikedev/comments/10nlfyr/ai_generated_sprite_sheets)**: 단일 스프라이트+수정은 쓸 만하나 "animation frames aren't there yet"(검색 요약만, 원문 열람 실패 — 낮은 확실도).
- **[HN 토론](https://news.ycombinator.com/item?id=44207304)**: "These are not pixel art because they don't use a regular pixel grid... style is inconsistent."
- **원인 종합**: 확산 모델은 프레임마다 이미지를 '재해석'한다. 진짜 픽셀 애니메이션은 "움직이는 부분만 손대고 나머지는 미수정"인데 통생성은 그 불변성이 없어 윤곽 요동·클러스터 이동·비례 호흡이 'boiling'으로 관측된다. 성공 사례 작성자 표현대로 "Step 4(후처리) is honestly 80% of the result".

## 3. 상용 도구 방법론 역설계

**PixelLab** ([스켈레톤 문서](https://www.pixellab.ai/docs/tools/animate-with-skeleton)): 스켈레톤 가이드 프레임 생성. 핵심 기법 = **키프레임 freeze → 나머지 프레임 생성/inpainting**(예: 1·3·4 고정, 2만 inpaint), fixed head로 얼굴 고정, 16~256px 캔버스. → **로컬 재현 가능부분**: freeze+inpaint 루프(img2img·inpaint), 스켈레톤≈OpenPose/ControlNet. **불가부분**: 그들의 전용 모델(비공개).

**Retro Diffusion** ([애니메이션 페이지](https://retrodiffusion.ai/ai-pixel-art-animation-generator)): 캐릭터 레퍼런스 재사용 + **팔레트 잠금** + "animates on the pixel grid itself", 4/8방향, 시트·GIF 내보내기, $0.05/이미지. 공개 가중치 [rd-flow-64](https://huggingface.co/Retro-Diffusion/rd-flow-64): 271M, 64×64 전용, ComfyUI 노드 제공 — 그러나 **애니메이션 미지원**(애니는 유료 스튜디오 전용), **모델 자체는 비상업 라이선스**(생성 이미지는 상업 가능), [기술 리포트](https://retrodiffusion.ai/blog/rd-flow-64-technical-report)(열람 타임아웃, HF 카드로 대체 확인). **rd-animation 류 공개 가중치: HF 조직 페이지에 없음 — 확인 못함(비공개)**. RD 저자 본인의 원인 분석: AI 실패 = intention·precision·consistency ([X 아티클](https://x.com/RealAstropulse/article/2039341997639565586)).

**Astort**: 해당 명칭의 도구를 **확인 못함** — 유사명은 AutoSprite(유료, 사용자 보고상 수작업 보정 여전).

**공통 역설계 결론**: 유료 도구의 우위는 모델 자체보다 **①온모델 정렬(스켈레톤/레퍼런스) ②팔레트 고정 ③키프레임→중간 보간 ④격자 강제**의 파이프라인이며, 이 중 ①③④는 로컬 무료(ControlNet, img2img, k-centroid/양자화)로 재현 가능하다. "전용 픽셀 모델이 걷기 시트를 잘 내놓는다"는 우위는 유료 API에 의존.

## 4. 장인 기준 → 채점 체크리스트

[slynyrd Pixelblog 50](https://www.slynyrd.com/blog/2024/5/24/pixelblog-50-human-walk-cycle) + [Pixelblog 25](https://www.slynyrd.com/blog/2020/1/23/pixelblog-25-motion-cycles) + [lospec Sandy Gordon](https://lospec.com/pixel-art-tutorials/walk-cycles-by-sandy-gordon) + [Spritefy](https://spritefy.com/blog/pixel-art-walk-cycle) 기준:

1. **프레임 수**: 8이 최적("economy and fluidity" 균형), 4는 최소·단독 부족, 6이 절충.
2. **4키프레임 구조**: Contact(인물 최저 높이, 다리 최외곽) → Down → Pass(최고 높이, 다리 교차) → Swing, 후반 4프레임은 미러+원근 보정.
3. **머리 높이 곡선**: **삼각파**여야 유기적 — 완전 사인파는 부자연.
4. **팔-다리 역스윙**: 반대편 팔다리가 공유 운동량으로 연동.
5. **주름 일관성**: "consistent tension anchor points and direction throughout all frames".
6. **픽커(뭉개짐) 지표**: 움직이지 말아야 할 부위의 프레임 간 색 변화 픽셀 비율(성공 사례 기준 0.36 이하 = 수작업급).
7. **격자·팔레트**: 단일 블록 크기, 프레임 전체 공유 팔레트(40색 내외), 2픽셀 미만 디테일 생존 여부.
8. **게임 통합**: 보행 속도-애니 속도 일치(불일치 시 skating).

## 5. 대안 접근의 증거

**(a) 고해상도→결정론 픽셀화 2단계**: 격자·팔레트 문제는 확실히 해결됨 — k-centroid([Astropulse Aseprite 확장](https://astropulse.itch.io/k-centroid), [오픈 구현](https://github.com/MiniMages/aseprite_k_centroid)), LoRA 다운스케일 표기([nerijs/pixel-art-xl](https://huggingface.co/nerijs/pixel-art-xl) 8x NN, [8bitdiffuser](https://civitai.com/models/185743/8bitdiffuser-64x-or-a-perfect-pixel-art-model) "8x로 pixel-perfect", [Flux.2 Klein pixel LoRA](https://civitai.com/models/2606611/high-resolution-pixel-art) 4x). 그러나 Rangy 실측상 **얼굴·손·가는 선 소멸, 32px 이하는 "needs redrawing rather than converting"**, 프레임 간 일관성은 여전히 모델 최약점. → 단독으로는 부족, 후처리 단계로서 필수.

**(b) 3D→렌더→픽셀화**: 가장 강한 결정론적 일관성 증거군. [Mesh2Sprite v2.5](https://blenderartists.org/t/addon-mesh2sprite-v2-5-batch-bake-3d-models-into-8-dir-pixel-art-2d-normal-maps/1659109)(믹사모 애니 포함 배치 베이크 → 8방향 시트+노멀맵), [PixelOver 3D 워크플로](https://docs.pixelover.io/tutorials/first_steps3d)(믹사모 캐릭터 예제), [Pixelize3D 가이드](https://2bytesgoat.com/projects/pixelize3d/mastering-pixelize3d). 성공 사례의 "Blender 블록아웃 실루엣 잠금"이 이 계열의 변형. 품질 한계: 3D 렌더 특유의 뭉툭한 실루엣 — 커멘터 Tarrantx는 이 경로의 "pixel movement/flicker issue was pretty distracting"이라 보고하고 **WAN 2.2 영상모델+movement LoRA**(수십 시간 훈련)로 이동. 영상모델 경로의 로컬 자원: [svjack/Pixel WAN LoRA](https://huggingface.co/svjack/Pixel_wan_2_1_14_B_image2video_lora) 등 존재하나, **픽셀화 시 팔레트·격자 재요동이 미해결**이라고 같은 스레드에서 지적.

## 최종 판정

**커뮤니티는 "시트 통생성"으로는 게임급 걷기 시트를 달성하지 못했다(이미지 증거 없음). 달성된 사례는 전부 '생성은 룩에만, 정합성은 결정론에'라는 하이브리드다.** 공통점: ①움직임·정렬은 3D/스켈레톤이 담당 ②스타일 레퍼런스로 포즈별 재생성 ③모든 프레임을 한 시트에 ④팔레트 강제·격자 스냅·자동 기각이 결과의 80% ⑤프레임 간 불변 픽셀을 지표로 측정. 유료 도구(PixelLab 스켈레톤, RD 스튜디오)가 이를 제품화했으나 API 의존이고, 그들의 공개 가중치(rd-flow-64)는 애니미지원이며 비상업 라이선스다. **확인 못함 목록**: 완전 로컬 16GB 확증 사례, 성공 사례의 사용 이미지 모델, rd-animation 가중치, Astort라는 도구, itch.io devlog의 확정 성공 사례. 근접 로컬 경로: PixelOver/Mesh2Sprite식 3D→픽셀화(전 단계 16GB 가능, 품질 증거 가장 강함)에 slynyrd 체크리스트(위 8항)를 자동 채점 게이트로 결합하는 것.
