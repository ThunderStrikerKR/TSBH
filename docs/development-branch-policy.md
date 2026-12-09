# TSBH 브랜치 운영 규칙 — 2026-11-16

## 기준 브랜치

- **`main`은 유일한 신규 개발 기준선이다.** 2026-11-16 PR #24 병합 커밋 `b3b45156cfb7265e99e46c4f3b86f9023144ad18`부터 Rust/Tauri 통합 코드가 들어 있다.
- 병합 직전의 구 `main`은 `backup/main-before-rust-integration-20261116` (`30a19cd2da7533dd2ed36b807593309bde70a7eb`)에 보존한다. 복구 판단 없이 덮어쓰거나 지우지 않는다.
- `integration/final-rust-migration-20261116`은 이전 통합 검증 기준을 추적하기 위해 보존하지만 **새 작업의 기반으로 사용하지 않는다**.
- `main` 통합 완료, 전체 Rust 업무 소유권 이전 완료, 반도 현장 배포 승인 및 기존 운영 데이터 이관 승인은 **서로 다른 상태**다.

## 새 작업 방식

1. GitHub Desktop에서 `Fetch origin` 후 `main`으로 전환하고 `Pull origin`으로 최신 상태를 가져온다.
2. **매번 최신 `main`에서** `fix/<문제>` 또는 `feat/<기능>`의 짧은 작업 브랜치를 만든다. 여러 병렬 세션은 소유 파일과 작업 범위를 서로 겹치지 않게 분리한다.
3. 해당 브랜치에서 수정·타입 검사·업무 동등성·회귀 테스트를 완료하고 `main`을 대상으로 PR 하나를 만든다.
4. `main` 대상 PR에서 `.github/workflows/migration-output.yml`의 **Rust/Windows 15개 선행 작업 + 최종 게이트**가 모두 성공해야 병합한다. 별도 `verify-tauri.yml` 회귀 검사도 실패를 방치하지 않는다.
5. PR을 `main`에 병합한 후 `main`에서도 동일한 통합 CI를 다시 실행한다. 검증된 병합 SHA를 업무 기록에 남긴다.
6. 완료된 작업 브랜치는 원격 병합·데이터 보존을 확인한 뒤 삭제할 수 있다. 고유 변경이 남은 브랜치는 원칙적으로 보존하되, 아래의 검증된 보관 이관 조건을 모두 충족하면 사용자 승인 범위 내에서 원격 브랜치만 삭제할 수 있다. PR 종료는 브랜치 삭제와 다르다.

## 과거 브랜치 보관 이관 — 2026-12-10 (259차 사용자 승인)

- `main`, `backup/main-20261128-0213`, `backup/main-before-egui-20261119`, `backup/main-before-rust-integration-20261116`, `integration/final-rust-migration-20261116`, `integration/main-approved-255` 및 활성 업무·워크플로·PR 참조는 유지한다.
- 2026-11-16 감사의 상품 수정 전 백업 `backup/feature-before-*` 6개에 한하여 기존 보존 지시를 해제한다. 승인된 정확한 이름과 HEAD, 모든 커밋의 현행 `main` 포함 여부를 삭제 직전 확인한 경우에만 별도 Bundle 없이 삭제할 수 있다. 다른 백업의 보호는 해제하지 않는다.
- 승인된 과거 개발·검증 브랜치 46개는 기존 분류의 이름과 HEAD를 기준으로 전체 Git 이력을 포함하는 로컬 Git Bundle에 이관한다. `git bundle verify`, `git bundle list-heads`의 모든 대상 SHA·ref 일치, SHA256과 대상 목록 기록을 확인한 뒤 원격 ref 삭제를 허용한다. 보관 파일은 삭제 후에도 유지한다. 고유 변경이 운영에 반영되었거나 폐기 승인되었다는 뜻은 아니다.
- 실제 삭제 전 열린 PR의 head/base, 유지 대상의 직접 워크플로/작업 참조, 로컬 사용 여부 및 HEAD 변경이 없는지 확인한다. 필요한 기존 CI 로그·Artifact는 Git Bundle에 포함되지 않으므로 별도 보존되거나 이미 보존된 근거로 충분함이 확인된 범위만 이관한다. 남은 미확정 참조·증거가 있으면 해당 브랜치만 보류한다. 새 CI·회귀검사를 추가로 실행하지 않는다.
- 삭제는 승인된 정확한 원격 ref에 한하여 현재 HEAD를 검증하는 lease 및 명시적 확인을 거쳐 수행한다. 운영 소스, 데이터, 브랜치 보호 설정, 기존 필수 검사 및 배포 승인 조건을 변경하거나 우회하지 않는다. 역사적 감사 문서는 당시 기록으로 보존하며 이 예외는 이번 승인 범위에만 적용한다.

## 과거 기준점 태그 전환 및 완료 검증 정리 — 2026-12-10 (261차 사용자 승인)

