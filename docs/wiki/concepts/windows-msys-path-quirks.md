---
status: active
description: "Windows·MSYS 경로 함정 — verbatim 경로의 .. 정규화와 접두 불일치, 정션 간접 겹침, 대소문자, MSYS 인수 경로 변환"
tags: [concept, windows, path, msys]
aliases: [windows-msys-path-quirks, verbatim 경로 함정, MSYS 경로 변환]
created: 2026-12-13
confidence: 3
---
# Windows·MSYS 경로 함정 (windows-msys-path-quirks)

Windows 의 `canonicalize()` 는 verbatim 경로(`\\?\`)를 돌려주고, 그 접두 때문에 `..` 검사와 `starts_with`/`==` 비교가 조용히 무력화됐다. 정션 경유 간접 겹침은 생성 전 비교로 원천적으로 안 보였다. MSYS 는 인수를 경로로 바꿔 카드를 못 찾게 한다.

## First Principles
- 경로 포함 검사의 강제점은 canonicalize + starts_with(pack_root) 다. `..` 조기 검사는 명확한 오류 메시지용 벨트이고, 서스펜더는 starts_with 다.
- `..` 검사는 사용자 원문 문자열에서 join 전에 한다. verbatim 베이스로 join 한 뒤에는 흔적이 없다.
- 비교 전에 양변을 평문으로 통일한다. 오류 메시지는 원문 경로를 유지한다.
- 링크는 언제든 실경로를 바꾼다 — 생성 전 원문 비교와 기록 직후 실경로 재검증 2층이고, 덮어쓰기는 사전 스냅샷으로만 되돌린다.

## Details

### 함정 1 — verbatim 베이스 join 의 `..` 정규화 (Case 45)
- 증상: `경로 해소 실패(채택): "\\?\C:\Users\kybir\AppData\Local\Temp\adopt-test-trav1-...\outside.png": 지정된 파일을 찾을 수 없습니다. (os error 2)`
- 증상: `DEBUG adopt: raw="../outside.png" joined="\\?\C:\...\outside.png" has_parent=false`
- `pack_canon.join("../outside.png")` 의 결과에 `blaster-kit\..` 가 이미 사라져 있다. join 뒤의 `Component::ParentDir` 검사는 아무것도 못 잡는다.
- 수정: `has_parent_dir(&raw)` — 사용자 입력 원문에서 조기 검사(join 전). 참조 에셋 경로(obj mtllib·mtl map_*·gltf uri)도 동일 게이트 통과.

### 함정 2 — verbatim 경로 컴포넌트 파싱 (Case 45)
- verbatim 경로 문자열을 그대로 `components()` 로 파싱하면 접두가 `Prefix`/`Normal("?")`/`Normal("C:")` 로 깨진다. 검사하려면 `strip_prefix(r"\?\")` 후 재파싱해야 한다.

### 함정 3 — verbatim vs 평문 접두 불일치 (Case 47)
- 증상: `입력 파일 경로 아래 출력은 거절: ()`
- `check_output_overlap` 은 `output.canonicalize()` 실패 시 원문 경로로 폴백한다. 입력은 `fingerprint` 시점에 canonicalize된 verbatim 경로로 저장돼 있다. Windows 에서 두 형태의 `starts_with`/`==` 비교는 접두 컴포넌트(Prefix::VerbatimDisk vs Prefix::Disk)가 달라 항상 false 다.
- 출력이 아직 없어 canonicalize 가 폴백하는 상황(생성 전 출력 — 실사 공통)에서 겹침 검사 3분기가 전부 무력화됐다. 케이스 1(출력 디렉터리가 존재)만 canonicalize 성공으로 우연히 통과했다 — 구멍 닫기 테스트가 기능 버그를 잡은 사례.
- 수정: `normalize_for_compare` — 비교 전 양변에서 verbatim 접두(`\\?\`·UNC 형태)를 제거해 평문으로 통일. 3분기 비교(equality·output-in-input·input-in-output)를 모두 정규화 경로로 수행. 수정 후 케이스 2 Err("내부") + 케이스 1·형제 허용 유지, recovery 15 passed.

### 함정 4 — 정션 경유 간접 겹침·대소문자 (Case 49)
- 증상: `(정션 설치 후) outj/in.png의 실경로 == real/in.png == 입력 파일 자체 — 자기 복제 착지 가능`
- 생성 전 비교는 원문 경로만 본다. 정션·심링크는 쓰는 시점 이후 생겨도 실경로는 canonicalize 해야 드러난다.
- 수정: `verify_output_after_write` — 기록 직후 canonicalize 로 실경로를 얻어 같은 3분기 비교. Err 이면 호출자가 이번에 쓴 출력만 되돌린다(입력 절대 미삭제). 3분기 비교를 `overlap_reason` 공유 헬퍼로 뽑아 두 검사가 같은 판정을 쓴다.
- 대소문자: Windows 는 비구분 FS 인데 비교가 구분적이었다. 영향은 거짓 음성(같은 파일 다른 표기를 놓쳐 자기 복제 허용)이지 거짓 양성이 아니다. `normalize_for_compare` 에 Windows 비교 전용 소문자화(cfg(windows); unix 는 미접용).
- 실측: mklink /J outj→real 설치 전 Ok → 설치 후 재검증 Err("기록 후 재검증")·Err("포함") → rmdir 로 정션만 제거 → 입력 파일 존재+지문 동일. recovery 16 passed, 전체 191 passed.
- 정정: 처음 주장은 "계층 준비+테스트 증명"(재검증이 파이프라인 기록 지점에 아직 연결되지 않았다)이었으나, 재작업으로 기록 지점 3곳이 실제로 재검증하고 정션 착지를 거절·복원한다(테스트로 단정).
- 연결 3곳: `unity_meta::write_deliverable(base, d, guard: Option<&InputGuard>)`(시트·meta·manifest 기록 직후 3파일 재검증 — T4·T5 는 Some, T2·T6 는 로컬 입력 부재로 None), `adopt.rs`(소스 전부 지문 → 복사+바이트 검증 뒤 dest 재검증), `write_t7_texture_files`(텍스처 기록 직후 재검증 — 현재 None, 테스트는 Some 으로 방어 실증).
- 롤백 한계: 삭제만으로는 부족했다 — 정션 착지 시 기록이 입력 파일을 덮어썼고(유닛 단언 실패로 관측) 삭제 스킵으로는 내용이 돌아오지 않는다. 사전 스냅샷 복원(write_deliverable 3파일·t7 1파일: 기록 전 바이트 저장, 실패 시 원본 복원·신규는 제거)으로 보강, 196 passed.

### 함정 5 — MSYS 인수 경로 변환 (Case 63)
- 증상: `✗ 카드를 못 찾았다: T1 크로마 근원 결함: SDXL+pixel-art-xl 플랜 크로마 비생성(0/18)`
- 제목에 `/` 가 있는 카드가 Git Bash 에서 안 찾아졌다 — MSYS 인수 경로 변환. `MSYS_NO_PATHCONV=1 llm-wiki …` 로 돌린다.

### 함정 6 — ugrep 래퍼의 역슬래시 경로 출력 (Case 77)
- 증상: `ugrep: warning: docs/kanbancardsT5-후속-소건-—-증거-이미지-라벨-확대-·-게이트-상태-화면-표시-·-정지-표본-보강.md: No such file or directory`
- ZCode 셸의 `grep` 은 ugrep 7.8.4 래퍼 함수고 `-l` 출력이 `docs/wiki\index.md` 처럼 역슬래시를 섞는다. 파일 목록은 `find`(또는 `git ls-files`)로 얻고 검색은 `/usr/bin/grep` 으로 한다.

## Related
- [[recovery-policy]] — 입력 보호·기록 후 재검증 계약
- [[bash-pipestatus]] — grep 래퍼·한글 출력
- [[kenney-assets]] — 채택 복사의 경로 게이트
- [[workloop]] — MSYS 인수 변환으로 카드 못 찾음
- [[verification-layers]] — 생성 전·기록 후 2층

## Grounding (References)
- [[2026-12-12]] — Case 45, 47, 49, 63 · hash:2f0fca4
- [[2026-12-13]] — Case 77 · hash:a8d09e2
