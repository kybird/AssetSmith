---
status: active
description: "셸 검증 신호의 함정 — 파이프 종료코드 위장, JSON grep 무음 실패, 백틱 명령 치환, ugrep 래퍼 경로와 한글 깨짐"
tags: [concept, bash, shell, verification]
aliases: [bash-pipestatus, PIPESTATUS 패턴, 셸 검증 신호]
created: 2026-12-13
confidence: 3
---
# 셸 검증 신호의 함정 (bash-pipestatus)

파이프 끝 `tail` 의 종료코드가 cargo 실패를 종료코드 0 으로 위장했다. 같은 종류의 조용한 실패가 JSON grep(3세션 연속), 큰따옴표 안 백틱, ZCode 셸의 ugrep 래퍼에서도 났다.

## First Principles
- 파이프의 종료코드는 마지막 명령의 것이다. 관심 명령의 실제 코드는 `${PIPESTATUS[0]}` 로 명시 출력한다.
- JSON 상태 판정은 셸 grep 으로 하지 않는다 — 파서를 쓴다.
- 셸 유틸리티는 `type <이름>` 으로 정체를 먼저 확인한다. 파일 목록은 `find`·`git ls-files` 로 얻는다.
- 한글 출력을 바이트 길이로 자르지 않는다. 파일 내용은 Read 도구로 본다.

## Details

### 파이프 종료코드 (Case 1)
- `cargo check 2>&1 | tail -20` 형태에서 cargo 실패가 삼켜졌다. run_in_background 통지는 파이프 최종 exit 만 본다. 환경: Git Bash (MSYS), cargo 1.97.1.
- 증상: ``error: could not compile `assetsmith` (lib) due to 3 previous errors.``
- 통지는 `Background command "Type-check Rust backend with cargo" completed (exit code 0)` 였고, 이를 성공으로 오독해 1차 수정이 지연됐다. 백그라운드 검증 커맨드는 아래 패턴이 필수다.

```bash
cargo check --message-format short 2>&1 | tail -15; echo "CARGO_EXIT=${PIPESTATUS[0]}"
```

### JSON grep 무음 실패 (Case 18)
- ComfyUI 0.24.0 /history(및 일부 엔드포인트)는 콜론 뒤 공백이 있는 JSON 직렬화다. `grep -c '"completed":true'` = 0, `'"completed": true'` = 1.
- 증상: `(무음 — 스크립트가 '"completed":true' grep으로 완료를 감지 못해 300초 풀 대기)`
- 같은 패턴이 3세션(템플릿 엔진·T3·klein)에 걸쳐 재사용됐다. 실패가 "조용히"(폴링 타임아웃 후 어차피 결과 출력)라 드러나지 않았고, wall_ms 왜곡으로 발각됐다.
- 수정: `': *true'` 패턴 + 폴링 간격 1s 로 타이밍 정밀도 회복. 근본 대책은 완료 판정을 python json 파싱으로.

### 큰따옴표 안 백틱 (Case 63)
- 카드 지시서를 큰따옴표 문자열에 넣으면서 파일 이름을 백틱으로 감싸자 셸이 명령 치환으로 해석했다. 모든 줄이 실패해 부작용은 없었다.
- 증상: `src-tauri/tauri.conf.json: line 3: productName:: command not found`
- 증상: `line 34: syntax error near unexpected token '}'`
- 본문은 항상 quoted heredoc 변수(`N=$(cat <<'EOF' … EOF)`)로 만들어 `"$N"` 으로 넘긴다.

### ugrep 래퍼의 경로 출력 (Case 77)
- ZCode 셸(Git Bash/MSYS)의 `grep` 은 시스템 grep 이 아니라 ugrep 7.8.4 래퍼 함수다(`type grep` → "grep is a function").
- `-l`·`-r` 출력은 운영체제 구분자(역슬래시)를 섞는다 — `grep -r -l "Wiki Index" docs/wiki` → `docs/wiki\index.md`. 이걸 `while read`(백슬래시를 먹는 기본형)에 넘기니 경로가 `docs/kanbancards…` 로 변했다. 명령 자체는 성공했지만 루프 안의 두 번째 명령이 전부 실패했다.
- 증상: `ugrep: warning: docs/kanbancardsT5-후속-소건-—-증거-이미지-라벨-확대-·-게이트-상태-화면-표시-·-정지-표본-보강.md: No such file or directory`
- 증상: `ugrep: warning: docs/kanbancards\ComfyUI-크래시-자동-재기동-(계획-§6-M4-미구현-갭).md: No such file or directory`
- 수정 — 2026-12-13 실측: 카드 23장 전부 제목·상태·마일스톤 출력(작업 19·마일스톤 3·무소속 묶음 1). 파일 목록은 `find`(또는 `git ls-files`)로 얻고 검색은 `/usr/bin/grep` 으로 한다.

```bash
find docs/kanban/cards -name "*.md" | sort | while IFS= read -r f; do
  printf '%s | %s | %s\n' "$(/usr/bin/grep -m1 -E '^status:' "$f")" "$(/usr/bin/grep -m1 -E '^title:' "$f")" "$(/usr/bin/grep -m1 -E '^milestone:' "$f")"
done
```

### 한글 출력 바이트 절단 (Case 77)
- 한글이 든 줄을 `cut -c1-150`·`cut -c1-200` 으로 자르니 명령 출력 전체가 깨졌다 — 같은 grep 을 자르지 않고 돌리면 멀쩡하다. 메커니즘은 추정이다: 바이트 단위 잘라내기가 UTF-8 문자를 중간에서 끊어 무효 바이트가 생기면, 도구가 출력 전체를 다른 코드 페이지로 복호화하는 것으로 보인다. 짧게 자른 `cut -c1-40` 은 문자 경계에 떨어져 멀쩡했다 — 항상 깨지는 것은 아니다.

## Related
- [[piped-exit-code-as-success]] — 파이프 종료코드를 성공으로 오독
- [[verification-layers]] — 검증 신호의 신뢰 구간
- [[windows-msys-path-quirks]] — MSYS 인수 변환·역슬래시 경로
- [[workloop]], [[comfyui-api]] — 지시서 heredoc·/history 응답 형식
- [[fabricated-grounding-hash]]

## Grounding (References)
- [[2026-12-10]] — Case 1, 18 · hash:39c50ae
- [[2026-12-12]] — Case 63 · hash:2f0fca4
- [[2026-12-13]] — Case 77 · hash:a8d09e2
