---
status: active
description: "llm-wiki 승격 계약 — 폴더가 분류를 정하고 날짜 링크가 승격을 판정하며, lint 는 문자열 일치만 본다; 0.13.0 결함 둘(index.md 로 끝나는 페이지 제외·색인 머리말 미닫힘)"
tags: [concept, llm-wiki, wiki-compile, lint]
aliases: [위키 승격 계약, 승격 판정 기준, 대량 승격 방법, llm-wiki 결함]
created: 2026-12-13
confidence: 4
---
# 위키 승격 계약 (wiki-compile-contract)

raw 를 위키로 옮길 때 지키는 계약과 검증 범위. 승격 여부는 날짜 링크 하나로 판정되고 lint 는 문자열 일치만 본다 — 둘 다 "옮긴 내용이 사실"이라는 뜻은 아니다.

## First Principles
- 폴더가 분류를 정한다 — 페이지는 `docs/wiki/concepts|patterns|antipatterns|answers/` 에 두고 파일명이 페이지 id 다(Case 90).
- 승격은 날짜 단위 — 어느 페이지든 날짜 링크 한 번이면 그 날짜 raw 는 승격으로 센다(Case 90).
- lint 는 위키→raw 문자열 일치 — 해시·에러 인용이 raw 에 있는지만 보고 raw 해시의 git 실존은 보지 않는다(Case 89).
- 검증은 여러 층 — 구조 검사와 lint 와 실제 검색은 저마다 다른 것을 잡는다 → [[verification-layers]].

## Details
### 계약 — 소스에서 확인(lib/wiki-compile.js, 0.13.0)
- 색인 행은 페이지 머리말의 `description` 한 줄과 `aliases` 로 만들어진다 — 길고 두꺼운 설명은 색인 표를 부풀린다.
- `tags`·`aliases` 는 한 줄 배열(`[a, b]`)로만 적는다.
- 승격 판정(lib/wiki-compile.js:130): `if (reason === null && !referenced.has(date)) reason = 'unpromoted';` — 날짜 이름 링크나 `raw/날짜.md` 경로가 언급됐는가 만 본다.
- `compile list` 의 `No new logs found.` 는 날짜가 각각 한 번 이상 언급됐다는 뜻이지 **Case 전부가 페이지에 실렸다는 뜻이 아니다**.

### lint 가 보는 것 / 안 보는 것(Case 89·90)
| 본다 | 안 본다 |
|---|---|
| 머리말의 `status`(active·deprecated·draft·superseded·resolved)와 `created` | raw 해시의 git 실존 — 가짜 해시를 옮겨도 통과 |
| 모든 이중 대괄호 링크가 페이지 이름이나 실재하는 raw 날짜인가 | 페이지 내용의 진위 |
| 페이지의 `hash:` 와 에러 인용이 raw 에 문자 그대로 있는가 | 날짜 링크 밖의 Case 누락 |
| raw 에 2회 이상 나오는 이름에 페이지가 없는 경우(Uncompiled Knowledge) | |

- 처방: 해시는 `git cat-file -e` 로 실존을 확인한 목록만 인용한다 → [[fabricated-grounding-hash]].

### 0.13.0 결함 둘(Case 90 — 패키지 쪽 수정 사항, 저장소에서는 우회만)
1. **lint 는 파일명이 `index.md` 로 끝나는 페이지를 전부 건너뛴다.** lib/wiki-lint.js:64 — `const allFiles = getAllFiles(wikiRoot).filter(f => f.endsWith('.md') && !f.endsWith('index.md'));` 색인 파일만 빼려는 뜻인데 `kenney-index` 라는 페이지가 없는 것으로 계산돼 그 페이지로 가는 링크가 전부 깨진 것으로 보고됐다. 우회: 페이지를 `kenney-assets` 로 개명하고 옛 이름은 별칭에 둔다. **위키 페이지 파일명을 `index.md` 로 끝내지 않는다.**
2. **색인 머리말이 열리기만 한다.** lib/wiki-compile.js:215 — `let indexContent = \`---\ntags: [index]\n\n# Wiki Index\n\n${headerLine}\n\`;` 닫는 `---` 가 없다.
   - 증상: `⚠ 1 file(s) have invalid qmd.metadata frontmatter and are excluded from filtered search`
   - 색인 파일이 검색에서 빠진다(걸러진 파일이 색인 파일이라는 건 추정 — 그 모음에서 머리말이 고장 난 파일은 그것 하나뿐이다). 색인은 `compile index` 마다 다시 써서 손으로 고쳐도 되돌아온다.

### 대량 승격 방법 — raw 4일치(89 Case)로 페이지 68장(Case 90)
1. **추출** — 읽기 전용 조수들이 raw 와 조사 문서에서 사실·수치·증상을 뽑아 저장소 밖 임시 폴더에 Case 초안으로 쌓는다.
2. **이름 정리** — raw 에 2회 이상 나오는 이름은 페이지 id, 1회는 별칭. 문서끼리 충돌하는 수치는 한쪽을 고르지 말고 페이지에 비고·정정으로 나란히 적는다.
3. **초안** — 조수 여러 명이 각자 **자기 파일만** 쓴다. 링크는 미리 정한 목록만, 해시는 실존을 확인한 목록만 쓰게 한다. 지시서에는 "원문이 다르면 원문을 따르고 보고하라"를 넣는다 — 이번에 조수 5건이 지시서의 오류(누락·중복 배정·잘못된 날짜·잘못된 동작 이름)를 그렇게 잡아냈다.
4. **검증** — 구조 검사(예상 페이지 수·줄 수·들어오는 링크 없는 페이지) → `llm-wiki lint` → 설명 문장 정리 → `llm-wiki compile index` → `llm-wiki compile list` → 실제 검색.

### 이번 승격이 못 옮긴 것(Case 90 기준)
- raw 의 위생 문제는 원문대로 남아 있다 — Case 40 은 저장소 어디에도 없고 Case 72 는 둘로 나뉘어 있으며(72a·72b) 가짜 해시 7개(Case 45~51)는 정정 카드 대기다.
- 산출물 실측 일부는 raw 가 아니라 완료 기록(`docs/kanban/done/`)에만 있다 — 위키는 그 문서들을 보조 근거로만 인용한다.

## Related
- [[fabricated-grounding-hash]] — lint 가 잡지 못하는 가짜 근거
- [[verification-layers]] — 층이 다르면 잡는 결함이 다르다
- [[windows-msys-path-quirks]] — 검증 출력을 다루는 셸의 함정
- [[workloop]] — 카드와 완료 기록이 산출물을 남기는 곳

## Grounding (References)
- [[2026-12-13]] — Case 77, 89, 90 · hash:a4e992f, hash:a8d09e2
