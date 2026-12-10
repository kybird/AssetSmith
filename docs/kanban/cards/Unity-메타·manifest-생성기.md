---
title: Unity 메타·manifest 생성기
status: todo
ordinal: 13000
created: 2026-12-10
milestone: M2 후처리·게이트·Unity 출력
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

## Handoff

## Result