- 위 259차의 핵심 기준선 보존 규칙에 대한 이번 한정 예외다. `main`은 유일한 신규 개발 기준선으로 유지하며, 아래 5개 과거 기준점의 보존 매체만 원격 브랜치에서 같은 커밋의 고정 Git 태그로 바꿀 수 있다. 태그는 릴리스 발행이나 배포 승인이 아니다. 기존 태그를 덮어쓰지 않는다.

| 원격 브랜치 | 보존 태그 | 승인 기준 HEAD |
| --- | --- | --- |
| backup/main-20261128-0213 | archive/main-20261128-0213 | e2e6fcbaf45e2e5826a74be1c5f15102270bdbd3 |
| backup/main-before-egui-20261119 | archive/main-before-egui-20261119 | 5c2d4dacee7a0be401b08ed765169f1409a696f2 |
| backup/main-before-rust-integration-20261116 | archive/main-before-rust-integration-20261116 | 30a19cd2da7533dd2ed36b807593309bde70a7eb |
| integration/final-rust-migration-20261116 | archive/final-rust-migration-20261116 | feb029bbc645d94ef81f20d9d4f07c365bf2866e |
| integration/main-approved-255 | archive/main-approved-255 | 41fdf1853590188d171d151492307074180be3a9 |

- 완료된 검증 브랜치 `integration/main-merge-validation-250` (17276c7311dfcd699ffbd4c9339178c73f2af6f2), `integration/200-env14-residual` (23717c05b1442e993568d87ad348825006f2a337)만 추가 삭제 대상으로 승인한다. 기존 MAIN 포함 근거를 적용하고 필요한 원본 검사 증거는 유지한다. 250차 자동 push 검사 참조가 해소되지 않으면 그 브랜치만 보류한다.
- 실행 직전 7개 승인 HEAD와 MAIN ancestry, 로컬 worktree/열린 PR/활성 외부 참조, 필요한 기존 증거 및 태그·삭제 이벤트의 CI 영향을 확인한다. 태그 5개는 원격에서 동일 커밋을 가리키는지 확인된 후에만 원래 브랜치를 lease로 삭제한다. 과거 workflow의 역사적 실행 조건은 원본을 바꾸지 않고 보존하되 실제 재사용이 필요하면 명시적으로 원래 ref를 복원한다. 현재 MAIN의 200차 수동 portable acceptance 조건은 완료된 과거 실행 경로로만 취급하며 현재 배포 승인이나 필수 검사를 대체하지 않는다. 다른 활성 참조, HEAD 변경, 태그 충돌, 자동 CI 실행 위험 또는 미보존 필수 증거가 있으면 해당 작업을 중단한다.
- 이번 예외는 위 7개에만 적용한다. 이전 Bundle/Artifact, 나머지 원격 브랜치와 PR, 운영 소스·데이터·기존 필수 검사·GitHub 보호 설정·배포 승인 조건은 유지한다. 신규 CI/빌드/회귀검사와 검사 우회 금지.

## 과거 보안 및 종료 PR 브랜치 보관 이관 — 2026-12-10 (261차 후속 사용자 승인)

- 다음 6개만 기존 검증된 Bundle 이관 예외의 추가 대상으로 승인한다. PR #67/#76/#78은 원래 HEAD로 미병합 종료되었으며, PR #77/#90의 기존 운영 소스 통합과 별개로 과거 고유 변경 전체의 기능 동등성 또는 폐기를 선언하지 않는다.

| 원격 브랜치 | 승인 기준 HEAD |
| --- | --- |
| audit-154-p01-p02 | 27a21245312d0114b62cfcf1d0034f8106221b8f |
| test/191-env14-release-acceptance | fdb05c3c029e1f5ad490ea7a2f5b3fc4a589d0e0 |
| test/199-integrated-native-perf | 1d9994ce6e40360e32b0916acfbd93735dc839f5 |
| security/v0.8.0-pre-release | a867d4b5cb2ef0119039d723f0ec97aa80e5144e |
| integration/v0.8.0-security | d403db382baf8a5e156d6d757efdfd1648142665 |
| integration/v0.8.0-security-i09 | d35c3efaef6bff4c9815e7dcef411f89e18c08e3 |

