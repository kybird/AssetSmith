---
title: Unity 메타·manifest 생성기
status: doing
ordinal: 13000
created: 2026-12-10
milestone: M2 후처리·게이트·Unity 출력
claimed_by: worker
claimed_at: 2026-12-11T02:07+09:00
---

## Goal
<!-- kanban:goal:begin -->
sheet.png.meta와 manifest.json을 규격대로 생성한다
<!-- kanban:goal:end -->

## Acceptance Criteria
<!-- kanban:ac:begin -->
- [ ] #1 meta가 Multiple·grid rect·spriteID를 포함한다
- [ ] #2 manifest에 frame_layout이 기록된다
<!-- kanban:ac:end -->

## Plan

## Notes
- 2026-12-10T23:00+09:00 — 지시서(sprite-gen 조사 2026-12-10): [할 것] manifest에 ① frame_layout을 상태별 rect 배열(x,y,w,h)로 ② durations_ms 배열 계약(fps 등간격보다 우선) ③ 셀 재사용 허용(동일 프레임 인스턴스는 rect 공유 — 아틀라스 절약) ④ degraded_static_fallback 불리언(폴백 남발 방지 명시 필드). [건드리지 말 것] 런타임은 rect만 소비 — 알파에서 격자 추론 금지 원칙. [틀리기 쉬운 곳] rect와 Unity meta sprite rect의 좌표계(좌하 원점) 차이. 참조: sprite_gen\compose\compose_atlas.py 241-255행
- 2026-12-10T23:59+09:00 — 보강(2차 조사 D 2026-12-10): durations_ms는 균등 round(1000/fps) 원칙 — **프레임별 지속시간 변화는 프레임 복제가 담당**(복제는 셀 rect 공유라 비용 0, per-frame duration 이중 진실 금지). 셀 재사용 키=(소스인덱스, 변형, 픽셀편집, 위상). plain 변종 파일 부재는 조용한 pixel 폴백 금지 — 에러로 굽기 중단. 참조: compose\compose_atlas.py:84-208
- 2026-12-11T00:01+09:00 — 보강(2차 조사 A 2026-12-11 — 납품물 계층): **파생 캐시와 납품물 분리** — 중간 프레임은 파생 캐시(재유도 가능), 외부 소비자(Unity)는 확정 납품물(curated/상당)에서만 설치. 파생 캐시에서 직접 복사 금지 — 편집 전 이미지가 조용히 납품되는 실패 모드. 매니페스트 필수 필드: game_input·degraded_static_fallback:false·절대 rect·frame_variant·curation_applied. 참조: docs\run-contract.md §2-c, architecture.md

## Handoff

## Result