- 기존 46개 Bundle/Artifact를 변경하지 않고 6개 정확한 원격 ref의 전체 Git 이력을 별도 단일 Bundle로 저장한다. 기존 verify/list-heads SHA·ref 전수 일치, SHA256 및 목록 보존, 필요한 기존 로그·Artifact의 별도 보관 조건을 그대로 적용한다. 기존 기록을 재사용하며 미회수 원본 증거를 재생성하기 위한 CI는 실행하지 않는다.
- MAIN의 위 보안 브랜치 전용 자동 실행 조건만 퇴역시킨다. MAIN push/PR/수동 검사, 독립 OCR 승인, Full/Update/선택 이미지 패키지, 운영 DB 복원·ACL·SMB 및 현장 배포 승인 조건은 유지한다. I09에서만 실행되던 세 job/step은 MAIN 검사로 전환하지 않으며 과거 코드를 보존한다. IMG-08의 기존 수동 실행은 유지한다. 과거 ref의 재현이 필요하면 기존 Bundle로 복원한다.
- 삭제 전 열린 PR, 활성 workflow/작업 참조, 로컬 worktree, 정확한 HEAD, 필요한 증거 보존 및 자동 CI 영향 확인 후 승인된 ref만 lease로 삭제한다. 이전 사본에 남은 참조는 활성 사용 여부를 구분하고 별도 명시적 근거 없이는 예외 처리하지 않는다. 나머지 브랜치/PR, 기존 필수 검사 및 배포 승인, 운영 소스·데이터·GitHub 보호 설정은 변경하지 않는다. 신규 CI·빌드·회귀검사 및 검사 우회 금지.

## 인식 엔진 기록 브랜치 보관 이관 — 2026-12-10 (261차 후속)

- MAIN의 유일한 활성 업무추적표 이관 커밋 e45ab6c4e9bbae91d659d52eb45e2d6102eb492c를 기준으로 `integration-recognition-rebuild`의 활성 보존 목적은 종료되었다. 대상 HEAD 240c4365f913da002b610ac24919defd06fc7ba4 및 고유 이력 62개를 기존 전체 이력 Bundle 방식으로 별도 보관하고, 기존 정책의 원격 삭제 조건 충족 후 이관할 수 있다. 공통 조상 이후 순변경은 업무추적표 1개이며, 원본 본문과 MAIN 고유 이력 문구는 이관 기록에 보존되었다. 전체 브랜치 재병합 또는 고유 이력 폐기가 아니다.
- MAIN의 해당 브랜치 push 참조 8개만 정리한다. 기존 MAIN push/PR/수동 검사와 7개 과거 전용 감사·벤치마크의 수동 실행 및 검사 본문은 유지하고, 과거 브랜치 전용 자동 검사를 MAIN 자동 검사로 확대하지 않는다. 원본의 역사적 workflow 사본을 수정하지 않는다.
- 삭제 직전 승인 HEAD, 열린 PR 및 활성 참조, 로컬 worktree, 기존 필요 증거 보존, 자동 CI 영향, 별도 Bundle의 verify/list-heads ref·SHA 일치와 SHA256·목록 기록을 확인한다. 다른 보존 브랜치 사본의 과거 조건은 실제 사용과 구분하고 확인된 조건만 예외로 인정한다. 외부 사용 또는 미보존 필수 증거가 있으면 중단한다. 정확한 원격 ref의 lease 삭제만 허용하며 실제 실행은 명시 확인 후 진행한다.
- 기존 업무추적표의 25책임/78ID/12조건, 공식 종결3/25·0/12, 자료·학습·장기 안정성·formal UI 미종결 범위, 미승인 학습 운영 반영 금지, 별도 보안/OCR/배포 승인 조건 및 MAIN 병합 승인 유지. 기존 46개 및 6개 Bundle/Artifact, 과거 기준 태그, 다른 브랜치 및 PR, 운영 소스·데이터·GitHub 보호 설정·필수 검사는 변경하지 않는다. 신규 CI·빌드·검사 반복·전체 재병합 금지.

## 작업 종료 기준

- Rust 이전 작업 완료: 실제 운영 UI의 업무 판단이 Rust를 호출하고, 원래 TS 테스트 오라클과 동등하며, 업무 데이터 보존과 Windows 네이티브 동작을 확인한 상태.
- UI 안정화 완료: 실데이터형 주문·상품·배송, 다양한 화면 크기와 배율, 카카오톡 연동 등 실제 UI 기준을 충족한 상태.
- 현장 배포 완료: 배포용 EXE, 원래 DB 백업·복원·설치, 작업자 인수 검증을 모두 통과한 상태.
- `main`의 CI 성공만으로 위 3가지를 한꺼번에 완료 처리하지 않는다.

## 금지사항

- `main` 또는 오래된 브랜치에 `force push`하여 기록을 덮어쓰지 않는다.
- 내용이 다른 과거 작업 브랜치를 확인 없이 일괄 삭제하지 않는다.
- 타입스크립트 화면 코드 및 ExcelJS 파일 생성까지 무조건 Rust로 제거하려 하지 않는다.
- 이미 병합한 이전 PR을 다시 머지하거나 무검증 병렬 세션 변경을 한 PR에 섞지 않는다.

## 참고

- 초기 코드 통합: [PR #24](https://github.com/ThunderStrikerKR/TSBH/pull/24)
- 초기 통합 녹색 CI: [16/16 성공](https://github.com/ThunderStrikerKR/TSBH/actions/runs/43764853761)
- 원래 운영 DB를 수정하지 않는 합성 데이터 네이티브 테스트는 실제 회사 운영 DB 인수 검증을 대신하지 않는다.
