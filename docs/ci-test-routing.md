# 36차 Windows CI 변경 범위별 검증

| Scope | 조건 | 실제 처리 |
|---|---|---|
| fast | 창 관련 정적 회귀 테스트만 수정 | Ubuntu Node 검사만 실행 (Windows 빌드 생략) |
| window | 창 복원 PowerShell 또는 lib.rs 창 전용 두 영역만 수정 | 실제 격리 Windows DEV EXE 재실행 3회, 위치·크기·최대화·설정 격리 검사 |
| full | 업무 로직, 공통 진입점, 런처, 워크플로, 혼합/불명확 변경 | 기존 Windows WebView2 업무 GUI 37개 + 창 복원 검증 |

- 분류: `scripts/classify-dev-windows-smoke.mjs`. 코드 변경은 이전/현재 `lib.rs`의 창 전용 영역을 제외한 부분이 동일해야 window로 인정한다. 앵커 변경·비정상 Git diff·알 수 없는 변경은 full로 처리한다.
- workflow_dispatch에서 수동 full 또는 window를 선택할 수 있다. window PASS는 전체 GUI PASS로 승격하지 않는다.
- npm ci 실행은 기존 DEV 런처만 담당한다. full GUI의 Playwright는 네이티브 실행 준비 후 한 번 설치하고, window에서는 설치하지 않는다.
- 기존 소스·테스트 수정에 대한 Rust/TS CI 게이트는 유지한다. migration-output은 문서 전용 변경에는 실행하지 않는다.
- 최신 push가 발생하면 동일 이벤트/브랜치의 이전 Windows 시도는 취소한다.


## 기능별 실제 Windows 업무 검증

수동 workflow_dispatch에서 orders, pricing, shipping, clients, factory 중 하나를 선택하면 각 실행이 독립된 GitHub Windows runner와 새로운 developer TEST SQLite로 시작한다. 이전 시나리오의 주문·거래처·운송장 상태를 재사용하지 않는다.

- orders: 실제 입력으로 주문 2건 확정·SQLite 주문/수취인 ID 분리
- pricing: 등록된 소매가 84,000원과 비동기 안정성 확인
- shipping: 4,500원 운임 입력, Rust 합계 88,500원, 실제 주문 확정
- clients: 발주 원문의 거래처 증거 기반 Rust 자동 연결·화면 표시
- factory: 로젠 XLSX 오류·운송장 15자리 초과 검증·SQLite 알림 영속성

기본 full은 기존 GUI 37개와 창 재실행 검증을 모두 보존한다. 공통 Rust/React 변경 및 범위가 불분명한 변경은 반드시 full을 실행한다. 파일 소유권이 단독으로 확정된 공장 회신 fixture 스크립트만 자동 factory로 분류한다.

### 36차 후속: 도메인별 테스트 스크립트 독립 소유
- `scripts/ci-domains/orders.mjs`, `pricing.mjs`, `shipping.mjs`, `clients.mjs`, `factory.mjs` 각각 실제 화면 조작과 SQLite 검증을 가진다.
- 각 도메인 스크립트만 수정한 커밋은 해당 Windows GUI 검증만 자동 선택한다. **Rust/React 업무 로직, 공통 GUI 런처, 두 도메인 이상 수정**은 여전히 전체 37건으로 확인한다.
- `migration-output.yml`의 세 Rust 배치 작업은 `Swatinem/rust-cache@v2`로 공통 Cargo 대상 경로의 컴파일된 의존성을 캐시한다. 범위별 컴파일 및 테스트 명령 자체는 유지한다.

## 270차 — 필수 회귀 검사와 정밀 실험 분리 (2026-12-10)

기준: 63be39f8ab6f90241542e4a0c06c7c378236c627; 기존 실행 증거 747ce8d5 / Actions 48502131004, 48502130960, 48502130971, 48502130927. 최장 작업 12m41s, recipient_regressions 439.60s(7건), XLSX 10k/100k 측정 51.17s + 21.14s. 기존 검사의 의무·정답·가중치 승인 조건은 보존한다.

| ID | 범위 | 상태 |
|---|---|---|
| CI-00 | 기존 로그 및 병목 분석 | CLOSED (기존 증거) |
| CI-01 | 가중치 전수 실험·연구용 보고서 실행 분리 | PARTIAL: 기존 일반18/관련19 및 Linux quick·deep PASS, 281차 MAIN 전체20 및 실제 Worker/A1000_B30 PASS 추가; 기존 PR/명시 full 및 연구 경계 미확인 범위 유지 |
| CI-02 | 기존 검사 목적 분류·XLSX 대규모 실험 분리 | PARTIAL: 기존 관련/full 정상8+정밀2 PASS, D05 무관 혼합 정상8 PASS+정밀2 제외 증거 잔여 |
| CI-03 | 동일 소스 중복 컴파일·중복 실행 조사 및 제거 | CLOSED: 독립 출력31·통합581·독립 rules55·fallback 인식 전체 PASS; owner 실행 조건은 기존 CI-04에서 보존 |
| CI-04 | 전체 변경 영향 범위 검토 | PATCH: 기존 일반18/관련19 및 dispatcher owner handoff(quick) PASS, 281차 MAIN 전체 checkpoint PASS; 기존 PR/명시 full 및 D05 무관 혼합 증거 잔여 |
| CI-05 | 캐시·실행 구조 개선 | PARTIAL: 기존 cold/warm 및 MC-01-D CLOSED, 281차 Windows/Linux 통합 및 전체 checkpoint DAopt0/debug1 cold·warm PASS; 개선 대상 Job 합산 로그 시간 2971.024→1640.707s 관측, 전체 시간목표·Warning0 및 미실증 범위 잔여 |
| CI-06 | 기존 자동 결과 및 전체 종결 | PARTIAL: 281차 MAIN 전체 checkpoint 10 workflow 성공 및 개선 대상 합산 로그 44.8% 관측 감소; 전체3/5분 목표 미달, D05·Warning0·CT-01-E·전체 CI 비용/완료 시간·미실증 PR/dispatch 유지 |

- migration-output의 4개 기존 recipient 기본 검사(독립 필드 정답 보고서 포함)는 매번 실행한다. baseline_weight_experiment_report, sender_direction_weight_grid_report, sender_direction_failure_audit_report만 명시적으로 분리한다. 인식 엔진·standalone fixture·seed·catalog_membership/postcode/address_relation·공통 설정 또는 불명확한 변경과 명시적 전체 실행은 세 실험도 모두 실행한다. 기존 18건/가중치 정책·보호 검사를 수정하지 않는다.
- native-workbook-boundary의 실제 XLSX/SQLite/백업·복구·5000행 등 기존 기능 검사는 유지한다. 10k/100k 벤치마크 2개만 관련 변경과 명시적 전체 실행에서 수행한다. 거래처 전용 UI 세 경로만 확실한 비관련 변경으로 분류하며 공통 DB·업무 규칙·gateway 등은 정밀 검사 유지. 실제 의존 파일 및 lockfile 변경도 기존 workflow를 실행시킨다.
- 동일 기존 job 이름·workflow 이름·일반 실행 조건·권한·캐시·실패 정책 유지. 새 검증 업무/새 workflow/운영 Rust 변경/수동 CI 없음. 비교 누락·알 수 없는 범위는 full로 복귀한다. 명시적 전체 실행은 기존 workflow_dispatch를 의미하며 이번 업무에서 실행하지 않는다.
- full GitHub branch-protection 세부 endpoint는 연결 권한 403; 공개 branch 응답 protected=false, rulesets 목록 [] 확인. 보호 설정 변경·우회 없음. 실제 새 SHA의 자동 CI는 기존 실행이 완료된 뒤 회수하며 이전 PASS를 승계하지 않는다.

### CI-03 중복 실행 정리
- 기준 423c0891435ce2748ddc5e447e32dbeb50e1e9cc. 기존 로그 48502131004/job 148998887898: output 544개와 integration 584개 목록에서 production 모듈의 동일 원본 테스트 513개(기존 ignored 포함) 일치. output 고유 31개, integration 고유 71개(디스패처 및 catalog 포함)는 유지. 통합 library 전체 실행이 공통 모듈 단위검사의 소유자이며 standalone output library 컴파일 및 고유 fixture는 유지한다. 서로 다른 dependency feature context에 대한 컴파일은 제거하지 않는다.
- rules 독립 fixture 55개 유지. pricing 9, shipping 10, factory reply 20, history 7은 integration 전체 목록에 이미 존재하며 rules/lib 및 json_rules 바이너리에서 다시 포함된 동일 운영 모듈이다. 별도 반복 명령을 제거하고 --lib를 사용하여 테스트 없는 CLI 어댑터 및 중복 모듈 컴파일을 피한다. CLI 소스·독립 테스트·기존 ignored 규칙은 삭제하지 않는다. 공통 Cargo target/cache 그대로.
- 기존 recognition-core 자동 gate는 전체 standalone suite, 고정 MAIN과 현재 엔진의 독립 필드 truth 비교 및 보고서 검증을 이미 수행한다. 경로 필터가 일치하는 main push(확인된 diff 300파일 이하)에서만 migration-output의 중복 standalone 실행을 넘긴다. PR/수동/불명확한 범위는 fallback 유지. 두 workflow 및 모든 job 이름 유지. recognition-core는 기존 고정 기준선/18건/아키텍처 및 PR 최종·수동 full 계약 보존; 일반 main push에서 관련 없는 연구 3개만 기존 scope로 분리. 기존 Windows, Ubuntu 플랫폼 차이, Release/Debug 및 SQLite 독립 검증은 유지.
- 수동 전용 egui-targeted-check와 자동 manual-classification의 중복 명령은 다른 실행 이벤트/독립 checkpoint 계약이므로 유지. cell-navigation의 Ubuntu 검증과 Windows 검증도 유지. Windows 전체 SQLite 및 별도 격리 freight fixture/backup/egui gateway, force-warn compile과 실제 test 빌드는 다른 검증 책임. 공통 Windows runner/cache 최적화는 CI-04~05 범위이며 아직 실제 절감 검증되지 않았다.
- CI-01~02 기존 commit e4080be6: 48506378499/job 149013209241 PASS, scope true, 10k/100k 두 테스트 42.27s/17.87s 성공; 일반 XLSX 검증 모두 통과. unrelated fast 경로는 미실행. 48506378610 및 48506378355 PASS, 48506378693 및 48506378535 CANCELLED (PASS 아님). 이전 완료 증거를 최신 SHA에 승계하지 않는다. 수동 CI·신규 검사·운영 소스 수정 없음.

- CI-03 첫 반영 c0a9344d / 48508097626은 workflow-level failure, job 0개. YAML plain scalar에서 `output:: ` 등 콜론+공백을 포함한 명령을 block scalar로 정정. 기존 실행 실패를 보존하며 수정 SHA의 자동 결과 대기.

### CI-04 자동 실행 영향 범위 최소 조정 (2026-12-10)

기준 b68efd6711fc744a17adaf4bd409bd1ed52a7959. 기존 워크플로/Job 식별자, 권한·필수 체크·보호 설정 및 테스트 함수는 변경하지 않는다. 기존 경로 필터가 있는 workflow의 비관련 경로만 좁히고, 불명확하거나 공통 업무 의존성이 포함된 변경은 기존 범위를 유지한다.

| 대상 | 실제 의존성 및 조치 |
|---|---|
| workflow-performance | output 테스트 크레이트가 직접 참조하는 output/rules/recognition 및 공통 business_core를 유지. 기존 업무 UI 진입점·data-access 및 미분류 UI 변경도 유지. 순수 egui theme/typography/layout/ui_primitives 4개 경로만 제외. 직접 harness/seed/config 변경 누락 보완. 기존 push-only/수동 조건 유지. |
| egui-unused-code | 실제 bando-hub-egui bin 및 tests를 cargo check하는 검사. 독립 manifest/lock의 egui-app/packaging만 push·PR에서 제외. 애플리케이션/공통 Rust 의존성과 플랫폼별 강제 진단은 유지; 실제 아이콘·seed 등 리소스/공통 compiler config 변경 포함. |
| recognition-core | 기존 ci-precision-scope.sh의 full=false가 확인된 push만 기존 quick correctness-only(20 fixture) 사용. 고정 기준선 대조·18개 독립 field truth·전체 일반 회귀·아키텍처/검사 발견 조건 유지. 관련·미분류·PR·수동은 deep(100 timing samples per engine) 및 기존 정밀 실험 유지. 새로운 검사/분류 시스템 없음. |
| egui-compile-gate | 정적 디자인 API 및 category assignment 검사가 git ls-files *.rs 전체를 검사하므로 전체 Rust glob 유지. |
| verify-tauri / freight-sqlite / native-workbook / client-name | 공통 relational/storage/recovery/rules 및 Windows fixture 실행이 연결되어 있으므로 기존 공통 경로와 독립 플랫폼 책임 유지. |
| security-dependency-audit / security-gitleaks / UI terminology | exact-SHA 배포 보안 계약/전체 이력 및 전역 용어 검사 유지. 경로 제외·필수 체크 변경 금지. |
| cell-navigation / state-layout / OCR 및 데이터 갱신 / 기존 수동·릴리스 검사 | 기존 책임·실행 조건 유지. |

CI-01~03 완료된 실행 상태만 추가 회수: c0a9344d: 48508099878 success, 48508099910 cancelled, 48508099874 cancelled, 48508099951 success, 48508097626 failure; 0a5ec030: 48508201217 success, 48508201213 cancelled, 48508201251 success. 미완료 c0a9344d: 48508099938 pending; 0a5ec030: 48508201212 in_progress는 PASS로 판정하지 않는다. 기존 e4080be6 XLSX 원본 로그 PASS 기록 재사용. c0a9344d workflow YAML 실패는 수정 이력 유지. 0a5ec030 Git history 감사 완료 job 149019437099 success. 비관련 scope 절감 시간은 아직 실측하지 않았다. 수동 CI·신규 검증·추가 빌드·운영 소스 수정 없음.

### CI-05 동일 Runner 컴파일 캐시 개선 (2026-12-10)

기준 05cde8c24b879f1c46a2a903aa25dde8888114d3. 기존 747ce8d5 job 148999483558 (freight): src-tauri cache hit (~670 MB), data-access 별도 target 110 compile lines/1m48s, egui 별도 target 252 compile lines/4m04s. Job 148998755985 (XLSX): egui cache hit (~539 MB), data-access 별도 target 110 compile lines/1m36s. Job 148998811350 (compile): restore-key hit (~563 MB), data-access 별도 target 110 compile lines/1m27s; 독립 packager test/release 126 compile lines each, 1m06s/1m36s. 동일 lock package name/version/checksum egui/data-access 137, Tauri/data-access 124, egui/Tauri 267, egui/packager 159 (feature/profile 차이는 Cargo fingerprint에 맡기며 실제 재사용 수로 간주하지 않음).

- freight 및 client-name의 기존 src-tauri/target에 같은 Runner의 data-access·egui 테스트 target을 연결. XLSX 및 manual-classification Windows job의 기존 egui-app/target에 data-access를 연결. compile job은 data-access 명령 19개에 기존 egui-app/target 명시, 패키저 기본 target은 유지하면서 별도 manifest/lock/target을 기존 pinned rust-cache workspaces에 추가. 캐시 설정에 각 실제 manifest와 lock을 포함하며 기존 job 이름, profile, --locked, 검사 기대값·실행 조건·격리 fixture·실패 처리 그대로.
- 서로 다른 Runner/job의 빌드 결과를 강제로 공유하지 않는다. Cargo의 OS/toolchain/profile/feature/Rustflags/lockfile fingerprint 구분 유지. 강제 unused 진단, Release 전용 검증, 고정 인식 기준선 checkout의 격리 target 및 기존 Linux migration-output 공통 target은 유지. 신규 workspace·공통 운영 엔진·lock 변경 없음.
- RustSec job 148998788258: cargo-audit 0.22.2 --locked 설치 2m25s/301 compile lines. Gitleaks job 148998756821: Go checksum database 기반 v8.30.1 설치 약 32s. 보안 도구 실행 파일의 독립적으로 고정된 검증 해시/서명 및 신뢰 캐시 원장이 현재 없음. 캐시 복원 실행 파일을 신뢰하거나 버전 문자열만으로 대체하는 것은 보안 게이트를 약화하므로 두 도구는 기존 검증된 pinned 설치와 실제 감사 유지. 기존 필수 check matrix/job 이름 변경 없음. 이 반복 설치 절감은 미적용으로 명시하며 임의 보안 우회 금지.
- 기존 완료 로그 추가 회수: 0a5ec030 / 48508201212 job 149019531372 CANCELLED. 실제 31 standalone PASS(513 filtered), 581 integration PASS/3 ignored, Hongcheon 1 PASS, 20 documents PASS, 4 recipient PASS, baseline experiment 1 PASS, 후속 grid 취소 및 institution/rules 미실행. 전체 PASS 아님. bf3f7ebb / 48509020593 job 149022177833 release projection PASS (1+1+3+2), cache hit, 첫 release build 60s, 후속 0.02s. 48509020614 terminology PASS, 48509020745 unused CANCELLED, 48509020692 dependency CANCELLED, 48509020672 history CANCELLED. 48509020773 recognition gate 미완료 상태는 승계하지 않음.
- 실제 새 캐시 적중/단축시간은 최신 기존 자동 결과에서 확인해야 한다. 새 검사·수동 CI·추가 빌드 없음.

### CI-06 최종 종결 심사 (2026-12-10)

심사 기준 MAIN da5e119fc3aeb795b64b52b8ef3ae0bb79529904; CI-01~05 소스 반영 SHA e4080be6 / c0a9344d / 0a5ec030 / bf3f7ebb / cb1c12de. 기존 자동 결과만 사용, 수동 CI·추가 빌드·재실행·신규 검사·운영 소스 변경 없음. 전체 업무 CLOSED 선언 금지.

| 기존 실행 기준(747ce8d5) | 완료 또는 취소 로그에서 확인된 실제 결과 | 판정 |
|---|---|---|
| dispatcher job 148998887898 전체 12m40.6s, 출력 541 pass/3 ignored 50.50s | 0a5ec030 job 149019531372 출력 31 pass/513 filtered, 0.15s | 독립 출력 및 중복 분리 실행 증거 확보, job 전체 취소 |
| 통합 581 pass/3 ignored 51.43s | 동일 job 통합 581 pass/3 ignored 29.17s | 기존 실행 수 보존(소스 변화 및 runner 차이, 인과 추정 금지) |
| recipient 7개 439.60s | 동일 job 기본 4개 9.08s, 기본 weight 1개 19.17s; grid 도중 취소 | 서로 다른 검사 범위이므로 439.60s와 9.08s를 전체 개선율로 비교 금지 |
| XLSX job 148998755985 약 7m30s, bench 51.17s/21.14s | e4080be6 job 149013209241 PASS 약 5m55s, 42.27s/17.87s; c0a9344d job 149019047819 PASS 5m07s, 32.79s/13.44s, scope true, cache hit | 전체 bench 보존 확인, 기존 대비 약 32% 짧은 관측값(동일 소스/runner 통제 없음); skip 미실증, CI-05 전 결과 |
| release 성능 | bf3f7ebb job 149022177833 PASS 7개, cache hit, 첫 compile 60s 및 후속 각 0.02s | 전체 관련 검사 성공 |
| Windows compile 10m46s, freight 약 9m, data-access 별도 compile 87/108/96s | cb1c12de compile job 149026752331 CANCELLED, packager 39 PASS, 78s compile, 이후 취소; freight/XLSX/client/manual 미완료 | 공통 target 절감 미실증 |
| RustSec 2m25s / Gitleaks 32s 설치 | cb1c12de RustSec egui 2m19s·packager 2m23s PASS, Python PASS; data-access/xlsx-resource CANCELLED; Git history PASS | 보안 설치 정책 및 검사 유지, 전체 security gate 미완료 |

- CI-05 commit cb1c12de: 48510350220 terminology PASS, 48510350289 full history PASS. 48510350222 compile CANCELLED: design-ownership 149026751864 PASS, category-assignment 149026752312 PASS, compile 149026752331 CANCELLED, integration-release-build skipped(기존 조건). 48510350292 dependency CANCELLED: egui 149026739572 PASS, packaging 149026739998 PASS, python 149026740166 PASS; data-access 149026740004/xlsx-resource 149026740061 CANCELLED. 기존 CI-03 및 CI-04 interaction 48508099938/48509020773 CANCELLED (job 없음). 기존 실패 48508097626은 YAML 수정 이력 유지. 최신 미완료 48510350187(client), 48510350402(XLSX), 48510350193(interaction), 48510350233(freight)는 통과/실패 판정하지 않음.
- 캐시 적중률: 표본별 cache hit/restore 로그는 존재하나 CI-05 완료된 대표 동일 조건 실행 및 반복 실행 표본 부족으로 전체 적중률/최장 wall-clock 단축률 산출 불가. 12m40.6s 기준 대비 최신 전체 성공 실행의 최장시간 미확정.
- 기존 필수 workflow/job 이름 및 보안 gate, Windows 플랫폼 분리, fixture 및 --locked 보존을 소스로 확인. 보호 설정 변경 없음. branch main 공개 응답 protected=false 및 required_status_checks enforcement off; 전체 protection endpoint 권한 403으로 서버측 비공개 정책 전수 확인 불가(기존 제한 유지). workflow별 완료 목록 endpoint 미지원, 확인 가능한 commit별 자동 실행만 근거 사용.
- 판정: CI-00 CLOSED 유지. CI-01~05 구현은 반영됨, CI-06 증거 회수/심사 완료이나 전체 종료 조건 미충족으로 PARTIAL. 새로운 결함은 완료 로그에서 확인되지 않아 운영/CI 추가 수정 없음. 단일 실제 잔여 조건은 이미 예정된 관련·비관련 자동 실행의 완료 증거 및 공통 target 실측 확보이며 신규 검증 업무 신설 금지. 이후에는 기존 완료 결과만 증분 회수하며 통과한 원본 로그를 재조회/재실행하지 않는다.

### CI-01·CI-04 잔여 병목 최소 수정 (2026-12-10)

기준 MAIN 45dfc0cc7635daeea577ead4a6f72afb49b21844. 기존 cb1c12de / 48510350193 완료 PASS 회수(기존 확보 원본 로그 재사용). 전체 wall clock 17m09s(09:01:53~09:19:02 UTC); Windows 149027787016 15m11s, Linux 149027787423 12m55s. Windows cold cache, 최초 egui build 2m41s, data-access 31 compile lines/40.85s, pattern_learning 20 parent tests PASS/591.34s(자식 worker 1 test PASS/102.52s). Linux cache hit, baseline pair ~173s, independent field truth ~29s, failure audit ~53s, full suite 364 PASS/3 ignored/485.55s. 이번 CI 설정 변경에 대해 scope true (related-or-unknown)로 불필요하게 deep 실행된 실증 기록. 전체 PASS를 최신 SHA에 승계하지 않는다.

- `preview_store::pattern_learning_lifecycle_tests::pattern_a1000_b30_keeps_native_fit_independent`: 합성 A1000+B30의 실제 분석·봉인 ledger·context fit·패턴 선택/학습/보정/검증 독립성, 미승인 보호. 원본 fixture 수량/검사 함수/기대값 보존.
- `preview_store::pattern_learning_lifecycle_tests::requested_type_learning_uses_native_assignment_and_audit`: 실제 native worker child process, 원문·감사·예약·승인·고정 catalog/replay·holdout 및 거래처/패턴 독립성 보호. 단순 스트레스가 아닌 관련 변경의 종합 검증이므로 기존 실행 의무 보존. child 실행 방식 유지.
- 기존 scope script에 learning 모드 추가. 확인된 4개 presentation-only 파일(theme/typography/layout/ui_primitives)과 정확히 열거된 기존 CI 설정 파일·scope script·docs만 비관련으로 판정. 그 외 앱 소스, gateway, preview_store, reception, 데이터 접근/학습 원장, 공통 업무/인식 엔진, catalog, seed, manifest/lock, toolchain, 미분류·diff 실패·빈 diff는 full. PR 최종 및 수동 전체 실행은 기존대로 full. 관련 및 비관련 혼합은 full. 새로운 분류 엔진 없음.
- Windows 기존 pattern_learning 단계: 확인된 비관련 MAIN push에서 위 두 정확한 test identifier만 skip하고 나머지 18개 기존 일반 lifecycle 테스트 수행. 관련/unknown/PR/manual은 이전과 완전히 동일한 명령으로 20개 전체 및 child 실행; 기존 병렬성을 유지하여 관련 검증 시간 증가 방지. 실패 전파 유지. 테스트 삭제/ignore 지정/운영 Rust 변경 없음.
- recognition scope에 같은 정확한 CI-only 경로 허용: 기존 quick correctness-only 20 fixture/독립 field truth 18 유지, baseline 반복 100회 및 3개 연구 보고서만 비관련 push에서 생략. 기존 architecture, discovery, 일반 회귀, 고정 기준선 보호 및 PR admission/수동/관련 full 유지. migration-output의 같은 분류 재사용; owner 판단 변경 없음.
- manual-classification workflow 기존 push/PR에 seed 및 공통 compiler config/egui build/resource 경로 보완. 기존 job 이름/권한/필수 체크/기대값 유지. 최초 일반 CI 목표 3~5분은 추정이며 새 실행 실측 전 PASS/시간 보장 금지. 신규 검사·수동 CI·추가 빌드 없음.

### CI-01·CI-04 수정 후 자동 결과 회수 (2026-12-10)

- 46800ca8915048c64fed21f43092808aab271401 / 48514038732: completed / cancelled. run_started_at 09:23:28 UTC, updated_at 09:25:32 UTC, 124초 경과. Jobs endpoint 0개. 원본 job 로그가 존재하지 않아 실제 검사 실행/통과/실패 및 시간 단축으로 판정 불가. 취소 원인은 API 응답만으로 확정하지 않는다.
- 이전 48510350193 17m09s PASS 및 원본 로그 기록 재사용. 18개 일반 학습/장시간 2개 제외/recognition quick/연구 보고서 분리/일반 및 독립 field truth 회귀의 실행 증거는 모두 미확보. 설정 보존은 MAIN c24855db49a8be9c9b57d2c72d90c126e0188698 기준 기존 scope 및 workflow blob 동일 여부 확인(직전 조회 c24855db: 423069822a8ccdd4a5d3f7d2fc8e280e62e84f04 / 3570ecc8abf3c598fb9cc2e069e8f15aecebe8f3). 당시 기존 자동 interaction 48514385506 pending, 결과 승계 금지.
- 실제 실패 결함 없음(실행되지 않은 검사의 합격 의미 아님). 운영 소스 및 CI 설정 추가 수정 없음. 신규 검증/재실행/수동 CI/추가 빌드 없이 기존 완료 결과만 추후 회수. CI-00 CLOSED 유지, CI-01/04 PATCH 및 CI-06 PARTIAL 유지.

### CI-06 후속 관련 변경 자동 실행 결과 (2026-12-10)

- 48514385506 / c24855db49a8be9c9b57d2c72d90c126e0188698: completed SUCCESS, UTC 09:25:31~10:03:51, wall-clock 38m20s. 실제 Windows job 149047863521 09:37:52~10:03:49 약 25m57s, Linux job 149047864095 09:37:53~09:50:55 약 13m03s. 초기 Runner 대기 약 12m21s. 최초 비교 48510350193 17m09s 대비 +21m11s wall-clock, Windows job 15m11s 대비 +10m46s. 전체 시간 단축 아님.
- 실제 변경 파일: egui-app/src/address_service.rs, src-tauri/src/business_core/recognition/mod.rs, src-tauri/src/business_core/rules/document_review.rs, 주소 업무추적표. 주소 후보/인식/검토 근거 변경이므로 승인된 분류 정책상 관련 full이 정상이다. scope learning=true, recognition=true, recognition_owner=true; recognition deep. unrelated scope의 성능을 입증한 실행이 아니다.
- Windows cache exact hit (~190MB), egui 첫 compile 135 lines/3m56s, production_launch_defaults 41.49s, data-access 단계 약 60s. pattern_learning 20 parent PASS/1079.11s(17m59.11s), 2개 장시간 검사 모두 PASS, child worker PASS/186.48s. 이전 591.34s 대비 +487.77s. 일반 학습 18개는 전체 20개 안에서 통과했으나 분리 실행 실증은 아님. 기존 모든 Windows 단계 성공.
- Linux cache hit(~30MB), 최초 compile 30.86s, 고정 기준선 비교 약 172s, 독립 field truth 약 29s, sender 진단 약 53s, suite 364 PASS/3 ignored/3 filtered/481.23s; weight grid 실제 PASS. 전체 deep 및 기존 필수 회귀/검사 발견/정답 비교 성공. quick 또는 가중치 제외 증거 없음.
- 원본 로그에 실패 결함 없음. 26분 Job은 실제 관련 변경의 기존 정밀 검증 비용 및 Runner/컴파일 시간 증가이며, 18개 분리 정책의 오작동으로 판단하지 않음. 현재 합의한 관련 정밀검사 보존 조건상 이를 임의로 생략하거나 수량 축소하지 않는다. 3~5분 일반 목표는 여전히 미실증; 관련 full 목표로 간주하지 않음. 정상 엔진/CI 설정 변경 없이 기록만 갱신. 취소 실행 48514038732 재조회 없음, 신규 검증/추가 빌드/수동 CI 없음.

### CI-05·CI-06 관련 변경 실행 비용 개선 (2026-12-10)

기준 MAIN 3ef53df84246dc6739220ec9c7639d2928efa743. 48514385506 기존 성공 로그와 48510350193 비교 기록 재사용. Windows pattern_learning 1079.11s / 전체 Job 약 25m57s; Linux 정밀 suite 481.23s / 고정 기준선 비교 약 172s. 두 Job 모두 기존 test profile unoptimized + debuginfo이며 학습/인식 계산 실행이 주 병목이다. 주소 후보·인식·문서 근거 변경은 두 장시간 학습 검사 및 가중치 실험의 실제 공통 의존성에 연결되므로 관련 변경에서 이를 임의로 제외할 수 없다. 기존 scope learning/recognition, 일반 18개/정밀 20개, quick/deep, fixture 수량, 단계·검사 기대값, workflow/job 및 보안 정책 모두 그대로 유지.

- 기존 egui-manual-classification-check.yml의 recognition-core 및 manual-classification Job에 Cargo test profile opt-level=1을 환경 변수로 적용한다. debug-assertions=true, overflow-checks=true를 명시하여 gateway/preview_store의 debug_assertions 분기 및 기존 단언·오버플로 검사를 유지한다. --release 전환, production profile/Cargo.toml/lockfile/운영 Rust/fixture 변경 없음. 고정 baseline과 current 모두 동일 job 환경의 동일 최적화 조건 사용. 기존 고정 기준선/정답 비교와 모든 테스트 및 하위 worker 실행 보존.
- 기존 rust-cache에 두 Job 각각 key=test-opt1 추가하여 기존 opt0 캐시와 분리하고 플랫폼/toolchain/lockfile/fingerprint 및 공통 target 보호. 별도 runner/job/new cache action/workspace 없음. 최초 cold cache에서는 최적화 컴파일 증가 가능, 이후 적중 시 학습 및 연구 실행 비용 절감을 기대하나 전체 개선률은 미실측. 이전 opt0 성능 보고서 절대 수치와 opt1 성능 보고서를 같은 프로파일의 측정으로 취급 금지. migration-output 등 다른 업무 CI의 profile은 변경하지 않음.
- 기존 자동 실행 결과만 회수하여 일반 비관련 18개, quick 및 필수 회귀와 관련 full 20개/연구 보고서 보존, 실제 compile/test/전체 비용을 판정한다. 별도 확인 검사, 테스트 삭제, 신규 검증, 수동 CI, 추가 빌드, 무리한 제외 조건 변경 없음. 관련 full 3~5분 목표 보장 금지. 

### CI-01·CI-03·CI-04·CI-05 장시간 검사 내부 효율성 감사 (2026-12-10)

감사 기준 03ed0208a27fcee2039bb41857dcbcc52b4153b0, 기록 기준 MAIN 03ed0208a27fcee2039bb41857dcbcc52b4153b0. 이전 48510350193 및 48514385506 로그 증거 재사용. 범위: preview_store.rs의 2개 병목, recognition harness의 baseline·field truth·baseline weight·sender grid·sender audit와 기존 workflow 단계, 테스트 gateway 및 native_order 연결. 운영 엔진/테스트/실행 의무 변경 없이 개선안 기록만. 전체 저장소 모든 테스트 또는 SQL 내부 실행계획의 전수 감사로 확대 해석 금지.

| 대상/근거 | 반복 원인 및 실제 중복 판정 | 최소 개선 방향 |
|---|---|---|
| preview_store.rs:4594~4703 A1000+B30 | 30개 B를 실제 분석/봉인한 후 fit, 1000개 독립 A 추가 후 동일 B 선택/ledger/fit 재확인. 전후 두 fit과 1030개 개별 원문은 규모 독립성의 검증 자체. 삭제·캐시·수량 축소 금지. DB transaction은 cohort 단위로 이미 묶임. | 정확성 회귀와 규모 스트레스의 책임을 분리해 실행 시점 승인 후 조정. 기존 A1000/B30 전체는 승인된 규모 검증/단계 종결/배포 또는 명시 full에서 보존. 현행 관련 full은 승인 전 유지. |
| preview_store.rs:3002~4445 requested_type | 총 172개 실제 원문(50 최초+10 후속+2 명시 수취인+60 반대 정책+50 역순 별도 패턴), 각 독립 분석/수동 분류/감사/확정/ledger. 30/10/10 분할, 반대 정책 및 별도 패턴은 별도 증명. 원문·근거 복제/수량 축소 금지. | 기존 첫 2개 shortage 및 6 task 검증, 50개 양성 fit 및 비교/후속/worker/정책 독립성 책임으로 소스상 경계를 명확히 구분. 당장 여러 test로 분할하면 172개 fixture 중복 생성 위험. 먼저 중복 불변 자료 및 진단만 제거하고 공유 mutable fixture/global 캐시 신설 금지. |
| preview_store.rs:3144/3240 | 각 172 입력의 2ms sleep 2회(요청 합계 688ms, 실제 OS scheduling 차이); strict chronological boundary 목적. | 시간 분리 계약 유지, 제거 우선순위 아님. |
| preview_store.rs:3156~3180 / manual_workspace.rs native_order | 초기 rules::install_document_review와 native_order 내부 install을 같은 recognition으로 호출하나 전자는 원본 직접 material 확인, 후자는 order-scoped 결과 확인. | 둘의 책임이 달라 삭제 금지. 단순 material 검사 비용은 병목으로 입증되지 않음. |
| preview_store.rs:3232~3387 | source CAS 저장 뒤 실제 별도 connection audit 조회, ledger apply·seal 재조회. 최초 50개에는 type/partial_order 및 최초 1개 client context 독립 검증. mixed/replacement/alternate scope 실제 분리. | SQL 호출 수를 줄이려고 connection/transaction 경계·readback·scope를 합치지 않는다. index/DB 비용은 로그에 계측되지 않았으므로 병목으로 단정하지 않음. |
| preview_store.rs:3370~3387 | index>=2 분기와 바로 다음 entries.push가 정확히 동일. | 조건 분기만 정리 가능하나 계산 절감 효과 사실상 없음, 단독 수정 불필요. |
| preview_store.rs:3481~3537,3734~3787,3908~4020,4142~4298 | 6 task별 ledger/fit, 두 rejection 경로, 신규 holdout, mixed 및 current approval 비교 등 입력/상태/기대 원인이 다름. replay counter·durable row 검증 포함. | 단순 memoize/동일 fit 결과 공유 금지. 기존 실제 fit 및 replay counter 보존. |
| preview_store.rs:4306~4335 및 4420~4435 | 두 고객의 2개 probe씩 × 5 정책 순서(20회) 및 두 패턴의 2개 probe씩 × 5(20회). baseline/own/foreign/두 등록 순서는 서로 다른 loader 계약; B/C 일부 동일 원문이어도 선택 정책이 달라 결과 재사용 금지. | 정확히 동일한 payload·정책·기대 분기인 호출만 재사용 후보. 현재 확인한 40회 중 제거할 호출 확정 없음. |
| preview_store.rs:4068~4075 / gateway.rs:1465 | child 1회, 실제 worker 스레드/환경·DB 경로 격리 및 join. parent 172개 fixture를 재생성하는 것이 아니라 env 분기로 worker만 실행. | 제거 금지. 20ms poll은 완료 경계, 600s는 timeout이며 고정 대기 아님. |
| recipient_regressions.rs:531~595 / 638~676 / 697~725 | 기본 4 profile×18 + 정상 18 + holdout 5=95 분석; grid 27×(18+8)=702; failure audit 5×18=90; grid의 active [1000,1000,1000] layout1 18과 audit의 augmented 동일 분석 입력, 기본 정상 18과 audit original/별도 current field truth 동일 입력. 각 리포트는 독립 실행 가능성이 계약. | 먼저 동일 process 안의 immutable fixture seed/샘플 parsing 재사용만 검토. grid/audit/normal 결과 공용화는 별도 실행 harness 및 독립 truth 보호 비용에 비해 절감 상한 36~54/887 이하로 낮아 이번에는 구현 보류. 고정 baseline과 current 결과 공유 금지. |
| recognition/src/lib.rs:124~180 | deep 20×(1 warmup+5 sample)×2=240 실제 분석, quick 20×1×2=40. 200회는 benchmark workload. | 기존 quick 정확성 비교 유지, 반복 측정은 실제 성능/연구 목적의 full에서만. related full을 일반 회귀와 별도로 전환하는 정책은 승인 후 적용. |

새로 완료된 03ed0208 / 48522600612 recognition-core job 149068947338 원본 로그 회수: 10:12:44.519~10:15:44.017 UTC, 179.50s(2m59.5s), scope false only-known-unrelated-paths, quick, cold cache, optimized+debuginfo compile 118s, baseline correctness pair 약 26s, independent truth 약 13s, regression 362 PASS/3 ignored/5 filtered/11.85s, 연구 보고서 제외 및 diagnostics skipped. 독립 정답 sourceLinks 17→18/18, 기타 기존 필드 정답 보존. 이전 관련 deep Linux 13m03s와 비교 가능하나 범위/프로파일/Runner가 다르므로 순수 opt1 단축률 산출 금지. 이 시점 Windows job 149068948014 in_progress; 전체 성공 아님. 비관련 Linux 3분 Job 목표 실측 확인(전체 wall-clock 아님).

최소 실행 계획(기존 CI-01/03/04/05 안에서만 관리): (1) 먼저 기존 opt1 Windows 일반 완료 결과 회수 및 관련 opt1 기존 자동 결과가 생기면 재사용; (2) 학습 원장/승인 보호/독립 정답/정확성은 일상 회귀에 유지, 1030 규모·27 grid·반복 timing은 연구/규모/성능 책임으로 분류하고 정책 변경 승인 범위에서만 단계 종결/배포/명시 full로 이동; (3) 종합 학습 test의 서로 다른 172개 입력 및 모든 승인/holdout 책임은 유지, fixture 단일 생성과 독립 검증 경계를 보호하며 동일 계산이 입증된 경우만 최소 수정; (4) opt1 후 남는 실제 독립 병목만 parallel shard 검토, cold compile/runner queue/Artifact 비용 포함. 일반 CI 3분 및 관련 5분은 목표, 기존 요구조건을 삭제하지 않고 충족 가능한지 미확정. 기존 검증 의무 완화, 신규 검증, 신규 CI, 재실행, 추가 빌드, 운영 엔진 변경 없음.

### CI-01·CI-04 단계 경계와 개발 검사 분리 (2026-12-10)

사용자 승인된 내부 감사 개선안 적용. 기준 MAIN 203b62e116ad66eecf9bb57990386cf06ef930d7. 기존 48522600612 Linux 149068947338 PASS(quick 179.50s, 362/0/3/5, 독립 field truth) 재사용, 원본 로그 반복 조회 없음. Windows 149068948014는 기존 workflow job 상태 확인 당시 첫 컴파일 단계 in_progress, learning 단계 pending. 완료 원본 로그 없음. 임의 통과 또는 성능 단축 판정 금지.

- 기존 ci-precision-scope.sh에서 동일 git diff로 boundary_full을 추가 출력. ordinary MAIN의 확인된 업무 소스 및 CI 설정/문서 변경은 boundary=false; 단계 marker scripts/recognition-stage.txt, egui manifest/lock, packaging, seed, recognition fixture/검사 변경, unknown path, PR, 기존 명시 full, missing/ambiguous/empty diff는 full. 기존 learning/recognition full 및 owner 분류 유지. 신규 workflow/job/test 없음.
- Windows ordinary 비관련 18개, related 19개(종합 학습 requested_type 실제 native worker/감사/holdout/승인·정책 독립성 포함), full 20개(A1000+B30 포함). 데이터 건수·검사 함수·기대값·병렬 스케줄링 및 opt1 Debug 단언 보존. 규모 검사만 단계 경계로 이동.
- Linux ordinary 모든 변경의 고정 baseline correctness 20 및 independent truth 18, architecture/discovery/일반 회귀 유지. 관련 변경은 baseline_weight_experiment_report의 baseline-v1 동등성 및 4 profile pattern/정확성 검사도 유지. 27 grid, sender failure diagnostic, 100 timing samples + warmup은 full 경계로 이동. full 단계에서는 기존 baseline/4-profile/27-grid report schema 및 승인 금지 검증 모두 수행. migration-output의 독립 fallback도 동일 boundary 사용, 기존 owner/일반 회귀 보존.
- AGENTS.md의 단계 경계 전체 CI 및 인식 업무추적표의 기존 종결·배포 승인 조건 유지: 단계 종결/배포 전 대상 revision의 기존 전체 검증 성공 증거가 필요하고, ordinary PASS를 full PASS로 인정하지 않는다. 기존 stage marker/egui release manifest 변경은 자동 full로 진입, 기존 PR/명시 full 경로 유지. 현재 실제 packager security.rs:163~206은 exact clean SHA 보안 두 workflow만 자동 차단한다. 이를 전체 학습 검증 자동 차단으로 오인하지 않으며 기존 보안 조건/packager 코드 변경 없음. 단계 marker/manifest가 변경되지 않는 로컬 배포는 기존 단계/배포 승인 심사에서 full 증거를 확인해야 한다(새 자동 차단 규칙이나 신규 수동 작업 신설 없음). 이번 작업 수동 CI 실행 없음.
- 기존 종합 학습 172건/worker 격리/상태별 replay와 SQLite readback은 서로 다른 책임으로 유지. 연구 보고서 간 소량 중복 공용화·조건 분기 정리는 실제 성능 이득 입증 부족으로 변경 안 함. 일반 3분/관련 5분 목표이며 보장 아님. 최초 opt1 Windows compile 비용과 actual related 19 test 실행시간 미확정. 운영 Rust/Cargo manifests/lock/packager 변경 없음; 신규 검증, 추가 빌드, 기존 검사 반복 없음.

### CI-04~05 전체 실행체계 감사 및 최소 수정 (2026-12-10)

기준 MAIN 99bdf5c43cc53dd81d484c32735a6223ecd6f6d3. 36개 기존 workflow의 trigger/header, concurrency, job OS/needs/timeout을 대조했다. 기존 로그 48514385506 wall 38m20s, runner 대기 약12m21s, Windows 25m57s 및 기존 취소 실행(48514038732 job0)을 재사용. 정확한 GitHub hosted runner 동시 할당 한도/계정 quota는 미확인; queue 감소량 실측 전 보장하지 않는다.

- 21개 push-enabled: cell-navigation-contract, client-name-migration-safety, egui-compile-gate, egui-manual-classification-check, egui-state-layout, egui-unused-code, freight-sqlite-verify, kasi-holidays, migration-output, native-workbook-boundary, ocr-approval-transfer, ocr-candidate-network, ocr-reviewed-portable-comparison, ocr-runtime-bytecode-review, ocr-runtime-review-export, recommendation-performance, security-dependency-audit, security-gitleaks, ui-terminology, verify-tauri, workflow-performance. 나머지 15개는 기존 명시 실행/호출/정기 수집: egui-portable-acceptance, egui-targeted-check, image-lifecycle-performance, juso-address-data, recognition-cumulative-scale-benchmark, recognition-merge-path-audit, recognition-optimization-benchmark, recognition-s01-audit, recognition-scale-benchmark, recognition-scale-diagnostics, recognition-scale-paired-benchmark, recommendation-sqlite-performance, security-auditor-lock, security-ocr-lock, ui-visual-evidence. 기존 예약·OCR 승인/후보·배포 경로의 조건/권한/needs는 유지.
- ui-terminology: scanner ROOTS egui-app/src, crates, src-tauri/src/resources, src/public/data/mobile 및 scripts 예외 JSON/자체 코드. docs tree만 변경한 push는 입력에 영향 없음. push paths-ignore docs/**만 추가, PR 및 명시 실행 무조건 유지, 기타 unknown paths도 실행. 동일 전체 scanner의 최신 자동 실행만 coalesce.
- workflow-performance: 고정 4 command/7개 projection test를 항상 동일하게 실행, 이전 관련 revision의 일반 실행을 최신 같은 workflow 실행으로 대체 가능. 기존 path/fixture/Release 측정 조건 유지. cell-navigation: 동일 고정 test suite 자동 push/PR은 같은 branch/ref의 최신 실행으로 coalesce. 취소된 SHA를 PASS로 기록하지 않으며 최신 성공 evidence 필요.
- 9개 기존 concurrency가 있는 regression/security workflow(egui manual/compile/unused, client-name, freight, security-dependency/gitleaks, migration-output, verify-tauri)에 event 및 명시 workflow_dispatch SHA 분리. 기존 자동 취소 여부 유지(특히 manual main/freight의 active false), 명시 checkpoint는 같은 ref의 다른 자동 push가 취소/대체하지 못함. 동일 SHA 명시 pending 중복은 GitHub 동시성 기본 동작으로 대체될 수 있음. security 자동 push/PR 무조건 유지: packager source_ci exact clean commit 및 최신 run attempt 보안 jobs 전체 성공 필수, OCR exact-security-ci 재사용. 자동 취소된 다른 SHA는 배포 증거 아님.
- egui-state-layout의 base SHA 기반 differential gate 및 native-workbook의 diff-dependent full/quick은 무조건 최신 취소하면 이전 변경/정밀 의무를 잃을 수 있어 신규 coalesce 미적용. 기존 scoped auto concurrency의 pending 대체는 GitHub 기본 한계이며 정밀 stage evidence 누락 시 종결 금지. 모든 workflow를 하나의 global concurrency group으로 묶거나 runner 직렬화 금지.
- 기존 boundary_full의 packaging manifest/lock 경계와 manual-classification push/PR trigger 불일치 보완. 전체 검증 20개/연구/성능 및 기존 PR, stage marker, 명시 full 보존. stage marker 없는 배포의 기존 승인 심사는 별도이며 security 자동 gate를 학습 full 자동 gate라고 주장하지 않음.
- 별도 오케스트레이터, schedule/dispatch/새 workflow/job, 운영 소스, 검사 함수/필수 체크 이름, 브랜치 보호 설정 변경 없음. 신규 자동 push 결과만 향후 회수. 여러 차수의 commit은 같은 단계 내 가능한 묶음으로 반영(AGENTS 기존 규칙); 통과 증거 기록만 계속 커밋하면 보안 CI가 다시 등록되므로 동일 기록 중복 금지. 전체 최종 목표 3/5분은 미확정.

### CI-06 최종 성능 심사 및 실제 분류 결함 수정 (2026-12-10)

심사 기준 MAIN 92ca2dcb5d4d2635e21d8507734859b995099d49. 지정된 03ed0208 / 99bdf5c4 / 92ca2dcb 기존 자동 CI만 사용. 이전 747ce8d5, 48510350193(17m09s), 48514385506(38m20s, Runner 대기 약12m21s) 증거 재사용. 03ed0208 Linux 179.50s PASS 원본 반복 조회 없음. 99bdf5c4/92ca2dcb interaction은 Linux job 완료, Windows job 진행 중(학습 단계 success이나 완료 원본 job log 없음). 통과 승계 금지.

| run / job | 원본 완료 결과 | 실제 비용 |
|---|---|---|
| 48522600612 / 149068948014 | Windows SUCCESS, scope false, 학습18 PASS/0 fail/0 ignored/1555 filtered, 2.04s | run 21m50s. cold cache, optimized+debuginfo compile 13m10s+2m11s+4m01s=19m22s, 이후 다수 0.13~0.54s |
| 48525261904 / 149082210156 | Linux quick, scope/boundary false, 362 PASS/3 ignored/5 filtered, 독립 truth 유지 | job139.368s, compile84s, suite9.58s, cache hit. 약6m37s 선행 대기(원인 세부 미확정) |
| 48526362261 / 149082020867 | Linux deep, scope/boundary true, 364 PASS/3 ignored/3 filtered, truth/diagnostics PASS | job167.523s, compile74s, suite41.69s, cache hit. 기존 deep suite481.23s 대비 관측 단축(동일 소스/runner 통제 없음) |
| 48525261694 / 149078206890 | dispatcher scope/boundary false, owner false, 출력31/통합581/홍천1/20/recipient4/institution10/rules55 PASS | job194.198s, run3m19s, cache hit64MB, compile102 lines, 통합38.75s |
| 48526362267 / 149082019871 | dispatcher scope/boundary true, owner false, 동일 일반 회귀 및 baseline/grid/audit PASS | job566.371s, run9m31s, cache hit64MB, compile102 lines, 연구25.74+316.17+39.95=381.86s |
| 48525261766 / 149078206866 | XLSX 기존 일반 및 benchmark2 PASS | job327.017s, run5m32s, cache hit190MB, compile137 lines, benchmark31.44/15.05s; scope true |
| 48526362313 / 149082021714 | compile/category/design PASS, packager39 및 기존 UI/보안 검사 PASS | job518.999s, run8m47s, cache hit412MB, compile159 lines |
| 48526362322 / 149082020854 | freight shared/SQLite/gateway PASS | job582.747s, run9m49s, cache hit329MB, compile285 lines, 주요 compile502s |
| 48526362320 / 149082021368 | client 3+5+6 PASS | job553.737s, run9m20s, cache hit329MB, compile285 lines, 주요 compile504s |
| 48526362415 | unused 양 플랫폼 PASS | jobs115.86/42.595s, run2m02s, 양측 cache hit |
| 48526362227 | projection7 PASS | job101.946s, run1m50s, cache hit |
| 48526362348 | cell navigation PASS | job129.097s, run2m15s |
| 48526362280 | reception11/backup14/SQLite1+700(6 ignored) PASS | jobs7.629/92.413/254.286s, run4m30s |
| 48526362561 / 48526362488 | 보안5 jobs 및 history PASS, 삭제 synthetic credential 검출 | xlsx-resource579.058s, RustSec177.002/162.315/155.763s, Python14.815s, history31.275s |

03ed0208 전체4/4 SUCCESS. 99bdf5c4 5/6 SUCCESS, 92ca2dcb 11/12 SUCCESS, 각각 interaction 전체 in_progress. 03ed0208/99bdf5c4 security 및 terminology 완료 상태/보안 job 결과 확인, 해당 원본 전체는 별도 회수하지 않음. 92ca2dcb 보안 원본 회수, terminology 상태 SUCCESS. 최신 대표 완료 job의 시작은 workflow 시작 후 약3~6s, 과거 12m21s 대비 대기 감소 관측. 동시성 변경에 의한 인과·전체 queue 감소율 미확정.

실제 결함: 92ca2dcb CI-only 12 workflow 변경 중 cell-navigation-contract.yml, security-dependency-audit.yml, security-gitleaks.yml, ui-terminology.yml, verify-tauri.yml 5개가 recognition/learning/boundary의 정확 경로 목록에서 누락되어 full 실행. 기존 두 whitelist에 5개만 추가. 전체 .github 일괄 허용 금지. workbook 기존 정책, 관련19/일반18, full stage/manifest/fixture/unknown/PR/manual, owner, 보안 보호 유지. 불필요한 dispatcher grid/audit 356.12s(기본 weight 포함381.86s) 실측. 수정 이후 자동 결과 미확인.

CI-03 CLOSED: 완료 dispatcher 두 실행의 31+581+55 및 독립 recognition fallback 전 범위 PASS, 이전 독립 recognition full PASS 증거 및 소스 연결 보존에 근거해 중복 제거 책임 종결. 관련 push의 dispatcher owner handoff 실행 실증은 기존 CI-04 잔여. CI-00 CLOSED 유지. 나머지 미종결 사유는 기존 표에 기록. 일반3분/관련5분 전체 목표 미충족: 최초 Windows opt1 run21m50s, 최신 완료 freight9m49s 및 security xlsx-resource9m39s(job), interaction 전체 미완료. Linux 개별 job quick2m19s/deep2m48s 달성과 전체 목표 구분. opt1 cold compile 및 freight/client 독립 compile 비용은 기록만, 신규 최적화 금지로 추가 재설계 없음. 검증 의무 완화, 신규 테스트/job/workflow, 추가 빌드, 수동 CI, 운영 코드 변경 없음. 최신 MAIN에 기록과 5개 CI 경로 누락만 한 묶음으로 반영.

### CI-06 잔여 자동 완료 결과 회수 (2026-12-10)

기준 MAIN 93ba159add23058d6b7bd2312415bdbaaf396960. 지정 48525261904, 48526362261의 미회수 Windows 완료 원본과 93ba159a의 완료 job만 회수. 기존 Linux 및 나머지 성공 증거 재사용. 기존 CI-00/03 CLOSED 유지.

| run / Windows job | 결과 | 실제 비용 |
|---|---|---|
| 48525261904 / 149082210506 | SUCCESS, learning scope false/boundary false, 일반18 PASS/0 fail/0 ignored/1555 filtered, 1.95s. 뒤의 별도 19 PASS(0.03s)는 learning related19가 아님. | run 10:27:57~10:54:19 UTC=26m22s; job 10:34:50.153~10:54:17.362=1167.21s(19m27s); 선행 대기 약6m53s(동시성/runner 원인별 분해 불가). cache hit/restore ~192MB, compiled137 lines, 주요 test compile 11m42s+2m13s+3m21s=17m16s. |
| 48526362261 / 149082021367 | SUCCESS, learning scope true/boundary true, A1000+B30 및 requested_type native worker 모두 PASS, 학습20 PASS/0 fail/0 ignored/1553 filtered 181.68s. | run 10:34:11~10:52:47=18m36s; job 10:34:16.512~10:52:44.759=1108.246s(18m28s); 선행 대기 약5.5s. 같은 cache key/restore ~192MB, compiled137 lines, 주요 compile 9m00s+1m41s+2m40s=13m21s. |

기존 Windows full 학습1079.11s(48514385506) 대비 181.68s: 관측 감소83.16%, 약5.94배. 동일 소스/Runner 통제 없음. 03ed0208 cold 일반18=2.04s 대비 warm 1.95s; cold 주요 compile19m22s 대비 warm 일반17m16s(약10.84% 감소), warm full13m21s(상이한 실행 조건). cache hit가 전체 crate compile 회피를 의미하지 않음. 두 workflow 모두 Linux 기존 PASS 및 Windows 완료 PASS로 전체 SUCCESS; 99bdf5c4 6/6, 92ca2dcb 12/12 자동 실행 성공. 관련19 분리 실증은 여전히 없음. 전체 학습20 검사는 CI-only 경로 누락으로 발동한 기존 full 실행이며 93ba159a 수정 후 경로 해소 증거가 아님.

93ba159a 자동 실행 확인 시점: history 48529743763/149093734346 SUCCESS(44.795s, 삭제 synthetic credential 검출, fetched history no findings), terminology 48529743946/149093734826 SUCCESS(3.69s,265 files/0 violations), dependency 48529743764의 python 149093734241 SUCCESS(17.068s, inventory 검증 및 no known vulnerabilities). 나머지 dependency 4 jobs 및 dispatcher48529743794/XLSX48529743765/interaction48529743873는 in_progress; 분류 단계 성공만으로 scope false 또는 전체 PASS 판정 금지. 완료 원본 없음. 5개 CI-only whitelist 수정은 소스 반영됐으나 실행상 해소 확인 보류.

최종 성능 판단: 학습 연산과 일반18/full20 분리 성공, Linux 개별 3/5분 달성 유지. 전체 일반 CI3분/관련5분 목표 미충족 또는 관련 경로 미입증. 캐시 적중 후에도 Windows 주요 compile이 13~17분, 일반 전체 workflow26m22s. 이전 17m09s보다 일반 전체가 느린 관측 사례이며 선행 대기 포함; 이전 관련 full38m20s 대비 최근 full18m36s 단축 관측(조건 상이). 검증 의무 보존 상태에서 전체 성능 목표 달성 선언 금지. CI-01/02/04/05/06 미종결, CI-00/03 CLOSED. 신규 최적화, 검증, 재실행, 빌드, 수동 CI, 운영/CI 설정 수정 없음. 기록만 갱신하며 문서-only push에서도 기존 exact-SHA 보안 CI 자동 등록 가능; 반복 기록 커밋 불필요. 지정 미완료 실행은 이후 실제 완료 증거가 있는 경우에만 회수하고 동일 완료 로그 반복 금지.

### CI-05 Windows 컴파일 병목 최소 수정 (2026-12-10)

기준 MAIN 28dd64aa2df2d5a5032533baa14a01e4df2d189b. 기존 149068948014/149082210506/149082021367 완료 로그(일반18 2.04/1.95s, full20 181.68s, 주요 compile19m22s/17m16s/13m21s, warm137 compile lines), freight149082020854/client149082021368 warm285 lines 및 502/504s 재사용. 원본 로그 재조회/새 검사 없음.

확정 원인: 사용 중인 pinned rust-cache d1527c8f67ef9af357290475d4af4b0fab8f12e0의 action.yml, src/save.ts:39~50, src/workspace.ts(getPackagesOutsideWorkspaceRoot), src/cleanup.ts(cleanProfileTarget), src/restore.ts:29~30을 직접 대조. save는 workspace별 packages로 같은 target을 각각 clean하며 마지막 graph만 남는 것이 아니라 반복 정리의 교집합으로 축소된다. egui와 독립 data-access를 동일 target에 등록하면 작은 data-access graph에 없는 GUI 의존성/앞서 cache한 target이 삭제될 수 있음. freight/client는 Tauri/DA/egui 3 graph 동일 target. 정확 cache hit에서도 반복 재컴파일과 부합하는 설정 결함이며 모든 137/285 compile의 원인이라고 단정하지 않는다.

- manual-classification, native-workbook, egui-compile의 egui target은 egui graph 하나로 등록. egui manifest가 bando-data-access path dependency를 포함하므로 같은 target에서 기존 독립 DA test 실행 유지. package lock/features 차이로 일부 재컴파일 가능. packager 별도 target/Release 보존.
- freight/client는 Tauri/DA 공통 target 유지, egui test 명령만 기존 egui-app/target 명시하여 Tauri와 egui 각 target을 1회 정리. Tauri와 egui 사이 교차 target 공유는 줄지만 서로 다른 graph의 캐시 파괴를 제거; 동일 job 내 일부 의존성 중복 compile/캐시 용량 증가 가능. fixture DB 절대 경로, env, 모든 테스트와 독립 플랫폼 조건 그대로. client search tags는 기존 egui bin target만 지정.
- Windows manual-classification의 existing scope 이후 일반 비관련 push(learning=false AND boundary=false)만 test opt0, 관련/전체/PR/unknown opt1 유지. 일반18 실행 자체 1.95s에 비해 opt1의 11m42s 초기 compile은 과도. opt0 변경은 전체 속도 개선 후보이며 실측 전 보장 안 함. Debug 단언·overflow-check true 유지. Linux opt1, production profile.release opt-level=s/lto=true/codegen-units=1 전부 유지. 새로운 job/테스트/빌드 명령 없음.
- manual-classification 기존 unqualified egui cargo test 78개 명령에 --bin bando-hub-egui를 명시. egui manifest의 단일 app binary와 기존 3 integration harness(native_workbooks: native_workbooks/client_preview, portable_ocr: private_storage/ocr_image, recommendation_performance: 별도 benchmark) 및 기존 filters를 대조: 이 명령은 app unit/in-module integration 책임만 선택하고 별도 integration harness에 해당 filter 없음. 별도 기존 workbook/portable/benchmark gates 및 모든 filter·assertion·실패 처리 유지. 일반 app executable 및 0-match integration harness가 불필요하게 컴파일되는 경로 축소.
- 기존 cache key는 잘못 정리된 cache의 exact hit가 immutable라 새 key로 구분. 기존 toolchain/OS/manifest/lock/env hash 및 Cargo fingerprint 유지. 첫 실행 cache miss/fallback 가능. pinned cache restore는 CARGO_INCREMENTAL=0 강제, cleanup은 incremental artifacts 삭제. 따라서 incremental=1만 설정하거나 cache-workspace-crates=true만 추가해도 cross-run incremental 재사용이 성립하지 않는다. egui build.rs는 Git HEAD/refs/GITHUB_SHA로 BANDO_BUILD_ID를 생성하므로 commit별 app 재컴파일 일부 필수; build ID/fingerprint 우회 금지. workspace crate caching 일괄 강제하지 않고 현재 action의 workspace default 유지. data-access path dependency는 parent graph에서 보존 대상. Cargo jobs 기본 병렬(명시 override 없음), test dev 기본 codegen 16 non-incremental/256 incremental, debug 기본 full, test LTO 기본 false. 개별 codegen/link/PDB 비용은 기존 로그로 분리 계측되지 않아 변경하지 않음. sccache는 wrapper/별도 캐시 운영 및 incremental 제약, artifact 분배는 전송·동일 SHA 검증·환경/fixture 보존 비용이 있어 미도입. 기존 cache action/version 유지.
- 관련19/full20·일반18 및 CI scope/단계 종결/배포 보안 조건 유지. 정확한 전체 3/5분 개선은 기존 자동 실행 결과로만 판정. 운영 Rust/Cargo manifest/lock/Release 설정 변경0, 신규 job/검사/수동 CI/추가 빌드0. CI-00/03 CLOSED 보존. 

### CI-06 컴파일 병목 수정 자동 결과 증분 회수 (2026-12-10)

대상 c5f7548f4f338737c51959cd39964a7b1d07f56a, 기록 기준 MAIN c5f7548f4f338737c51959cd39964a7b1d07f56a. 지정 커밋의 기존 자동 실행만 확인했다. 기존 Windows cache hit 137 compile lines / 주요 compile17m16s·13m21s, freight/client 285 lines/502·504s, cold19m22s 등 확보 증거 재사용. 완료 로그를 반복 회수하거나 기존 검사 실행하지 않았다.

완료 원본 로그 5 jobs:
- UI terminology 48531397840 / 149099445874 SUCCESS 3.185s: self-test PASS, tracked265 files, 0 violations.
- Git full-history secret audit 48531397752 / 149099446037 SUCCESS 30.981s: synthetic deleted credential 검출, fetched reachable history no findings.
- dependency audit 48531397689 / python 149099497770 SUCCESS 13.996s: installed/ZIP inventory 검증, no known vulnerabilities. 나머지 4 security jobs in_progress, 전체 보안 PASS 미판정.
- compile gate 48531397940 / category-assignment-contract 149099446630 SUCCESS 6.262s, design-ownership 149099447131 SUCCESS 9.056s. 두 job 완료 원본 회수. retired integration-release-build 149099448775 skipped(기존 정책). compile job 149099447295 in_progress.

미완료: freight48531397764/149099446254, client48531397603/149099446077, XLSX48531397878/149099445598 모두 in_progress; cache action step success만 확인했으며 exact hit/miss, 컴파일 횟수, 테스트 성공, cache save, 전체 시간은 아직 판정 불가. interaction48531397693 pending, job0으로 일반 opt0, 정밀 opt1, --bin 필터 보존 및 실제 scope 결과 미확인. 총 8 workflows 중 2 SUCCESS, 5 in_progress, 1 pending(조회 시점); 완료 job5개 SUCCESS. 기존 검사 보존 중 완료한 보안/용어/category/ownership만 실증. target 중복 정리 제거 효과·opt0/opt1·정확 binary 선택 효과·최초 및 후속 cache 성능·전체3/5분 목표 미확정. 이번 완료 로그에서 실제 실패 결함 없음, 미완료를 PASS 또는 무결함으로 승계하지 않는다. 신규 최적화/검증/추가 빌드/수동 CI/운영 및 CI 설정 수정 없음. CI-00/03 CLOSED 유지, CI-05 PATCH 및 CI-06 PARTIAL 유지. 기록만 1회 갱신하며 기존 exact-SHA 보안 자동 실행은 문서 변경에도 발동 가능.

### CI-06 c5f7548f 컴파일 병목 수정 잔여 완료 결과 (2026-12-10)

대상 c5f7548f4f338737c51959cd39964a7b1d07f56a, 기록 기준 MAIN 0450fb119143a917ad9d7d65daf308bff434d9cd. 기존 완료 5 jobs 원본(149099445874/149099446037/149099497770/149099446630/149099447131)은 재조회하지 않고 이전 PASS 기록 재사용. 이번 지정 범위의 신규 완료 5 jobs 원본만 회수. dependency audit 나머지 job은 이번 요청 범위 제외. 신규 실행 없음.

| run / job | 캐시 / compile lines | 주요 compile / Job 실행시간 | 검증 결과 |
|---|---|---|---|
| 48531397940 / 149099447295 compile | No cache found / 575 | 60+72+64+179=375s (로그상 주요 4 compile만 합산, 전체 compile 비용 아님) / 612.274s (10m12s) | SUCCESS. packager39, 기존 egui/DA/portable OCR/검사 발견 계약 유지. category/design 이전 PASS, retired release skipped. |
| 48531397764 / 149099446254 freight | No cache found / 622 | 95+208+198=501s / 613.269s (10m13s) | SUCCESS, 기존 shared/SQLite/fixture/gateway 16개 실행 묶음 PASS(합계 26개). |
| 48531397603 / 149099446077 client | No cache found / 622 | 107+250+249=606s / 682.013s (11m22s) | SUCCESS, 기존 3+5+6 PASS, egui bin 검사 유지. |
| 48531397878 / 149099445598 XLSX | No cache found / 284 | 215+71+115=401s / 595.846s (9m56s) | SUCCESS, 24+1+8+18+14+24+1+1 및 기존 benchmark2 PASS(51.49/21.46s), 기존 ignored 유지. workbook scope true/boundary false. |
| 48531397693 / 149103643240 recognition-core | exact cache hit 33MB / 1 | 109s / 173.502s (2m53.5s) | SUCCESS, scope false/boundary false/quick, 362 PASS/3 ignored/5 filtered 11.49s, 독립 truth 유지, grid 및 반복 timing 제외. 기존 Linux opt1 유지. |

비교: 이전 warm freight/client 각각 285 compile lines, 주요 compile502/504s, job582.747/553.737s. 새 cold 각각622 lines, 주요 compile501/606s, job613.269/682.013s. 이전 warm compile gate159 lines/518.999s 대비 새 cold575/612.274s. 이전 warm XLSX137 lines/327.017s 대비 새 cold284/595.846s. 새 key 최초 miss와 기존 warm을 직접 개선율로 사용 금지. target별 정리 중복 제거 설정 반영 및 기존 검사 통과는 확인, 후속 동일 key cache hit의 저장된 artifact 보존 및 실제 절감 효과 미실증. cargo compile lines는 고유 crate 수가 아니라 로그 발생 횟수. cache post step success 확인, 실제 저장 용량 및 후속 restore 미확정.

수동 분류 Windows 149103644126은 조회 시점 in_progress, scope/profile 선택/cache step success 및 학습 단계 in_progress. 완료 원본 없음. 따라서 이전 137 lines/17m16s/13m21s와 비교할 최신 Windows 학습 비용, opt0/opt1 실제 선택, 전체 78개 --bin 변경의 실행 검증, 전체 workflow 시간 미확정. Linux quick에서는 CI-only 경로가 정상적으로 분류된 실행 증거 확보(이번 diff는 c5f7548f 자체이며 92ca2dcb의 5개 경로 각각에 대한 재현 증거 아님). XLSX는 기존 workbook 보수 분류에 따라 full benchmark 실행 유지. 새 최적화는 적용하지 않음.

CI-00/03 CLOSED 유지. CI-01/02/04 기존 미종결 조건 유지, CI-05 PARTIAL/CI-06 PARTIAL. 완료 5 jobs 실패0, 추가 수정할 실제 결함 없음. 일반 전체 3분/관련5분 성능 목표는 아직 충족하지 않음. 신규 최적화/검증/기존 검사 반복/수동 CI/추가 빌드/운영 및 CI 설정 변경 없음. 기록만 갱신. 이후 기존 자동 실행에서 미회수 완료 Windows 학습 및 실제 후속 cache hit 결과가 확보되는 경우에만 증분 회수; 새 검증 업무 생성 금지.

### 273차 — 270차 미종결 CI 증거 인수 및 Windows 학습 완료 (2026-12-10)

기준 MAIN 7d9a2b4853da4009b497b4fa14a97aea9dff51c3, 구현 c5f7548f4f338737c51959cd39964a7b1d07f56a. 기존 자동 interaction 48531397693 / manual-classification 149103644126 SUCCESS. 기존 인식 job 149103643240 PASS는 이전 기록 재사용. Windows 학습 로그: 11:10:14.742Z~11:18:34.246Z, 약 499.5s(8m20s, runner 로그 첫/마지막 시각 차이, queue 제외). learning scope false (only-known-unrelated-paths), Windows test optimization level 0, No cache found. 학습18 PASS/0 failed/9.72s, 기존 opt1 일반18 1.95~2.04s보다 개별 테스트는 느려졌으나 전체 Windows job은 이전 주요 compile 단독 13m21s/17m16s보다 짧다. 첫 실행 결과까지 약 4m52s(전체 job 시작 기준, 준비 및 테스트 포함; 순수 compile 합계 아님). 정확 compile lines/단독 합계는 이번 추출에서 확정하지 않았으며 0으로 판정하지 않는다. 수동 분류·원문·수취인·운임·학습 원장·기존 admission/scope 계약 단계 전부 SUCCESS. 일반 opt0 실행과 기존 검사 통과 확인; 관련 opt1 및 별도 integration target의 전체 후속 실측은 미확보. 일반18의 실행 시간 증가와 전체 job 개선 관측을 함께 기록하며 조건이 다른 이전 warm/opt1과 직접 개선율 산출 금지.

기존 7d9a2b48에 기록된 Windows compile/freight/client/XLSX 4 cold jobs PASS 및 Linux recognition exact hit PASS 재사용. 273차 초기에 이전 채팅 인수 정보가 7d9a2b48 기록보다 이전 상태여서 Windows 4개 완료 로그를 중복 회수했으나 검사 재실행은 하지 않았으며 기존 측정값을 변경하지 않는다. 최초 5개 통과 Job 원본은 재조회하지 않았다. 후속 기존 문서-only push 0450fb11 및 7d9a2b48은 Git history/dependency security만 등록되어 Windows 동일 새 key 적중 성능 증거 없음. c5f7548f dependency security의 Python은 기존 PASS, Rust 3 및 XLSX-resource 1 cancelled; 보안 전체 PASS 승계 금지. 0450fb11의 보안 workflow는 SUCCESS(메타데이터만), 7d9a2b48 보안은 조회 당시 in_progress; 서로 다른 SHA이므로 c5f7548f 취소 판정을 대체하지 않는다.

CI-00/03 CLOSED 유지. CI-01/02/04 기존 미종결 조건 보존(관련 학습19/full/owner 분류 및 비관련 XLSX benchmark 제외 실증 잔여). CI-05/06 PARTIAL 유지: 지정 Windows 작업 모두 PASS, 신규 실제 실패 없음, 일반3분/관련5분 목표 미달, Windows 후속 warm cache 및 관련 opt1 실측 미확보. 운영/CI 설정 변경·신규 최적화·신규 검증·검사 재실행·추가 빌드·수동 CI·Work 모드 없음. 기록만 1회 갱신(기존 exact-SHA 보안 자동 실행 가능). 다음 회수는 동일 구성 후속 기존 자동 CI의 실제 warm evidence가 생긴 경우에만 시행.


### 273차 CI-D01 — 의존성 보안 감사 책임 및 중복 설계 감사 (2026-12-10)

소스 감사 기준 MAIN 4cb5fe5b14ee3862ec8430abd0f3d8b7a68b8a94. 대상 security-dependency-audit.yml, egui-compile-gate.yml, egui-manual-classification-check.yml, native-workbook-boundary.yml, egui-portable-acceptance.yml, 관련 3 manifest 및 테스트 원본, packaging/security.rs:155~209, packaging/main.rs:70,121~139, PACKAGE_WINDOWS_EGUI.cmd. 기존 완료 로그 재조회/검사 실행 없음.

배포 계약: source_checkout/same_checkout은 정확한 HEAD 및 clean tree/추적 lock을 확인한다. source_ci는 동일 저장소·동일 SHA·push 또는 workflow_dispatch의 최신 해당 workflow를 선택, completed/success 및 동일 run_attempt의 필수 Job 각각 정확히 1개 SUCCESS를 요구. security-gitleaks.yml/history, security-dependency-audit.yml/rust (egui-app), rust (crates/bando-data-access), rust (egui-app/packaging), python, xlsx-resource 모두 유지. 누락/실패/취소/다른 SHA/이전 attempt/PR 결과 대체 금지. 실제 Full/Update, 독립 OCR 승인 및 패키지 무결성/Windows release acceptance 의무 변경 금지. 이전 PS check-release-security.ps1은 현 기준에 존재하지 않아 현행 Rust consumer를 기준으로 감사. 현재의 보안 CI 자동 실행 범위는 문서-only를 포함하며 단순 paths 제외 또는 조건부 빈 성공은 허용하지 않는다.

| 보안 xlsx-resource 검사 | 기존 중복 및 원본 확인 | 판정 |
|---|---|---|
| Windows hash-locked Python scanner | Ubuntu python과 별도 플랫폼 lock | 유지 |
| native_workbooks::xlsx_resource_tests:: (최소11) | egui main 모듈 + tests/native_workbooks.rs가 같은 원본 포함, native-xlsx integration 전체도 실행 | 동일 소스 11개, 별도 harness 보존 |
| business_state::auto_database_location_tests:: (최소7) | compile의 exact 2개 (explicit sidecar, external backup) | 부분 중복, 전체 그룹 유지 |
| private_storage::tests:: (최소3) | compile exact 3개, portable_ocr.rs에도 동일 원본 포함, Windows DACL/권한 복구 등 cfg 차이 | 부분/다중 harness 중복, 기존 앱 및 portable 검사 유지 |
| factory_reply_inbox::tests::original_archive_is_content_addressed_and_never_overwrites_mismatch | native-xlsx의 factory_reply_inbox::tests | 동일 함수 |
| PS parser 4개, OCR trust fixture, prepare-ocr-inputs/build-fresh-ocr self-test | 동일 전체 책임을 가진 다른 자동 gate 미확정 | 유지 |
| packager metadata::tests::native_metadata_tree_and_zip_contract | compile packager 전체 test, source metadata.rs:198, 8 fixture 경로 출력 검증 | 동일 함수, marker 유지 |
| packager -VerifyPackagingPython (release) | compile CMD도 release packager 빌드하지만 help/잘못된 옵션 거부만 검사 | 컴파일 중복 후보, 동작 다름; release/bootstrap 유지 |
| large_daily_workbook_roundtrip_without_individual_files | native-xlsx excel_aggregate::tests, source excel_aggregate.rs:877 | 동일 함수 |
| user_error::tests:: | compile exact 5개와 원본 user_error.rs의 5개 일치 | 동일 그룹 |
| legacy_original_is_verified_and_read_from_exact_row | native-xlsx excel_aggregate::tests, source excel_aggregate.rs:511 | 동일 함수 |
| backup_service::operational_backup_tests:: (최소9, no ignored) | manual-classification operational_backup_tests, XLSX의 aggregate_jobs_survive_real_backup_and_restore_with_new_generation | 동일 원본 그룹 및 개별 함수, profile/독립 target 차이 가능 |

확정 구조 결함: security Windows job은 Rust cache 설정이 없으며 egui cargo test 6개 호출 선언(한 곳 2개 filter 반복으로 실제 egui 호출 7회)이 target 미지정이다. 앱 binary와 native_workbooks, portable_ocr, recommendation_performance integration harness를 불필요하게 빌드/실행 준비하는 구조. 단 native_workbooks 11개와 private_storage는 실제로 각각 integration harness에도 포함되므로 단순 전체 --bin 치환 금지. portable_ocr의 Windows cfg/무시 규칙과 recommendation_performance의 독립 benchmark 계약 유지. 별도 Windows Runner의 동일 manifest/profile 컴파일 및 packager debug/release 중복 가능성은 소스로 확인, fingerprint/실제 절감 시간은 미실측. 보안 Rust 3 matrix의 cargo-audit 0.22.2 --locked 설치 중복은 CI-D06 별도, 검증되지 않은 실행 파일 캐시나 matrix 통합 금지.

최소 개선 설계(승인 전 미구현): 보안 workflow/job 이름·이벤트·권한·실패 처리·exact-SHA 소비자 모두 유지. xlsx-resource 내 기존 pinned rust-cache를 재사용하여 egui-app/target, crates/bando-data-access의 독립 target, egui-app/packaging/target을 각각 자기 graph로 등록; 동일 target을 여러 graph로 prune 금지. 우선 현재 독립 target 유지, 무리한 cross-crate/profile/Runner 공유 금지. Debug/Release, --locked, 기본 feature 및 기존 플랫폼/fixture/env 보존. DB path, factory original, 5000행, user_error, legacy original은 egui --bin bando-hub-egui로 정확히 선택(다른 harness에 해당 함수 없음). XLSX resource는 기존 app + --test native_workbooks, private storage는 app + --test portable_ocr의 두 실제 실행 문맥을 명시적으로 유지; 두 문맥의 기존 테스트 집합·기존 결과 guard(최소11/7/3/9, exact 1, no ignored, metadata marker) 및 native exit code를 보존. 별도 packager bin test, release bootstrap, PS 및 Python 검사 그대로. 추천 benchmark 등 해당 filter와 무관한 harness를 보안 job에서 불필요하게 빌드하는 경로만 제거. 중복 테스트를 다른 workflow로 이동/삭제하지 않는다: exact-SHA 보안 의무와 타 gate의 독립 조건, opt0/opt1, target/feature, fixture, pass-count 계약을 모두 충족하는 대체 증거가 현재 없음. CI-D02~06로 넘길 책임 중복은 후보만 기록. 신규 엔진/검증/워크플로/배포 정책 변경 없음.

| ID | 책임 | 상태 |
|---|---|---|
| CI-D01-A | exact-SHA 배포 계약 및 기존 검사 책임 감사 | DESIGN DONE |
| CI-D01-B | 동일 함수·harness·컴파일 경로 대조 | DESIGN DONE |
| CI-D01-C | 기존 보안 Job 내 cache/정확 target 최소 개선 | PATCH / 소스 반영 |
| CI-D01-D | 기존 자동 CI 성공 및 실제 성능 증거 판정 | CLOSED / 최초 miss·cold PASS·후속 warm hit 실증 |
| CI-D02 | compile gate 책임 정상화 | CLOSED / 승인된 순서·검사 보존 실증 |
| CI-D03 | 교차 workflow 중복 검사 책임 | CLOSED / 승인 범위 2개 제외 실증, 7개 보류 유지 |
| CI-D04 | Cargo 반복 호출 | CLOSED / 승인 범위 두 Step 성공, 시간 절감량 미분리 |
| CI-D05 | 영향 범위 분류 | PARTIAL / 관련 full PASS, 무관 혼합 경로 증거 대기 |
| CI-D06 | 보안 도구 설치 중복 | DESIGN DONE / 안전한 변경 0, 기존 설치 유지 |

CI-00/03 CLOSED 및 나머지 기존 상태 유지. 3/5분 목표 달성 미입증. 이번 변경은 설계 기록만이며 사용자 금지에 따라 문서-only [skip ci]를 사용; 이 문서 커밋에는 exact-SHA 보안 PASS가 없어 기존 배포 게이트가 그대로 차단해야 한다. 기존 trigger/보안/운영 코드 변경 및 새 검사/빌드/수동 CI/Work 모드 없음. 이후 사용자가 승인한 실제 변경의 정상 자동 CI만 활용; 신규 검사 업무 만들지 않는다.

### 273차 CI-D01-C — 승인된 최소 개선 반영 (2026-12-10)

기준 MAIN 6e9f12b5684eaecde31f5cadf37b07c8b82cda31. security-dependency-audit.yml의 xlsx-resource Windows Job만 변경. 기존 Windows hash-locked Python scanner 뒤에 기존 pinned Swatinem/rust-cache(d1527c8f67ef9af357290475d4af4b0fab8f12e0) 추가, 새 key security-xlsx-resource-independent-roots-v1 및 egui-app/target, crates/bando-data-access/target, egui-app/packaging/target 각각 독립 graph 등록. 기존 toolchain/프로필/feature/target 실행 경로 변경 없음. egui cargo test 선언 6개(기존 반복 포함 실제 7호출)의 target만 명시: XLSX resource는 --bin bando-hub-egui --test native_workbooks, private storage는 --bin bando-hub-egui --test portable_ocr를 동일 명령 내 지정하여 두 실제 harness 모두 유지. DB path, factory archive, 5000행, user_error 및 legacy original은 --bin bando-hub-egui. 기존 11/7/3/9 최소 통과 개수, exact 1/no ignored, metadata marker, native exit code, 기존 호출/필터/스크립트/Debug/Release/Windows fixture 유지. DA --lib와 packager --bin 및 -VerifyPackagingPython release 명령 불변. 원래 workflow 문자열에 추가 cache 블록 및 6개 target 옵션만 역변환하면 기존 소스와 완전히 일치함을 변경 작성 중 확인. 기존 검사를 새로 실행하지 않음.

기존 Workflow/Job 이름 및 trigger/권한/취소 정책, 배포 엔진과 exact-SHA 보안 의무, RustSec matrix 및 Linux/Windows Python 감사, 교차 Workflow 테스트 책임 전부 불변. 신규 검증/추가 빌드/수동 CI/기존 완료 로그 재조회/운영 소스 수정/Work 모드 없음. 구현과 이 문서를 하나의 정상 커밋으로 반영하여 기존 자동 CI만 발동하도록 함. CI-D01-C PATCH, D01-D PARTIAL: 실제 자동 성공, 최초 miss 및 이후 hit, 기존 복수 harness 실행·컴파일 비용 미입증. 3/5분 목표 미확정(기존 미달 상태 유지). CI-D02~06 후보 및 CI-00~06 기존 판정 유지.


### 273차 CI-D02 — Windows compile gate 책임 정상화 설계 감사 (2026-12-10)

기준 MAIN f4611387cf72c56d471ea5ed8066c89c24e78d40, egui-compile-gate.yml blob b004e80a5c679f186014079992da98033252af5d. 기존 완료 로그 재조회 없이 CI-05/06 기록과 현재 workflow, egui/packager manifests, PACKAGE_WINDOWS_EGUI.cmd, packaging/main.rs/policy.rs/security.rs, egui-app/build.rs, egui-unused-code.yml 및 scripts/check-egui-unused.py, manual-classification/security CI 소스를 대조. 현재 Job은 category-assignment-contract, design-ownership (Ubuntu), compile (Windows), integration-release-build (기존 false로 퇴역, 재활성화 금지). 기존 모든 식별자/트리거/권한/timeout/취소 정책 유지.

| 책임 | 현행 실제 실행 | 판정 |
|---|---|---|
| Packager candidate | compile:135~142, 발견 최소28 및 전체 bin test (기존 실제39 PASS) | egui compile의 선행 의존성 아님, 검사 보존 |
| CMD dispatch | 143~157, 실제 CMD가 cargo run --release --locked를 호출, --help exit0 및 -Full -Update exit1/정확 메시지, 마지막 exit0 | egui compile의 선행 의존성 아님; 실제 release CLI/CMD 전달 검사는 unit test와 별개 |
| Windows app compile | 158~160, cargo check --locked, compile_source ID | 비테스트 운영 코드 검사, 기존 명령 보존 |
| Security regression | 161~210, 정확32개, 각 발견 및 1 PASS/0 fail/0 ignored + portable OCR exact1 | 기존 대상/개수/실패 조건 보존 |
| Image/notification | 211~229, DA group 1 및 exact1 | 기존 보호 유지 |
| UI popup/editor | 230~273, exact29, 누락/실패 집계 | 기존 보호 유지 |
| Shared design/rendering | 274~331, prefix40 그룹, 동적 전체 그룹 포함, compile 성공 및 !cancelled 조건 | 앞선 일반 회귀 실패 후에도 수행되는 현재 조건 보존 |
| Business transition/legacy/gate/dependency/change/category/drag | 332~394, DA 7개 그룹 발견/실행 | 기존 보호 유지 |
| Native brand deletion | 395~411, DA filter4, compile 성공 및 !cancelled 조건 | 앞선 일반 회귀 실패 후에도 수행되는 현재 조건 보존 |

정확한 선행 낭비: packager는 독립 manifest이며 egui Cargo.toml에 의존하지 않고 CLI help/옵션 충돌 경로는 앱 compile/실행이나 실제 운영 DB를 요구하지 않는다. 기존 747ce8d5 job148998811350 기록의 packager test/release 126 compile lines 각각, 66s+96s=162s(2m42s) 주요 compile 비용이 egui cargo check 앞에 놓임. 기존 c5f7548f job149099447295 cold575 lines, 주요 compile375s/전체612.274s PASS; 이전 warm159 lines/518.999s. 현재 실행 실측 및 통제된 전후 절감률 없음. 162s는 해당 과거 sample의 선행 compile만, 현행 고정 비용/전체 단축량 아님.

컴파일 중복 분류: (1) packager Debug test와 Release CMD는 동일 crate지만 profile과 실행 대상 다름; 둘 다 필수. (2) egui cargo check는 비테스트 운영 컴파일, egui bin test/portable_ocr/DA --lib는 실행 검증이며 cfg(test), linking, graph 차이; check 삭제/테스트로 대체 금지. (3) unused-code는 --force-warn Rustflags와 production/test 진단 별도 계약으로 일반 check 대체 금지. (4) CI-D01 security Job은 packager Debug metadata와 Release bootstrap을 별도 Runner에서 빌드하고 egui의 2 DB path/3 private storage/5 user_error exact와 겹침. manual-classification은 folder_image, item_editor, brand/modal, category/model/alias/table 등 동일 모듈을 실행. 모듈 중복과 별도 compile 경로는 확인되지만 exact-SHA/opt0·opt1/profile/fixture/trigger/실패 계약 및 실제 fingerprint를 동일하다고 단정하지 않음. CI-D03에서만 검토. (5) compile 내부 egui exact32+29=61과 prefix40의 문자열 prefix 교차/그룹 상호 포함은 발견되지 않음; 단 --list 3회 및 다수 반복 cargo 호출은 CI-D04로 이관. 270차 독립 root cache와 DA 공통 target 유지, cross-runner artifact 전송/새 cache key/프로필 변경 금지. (6) build.rs는 HEAD/GITHUB_SHA와 Windows icon resource를 추적하므로 서로 다른 SHA의 완성 앱/테스트 실행 파일 재사용 금지.

최소 개선안(승인 전 미구현): 기존 compile Job 안에서 checkout/toolchain/cache 뒤에 기존 compile_source cargo check를 가장 먼저 배치한다. Packager 두 Step의 명령/순서/발견 개수/exit0·exit1/문구 및 실제 CMD Release 실행을 그대로 유지. 기존 setup 실패/취소 시 packager 실행 금지; compile_source outcome success 또는 failure이고 !cancelled()일 때만 packager candidate 실행, 기존 packager candidate outcome success 및 !cancelled()일 때만 CMD 실행(새 step ID 두 개만). compile failure여도 원래 실행되던 독립 packager 검사를 수행하고 실패는 그대로 Job failure(continue-on-error 금지). 일반 security/UI/DA 단계는 기존 success() 유지. 기존 shared design 및 brand deletion 두 특수 조건은 !cancelled() AND compile_source success AND packager candidate success AND CMD success로 기존 실질 전제 복구; 앞선 일반 회귀 실패 후에도 수행되는 기존 진단 정책 유지. Packager 실패에도 선행 compile 결과가 이미 생성되는 것이 유일한 의도적 증거 순서 차이이며 Job 성공 조건은 완화하지 않는다. 추가 job/workflow, 검사 생략, 경로 필터 변경, 검사 횟수 축소, parallel runner 추가, 패키저 명령 변경, 운영/배포 코드 수정 없음. 이 개선은 첫 compile 결과 관측 시점만 당기며 정상 전체 wall clock의 직접 감소를 보장하지 않는다. 실제 총 비용 단축 후보인 동일 검사 owner/반복 cargo는 D03/D04에서 별도 승인; D02에 편입하지 않는다.

배포 계약: packaging/security.rs source_ci()가 exact SHA의 security-gitleaks/history 및 security-dependency-audit 5개 Job을 확인하며 compile gate는 직접 열거되지 않으나 기존 검증 의무로 유지. Full/Update/독립 OCR 승인/실제 Release/portable acceptance 및 CI-D01 변경 불변. 퇴역 release job의 false, 정적 category/design Jobs와 기존 artifact 및 !cancelled 정책 그대로. 이전 branch protection 전체 조회 403 제한 유지(설정 변경 없음).

| ID | 책임 | 상태 |
|---|---|---|
| CI-D02-A | 실제 단계 책임/선행 의존성 분석 | DESIGN DONE |
| CI-D02-B | 컴파일 중복 및 실패 정책 분류 | DESIGN DONE |
| CI-D02-C | 동일 Job 내 compile 우선 배치 및 기존 실패 계약 보존 | PATCH / 소스 반영 |
| CI-D02-D | 기존 자동 CI 결과/첫 compile 시점/전체 비용 판정 | CLOSED / 후속 compile 우선·전체 gate PASS |

CI-D01 PATCH/PARTIAL 및 CI-00~06 기존 판정 유지. CI-D03~06 미착수. 일반3분/관련5분 목표 미입증. 이번은 설계 문서만 [skip ci]로 기록하여 신규 검사 실행을 피함; 이 SHA에 exact-SHA 보안 PASS가 없으면 기존 배포 게이트가 차단해야 함. 신규 검증/추가 빌드/기존 검사 반복/수동 CI/Work 모드/운영 및 CI 설정 변경 없음.

### 273차 CI-D02-C — 승인된 실행 순서 정상화 반영 (2026-12-10)

기준 MAIN 1ef2c287dba2ec385f6454afd2977110c6e001b3, 기존 workflow blob b004e80a5c679f186014079992da98033252af5d. egui-compile-gate.yml의 compile Windows Job에서 checkout/toolchain/cache 직후 기존 compile_source cargo check --locked를 이동. 기존 두 packager step 순서와 실행 명령을 유지하고 id: packager_candidate, id: packager_cmd 및 최소 조건만 추가. candidate는 !cancelled() AND compile_source outcome success 또는 failure, CMD는 !cancelled() AND candidate outcome success. 초기 setup 실패로 compile_source skipped이면 candidate/CMD도 skipped. 실제 compile failure는 기존 독립 packager 검사 수행 여부를 보존하되 Job failure 유지; packager failure 이후 CMD/일반 업무 검사 중단 유지. 일반 검사 기본 success() 불변. 기존 !cancelled() && compile_source success 조건의 shared design 및 native brand deletion 두 step에는 candidate/CMD success를 추가해 기존 실질 전제 복구; 앞선 일반 회귀 실패 이후에도 기존 강제 진단 수행 조건 유지. Packager 실패 이전에도 compile 결과가 존재하게 되는 것은 승인된 순서 정상화의 의도적 차이. 취소 시 후속 실행 금지, continue-on-error 없음.

기존 최소 발견28/전체 packager test, CMD --help exit0 / -Full -Update exit1 및 문자열 확인, 마지막 exit0, 모든 egui/portable/DA 검사, 강제 디자인/브랜드 검사 명령 그대로. 변경 작성 중 이동한 compile block과 2개 id/if 및 2개 수정 조건만 역변환 시 원본 workflow와 완전히 일치함을 확인. 새 검사/빌드 실행 없음. 기존 Workflow/Job 이름, cache key/roots, profile, 권한, trigger/timeout/concurrency, Ubuntu 정적 Job, 퇴역 release false, 운영/배포 코드 및 exact-SHA 보안 의무 불변. 소스 및 업무추적표 단일 정상 커밋; 기존 자동 CI만 발동. CI-D02-C PATCH, D02-D PARTIAL: 최초 compile 결과 시점과 정상 자동 CI 성공/실제 전체 비용 미확인; 전체 실행량 감소 주장 및 3/5분 목표 달성 선언 금지. CI-D01 및 CI-00~06 기존 판정 보존, CI-D03~06 후보 유지. 기존 완료 로그 재조회, 신규 검증, 추가 빌드, 기존 검사 반복, 수동 CI, Work 모드 없음.


### 273차 CI-D03 — 자동 CI 동일 검사 책임 및 중복 실행 감사 (2026-12-11)

기준 MAIN b77dc9f3cd170cb6a86169d89428f6c3cfdbc546. .github/workflows 36개 파일의 선언된 이벤트 및 실행 명령 조사: 자동 이벤트 포함 22개, workflow_dispatch 전용 14개(일부 OCR workflow는 별도 자동 caller에서도 사용). 자동 22개: 일반 Rust/SQLite/UI/보안 gate 및 recommendation/workflow-performance, 주소/공휴일 갱신, OCR 승인/후보/검토/내보내기/portable comparison. 수동 연구/정밀 benchmark 및 퇴역 false 단계는 일반 자동 비용에서 제외. OCR reviewed comparison은 동일 SHA security CI 성공을 확인하고 기존 approval-transfer/portable-acceptance를 호출; 독립 승인 및 actual Release 계약 유지. 기존 완료 로그 재조회, CI 실행 없음.

| 교차 중복 | 실제 환경/조건 | 판정 |
|---|---|---|
| security xlsx-resource / compile / native-xlsx / manual-classification | D01/D02 기존 원본 및 동일 함수 증거 재사용. security는 전체 main push/PR, exact-SHA 배포 consumer와 통과수/marker; 나머지 scoped trigger 및 서로 다른 fail-fast/강제 조건 | 전부 유지 |
| backup_service:: / operational_backup_tests / aggregate_jobs_survive_real_backup_and_restore_with_new_generation | verify-tauri shared-native-backup은 전체 backup_service, 최소10/no ignored/backup_path_security_tests 정확한 결과; security는 operational group 최소9, manual opt0/1, XLSX 단일 함수 | 같은 원본 포함 확정, 독립 gate/프로필 유지 |
| verify-tauri src-tauri 전체 --lib / freight / client-name | 정상 Tauri 단위 함수 중복, 별도 path trigger/PR 범위, freight ignored benchmark 및 fixture initializer -> egui gateway DB env 연결은 full 정상 suite에서 실행되지 않음 | 유지 |
| client-name / manual-classification client_search_tags::tests | 동일 함수 범위, client-name은 source 존재 guard 및 다른 trigger, manual opt0/1 | 유지 |
| cell-navigation / manual-classification | 동일 cell_navigation 및 화살표 함수, Ubuntu vs Windows | 유지 |
| compile / unused-code | 일반 check와 --force-warn 생산/test diagnostics | 유지 |
| migration-output / recognition-core / integrated output/rules | CI-03에서 이미 적용한 기존 owner/skip, main push 경로 확인 <=300 파일 및 불명확/PR/manual fallback 유지 | 추가 삭제 없음 |
| reception standalone / Tauri --lib | 동일 reception.rs 원본 포함, standalone serde_json only Ubuntu vs Windows Tauri/SQLite | 유지 |
| workflow-performance / migration-output 및 recommendation | Release 성능/프로젝션과 Debug 회귀, 독립 benchmark | 유지 |
| 주소/공휴일 / OCR 데이터/승인/실제 portable | 데이터 수집 또는 독립 승인/패키지 책임, 일반 컴파일 대체 아님 | 유지 |

교차 Workflow의 강제 보안/Windows 플랫폼/feature/fixture/프로필/checkout SHA/트리거/실패 계약 전체 동등성 및 동일 SHA의 확실한 성공 증거 대체가 성립한 추가 제거 대상 0개. 서로 다른 runner의 중복 컴파일 경로는 존재하지만 cache fingerprint 및 실제 재빌드 수/시간 미확정. CI-D01/D02/CI-03 변경을 되돌리지 않음. 신규 공유 artifact, owner router, cross-workflow dependency, cache/profile 변경 없음.

동일 Windows Job 내부에서 확정된 추가 중복 실행 9개: egui-manual-classification-check.yml의 manual-classification, 동일 checkout/manifest/bin/feature/target/선택된 opt0 또는 opt1/Windows fixture, 일반 성공 전제. 원본 egui-app/src/main.rs:12189~13287 및 manual_workspace.rs:3580~4216의 ordinary #[test] 함수, ignore 없음. 함수 중복은 9개이며 컴파일 9회 중복으로 환산 금지(동일 target에서 Cargo가 freshness 확인).

| 원본 모듈/함수 | 기존 첫 실행 / 후속 중복 |
|---|---|
| manual_workspace::manual_workspace_modal_routing_tests::shipment_count_is_one_date_selector_segmented_control (3811) | 개별509 / 그룹534 |
| manual_workspace::manual_workspace_modal_routing_tests::manual_cards_reuse_the_real_reception_renderers (3876) | 개별513 / 그룹534 |
| manual_workspace::manual_workspace_modal_routing_tests::arrows_move_to_visible_adjacent_cells_not_text_caret_positions (3620) | 그룹534 / 개별554 |
| manual_workspace::manual_workspace_modal_routing_tests::arrow_navigation_is_captured_before_text_edit_and_ime_is_respected (3686) | 그룹534 / 개별556 |
| reception_workflow_admission_integration_tests::pending_display_cache_reuses_exact_projection_and_rejects_edited_receipt (12319) | 그룹453 / 개별684 |
| reception_workflow_admission_integration_tests::periodic_workflow_read_is_advisory_but_post_commit_refresh_is_mandatory (13131) | 그룹453 / 개별694 |
| reception_workflow_admission_integration_tests::shared_reception_metadata_keeps_cached_values_on_unchanged_revision (12901) | 그룹453 / 개별698 |
| reception_workflow_admission_integration_tests::unchanged_workflow_revision_keeps_current_snapshot_and_selection (12923) | 그룹453 / 개별700 |
| reception_workflow_admission_integration_tests::failed_delivery_command_never_restores_a_hidden_editor (12783) | 그룹453 / 개별702 |

최소 개선 설계 승인 대기: 우선 line534 기존 manual_workspace_modal_routing_tests 실행에 위 shipment_count 및 manual_cards 두 완전한 test path만 --skip으로 추가(기존 509/513 개별 호출 그대로 유지). 두 최초 실행 실패 시 기존 default success로 후속 그룹 미실행, 다른 그룹 함수/발견/종료 계약 불변. 후속 7개 개별 short filter는 알려진 중복 함수 자체는 확정이지만 repository code-search의 정확 명칭 검색이 0건을 반환해 전체 selector 유일성 근거 미확보. 기존 source/inventory로 다른 대상이 없다는 근거가 있을 때에만 기존 후속 개별 호출 및 대응 exit guard 삭제 가능, 없으면 그대로 유지; 신규 list/검사 실행이나 0-test 통과를 만들지 않음. 첫 실행 순서 이동 금지. 따라서 현재 승인 제안은 2개 중복 함수의 후속 그룹 제외만, 기존 7개 후보 및 교차 workflow 삭제/컴파일 제거 미승인. 신규 Job/workflow/engine/검증/캐시/운영 소스 변경 없음.

| ID | 책임 | 상태 |
|---|---|---|
| CI-D03-A | 36 workflow 이벤트/실행 책임 조사 | DESIGN DONE |
| CI-D03-B | 교차 동일 테스트 및 독립 계약 대조 | DESIGN DONE / 추가 교차 삭제 0 |
| CI-D03-C | 동일 Job 내 9개 중복 중 안전한 2개 제외 | PATCH / 소스 반영 |
| CI-D03-D | 기존 자동 CI 결과 판정 | CLOSED / 개별 2개 PASS 및 그룹 skip 실행 |
| CI-D03-E | 나머지 7개 개별 selector 유일성 | 보류 / 기존 증거만 사용, 신규 검증 금지 |

CI-D01/02 PATCH/PARTIAL, CI-00~06 기존 상태 유지, CI-D04~06 후보 유지. 전체 비용 3/5분 목표 달성 미입증. 설계 문서만 [skip ci]로 갱신, 이 SHA의 exact-SHA 보안 성공 부재 시 기존 배포 차단 유지. 기존 완료 로그 재조회/신규 검증/추가 빌드/수동 CI/Work 모드/운영 및 CI 설정 변경 없음.

### 273차 CI-D03-C — 승인된 동일 Job 중복 실행 2개 제외 (2026-12-11)

기준 MAIN dcb68ee67b6269673a507f2c9ef228408a3bf96e, workflow blob baf8929719659c472f980c613a204efb78338d5b. 기존 manual-classification Windows Job의 manual_workspace_modal_routing_tests 그룹 명령 한 줄에 아래 두 전체 테스트 경로만 --skip으로 추가.

- manual_workspace::manual_workspace_modal_routing_tests::shipment_count_is_one_date_selector_segmented_control
- manual_workspace::manual_workspace_modal_routing_tests::manual_cards_reuse_the_real_reception_renderers

기존 최초 개별 실행(509/513행), 그룹 실행(534행), 나머지 테스트 및 7개 보류 후보, 기본 success() / 종료 코드, 실행 순서, opt0/opt1 선택, manifest/bin/target/cache, Windows fixture, 기존 Workflow/Job 이름 및 trigger/concurrency, 모든 보안 및 exact-SHA 승인 의무 유지. 기존 최초 개별 실행 실패 시 후속 그룹 미실행 계약 유지. 작성한 명령에서 두 --skip 옵션만 역변환하면 기존 workflow 전체 원문과 일치. 운영 소스/다른 Workflow/테스트 함수 변경 없음. 새로운 검사, 기존 검사 실행 또는 기존 완료 로그 재조회, 추가 빌드, 수동 CI, Work 모드 없음. 설정과 추적표를 하나의 정상 커밋으로 반영하여 기존 자동 CI만 발동하도록 함. D03-C PATCH, D03-D PARTIAL: 실행 결과 미확인. D03-E 보류 유지(7개 short filter의 다른 선택 대상 부재를 확인할 기존 증거 부족). 중복 함수 실행 2개 제거 설계 반영이며 Cargo 호출/독립 컴파일 감소나 전체 시간 절감량, 3/5분 목표 달성을 선언하지 않음. CI-D01/02 및 CI-00~06 기존 판정, D04~06 후보 유지.


### 273차 CI-D04 — Cargo 반복 호출 및 목록 재사용 설계 감사 (2026-12-11)

기준 MAIN 6be78c0539bebfcdf47406e02232cff4e91f50c4. D03의 36개 workflow/22개 자동 이벤트 분류 재사용, 현재 Cargo 명령이 있는 자동 gate 소스와 기존 직접 실행 사례/관련 fixture를 대조. 기존 완료 로그 회수/실행 없음. 아래는 소스 명령 위치이며 컴파일 횟수/경과시간이 아님. 주석 제외, 퇴역 false는 별도 표기.

| 자동 CI/Job | cargo test 선언 위치 | --list 선언 | 실제 반복 상한/특징 |
|---|---:|---:|---|
| egui-compile-gate / compile Windows | 28 | 13 | 모든 정상 단계 및 루프 확장 132회, list16; packager test2, app exact32/29와 group40, DA brand4 각각 list+run |
| manual-classification Windows | 108 | 8 | 정상 경로 최대135회, list11; 학습 3개 상호배타 분기 중 1개, quick3/추천17/sender6/archived4 루프 반영. 이전 109는 주석 1줄 포함이므로 정정 |
| recognition-core Ubuntu | 7 | 2 | no-run, 전체/ignored list, 독립 보고와 baseline checkout/분기; 다른 SHA/목적 유지 |
| security-dependency-audit Windows | 8 | 0 | filter loop 포함9회, 별도 packager release run; D01 복수 harness/최소 개수 및 marker 유지 |
| native-workbook-boundary Windows | 11 | 0 | 일반8, 조건부 benchmark2, 퇴역1; 실제 최대10 |
| freight-sqlite-verify Windows | 16 | 0 | DA/Tauri/egui, 독립 target 및 실제 SQLite initializer/DB env 연계 유지 |
| cell-navigation-contract Ubuntu | 8 | 0 | 동일 manifest이나 target 미지정; 다른 플랫폼/검사 보존 |
| client-name-migration-safety Windows | 3 | 0 | DA/Tauri/egui 독립 manifest |
| migration-output Ubuntu | 10 | 0 | owner 조건/독립 integration/rules/recognition/standalone 유지 |
| verify-tauri | 4 | 0 | 3 active jobs/명령, 퇴역 benchmark1; 독립 platform/crate |
| workflow-performance Ubuntu | 4 | 0 | Release output projection/caches |
| recommendation-performance Ubuntu | 1 | 0 | 기존 --no-run JSON executable 선택 및 독립 직접 실행 benchmark |

egui-unused-code의 별도 scripts/check-egui-unused.py cargo check 2종(--force-warn 생산/테스트) 및 OCR 자동 caller의 portable acceptance는 기존 별도 계약 유지. 나머지 D03 분류의 데이터 수집/정적 검사/수동 연구는 이번 반복 Cargo 대상에서 제외. compile 132 = 28 + (32-1) + (29-1) + (40-1) + 2*(4-1); manual135 = 108 - 2 + (3-1)+(17-1)+(6-1)+2*(4-1). 실제 실패/취소/조건에 따라 적어짐. list16+11=27 (ignored list 포함).

| 반복 위치 | 판정 |
|---|---|
| compile:202/268/325 egui full list 3회 | 동일 manifest/bin/기본 profile, 별도 Step 실패 집계 및 강제 실행 전제 차이; cross-step 저장/복구 없이 합치지 않음 |
| compile:219/340~394 DA group-filter list | 동일 manifest/target-dir/lib, 개별 단계의 발견/실행/실패 경계 유지 |
| compile:410 native brand deletion loop | 동일 DA manifest/target-dir/lib/profile에서 네 필터 각각 list; 같은 Step 내 한 번 전체 list 재사용 가능 |
| manual:422/437/518/623/644 egui 발견 | 같은 opt0/opt1 선택, 필터/최소개수/발견 시점이 다름; 별도 Step 유지 |
| manual:579/589 DA archive | 첫 별도 단계의 정확히2개 발견 guard 보존, 589 네 필터 loop 안 list만 단일 조회로 축소 가능 |
| manual:646 및 recognition-core ignored list | ignored 여부 독립 증거; 일반 list로 대체 금지 |

최소 개선안(승인 전 미구현): 두 파일의 기존 각각 한 Step에서만 적용. compile의 Mandatory native brand deletion safety 및 manual의 Verify archived product reference rules. 기존 foreach 직전에 동일 --locked manifest/target-dir(compile만 기존 지정)/--lib의 cargo test -- --list를 1회 실행하고 기존 exit code 검사. 루프 안 기존 filter별 suffix 발견 조건을 그대로 유지하되 전체 목록에서 Cargo의 대소문자 구분 substring 선택과 동일하도록 case-sensitive 선별(예: $_ -clike "*${filter}: test"; 현재 8개 필터는 고정 ASCII identifier이며 glob 특수문자 없음). 기존 발견 오류 문구, 각 필터의 검사 실행 명령, 순서, native exit code/fail-fast, 강제 brand 조건, 다른 Step 및 모든 함수 그대로. 목록 조회 4->1씩, 정상 경로 총6회 감소(compile132->129, manual135->132; list16->13,11->8). 전체 list 출력은 필터 list보다 길 수 있으나 동일 harness에서 매번 Cargo 준비/프로세스 실행할 필요를 제거. 한 번의 목록 조회 실패 시 기존처럼 실패; 이후 각 함수의 발견 여부는 그 순서대로 검사. 새로운 검사/스크립트/Step/Job/Workflow/검사 그룹 병합 없음. 7개 D03 보류 selector 삭제 금지.

직접 실행 파일 재사용은 큰 후보지만 현재 적용 보류. 기존 recommendation-performance.yml:31~51은 정확히 이름이 맞는 release integration executable을 JSON에서 선택, portable-acceptance.yml:131~137은 정확히 하나의 release OCR harness 선택 후 별도 승인된 실제 패키지 context 사용. 일반 cargo test를 단순 glob exe/직접 호출로 대체할 근거 아님. Cargo의 crate 작업 디렉터리, 실행 환경/PATH/DLL, 테스트 runner, build script/feature, 동일 SHA artifact 선택, 테스트별 process isolation 및 실패 집계 보존 필요. business_state.rs는 APPDATA/LOCALAPPDATA/BANDO DB 등 환경 변경 및 별도 process fixture, preview_store.rs:4061/5625는 current_exe 재실행. 동일 프로세스에 다수 filter를 합치거나 --test-threads 변경, profile/feature 변경, cargo check/no-run 삭제, 기존 ignored/정밀 benchmark와 보안 최소 개수/marker/독립 harness 변경 금지. 기존 직접 실행 사례의 제한된 환경을 전체 Windows Job에 일반화하지 않음. Cross-step 목록 공유/새 cache file 또는 범용 runner/dispatcher 개발은 이번 승인 범위에서 제외. 실제 절감 시간/빌드 횟수는 미실측, 전체 3/5분 목표 미확정.

| ID | 책임 | 상태 |
|---|---|---|
| CI-D04-A | 기존 자동 Cargo 호출/목록/분기 집계 | DESIGN DONE |
| CI-D04-B | 실행 환경 및 발견/실패/fixture 계약 대조 | DESIGN DONE |
| CI-D04-C | 동일 Step 내 DA 목록 반복 6회 제거 | PATCH / 소스 반영 |
| CI-D04-D | 기존 자동 CI 결과/실제 비용 판정 | CLOSED / 승인된 호출 구조 성공, 독립 절감시간 미확정 |
| CI-D04-E | 직접 실행/교차 Step 재사용 | 보류 / 기존 증거로 동등성 미확정 |

CI-D01~03 PATCH/PARTIAL, D03-E 보류, CI-00~06 기존 판정 유지. D05/06 후보 유지. 이번은 문서-only [skip ci] 기록; 이 SHA에 exact-SHA 보안 성공 없으면 기존 배포 게이트 차단. 운영/CI 설정 미변경, 기존 완료 로그 재조회/신규 검증/추가 빌드/수동 CI/Work 모드 없음.

### 273차 CI-D04-C — 승인된 동일 Step 목록 조회 재사용 (2026-12-11)

기준 MAIN a1eba4a241cd9b64b8b5606b8d40bafaa1112e43, compile workflow 422a12f77ca937ac25f0f65d95fda28412c66b5d, manual workflow 794fa1fface22c6217b0db59a940d821cfad03ef. 기존 Mandatory native brand deletion safety 및 Verify archived product reference rules 두 Step에서 각 4개 필터 반복문 내부의 cargo test --list를 반복문 직전 전체 --list 1회로 이동. --locked/manifest/--lib/기존 compile --target-dir egui-app/target 및 manual Job target/profile 그대로. 전체 목록의 suffix 발견 조건은 -clike로 변경하여 기존 Cargo filter의 대소문자 구분을 보존. 기존 각 필터/발견 오류 문구/실행 명령 및 순서/각 native exit guard/compile 강제 조건/개별 프로세스 격리 유지. 목록 조회의 exit guard도 직전 1회 유지. 기존 두 변경 블록만 역변환 시 각 workflow 전체 원문과 일치. 별도 archive_product_detaches_model_group 최소 발견2 guard, ignored 목록, D03 변경, 나머지 모든 Step/Job/Workflow, trigger/concurrency, cache/profile, exact-SHA 보안 의무 및 운영 소스 불변.

정상 경로에서 두 Step 각각 목록 4->1, 총 6회 감소. 전체 목록 조회 27->21, 전체 Cargo test 호출 267->261(compile132->129, manual135->132)이라는 D04 소스 집계 기준의 예상치이며 실제 완료 결과/시간/재컴파일량 미확인. 전체 목록 출력량은 늘 수 있고 후속 개별 조회 실패 시점은 단일 목록 조회로 통합되지만 실패는 그대로 차단. 직접 실행 파일 호출/교차 Step 공유/신규 검증/기존 검사 실행/완료 로그 재조회/추가 빌드/수동 CI/Work 모드 없음. 두 workflow와 업무추적표를 단일 정상 커밋으로 반영; 기존 자동 CI만 발동. D04-C PATCH, D04-D PARTIAL, D04-E 보류 유지. D01~03 및 CI-00~06 기존 판정, D03-E 보류, D05/06 후보 유지. 3/5분 목표 달성 선언 없음.


### 273차 CI-D05 — 자동 CI 변경 영향 범위 설계 감사 (2026-12-11)

기준 MAIN 066d973516d1f56ead569495efa59ee54b9823f8, scripts/ci-precision-scope.sh blob 2073b07943bf58b15c870954f4d862211fa68fb6. D03의 36 workflow 분류를 재사용하고 22개 자동 이벤트 선언의 push/PR/schedule 경로 및 조건을 현재 소스로 대조. 기존 완료 로그 재조회/검사 실행 없음.

| 자동 CI | 실제 trigger/책임 | 판정 |
|---|---|---|
| compile gate | 모든 **/*.rs, egui-app/**, shared DB/Tauri, CMD 및 정적 계약 | 광범위: standalone fixture/packager 단독 변경도 Windows 전체 gate. 필수 검사/강제 실패 계약 때문에 paths 축소 보류 |
| interaction/manual classification | egui src 전체, business_core/DA, recognition fixtures, app/packager manifest, scope/stage/seed 및 config | Linux standalone/Windows app 정상 회귀 유지; 기존 quick/opt0/1 및 stage 경계 유지 |
| unused-code | egui-app/** 제외 packaging/**, shared src/resource/toolchain | 별도 --force-warn production/test, 유지 |
| state-layout, cell-navigation, ui-terminology | egui source/선택 UI, 문서-only push 제외 terminology | 정적 및 Ubuntu 독립 검증 유지 |
| workflow-performance | business_core/DA/output/seed/config 및 egui src, 이미 theme/typography/layout/ui_primitives 제외 | 기존 Release 측정/경로 제외 유지; 새로운 UI 전체 제외 금지 |
| migration-output | business_core/DA/fixtures/config, recognition_owner 조건 | 기존 독립 harness 및 bounded main push owner, PR/manual fallback 유지 |
| native-xlsx | XLSX/UI/DA/관련 shared modules/manifest/config 및 자체 workflow/scope | 정상 8개 Cargo 실행 무조건, ignored benchmark2는 full 출력만 소비; 혼합 무관 경로 누락 확정 |
| freight-sqlite | DA 전체 및 선택 gateway/shipping/Tauri, PR 범위 더 좁음 | 실제 Tauri initializer와 egui gateway 연계, ignored phase benchmark 및 정상 검사 유지. 별도 scope 신설 금지 |
| client-name | 선택 client/backup/UI, PR은 push보다 좁음 | 독립 소스 guard와 Windows migration 검증 유지 |
| verify-tauri | Tauri src/DA/reception harness | Linux standalone, Windows backup/SQLite 독립 유지 |
| recommendation-performance | 자체 workflow push 또는 명시 dispatch | 의도적인 Release 성능 경계 유지 |
| security-dependency-audit, security-gitleaks | 모든 main push/PR 및 dispatch | 문서-only 포함 exact-SHA 의무, trigger/job/검사 축소 금지 |
| juso-address-data, kasi-holidays | 일정/명시 호출, holiday는 자체 workflow/script push | 공식 데이터 갱신 유지 |
| OCR approval-transfer, candidate-network, reviewed-portable-comparison, runtime-bytecode-review, runtime-review-export | 명시 요청/독립 검토/후보 입력/관련 도구 경로, main 제한; reviewed caller의 exact security 및 실제 portable acceptance | 승인/후보/실제 Release 분리 유지, 자동 조건 축소 금지 |

소스 의존성: recognition standalone lib.rs는 production recognition/mod.rs와 seed 및 fixtures를 가져오며 recognition/mod.rs는 rules/catalog_membership.rs, postcode.rs, address_relation.rs를 직접 포함. DA lib.rs는 rules/mod.rs, recognition/mod.rs 공유 및 storage.rs의 reception.rs 경로; output harness는 output/rules/recognition 실제 모듈을 가져옴. egui main.rs는 공통 UI/업무 모듈 전체를 컴파일하고 build.rs는 Tauri icon과 HEAD/GITHUB_SHA를 추적. 따라서 독립 manifest, UI 영향 없는 정밀 실행과 전체 컴파일/정상 회귀 의무는 구분. 현재 compile broad **/*.rs 및 freight DA 전체는 과포함 후보이나 반대로 compile의 root config/icon 일부 및 freight/client PR path 비대칭도 확인; 실제 의존성/required check 전체 미확정 상태에서 기존 경로 축소/확대 금지. branch protection 전체 조회 기존 403 제한 유지.

확정 분류 불일치: scope는 recognition/learning에서 기존 명시 CI 경로를 known-unrelated로 취급하지만 workbook에는 기존 세 UI 진입점 및 docs만 허용한다. workbook의 자체 workflow 또는 scope 변경은 trigger 자체에 포함되고, 예컨대 이미 workbook trigger에 맞는 client_manager.rs와 theme.rs/타 독립 CI 설정이 함께 변경되면 현재 full=true로 두 대규모 benchmark 실행. 단 theme 단독 또는 독립 타 CI 설정 단독은 workbook trigger에 맞지 않음. 기존 c5f7548f 기록은 5개 CI 설정 수정(자체 native-workbook-boundary 포함), workbook full=true/boundary=false, 51.49+21.46=72.95초의 실제 benchmark 비용(기존 48531397878/job149099445598, 전체595.846s). 이전 warm 48525261766/job149078206866 benchmark31.44+15.05=46.49초. 기존 증거 재사용; 동일 조건 실측/새 절감률 없음. 자체 workflow 파일의 미래 변경은 검사 명령/fixture/profile 변경일 수 있으므로 경로만 보고 항상 무관하다고 간주하지 않는다; 이전 c5f sample 전체를 새 규칙으로 생략할 수 있다고 주장 금지.

실제 두 benchmark: crates/bando-data-access/src/excel_aggregate_jobs.rs:692~ (SQLite isolated in-memory, STORE/REPLY 1만/10만, 5회), egui-app/src/excel_aggregate.rs:809~ (isolated disk SQLite, XLSX encode/publish, 3회), excel_service header/width 및 공통 jobs 사용. 현재 두 함수 및 해당 fixture는 theme.rs, typography.rs, layout.rs, ui_primitives.rs 렌더링 모듈을 사용하지 않음. 이 네 파일은 기존 learning 및 Release workflow-performance에서 이미 독립 경로로 분류, 원본도 재대조. 일반 egui compile/정상 XLSX UI 검사는 계속 필수. 현재 workbook scope의 full 외 boundary_full을 직접 소비하지 않는 점(기존 UI-only PR에서 full=false 가능)은 별도 기존 정책 차이; 이번 축소안에서 PR 결과나 boundary 조건을 변경하지 않는다.

최소 개선 설계(승인 전 미구현): scripts/ci-precision-scope.sh 한 파일만 수정. 기존 full/owner/boundary 출력, 검증, diff 수집, mode 분기 및 trigger 유지. workbook mode의 일반 MAIN push AND boundary_full=false 조건에서만 기존 허용 목록에 네 개 명시 UI 파일(theme.rs, typography.rs, layout.rs, ui_primitives.rs) 및 기존 recognition/learning의 명시된 독립 CI workflow 목록 중 native-workbook-boundary.yml을 제외한 12개 경로를 추가 허용: egui-manual-classification-check.yml, migration-output.yml, workflow-performance.yml, freight-sqlite-verify.yml, egui-compile-gate.yml, client-name-migration-safety.yml, egui-unused-code.yml, cell-navigation-contract.yml, security-dependency-audit.yml, security-gitleaks.yml, ui-terminology.yml, verify-tauri.yml. 이들 workflow 설정은 해당 XLSX benchmark의 crate/fixture/호출 인자가 아님. 전체 diff가 기존 또는 이 추가 known-unrelated 경로만 구성될 때만 full=false; 하나라도 관련/unknown이면 기존 full. 자체 native-workbook-boundary.yml, scripts/ci-precision-scope.sh, manifest/lock/build/config/resource/fixture/DA/Excel engine/관련 source는 기존 full 유지. PR/manual, missing/zero/invalid base, unavailable/diff failed/empty/ambiguous PR, non-main, stage/release 경계 보존. 기존 workflow 정상 8개 Cargo 검사 및 두 benchmark의 명령/판정/실행 조건 불변; 기존 1만/10만 benchmark는 관련 변경에서 모두 실행. 기존 CI-only 경로라도 자기 workflow나 scope 변경은 exemption 대상 아님. 전역 paths 변경/Job 생략/새 mode/새 분류 엔진/기존 보안 조건 수정 없음. 기존 실제 성능은 비용 규모의 증거만, 개선 효과는 향후 정상 자동 CI로만 판정; 적용 범위가 좁아 전체 3/5분 목표 달성 보장 없음.

| ID | 책임 | 상태 |
|---|---|---|
| CI-D05-A | 자동 22개 이벤트 및 path/의존성 대조 | DESIGN DONE |
| CI-D05-B | precision 분류와 기존 비용/보안 계약 대조 | DESIGN DONE |
| CI-D05-C | workbook의 명시적 무관 혼합 경로 분류만 개선 | PATCH / 소스 반영 |
| CI-D05-D | 기존 자동 CI의 무관/관련 분류와 정상 검사 결과 | PARTIAL / 관련 full PASS, 적격 후속 혼합 경로 없음 |
| CI-D05-E | 전역 trigger/Job 축소 및 의존 경로 비대칭 | 보류 / 기존 의무 보존 근거 부족 |

CI-D01~04 PATCH/PARTIAL, D03-E/D04-E 보류, CI-00~06 기존 판정 유지, D06 후보. 이번은 설계 문서만 [skip ci]로 기록; 이 SHA의 exact-SHA 보안 PASS 부재 시 기존 배포 게이트 차단. 신규 검증/추가 빌드/기존 완료 로그 재조회/수동 CI/Work 모드/운영 및 CI 설정 변경 없음.

### 273차 CI-D05-C — 승인된 workbook 무관 경로 분류 반영 (2026-12-11)

기준 MAIN e496a91ff89c0252a9095c2687729a7492e47999, 기존 scope blob 2073b07943bf58b15c870954f4d862211fa68fb6. 기존 파일별 분류 반복문에 workbook AND push AND main AND boundary_full=false일 때만 적용되는 명시 case 추가. 승인된 UI 4개: egui-app/src/theme.rs, egui-app/src/typography.rs, egui-app/src/layout.rs, egui-app/src/ui_primitives.rs. 독립 CI 12개: .github/workflows/egui-manual-classification-check.yml, .github/workflows/migration-output.yml, .github/workflows/workflow-performance.yml, .github/workflows/freight-sqlite-verify.yml, .github/workflows/egui-compile-gate.yml, .github/workflows/client-name-migration-safety.yml, .github/workflows/egui-unused-code.yml, .github/workflows/cell-navigation-contract.yml, .github/workflows/security-dependency-audit.yml, .github/workflows/security-gitleaks.yml, .github/workflows/ui-terminology.yml, .github/workflows/verify-tauri.yml. 기존 분류는 그대로 통과하며 신규 허용 경로만 continue; 관련/unknown 경로가 하나라도 있으면 기존 full. 자체 native-workbook-boundary.yml 및 scripts/ci-precision-scope.sh는 추가 허용하지 않음; 이 구현 커밋 자체도 기존 full 경계. 기존 PR/명시 실행/비MAIN/불명확 base/fixture/config/manifest/lock/DB/업무 엔진 처리, recognition_owner/full/boundary_full 출력, 인식·학습 분류 불변. 기존 XLSX 정상 8개 명령 및 정밀 benchmark2의 실행 조건/명령, 모든 Workflow paths/Job/cache/profile 및 exact-SHA 보안 승인 계약 불변. 추가 블록만 제거 시 기존 스크립트 전체 원문과 일치. 실행 기반 검증은 수행하지 않음.

스크립트와 공식 추적표 단일 정상 커밋, 기존 자동 CI만 발동하도록 함. D05-C PATCH, D05-D PARTIAL: 실제 무관 혼합 변경에서 benchmark 제외 및 관련 변경에서 정상 실행 증거 미확인; 이번 scope 변경의 full 실행은 유지해야 하며 무관 분류 실증으로 간주하지 않음. D05-E 보류 유지. D01~04 및 CI-00~06 기존 판정, D03-E/D04-E 보류, D06 후보 유지. 기존 비용 46.49/72.95초는 과거 정밀 실행의 규모이지 이번 절감 실측이 아님. 신규 분류 엔진/Job 생략/paths 변경/운영 소스 변경/신규 검증/추가 빌드/기존 검사 반복/완료 로그 재조회/수동 CI/Work 모드 없음.


### 273차 CI-D06 — RustSec 도구 반복 설치 및 신뢰 경계 감사 (2026-12-11)

기준 MAIN 2be3e9d11abf3ee4b2c454b9457e95b1b1a77c82, security-dependency-audit.yml blob 1b3724a7252667d947acb4c5f0942f38a80bbae5, packaging/security.rs blob 3c342c63557301d5361cabd45dd6ba7f2d331682. 기존 완료 로그 재조회/실행 없음.

현재 rust matrix는 ubuntu-latest, timeout25, fail-fast:false, crate=[egui-app, crates/bando-data-access, egui-app/packaging]. 각 독립 runner는 pinned checkout(persist-credentials:false), tracked lock 확인, Windows MSVC cargo fetch --locked, git diff lock 무변경, packager 전용 failure() 진단(격리 scratch, 실패를 성공으로 대체하지 않음), runner.temp에서 cargo install cargo-audit --version 0.22.2 --locked, cargo audit --version 및 cargo audit --file "$GITHUB_WORKSPACE/$CRATE_DIR/Cargo.lock"을 수행. 정상 경로 설치 3회, audit 3회; 설치 실패/감사 실패는 기존 Job 실패, matrix의 다른 독립 Job 진행 유지. 모든 main push/PR/dispatch, contents:read, 기존 concurrency/cancellation 보존. --locked는 배포된 crate의 잠금 의존성 사용을 요구하며 실행 파일의 독립 해시/서명 검증 자체는 아님. 기존 rust job은 전용 binary digest 또는 절대경로 검증을 하지 않고 cargo 설치/실행 경로 및 hosted runner를 신뢰함; 기존 정책을 완전한 바이너리 무결성 검증이라고 과장하지 않음.

기존 보유 비용: RustSec job148998788258 설치145초(2m25s), 301 compile lines. 세 matrix가 같은 비용이라고 가정한 총 runner-time435초(7m15s), 동일 설치 1회 대비 이론상 290초(4m50s) runner-time 중복; 단일 관측의 산술 환산이며 실제 세 Job 동시 실측/벽시계 감소 아님. 기존 cb1c12de의 egui139초/packager143초 설치 성공, DA/xlsx 취소. 이전 48526362561 RustSec 전체 Job177.002/162.315/155.763초(설치 전용 시간 아님), Python14.815초, xlsx579.058초. matrix 병렬이므로 단일 설치 producer의 선행 직렬화는 오히려 critical path 증가 가능. 신규 실측/절감 보장 없음.

신뢰 경계 대조: security/auditor 디렉터리에는 linux-requirements.lock/win32-requirements.lock 두 Python lock만 존재. run-locked-auditor.py는 격리 venv, --require-hashes/--force-reinstall 및 검사 자체를 수행하고 wheel cache도 고정 해시를 유지. security-auditor-lock.yml은 Python 후보 wheel bytes 검토일 뿐 RustSec 실행 파일 신뢰 원장이 아님. security-gitleaks.yml의 Go checksum DB/pinned 버전/격리 GOBIN/삭제 synthetic credential 실제 검증 역시 RustSec 바이너리 승인 증거 아님. 기존 추적표의 독립 RustSec binary digest/signature/trusted cache 부재 판정 유지.

| 후보 | 판정/이유 |
|---|---|
| cargo-audit 설치 bin/cache 복원 후 version 검사 | 불가: version 문자열은 인증 아님, cache key 또는 동일 artifact와 함께 저장된 hash도 독립 신뢰 근거 아님 |
| cargo install --locked을 그대로 두고 install target/build artifacts cache | 보류: 기존 compile artifact의 신뢰/변조 방지 미확립, locked source graph가 cached executable/object의 bytes를 인증하지 않음 |
| Cargo registry source/download cache | 보류: extracted sources 및 cache 신뢰가 다르고 301 compile lines 제거 근거 없음; download-only 이득 미실측 |
| upstream prebuilt binary/설치 Action | 불가: repo 내 고정 독립 digest/signature/출처 승인 및 locked source install 동등성 없음; 별도 supply-chain trust와 검증 추가 필요 |
| matrix 통합 및 설치 1회 후 lock3 감사 | 불가: 독립 runner/job 명칭/실패 격리와 exact-SHA required consumer 변경 |
| 신규 installer job 및 같은 run artifact fan-out | 보류: 신규 Job/전달 provenance/독립 해시 검증 및 실패 전파 계약 필요, 기존 독립 설치 책임 변경, 병렬 설치보다 wall-time 절감 미확정 |
| 기존 pinned locked 설치 3회 유지 | 채택: 현재 승인 범위에서 기존 신뢰/실패/검사 의무를 보존하는 최소 설계 |

최종 최소 설계: 구현 변경 0건. 기존 rust matrix의 세 pinned locked install과 각 committed lock audit 유지. 보안 도구 버전 변경, executable/cache restore, source/target cache 추가, 설치 profile/flags 변경, PATH 전환, 새 producer/artifact/검증/Job/Workflow, matrix 통합, 검사 경로 축소 금지. 현재 자료에서 신뢰 보존과 설치 감소를 동시에 확정할 수 없음. 미래 별도 승인이 있고 독립적으로 인증된 binary/source provenance 및 실행 무결성/동일 locked 설치 계약이 확보될 경우에만 기존 설치 변경 재심사 가능; 이번에 신뢰 원장이나 검증 업무를 신규 생성하지 않음.

배포 보호: packaging/security.rs:153~209는 clean exact checkout/5 tracked locks, 동일 repository/path/exact SHA의 최신 push 또는 workflow_dispatch 성공 및 완전한 API page, 동일 run_attempt/head_sha와 각 완료 성공 Job 정확히1개 확인. required history 및 rust (egui-app), rust (crates/bando-data-access), rust (egui-app/packaging), python, xlsx-resource 전부 유지. packaging/main.rs:121 exact source security CI, full OCR dependency audit 및 same_checkout 반복 유지. 보안 CI scope/cancellation/실패 진단, D01 Windows cache/harness 수정, Gitleaks/Python/independent OCR approval 불변. 이전 branch protection 전체 조회403 제한 유지.

| ID | 책임 | 상태 |
|---|---|---|
| CI-D06-A | 반복 설치 구조 및 기존 비용 조사 | DESIGN DONE |
| CI-D06-B | 신뢰 경계/실행 파일/독립 lock/배포 계약 대조 | DESIGN DONE |
| CI-D06-C | 안전한 설치 비용 감소 구현 | BLOCKED / 현 근거에서 안전한 변경 0 |
| CI-D06-D | 실제 절감 효과 판정 | NOT APPLICABLE / 미구현 |
| CI-D06-E | 현행 보안 정책 유지 설계 | DESIGN DONE / 변경 없음 |

D06은 설계 감사 완료, 성능 최적화 미적용(종결률/구현률에 포함 금지). CI-D01~05 승인 범위 PATCH/PARTIAL, D03-E/D04-E/D05-E 보류, CI-00~06 기존 판정 유지. 전체 일반3분/관련5분 목표 미입증. 다음은 신규 작업 생성이 아니라 기존 D01~05 정상 자동 CI 신규 완료 증거 회수만으로 판정. 설계 문서만 [skip ci]로 기록; 해당 SHA exact-SHA 보안 PASS 부재 시 기존 배포 게이트 차단. 기존 완료 로그 재조회/신규 검증/추가 빌드/수동 CI/Work 모드/운영 및 CI 설정 변경 없음.

### 273차 종결 심사 — 신규 완료 증거 (2026-12-11)

기준 MAIN 3e686527d24e9a9a5dea26ce513ba5b34ccfd251. 실제 구현 051def7a, d0f41198, 50064fc2, 7909eda6, 2be3e9d1 및 후속 54d66ab7/feef2fe6/0344de18/0dbb66a0/6be78c05/b4f9645f 기존 push 완료 메타데이터 확인. 구현별 성공/취소 Workflow: 051def7a 2/1, d0f41198 1/3, 50064fc2 2/2, 7909eda6 5/0, 2be3e9d1 6/0. 조회 당시 위 대상 전체 완료, 취소는 PASS 아님. 후속 소스 동일성: 7909eda6 및 2be3e9d1와 기준 MAIN의 security workflow 1b3724a7, compile 26513e8d, manual 13f770aa, packaging/security.rs 3c342c63 동일; 2be3e9d1의 scope fe3796bb도 기준 MAIN 동일. 다른 차수에서 기록한 성공은 해당 책임에 재사용, 신규 성능 원본 발췌만 별도 기록. 이전 성공 원본 로그의 반복 회수/실행 없음.

| SHA / run / job | 완료 및 기존 의무 | 신규 성능 원본 증거 |
|---|---|---|
| 7909eda6 / 48609594625 / 149377965012 compile | SUCCESS, category149377964149/design149377964835 SUCCESS, 퇴역149377967423 skipped. 기존 cargo check가 packager 앞에 실행, CMD help/rejection exit1 PASS, 기존 security/portable/DA/UI/강제 brand 등 Step 전부 success | exact cache hit705MB, Compiling crate 행7(정규식 v숫자 포함 행), job446.589s. 첫 check43.43s, job 첫 로그→check 완료81.564s. packager test4.74s/release11.33s, 앱 test137s. 전체 컴파일 시간 합계 미확정. 117 test result ok 행/합산357 pass(고유 함수 수 아님). |
| 7909eda6 / 48609594645 / 149381001770 manual | SUCCESS. 기존 두 개별 함수 각각 ok, 후속 modal 그룹 두 --skip, 전체 목록1회 및 archived 4개 ok, 기존 Step 전부 success | exact hit444MB, compile 행3, job319.512s, opt0/scope false/boundary false, 주요 test build139+48.38s, learning18/0/0 7.65s, 결과124행/합산515 pass |
| 7909eda6 / 48609594674 / 149377964579 security xlsx-resource | SUCCESS, 기존 271차 tracker의 5 Job 성공 및 개별 Step 보존 재사용 | exact hit654MB, compile 행6, job369.062s, 주요 test202+49.40s, packager release9.78s, 11 결과행/합산60 pass, metadata marker 실제 출력 |
| 2be3e9d1 / 48613688294 / 149392617482 security xlsx-resource | SUCCESS, 기존 Windows scanner/XLSX/DB/private/원본/OCR/packager/aggregate/error/backup Step 모두 success | exact hit654MB, compile 행6, job346.171s, 주요 test183+61s, packager release11.76s, 11 결과행/합산60 pass, metadata marker 실제 출력 |
| 2be3e9d1 / 48613688172 / 149392615984 XLSX | SUCCESS, 정상8개+정밀2개, 퇴역1 skipped. scope true related-or-unknown, boundary false(분류 스크립트 자체 변경) | exact hit444MB, compile 행4, job436.104s, 주요 test99+55.78+96s, 10 결과행/합산93 pass, benchmark57.85+47.18=105.03s |
| 2be3e9d1 / 48613688100 / 149392616672 manual | SUCCESS, D03 두 개별 검사 ok/후속 skip, archived 4개 ok/전체 list1회 | exact hit444MB, compile 행3, job393.490s, opt0/scope false/boundary false, 주요 test180+62s, learning18/0/0 9.73s, 124 결과행/합산515 pass |
| 2be3e9d1 / 48613688100 / 149392617193 recognition | SUCCESS, 362/0/3 ignored/5 filtered, scope false/boundary false, sender diagnostic skipped | exact hit33MB, compile 행2, job174.563s, compile111s, 일반 suite12.76s |
| 2be3e9d1 / 48613688128 / 149392616711 dispatcher | SUCCESS, 기존 standalone/integrated/20/recipient/institution/rules, 연구 skipped | exact hit64MB, compile 행103, job246.656s, 7 결과행/합산702 pass, 통합581 pass/3 ignored/50.95s |

로그 시간은 첫/마지막 timestamp 차이(대기 제외), Compiling 수는 지정 정규식에 일치하는 로그 행, Finished는 Cargo 준비 포함 경과(순수 CPU compile 아님), pass 합계는 결과행 합산(고유 검사 개수 아님). 원래 비교 기준 270차 c5f7548f cold compile575행/612.274s, Windows manual499.5s, XLSX284행/595.846s 및 이전 warm compile518.999s/159행, security 이전579.058s를 재사용. 다른 SHA/runner/cache 조건이므로 통제된 개선율 또는 D01~05 개별 인과효과로 해석 금지. warm compile446.589s, manual319.512/393.490s, security346.171s, XLSX436.104s: 개선 관측에도 일반180/관련300초 전체 목표 미달. recognition174.563s만 일반3분 Job 목표 충족, dispatcher246.656s는 일반3분 미달. 관련 opt1 전체 비교/무관 XLSX 혼합 경로 미확인. D01 최초 miss 원본 미회수, 최신 warm 2회 입증. D02 첫 check 순서와 81.564s 실증(과거 packager 선행162s는 별개 관측; 직접 단축량 아님). D03 승인 범위 개별2개 실행 및 후속 skip 실증, 보류7개 유지. D04 두 기존 Step success 및 변경된 전체 list 구조, manual4개 실제 PASS, 소스 기준 목록 호출 각4->1/합계6회 감소; 실제 전체 호출 수/분리 절감 시간은 미계측. D02/D03/D04의 승인 범위만 CLOSED, 전체 성능 목표 미충족은 별도 유지. D01/D05 PARTIAL. D06 기존 보안 유지 설계, 최적화 미적용.

exact-SHA 보안: 2be3e9d11abf3ee4b2c454b9457e95b1b1a77c82의 48613688260(history) 및 48613688294(dependency) 모두 same repo/path/event=push/attempt1/completed success. raw jobs page total1/5와 실제 개수 일치, 각 이름/head_sha/attempt1/completed success 일치: history149392619241 56s, python149392616970 18s, rust egui149392617642 190s, packager149392617665 159s, DA149392617833 147s, xlsx149392617482 348s. 필수 6/6 해당 SHA의 source_ci 조건 충족. 최신 MAIN 문서 SHA 및 다른 SHA로 자동 승계 금지, 실제 Full/Update 배포 승인 아님. 기존 D06 pinned lock install3 유지.

기존 실패 재수정 금지: 0344de18 과거 E0425 native_rules 공개 누락은 기존 272차 b77dc9f3 및 271차 원장에 기록된 0dbb66a0 수정/후속 compile 성공 승계, 6be78c05 레이아웃 실패는 기존 ADDR-08 c6c79b05/29b44e0f의 b4f9645f 수정과 후속 13/13 검사 책임 종결 재사용. 이전 실패 전체를 새 실패로 간주하지 않음. 7909eda6와 2be3e9d1 완료 자동 CI 실패0, 최적화의 확인된 잔여 결함0. 신규 운영/CI 수정 없음. 273차 전체는 PARTIAL: 승인범위 종결3/5, D01/D05 증거 부족, D06 보안 유지. CI-00~06 기존 판정 및 D03-E/D04-E/D05-E 보류 유지. 기존 완료 증거 외 신규 최적화/신규 검증/추가 빌드/수동 CI/Work 없음. 추적표만 [skip ci] 반영, 현재 문서 SHA exact-SHA 보안 PASS 부재 시 기존 배포 차단. 향후 기존 자동 CI의 D01 최초 miss(기존 완료 원본 중 미회수분만) 및 D05 무관 혼합 경로와 미확정 관련/일반 비용의 신규 완료 증거만 판정; 기존 성공 검사 재조회·재실행 금지.

### 273차 잔여 종결 심사 — D01 cold/warm 및 관련 opt1 증거 회수 (2026-12-11)

기준 MAIN ddcddbb36a7e12e4e8035720e29d024e85de7e11, f7c085eb 추적표 성공 원본 재사용. D02~04 CLOSED, D06 기존 보안 유지, D03-E/D04-E/D05-E 보류 및 기존 CI-00~06 판정 불변. D01 최초 미회수 cache 단계와 기존 미확보 cold 전체 실행, 관련 opt1만 원본 회수.

| SHA / run / job | 새로 확보한 증거 |
|---|---|
| 051def7a / 48537255289 / 149119902339 | 11:38:28.5257603Z No cache found, 첫 XLSX 검사 시작 후 11:38:38.0727951Z 취소. 최초 miss 확정, 전체 성공/compile 비용 없음 |
| 54d66ab7 / 48537444864 / 149120576908 | cache 단계 취소, hit/miss 판정 금지(메타데이터만) |
| feef2fe6 / 48537639117 / 149121277441 | 11:40:49.5500624Z No cache found, 11:44:35.4582037Z 첫 검사 취소. captured output이 없어 compile 비용/횟수 확정 불가 |
| b4f9645f / 48607553581 / 149370642404 | 전체 SUCCESS, 17:43:54.8184715Z No cache found, 17:52:08.8201141Z Saving cache. 첫/마지막 로그 567.049s, Compiling v숫자 행615, 주요 Cargo Finished 248+40.36+76+85s(합449.36s, 순수 CPU compile 아님), 11 결과행 합산60 pass/0 fail/0 ignored, 실제 metadata marker. 기존 XLSX 11+11, DB8, private4+4, 원본1, packager1, aggregate1, user_error5, legacy1, backup13 보존. 이전 ADDR-08 성공 메타데이터 재사용, 이번 성능 원본만 신규. |

보안 workflow blob1b3724a7252667d947acb4c5f0942f38a80bbae5 및 packaging/security.rs 3c342c63557301d5361cabd45dd6ba7f2d331682가 b4f9645f/cabc3036 및 이전 인정된 warm 후속과 동일. 기존 D04/D05 warm hit654MB/369.062s/346.171s/compile행6 및 전체 security PASS 재사용. cold 대비 최신 warm 관측 시간 감소 38.95%, 다른 SHA/runner로 통제된 인과 효과 아님. 최초 miss 자체 취소와 후속 cold 성공 구분; 최초 취소 로그에서 미출력된 Compiling 행은 실제 0건 아님. D01 승인된 cache/target 및 기존 검사 보존 책임 CLOSED, 성능 전체 목표 미달 별도 유지.

D05 이후 최신 비문서 커밋 cabc3036bbfedd0f29e25af4c0dc1269ab66f76a diff는 address tracker, manual_workspace.rs, native_order_change.rs, preview_store.rs, recognition/corrections.rs 5개. 기존 push workflow11개 완료 success, native-workbook-boundary 없음. 따라서 적격 workbook 무관 혼합 실행 증거 없음. scope fe3796bbbb49ba27c066a63a82bece61a8fcb434 및 manual workflow13f770aa92cf5e70bdd7280f909139b515b3619d 보존. D05 기존 related/full PASS는 재사용, 무관 혼합 경로 skip 미실증 PARTIAL 유지. 문서-only 후속 변경도 기존 workbook trigger와 일치하지 않음. 새 검사/합성 커밋 없음.

기존 미회수 관련 Windows opt1: cabc3036 / 48615656368 / 149399693346 SUCCESS, scope learning true (related-or-unknown), boundary false, Windows opt1, exact cache hit442MB, Compiling 행3, job1112.012s(18m32.012s, 대기 제외), 주요 Cargo Finished 537+213=750s(12m30s), 기존 learning19 pass/0 fail/0 ignored/1554 filtered, 203.21s. 기존 일반 opt0 319.512/393.490s, learning18/7.65/9.73s 재사용; 이전 warm opt1 137행/주요 compile801s(13m21s), job1108.246s 기록은 full20/다른 SHA, 직접 동일조건 개선율 산출 금지. 관련 opt1 검사 성공/정밀 분리 증거 확보했으나 5분 목표 미달, 일반3분 목표도 기존 Windows 측정에서 미달 유지. 같은 run recognition-core149399692479 SUCCESS, job metadata 128s(3분 이내), 원본 로그 회수 안 함; scope 세부 추정 금지. 관련 실행 원본은 ADDR-09 기술 종결을 대신하지 않음.

실제 신규 잔여 결함0. 기존 성공 로그 재조회/실행 없음(이미 기록된 상태 및 소스 동일성 근거 재사용); security workflow 별도 필터 조회 endpoint는 접근 불허되어 기존 허용 commit/run 조회로 필요한 증거 확보, 추가 조사 불필요. D01~04 승인 범위 CLOSED 4/5(80%), D05 PARTIAL, D06 보안 유지(최적화 미적용, 분모 제외). 일반3분/관련5분 전체 목표 미달. 추가 운영/CI 수정0, 신규 최적화/검증/빌드/수동 CI/Work 없음. 공식 추적표만 [skip ci] 기록; 기존 exact-SHA 보안 증거는 해당 SHA에만 적용, 최신 문서 SHA의 배포 승인 아님. 잔여 D05는 적격 기존 자동 완료 증거가 생길 때까지 추가 작업 없이 보류.


### 273차 D05 후속 자동 CI 회수 — 296827d4 (2026-12-11)

기준 MAIN 296827d4fd765333dc60a3104444deda0af1871f. 91f7f132 이후 문서-only 813af4b2/7162d361 및 비문서 296827d4의 변경 범위 확인. 296827d4 변경은 egui-app/src/settings_view.rs 1개뿐. 기존 native-workbook-boundary.yml blob f41522ca90a154dc83d5eb26565cf173e30c0913 push paths에 해당 없음, scope blob fe3796bbbb49ba27c066a63a82bece61a8fcb434 유지. 해당 SHA 기존 자동 CI 8개 중 완료 SUCCESS 5개(terminology48622863198, layout48622863157, history48622863360, projection48622863270, unused48622863677), in_progress 3개(interaction48622863547, compile48622863531, dependency48622863338), 확인 실패0. 위는 조회 시점의 메타데이터만이며 완료 로그 회수/재실행 없음. native-xlsx 실행 없음: D05의 무관 혼합 변경에서 정상8개 유지 및 정밀2개 제외를 입증하지 못함. 기존 related/full 성공 재사용, D05 PARTIAL, D01~04 CLOSED 4/5(80%), D06 기존 유지, 전체 3/5분 목표 기존 미달 판정 유지. 실제 잔여 결함 확인0, 운영/CI 설정 변경0, 신규 최적화/검증/추가 빌드/수동 CI/Work 없음. 적격 기존 자동 완료 증거 없으므로 추가 작업 없이 보류. 추적표만 [skip ci] 갱신, 진행 중 CI 및 해당 SHA의 exact-SHA 보안 의무 불변; 새 문서 SHA로 PASS 승계 금지.


### 273차 D05 후속 자동 CI 재회수 — 296827d4 완료 및 276차 관련 XLSX (2026-12-11)

기준 MAIN b5912b344dbe63f1ef6781c6add2fdcbecfb5a3e. 이전 7616cc97 기록의 미완료 3개만 신규 완료 확인: 296827d4 interaction48622863547 SUCCESS(20m31s run elapsed, recognition149425606246/manual149425606818 성공), compile48622863531 SUCCESS(6m29s run elapsed, category149425601725/design149425602125/compile149425602200 성공, retired149425605776 skipped), dependency48622863338 SUCCESS(5m47s run elapsed, python149425600435/DA149425600470/egui149425600518/packager149425600621/xlsx149425600651 성공). 기존 성공5개 재사용하여 해당 소스 SHA의 자동 workflow8/8 성공. 시간은 run 시작~updated_at 메타데이터로 이전 Job 로그 경과와 직접 비교 금지. exact-SHA 보안 workflow 성공 메타데이터는 해당 SHA 한정, 전체 배포 승인/최신 MAIN 승계 아님. 기존 성공 로그 재조회 없음.

신규 85337935 계좌 이관 소스7개(DA lib/settings_commands/storage, egui gateway/main/settings_store/settings_view), b5912b34 소스7개(DA lib/settings_commands, egui settings_store/settings_view, output/automatic_full, rules/settings_accounts/workflow)는 공유 DB 및 업무 변경이므로 D05의 무관 혼합 경로가 아님. 양쪽 scope blob fe3796bbbb49ba27c066a63a82bece61a8fcb434 동일. 85337935 workflow13개 중 success11/failure1/in_progress1. 신규 완료 XLSX48625454989/job149434822762 SUCCESS: scope true related-or-unknown, boundary false, exact cache hit444MB, 정상8 Step 및 정밀2 Step 성공, 퇴역1 skipped, benchmark51.42+20.32=71.74s, job 로그418.429s(6m58s, 대기 제외), 관련5분 미달. D05의 관련 실행 보호 추가 증거이며 무관 skip 증거 아님. 85337935 layout48625454985/job149434819109 failure 원본: settings_view.rs:605/1047/1048/1109/1134 shared fixed viewport/layout 위반 및 966 raw tooltip/1045 raw width write. 276차 계좌 이관 화면의 별도 소스 결함이며 273차 CI 분류·검사 계약 결함 아님. 해당 업무 담당에 남기고 검사 무력화 및 운영 소스 수정 없음. b5912b34 후속 workflow12개는 조회 시점 success1/in_progress10/pending1, XLSX48627807311 및 layout48627807151 진행 중; 결과 확정 금지. 이전 실패가 후속에서 해소됐다고 선언하지 않음.

D01~04 CLOSED 4/5(80%), D05 PARTIAL, D06 보안 유지. 신규 적격 무관 혼합 경로0, 273차 확인된 신규 잔여 결함0, 일반3분/관련5분 전체 목표 미달 유지. 기존 성공 재실행/신규 최적화/검증/빌드/수동 CI/Work 없음. 추적표만 [skip ci] 갱신. 진행 중 증거와 D05 적격 기존 완료 증거는 보류, 다른 차수 실패의 중복 수정 금지.


### 273차 MC-01 — manual-classification 컴파일 소유권 설계 감사 (2026-12-11)

기준 MAIN db0eb8a9c216ca714714d63e0396e61ac2f33c7f. 262차 warning 수정 47575d47(00:11:45Z), 8cdb846c(00:17:48Z), 5ae73952(00:25:00Z), 실제 production 통합 28e52d873acb384599ab8405d3bb09b7f92e0b87(00:44:14Z)와 직접 parent 0a0cdf8ec487c81b9c3ced4dd96924877043b2f2 비교. 전후 gateway.rs 6e4f4087→becf8bdc, DA lib.rs parent a0d19bbd. 통합 commit 15개 파일에서 기존 native_rules/native_recognition façade와 필요한 공개 범위 추가, gateway의 recognition/rules path에 cfg(test), production에는 cfg(not(test)) 공유 compiled crate alias를 연결. output/title_clients 직접 path는 이번 통합 대상 아님. 통합 이전에도 DA lib.rs가 rules/recognition 원본 path를 포함하고 egui gateway가 동일 파일을 무조건 직접 포함. 통합 이전 manual workflow a5ea30b5에도 egui pattern_learning과 DA document_review/history/order_edit/backup/archive/CAS/freight/VAT/undo 독립 cargo test 존재. 따라서 기존 테스트 직접 포함 및 독립 DA test compilation은 통합이 신설한 것이 아님. 운영 egui의 두 엔진 중복 포함은 오히려 제거, 테스트 소유권은 기존 test-only instrumentation 보존을 위해 의도 유지. 당시 Warning 수치(40/76→0)의 정확한 원본 로그는 이번 범위에서 재회수하지 않았고 최신 모든 대상 Error/Warning 0을 새로 입증했다고 주장하지 않음.

현재 gateway 4f262eff:18~45 production alias와 test direct path 유지, output/title clients path46~49 별도. DA lib f53fc687: rules/recognition 직접 path 및 native facade. cargo test egui --bin은 egui cfg(test) 전체 main 모듈, 자체 recognition/rules + 일반 DA dependency(운영 lib) 링크. DA cargo test --lib는 DA cfg(test) 별도 harness, 동일 원본 recognition/rules와 DA private/storage/transaction tests 포함. 따라서 세 compilation unit의 공통 코드 중첩 가능성 구조상 확정; Cargo 최적화/링커 제거 및 실제 중복 코드 생성량 미계측. --bin filter는 실행 필터일 뿐 전체 test target의 컴파일 제외 아님. 공통 target 디렉터리는 cfg(test)/crate identity/feature/profile의 다른 artifact를 단일 바이너리로 만들지 않음. 이전 270차 single-root/cache 적용 유지. 현재 main.rs 29624ca4는 UI/업무 모듈 직접 연결. build.rs c74d7f71:4~35 HEAD/ref/GITHUB_SHA/Windows icon build provenance로 새 SHA에서 egui 자체 재컴파일 가능; SHA 고정/빌드 식별자 은폐 금지.

실제 test-only 계약: recognition/mod.rs dd60a511:19~20/288~300/1577~1620 및 다수 cfg(test), rules/mod.rs4498e954의 test modules; learning_profile.rs d4df773c:574~575 requested_observation_proof_for_test,1529~1542 thread-local approval replay counts와1643/1691 기록 지점. preview_store.rs7e058da0:3407/3491/3521/3557~3990 실제 내부 helper/정답 증명/계측 assertion; 4061~4070,5629~ current_exe 자식 프로세스 및 BANDO_TEST_NATIVE_WORKER_ROOT/LOCALAPPDATA/BANDO_EGUI_BUSINESS_DB 격리, actual gateway worker 호출(1474~1475), 62 orders/2 contexts/소비 원장 보호. 단순 cfg(test) 제거, production alias 강제, test helper 공개화/feature 추가, test function 이동/삭제, 새 harness에서 동일 코드 직접 포함은 현재 최소 개선 아님. 테스트 함수 이름/모듈 경로/선택 조건/발견 및 실패 계약과 실제 worker 실행을 깨뜨릴 수 있음. 운영 단일 소유권 및 기존 cfg(test) 차이를 보호. scripts/check-egui-unused.py 기존 --force-warn lint 및 production cargo check --bin, --tests 각각 유지, 경고 숨김 금지. Tauri/standalone parity/security 독립 harness 별도 책임 유지.

실제 원인 분리: 별개 후속 CI commit 03ed0208a27fcee2039bb41857dcbcc52b4153b0에서 Linux/Windows 전체 CARGO_PROFILE_TEST_OPT_LEVEL=1 및 debug_assertions/overflow=true를 도입, cache key test-opt1. 당시 262차 통합에서는 CI profile 변경 없음. c5f7548f의 일반 opt0/관련 opt1 및 single-root 개선은 후속 별개. 현재 manual workflow13f770aa:384~414 job-wide profile, pattern_learning 470/474/476의 full20/related19/general18, DA test 491/498~502/579~592/722~740도 같은 profile. 기존 실제 296827d4/48622863547/job149425606818 로그 재사용: settings_view.rs 계좌 삭제 UI+참조 판정 단독 수정, scope learning true/related-or-unknown, boundary false, opt1/cache exact442MB. Compiling bando-hub-egui1 및 DA2행, 주요 Cargo Finished617+243=860s(70.3% of 1222.834s job), learning19/0/0 215.53s(17.6%), 기타147.304s. 617초는 egui test+DA dependency 포함 단계,243초 DA 자체 test 단계; rustc 단독 CPU/공통 엔진 코드별 비용 아님. 기존 cabc3036 관련 opt1 1112.012s/750s/203.21s 및 일반 opt0 319.512/393.490s 재사용. 통합 이전 동일 조건 시간 근거 없음, 262차 통합이 slowdown을 초래했다는 인과 판정 불가. 후속 opt1 및 넓은 scope가 직접 관측된 비용 요인. settings_view.rs는 UI뿐 아니라 계좌 참조/삭제 판단 포함하므로 파일 전체를 학습 무관 whitelist에 넣지 않음.

최소 개선 설계 MC-01-C(승인 전 미구현): 운영 소스/manifest/엔진/테스트 직접 포함 구조/전체 opt1 선택을 건드리지 않고 기존 manual-classification Windows job의 test 디버그 정보 수준만 검토 적용. 일반 main push AND 기존 boundary_full=false일 때 기존 profile selector에서 CARGO_PROFILE_TEST_DEBUG=1(제한된 디버그 정보) 설정, 다른 PR/명시/stage/release/불명확 boundary는 현재 debug 기본 유지. 적용 시 해당 debug1 경로의 cache key에 명시 debug1 버전 구분을 붙여 기존 opt0/opt1/full cache 오염 방지, 기존 cache action/target/workspace 경로 유지. CARGO_PROFILE_TEST_DEBUG_ASSERTIONS=true, OVERFLOW_CHECKS=true, opt0/opt1 선택, 모든 test filters/count/discovery/exit/process/fixtures, worker current_exe, exact-SHA security, warning gate, production release/debug/profile 불변. Cargo debug=1의 효과는 디버그 정보량/링크 비용 감소 가능성으로만 판정, 실제 비용 분리 측정 없음. stack/local variable 디버그 정보 일부 축소가 trade-off; 전체 오류 위치/테스트 성공 및 실제 기존 출력 확인은 정상 자동 CI에만 의존. 적용 전 현재 workflow/selector와 기존 debug metadata 소비의 소스 대조, 실제 필요하면 기존 계약 보존 불가로 보류. 새로운 빌드/검증/benchmark/cache warming 금지. 기존 정상 자동 CI의 최초 miss와 후속 hit, compiler/test counts, actual execution 시간/오류/경고를 그대로 회수하여 판정. 전체3/5분 목표 보장 없음(관련 학습 자체215.53s). 기존 full debug profile 경계는 유지.

후속 후보 MC-01-D: DA만 opt0 등 profile 분리하면 egui가 이미 빌드한 opt1 DA dependency와 별도 fingerprint/cache graph가 생겨 실제 전체 비용 악화 가능, 현재 DA 243s 중 코드별 비용 미측정. 별도 Job/바이너리/feature, 내부 test module 이관, 운영 엔진 분리, build provenance 변경, settings_view 전체 예외, worker data/횟수/계측 축소 모두 보류. 추후 승인된 기존 자동 CI 근거로만 판단; 현재 신설하지 않음.

| 책임 | 상태 |
|---|---|
| MC-01-A 262차 전후 운영 소유권 및 기존 CI 대조 | DESIGN DONE |
| MC-01-B 실제 test-only 중첩 및 opt1 비용/격리 계약 조사 | DESIGN DONE |
| MC-01-C 기존 Windows test debug 정보 최소 개선 | CLOSED (승인 구현 범위 한정) / debug1 적용 및 기존 일반·관련 cold/warm 실행 증거 확보; 전체 시간·Warning0·full/PR/dispatch 및 보안 조건은 E와 기존 상위 업무 유지 |
| MC-01-D 테스트 소유권/DA profile 분리 | CLOSED / 승인된 DA 독립 호출 opt0 적용·정적 재감사·적격 혼합 실행 PASS, DA177s→40.06s 관측; 소유권 변경은 미시행·범위 외 |
| MC-01-E 기존 자동 CI 실측 | PARTIAL / 기존 일반 warm211.28s 및 관련 혼합570.36/793.34/824.26s PASS; 281차 MAIN 전체20 cold927.891s/warm673.482s PASS(DAopt0/debug1), 이전 full warm993.368s 대비32.2% 관측 감소; 283차 9680d5c6 인식364/0 및 학습20/0, 89.80s, 최적화5개 제한 CLOSED(본 문서 최신 283차 절); 개별 시간/전체 통합 PASS, Warning0, 3/5분 목표 및 별도 PR/dispatch 미확정 |

기존 273차 D01~04 CLOSED 4/5(80%), D05 PARTIAL, D06 기존 유지, CI-00~06 기존 상태 별도 유지. MC-01 신규 설계는 기존 종결률과 합산 금지. 승인 전 운영/CI 설정 구현0, 신규 엔진/검증/추가 빌드/수동 CI/기존 검사 반복/Work 없음. 공식 추적표만 [skip ci] 갱신, 해당 SHA exact-SHA 보안 PASS 부재 시 기존 배포 차단.

### 273차 MC-01-C — 승인된 Windows test 디버그 정보 최소 개선 (2026-12-11)

기준 MAIN 6c6df9d812ee7fdcc35b85fc8869265c371569e2, 기존 manual workflow 13f770aa92cf5e70bdd7280f909139b515b3619d. 기존 Windows Select existing Windows test profile Step에 boundary_full 출력을 전달, GITHUB_EVENT_NAME=push AND GITHUB_REF_NAME=main AND BOUNDARY_FULL=false에서만 CARGO_PROFILE_TEST_DEBUG=1을 GITHUB_ENV에 설정. 기존 LEARNING_FULL/level0·1 선택 및 출력 보존, 별도 profile/Job/Step 신설 없음. 해당 경로에만 TEST_DEBUG_CACHE_SUFFIX=-debug1, 기존 key 뒤에 suffix 추가(일반 test-opt0-single-root-v2-debug1 / 관련 test-opt1-single-root-v2-debug1). 조건 불충족 및 누락/unknown boundary에서는 debug env를 설정하지 않고 suffix 빈 문자열, 기존 key 및 profile 유지. 기존 scope script, cache action/workspaces/target, Linux recognition, debug assertions=true/overflow=true, PR/dispatch/stage/release/unknown full 경계, 모든 기존 cargo 명령 및 테스트/발견/실패/순서/fixture/worker current_exe, 운영 engine ownership, warning gate, exact-SHA security 계약 불변. 기존 selector/key 변경만 역변환 시 원문 전체와 일치. 기존 profile/manifest 및 분류 원문 대조, 저장소의 PDB/Backtrace::/CARGO_PROFILE_TEST_DEBUG/debuginfo 검색 결과 없음(검색의 완전성 보장 아님); 기존 검사에서 별도 PDB 소비 요구 확인되지 않음. 제한된 디버그 정보는 상세 변수/타입 등 디버깅 정보 일부 축소 가능; 실제 진단 및 성능 결과 미확인. 새 key 초기 miss 가능, 이후 warm 결과와 구분; 기존 full cache와 키를 분리하되 cache action의 fallback 재사용 가능성은 기존 정책 유지, Cargo fingerprint에 따른 artifact 재컴파일 필요. 기존 617+243s 및 215.53s/1222.834s 기준 재사용. 성능 절감량·3/5분 목표·최신 Error/Warning0 실증 선언 없음.

두 파일만 단일 정상 커밋에 반영하여 기존 자동 CI만 발동. MC-01-C PATCH, MC-01-E PARTIAL, MC-01-D 보류. D01~04 CLOSED, D05 PARTIAL, D06 기존 유지 및 기존 4/5(80%) 종결률 별도 유지. 운영/manifest/engine/test ownership 변경0, 신규 검증/추가 빌드/기존 검사 반복/기존 완료 로그 재조회/수동 CI/Work 없음. 이후 기존 자동 CI의 새로운 debug1 cold/warm, 기존 검사 및 오류/경고, 일반/관련 비용 증거만 회수.


### 273차 MC-01-E — 최초 debug1 자동 CI 결과 회수 (2026-12-11)

기준 MAIN b75b3dee9e9fa7a2b931da76f870a3e8ad034e3c. 구현 3c578935bc905a830f1df0221388f1fad0e83fa0 및 5116be667233b51abf9cc28b6887abeb066eebcc, b75b3dee의 manual workflow blob 832785024c68f3fdd515536b3f90f8b5fa9f53a6 동일. 기존 1222.834s/617+243s/215.53s 및 일반 opt0 cold499.5/warm319.512/393.490s 원장 재사용.

- 3c578935 기존 interaction48632242536 완료 SUCCESS, recognition149461185119 및 manual149461185457 SUCCESS. Windows 원본: learning false only-known-unrelated-paths, boundary false, opt0, 실제 Windows test debug information:1 및 후속 CARGO_PROFILE_TEST_DEBUG:1. 19:50:40.7541612Z No cache found. 새 debug1 최초 cold 실행, job 로그301.036s(대기 제외), Compiling v숫자 행283, 주요 Cargo Finished156+38.67=194.67s, learning18/0/0 5.27s, 결과124행/합산515 pass(고유 함수 수 아님). 모든 기존 Step 완료 성공, 기존 selector/fixture/Worker 보호 계약 소스 유지; 이 일반 실행은 기존 정책상 실제 무거운 Worker 및 1030-order scale 테스트 제외, 관련19/전체20 실제 통과로 확대 금지. 컴파일 Error0(해당 Windows Job), Rust test warning25(egui test cargo summary). 반복 warning 출력은 독립 개수 합산 금지. 기존 full/warm 증거와 서로 다른 SHA/runner/프로필이므로 debug1 단독 인과 절감률 미확정. 일반3분 목표 121.036s 초과. 관련 opt1 617/243/215.53s 기준과 직접 개선율 산출 금지.
- 같은 SHA dependency48632242784 FAILURE, Rust3/Python 성공, xlsx-resource149458985372 실패. 원본 E0433 automatic_full.rs:59 rules::settings_accounts::legacy_account_id, production rules façade에서 settings_accounts 미공개. 기존 default-profile 독립 security job에서 동일 egui test warning25 출력, debug1 변경 자체의 warning 원인으로 판정하지 않음. 이 실패 때문에 해당 SHA exact-SHA 보안 요구 미충족. 기존 Git history 성공과 합쳐 PASS 선언 금지.
- 5116be66: interaction48633047193 CANCELLED, 관련 debug1 완료 증거 아님. layout48633047283/XLSX48633047293/cell48633047431 실패 메타데이터, 276차 변경의 별도 책임; 이번 scope의 원본 전수 회수/수정 없음.
- b75b3dee: interaction48633162759 recognition149464758245/manual149464757660 in_progress, 신규 완료 관련 debug1 warm 증거 없음. compile48633162664/job149462318063 FAILURE 원본에서도 동일 E0433, package candidate39 PASS 및 expected CMD exit1 PASS는 전체 compile 성공 아님. dependency48633162538/job149462450770 동일 첫 XLSX regression 실패 및 egui test warning25; Rust3/Python 성공. unused48633162755 Linux/Windows failure 메타데이터, layout48633162836 failure 메타데이터; 실제 다른 업무의 실패를 MC profile 결함으로 오인 금지. 후속 업무 source b5912b34의 계좌 선택 연결 이후 automatic_full.rs:59가 기존 rules::settings_accounts::legacy_account_id를 호출하고 DA lib.rs68ac66ea native_rules에는 해당 namespace 없음, settings_accounts.rs455be350:113 기존 public 함수 존재, gateway production alias/test direct path 차이 확인. 이는 262차 facade 계약의 실제 소비 연결 누락이며 debug1 이전 계좌 범용화 소스 변경에서 발생. 276차 담당 범위와 중복 수정 방지 위해 운영 소스 수정하지 않음; 기존 함수/단일 소유권 재사용한 최소 공개 연결로 해당 담당에서 해결 필요. Warning25도 독립 원인 대조 및 기존 warning gate 담당에서 처리해야 하며 이번 승인된 profile 범위에서 경고 은폐/테스트 구조 변경 금지. 실패 원본의 E0433 정확한 위치 확인을 위해 149458985372/149462318063 로그 각각 1회 추가 발췌 조회(기존 성공 로그 반복 아님). 다른 실패의 세부 원인은 미회수.

MC-01-C PATCH 유지, E PARTIAL: 일반 debug1 cold PASS 확보, 일반/관련 warm/관련 opt1 및 정식 full 경계 실측 미확인, Error/Warning0 전체 미충족. 273차 profile 자체 확인된 신규 결함0, 별도 운영 컴파일 결함 E0433 1종 및 test warning25 실제 존재, exact-SHA 배포 차단 유지. D01~04 CLOSED(4/5,80%), D05 PARTIAL, D06 기존 유지, MC-01-D 보류 유지. 기존 검사 반복/신규 최적화/검증/추가 빌드/수동 CI/Work 없음. 추적표만 [skip ci] 갱신. 다음은 기존 완료되지 않은 interaction의 신규 완료 증거와 실제 후속 수정이 보존된 적격 debug1 자동 CI만 회수; 이미 성공한 원본 재조회 금지. 다른 차수 소스 수정 없이 보류.


### 273차 MC-01-E — 관련 opt1 debug1 cold/warm 증거 회수 (2026-12-11)

기준 MAIN 31b93cdf00b8352e11db0945d62f1835029c7582. 기존 32d58baa 일반 opt0 debug1 cold301.036s/18 PASS/egui test warning25 증거 재사용. b75b3dee/42c49877/06559eef/31b93cdf manual workflow832785024c68f3fdd515536b3f90f8b5fa9f53a6 동일. 32d58baa 이후 문서/주소 일정 skip CI 변경은 관련 실행 증거 아님.

| 신규 완료 SHA / run / job | 기존 검사 및 실제 비용 |
|---|---|
| b75b3dee / 48633162759 / 149464757660 | SUCCESS, recognition149464758245 SUCCESS. learning true related-or-unknown/boundary false/opt1/debug1, No cache found 19:55:47.1017919Z, Saving cache 20:13:40.5796068Z. Job 로그1105.287s, Compiling v숫자 행283, Cargo Finished599+183=782s, learning19/0/0 194.12s, 결과125행 합산517 pass, egui test25 및 DA lib test6 warnings. |
| 42c49877 / 48635617830 / 149477720908 | SUCCESS, recognition149477721465 SUCCESS. learning true related-or-unknown/boundary false/opt1/debug1, exact cache hit346MB, key v0-rust-test-opt1-single-root-v2-debug1-manual-classification-Windows_NT-x64-50152353-85961968, full match true. Job 로그626.323s, Compiling 행3, Cargo Finished277+123=400s, learning19/0/0 128.34s, 결과125행 합산517 pass, egui test25 및 DA lib test6 warnings. |

두 관련 실행 모두 actual native-worker-start orders=62 contexts=2 prior_general_consumed=20, native-worker-finished pending=0 general_prior=20 general_new=0 preserved_diagnostic=true client_reserved=0 matched=62 revision=2 approval=false, requested_type_learning_uses_native_assignment_and_audit 성공. 기존 자식 프로세스/fixture/실제 worker 및 관련19개 검사 보호 증거. 실제 1030-order scale 포함 전체20 및 PR/명시 full boundary 실측 없음; 정책 소스 불변. Error0 해당 두 Job, warning25+6 별도 컴파일 target summary(고유 원인31개라고 단정 금지). 시간은 로그 첫/마지막 timestamp, 대기 제외, Cargo Finished는 준비 포함 단계 경과.

기존 관련 opt1 debug 기본 warm 1222.834s/617+243=860s/215.53s와 비교: 신규 관련 cold1105.287s/782s/194.12s; warm626.323s/400s/128.34s. 최신 warm 관측 감소 전체596.511s(48.78%), 주요 단계460s(53.49%), 학습87.19s(40.45%). debug1 cold→warm478.964s(43.33%) 감소. 이전 warm442MB→346MB 관측 약96MB 감소. 서로 다른 SHA/runner/source/cache/작업량이므로 debug1 자체 인과 효과 또는 학습 알고리즘 개선으로 단정 금지. 관련5분 목표326.323s 초과; 일반3분 목표 기존301.036s로 미달, 일반 debug1 warm 미확인.

별도 오류: 06559eef compile48638345715/job149480759749 원본 E0433 automatic_full.rs:59 동일, packager39 성공은 전체 compile 성공 아님. unused48638345769/job149480760018 원본 production --bin 0 unused-code diagnostics but cargo exit101 E0433, --tests 0 unused-code diagnostics exit0; 기존 force-warn 검사 한정 집계이며 실제 test warning25/6과 동일 범위 아님. 최신31b93cdf의 DA lib68ac66ea, automatic_full74d1fb0d, gateway4f262eff 원문 동일, native_rules 공개 연결 누락 여전히 존재. 42c49877/06559eef dependency·compile·layout·unused 실패 메타데이터, 해당 SHA exact-SHA 보안 미충족, 다른 차수 운영 결함으로 수정하지 않음. Warning도 기존 담당에서 원인별 해결 필요, 은폐 금지. 06559eef interaction48638345599 manual149485056099 in_progress, recognition149485056953 success(메타데이터만); 31b93cdf interaction48639980377 pending, compile48639980352/dependency48639980276/unused48639980425 in_progress. 미완료 PASS 추정 금지.

MC-01-C PATCH 유지, E PARTIAL: 일반 cold/관련 cold·warm/실제 Worker 실행 증거 확보. 일반 warm, 기존 full 경계 및 Error/Warning0 미충족, 성능 3/5분 목표 미달. MC profile 자체 실제 신규 결함0. D01~04 CLOSED 4/5(80%), D05 PARTIAL, D06 기존 유지, MC-01-D 보류 유지. 추가 운영/CI 수정0, 기존 성공 로그 재조회/검사 반복0, 신규 최적화/검증/추가 빌드/수동 CI/Work 없음. 공식 추적표만 [skip ci] 갱신. 기존 성공 증거 재사용, 미완료 관련 후속 및 실제 오류·경고 해결의 신규 완료 증거만 회수. 다른 차수 중복 수정 금지.


### 273차 CT-01 — CI 실행 주기 및 검사 책임 감사 (2026-12-11)

기준 MAIN 51f5089d7ca5df344c0512ee0d335817367dab46/tree336f596ce470c0a95785e334db410316a8742794. 실제 .github/workflows 36개 원문 on/path/jobs/step/조건/concurrency 확인. 자동 push 21개, schedule 2개(holiday는 push와 중복), 자동 이벤트 보유 22개, 나머지14개는 명시적 workflow_dispatch/call 중심. 아래 분류는 책임 및 권장 시점이며 현재 trigger/검사 변경 아님. 자동 실행은 개별 git commit이 아니라 해당 push/ref 및 diff 조건 기준. docs-only [skip ci] 기존 정책, 배포 SHA 승계 없음.

| 기존 workflow (모두 .github/workflows/*.yml) | 현재 실행 | 실제 책임/권장 최소 주기 |
|---|---|---|
| security-gitleaks | MAIN push/PR/dispatch, 경로 제한 없음 | history 전수 secret scan, 매 MAIN push 및 exact 배포 필수 |
| security-dependency-audit | MAIN push/PR/dispatch, 경로 제한 없음 | RustSec3+Python+Windows xlsx-resource, exact 배포 5 Job 필수; 현재 매 push 유지 |
| ui-terminology | MAIN push(docs 제외)/PR/dispatch | 용어 gate, 현재 유지 |
| egui-unused-code | 관련 push/PR/dispatch, Linux/Windows | force-warn production+test check, 관련 변경마다 유지 |
| egui-state-layout | egui src/검사 script 관련 push/PR | 공통 UI·배치 정적 gate, 관련 변경마다 유지 |
| egui-compile-gate | 광범위 Rust/egui/DA/packager 관련 push/PR/dispatch | cargo check 선행 + category/design/packager CMD/security/UI/DA/brand 필수 회귀, 관련 변경마다 유지; 무조건 check-only 전환 금지 |
| egui-manual-classification-check | 광범위 앱/공통 engine/fixture/config 관련 push/PR/dispatch | Linux recognition + Windows 전체 업무, 기존 일반18/관련19/전체20 및 debug1, 관련 변경마다 정상 검사 유지; 기존 연구/scale만 정식 경계 |
| cell-navigation-contract | 지정 UI 파일 push/PR/dispatch | egui 실제 키/셀 이동 테스트, 관련 변경 유지 |
| client-name-migration-safety | 지정 DB/client path push/PR/dispatch | SQLite 백업/alias/immutable/workbook/CAS/tag, 관련 변경 유지; push/PR path 차이 보존 |
| freight-sqlite-verify | 지정 shipping/gateway/DA push/PR/dispatch | 기존 운임/권한/transaction/실제 fixture/bridge 검사, 관련 변경 유지; cancel-in-progress false |
| migration-output | 공통 engine/DA/fixture/config push/PR/dispatch | 독립 출력/dispatcher/reception20/recipient/institution/rules 및 조건부 연구, 관련 정상 유지 |
| native-workbook-boundary | workbook/DA/gateway/output/config push/PR/dispatch | 정상8, 관련/full 정밀2, 퇴역1 disabled, 관련 변경 유지; D05 기존 분류 유지 |
| verify-tauri | Tauri/DA/reception 관련 push/PR/dispatch | standalone receipt, native backup, Windows 실제 SQLite, 관련 변경 유지; I09 retired benchmark 미부활 |
| workflow-performance | 공통 engine/앱/DA 관련 MAIN push/dispatch, 4 pure UI 제외 | Linux release synthetic_full_vs_scoped_workflow_projection + reception_edit_cache/automatic_preview_cache/freight_issue correctness, 단순 benchmark 아님; 유지 |
| recommendation-performance | 자체 workflow 변경 push/dispatch | 독립 release 추천 benchmark, 기존 연구/업무 종결 필요 시 |
| image-lifecycle-performance | dispatch | 실제 이미지 scan/receipt/move 측정, 기존 연구/업무 종결 필요 시 |
| recommendation-sqlite-performance | dispatch | SQLite fresh-process 측정, 기존 연구/업무 종결 필요 시 |
| recognition-cumulative-scale-benchmark | dispatch | pinned paired release scale/accuracy |
| recognition-merge-path-audit | dispatch | 원문 candidate 생성/선택 trace |
| recognition-optimization-benchmark | dispatch | pre/post release paired full output/accuracy |
| recognition-s01-audit | dispatch | 독립 원문 match span 대조 |
| recognition-scale-benchmark | dispatch | 4 scale forward/reverse release |
| recognition-scale-diagnostics | dispatch | 4 scale counters |
| recognition-scale-paired-benchmark | dispatch | paired scale full response |
| egui-targeted-check | dispatch | 실제 UI geometry/native DA 2 Job, 기존 승인된 업무 완료/정식 경계 |
| ui-visual-evidence | dispatch | version-bound 독립 사람 UI review, 기존 검수 경계 |
| egui-portable-acceptance | call/dispatch | independently approved OCR, actual Full/Update ZIP, isolated EXE/CMD/DB/network, 정식 승인/배포 |
| ocr-approval-transfer | reviewed-input request push/call/dispatch | 독립 검토 입력 assemble/register, 요청/승인 전용 |
| ocr-candidate-network | 지정 acquisition/lock/script push/dispatch | 미승인 공식 후보 수집/bytes 검증, 승인 아님 |
| ocr-reviewed-portable-comparison | reviewed-runtime request/portable workflow push | review/register/exact-security-ci/acceptance, 독립 승인 전용 |
| ocr-runtime-bytecode-review | 지정 request/workflow/script push/dispatch | pinned compiler, approved ZIP bytecode 비교(실행 금지), 승인 경계 |
| ocr-runtime-review-export | request/workflow push/dispatch | 미승인 원본 ZIP 무변경 분할, 승인 경계 |
| security-auditor-lock | dispatch | candidate wheel resolution, 기존 보안 승인 전용 |
| security-ocr-lock | dispatch | candidate CPython OCR wheel resolve/audit, 기존 승인 전용 |
| juso-address-data | schedule/dispatch | 공식 주소 수집·manifest 마지막 배포, 별도 운영 일정 |
| kasi-holidays | schedule/지정 workflow/script push/dispatch | 공식 공휴일 갱신, 별도 운영 일정 |

실행 주기/소유권 대조: compile workflow26513e8d:136~137 cargo check, packager list/test/CMD 139~150, security/portable_ocr/UI/DA regression 및 mandatory shared/brand guards279/400. 기존 check 비용43.43s, 첫 결과81.564s, 전체446.589s, 앱 test137s, packager test4.74s/release11.33s(7909eda6/149377965012). unused workflow cb681a0a Linux/Windows 각각 scripts/check-egui-unused.py 39~46,83~84의 force-warn cargo check --bin 및 --tests: plain check와 컴파일 대상 일부 중복이나 lint flags/platform/별도 diagnostics/failure ownership 상이; check --tests는 테스트 실행 또는 link/codegen 보장 아님. lint gate의 0은 egui/src primary span 지정6개 lint만이며 공유 engine/DA warning0 전체 아님. 동일 check를 하나로 간주하거나 Warning 은폐 금지. 기존 MC-01-E에서 관련 warm debug1 626.323s/277+123=400s/learning128.34s, 일반 cold301.036s, 보안 xlsx-resource346.171s, XLSX436.104s, dispatcher246.656s 및 기존 Linux recognition174.563s 등 재사용. 서로 다른 SHA/runner/profile이라 합산을 단일 push wall clock 또는 순수 중복 비용으로 계산 금지. 별개 Runner에서 같은 코드가 다른 test targets/cfg/test flags/profile/platform으로 컴파일됨; 기존 D03 두 중복 제외 및 D04 목록 감소는 유지. 중복 rustc CPU 시간 미계측. compile-source 통과 이후 실제 테스트 실패 가능 및 반대로 cfg(test) 직접 포함 때문에 test PASS에도 production E0433 가능(32d58baa/c6995c3e 기존 근거).

취소/재컴파일 비용: 기존 D01 051def7a/149119902339 첫 XLSX 검사 11:38:28~38Z 취소, 54d66ab7 cache 단계 취소, feef2fe6/149121277441 첫 XLSX 검사 11:40:49~11:44:35Z 취소(226s 단계 경과, captured compile output 없음), 이후 cold miss 재발 및 b4f9645f cold567.049s→warm346.171s 기존 근거. 신규 미회수 취소 메타데이터 5116be66: 48633047331 compile149461847223 cancelled38s(cache 중), 48633047181 xlsx149461846490 cancelled37s(cache 중), RustSec DA14946184705949s/egui14946184728149s/packager14946184753750s(설치 중). 합223 runner-seconds=3m43s, 병렬 Job 시간 합, 실제 순수 컴파일 낭비 또는 wall clock 아님. 같은 run design/category/python 완료 메타데이터는 재실행·재조회하지 않음(응답에 포함된 기존 job만), interaction48633047193 cancelled/jobs[]로 비용 불명. 다른 차수 연속 MAIN push의 직접 시간 낭비 증거, 취소 원인/전체 기간 비용/대기 및 캐시 저장 손실 정확량은 미계측. 대부분 기존 자동 push concurrency cancel true; manual workflow는 MAIN push running 취소 false(PR/non-main만 true), freight false, layout/XLSX 등 concurrency 없음. pending 대체 가능성, 이미 running/취소/미생성 구분. 무조건 cancel true 전환은 기존 stage/실제 worker/직전 변경 책임 및 최신 SHA가 해당 path를 다시 trigger하지 않을 위험; 무조건 false도 중복 Runner 비용 증가. 기존 정책 유지.

정식 배포 보안: packaging/security.rs3c342c63 source_checkout/same_checkout/source_ci 153~209의 tracked5 lock/clean HEAD/동일 repo/path/latest exact SHA push 또는 dispatch completed success, complete page 및 exactly1 same attempt/head SHA의 history+rust3+python+xlsx-resource=6 책임, OCR reviewed comparison도 exact-security-ci 및 승인 runtime 사용. security workflows는 path filter 없음, [skip ci]/이전 SHA 성공/skip Job/PR 성공으로 해당 SHA 승인 불가. Full/Update native preflight 및 독립 OCR 승인 유지. 현재 branch protection 추가 신뢰성 검증 없음. 기존 Error/Warning0 및 운영 compile E0433/egui25·DA6 미해결 기록은 별도 담당, 이번 감사로 최신 해결 선언하지 않음.

최소 실행 주기 개선 제안 CT-01-C(승인 대기): 검사 명령/trigger/flags를 바꾸지 말고 승인된 하나의 업무 구현 단위를 MAIN에 한 번의 원자적 ref update로 묶는 기존 Git 작업 규율 우선 적용. 중간 편집은 승인된 작업 범위에서만 준비하고, 이미 합의된 구현 전체를 하나의 commit/tree로 반영, 기존 tracker를 같은 commit에 포함할 수 있으면 포함. 중간 커밋/branch가 필요한 경우 별도 승인 후 MAIN 미반영 상태로 보존; 기존 PR 자동 trigger가 있으므로 열린 PR의 잦은 push가 자동 비용을 줄인다는 주장 금지. 실제 MAIN 최종 push diff가 모든 변경을 포함해야 하며 GitHub path-filter 제한/불명확 diff/동시 작업으로 적격 검사 누락 우려 시 분할 통제 또는 기존 검사 완료 전 종결 금지. 기존 병렬 차수의 변경·승인·이력 덮어쓰기, 강제 push, 커밋 squash/rewrite, 장기 대기 또는 자동 묶기 도구 신설 없음. 최신 MAIN 기준 expected_sha CAS, 충돌 시 기존 변경 존중하고 재대조. 독립 업무를 임의 통합하지 않음. 중간 실제 MAIN push에 [skip ci]를 붙이는 개선 금지. 이미 현재 단일 구현 commit으로 진행하는 작업은 추가 효과0, 1개 단위에 여러 중간 push가 있는 경우만 불필요한 Workflow 발동 감소 가능. 예시10 push→1 push는 해당 동일 path를 모두 trigger할 때 실행 요청10→1, 실제 절감량/벽시계 보장 아님. 새 branch/CI/실행 예약/자동 checkpoint ledger 없음. 업무 완료/차수 종결에서는 이미 존재하는 적격 자동 CI 결과만 회수, 추가 full 검사가 필요한 기존 명시 경계는 원래 책임/별도 승인 유지, 이번에 dispatch하지 않음.

CT-01-D(보류): 실제 MAIN 중간 commit마다 quick check만 수행하고 heavy normal 회귀를 완료 시점에 이관하는 workflow 변경. 현 구조의 recognition-stage marker(06)는 manual 관련 full 경계 일부일 뿐 모든 workflow의 checkpoint 아님. 이전 변경 누적·실패/취소 채무를 기존 trigger가 자동 보장하지 않고, exact-SHA security 6 책임을 보류/skip하면 배포 불가; 정상 회귀/비교/권한/fixture 책임을 빠른 check로 대체할 근거 없음. 별도 checkpoint 시스템이나 신규 검증 Job 없이 안전하게 이관할 계약 미확립이므로 구현하지 않음. 기존 정밀 분리 D05/MC-01을 우회하지 않고, workflow-performance의 release correctness를 benchmark라 간주해 제거 금지. 실행 주기만으로 매 push의 관련5분 달성 보장 없음.

| 책임 | 판정 |
|---|---|
| CT-01-A 36 workflow/trigger/실제 책임 분류 | DESIGN DONE |
| CT-01-B 컴파일·취소·exact-SHA 계약 대조 | DESIGN DONE |
| CT-01-C 업무 단위 MAIN 반영 주기 합리화 | CLOSED / 사용자 승인·적용 규율 확정, workflow 변경0 |
| CT-01-D 실제 MAIN의 heavy normal 회귀 이관 | CLOSED (승인된 MAIN routing 책임 한정): 실제 defer 0e743beb heavy workflow 7 skipped 및 compile job skipped, checkpoint c70069b9 14/14, 1dcd84a9 10/10 workflow 성공; CT-01-E 전체 주기 비용 및 특수 승인/보호 설정 별도 |
| CT-01-E 기존 자동 CI 성능 효과 | PARTIAL / 기존 취소 누적20/2170s 유지; 281차 실제 defer 및 checkpoint 성공, 통합 대상 Job 합산 로그44.8% 관측 감소. 업무 단위 push 빈도/취소 순효과 및 전체 CI 비용 미확정 |

D01~04 CLOSED 4/5(80%), D05 PARTIAL, D06 기존 보안 유지, MC-01-E PARTIAL/MC-01-D 보류 별도 유지. 운영·CI 설정 구현0, 검사 삭제/의무 완화0, 신규 검증/빌드/수동 CI/기존 검사 재실행/Work 없음. 추적표만 [skip ci] 기록. 사용자 승인 전 Git 작업 규율 및 trigger 변경 금지.

### 273차 CT-01-C — 승인된 업무 단위 MAIN 반영 규율 확정 (2026-12-11)

사용자 승인: 기존 검사 명령/trigger 유지, 승인된 하나의 업무 구현 단위의 불필요한 중간 MAIN 반영 최소화, 기존 원자적 커밋 및 expected_sha CAS 재사용, 타 차수 변경/이력 보호. 신규 브랜치·시스템·Workflow·검증·추가 빌드·수동 CI·검사 생략·강제 push·과잉설계·Work 금지. 기준 MAIN b29c669a110d60e20c5b8e7c323b7e0fed031443, 추적표 blob 5e354136838e58538b05e2ebe4592be1b3657758.

확정 적용 규율(이 기록 이후 273차 및 동일 규율을 채택한 작업의 MAIN 반영에 적용; 타 세션 강제 집행 기능 신설 아님):
1. 반영 단위는 사용자가 승인한 독립 업무 하나 또는 승인된 동일 구현 범위. 파일별/편집 중간별 MAIN 반영을 기본으로 삼지 않으며, 승인된 구현에 필요한 파일 및 해당 추적표 변경을 가능한 한 기존 단일 tree/commit에 묶는다. 설계 승인 전 구현 금지, 서로 다른 차수 또는 별도 승인 대기 업무를 임의로 합치지 않는다. 이미 완료한 반영을 되돌리거나 squash/rewrite하지 않는다.
2. 기존 API의 최신 MAIN SHA/tree를 기준으로 승인 범위와 실제 변경 파일만 대조하여 blob/tree/commit을 준비. update_ref(branch=main, expected_sha=기준 SHA, force=false) 단 한 번으로 원자적 정상 반영. 타 차수의 최신 파일/변경/이력을 보존하며, CAS 충돌 시 강제 반영 금지, 최신 MAIN 및 변경 범위를 재대조한 뒤 충돌 없는 기존 승인 범위에서만 다시 준비; 충돌이 해소되지 않으면 보류.
3. 중간 반영이 필요한 실제 독립 책임/승인 경계/잔여 결함은 별도 업무 단위로 유지. 임의 대기, 커밋 수 자체 감축을 위해 정확성·승인·격리·추적성 손상 금지. 단일 업무가 이미 단일 반영이면 추가 절감 0. 신규 브랜치 또는 임시 저장 시스템을 만들지 않는다.
4. 최종 MAIN 반영 diff에 승인 변경 전체를 포함하여 기존 path trigger를 그대로 발동. GitHub diff 제한/불명확 경로/병렬 변경으로 기존 검사 누락 우려 시 반영 단위 분리 또는 종결 보류. 운영/CI 변경에 [skip ci] 금지. 문서 전용 기록은 기존 [skip ci] 규율만 유지하고 exact-SHA 배포 승계 금지. 모든 기존 검사·명령·profile·flags·concurrency 및 정상/관련/full 분류, 실제 학습 Worker/fixture/경고 검사/독립 보안 보존.
5. 업무 완료/차수 종결은 기존 자동 실행의 적격 완료 증거 기준. 실패·취소·미실행·미완료를 PASS로 간주 금지, 이전 SHA의 exact 보안 증거 승계 금지. 기존 성공 검사 반복 및 별도 검증/빌드/수동 CI 금지. 필요한 기존 증거가 없으면 종결 보류. 기존 정식 배포/독립 OCR 승인 및 기존 stage/full 책임을 완화하지 않는다.
6. 효과 판정 CT-01-E는 실제 후속 승인 업무의 원자적 MAIN 반영 횟수와 기존 자동 CI 발생/취소/완료 메타데이터만 이용. 추가 실험용 커밋·검증·로그 반복·자동 수집기 신설 금지. 이전 작업의 중간 반영 횟수와 비교 가능한 사례가 없으면 정량 절감 미확인, 새 단일 반영만으로 절감 또는 목표 달성 단정 금지. 기존 baseline 5116be66 취소 223 runner-seconds, MC-01-E 일반301.036s/관련626.323s 및 기존 compile446.589s 재사용.

CT-01-C 정책 확정 및 문서 반영 책임 CLOSED(실측 종결과 별개). CT-01-D BLOCKED 유지, CT-01-E PARTIAL(실제 적격 반영/효과 증거 대기). 기존 CI-00~06, D01~04 CLOSED 4/5(80%), D05 PARTIAL, D06 기존 보안 유지, MC-01-E PARTIAL/MC-01-D 보류, 기존 Error/Warning 및 exact-SHA 상태 불변. 이번 문서1개만 기존 blob/tree/commit 및 expected_sha CAS/force=false로 원자적 반영, [skip ci] 문서 기록. 새 branch/system/workflow/운영 변경/검사 생략/추가 build/수동 CI/Work 없음. 다른 차수에 자동 전파·강제 적용되는 기능은 없음; 해당 세션이 공식 규율을 읽고 채택해야 적용됨. 실측 절감량 미확인.


### 273차 D05 / MC-01-E / CT-01-E 통합 종결 심사 (2026-12-11)

증거 기준 MAIN b5a9dcd4c09aab686179a26ccb5172807d695201, 문서 반영 기준 HEAD 228fd4d20371157cab2f404a687f91adca7ba47a. 기존 c6995c3e 및 8a35fb78 기록 재사용. D05 scope fe3796bbbb49ba27c066a63a82bece61a8fcb434, workbook f41522ca90a154dc83d5eb26565cf173e30c0913, manual 832785024c68f3fdd515536b3f90f8b5fa9f53a6 최신 기준 동일.

D05: 신규 51f5089d 변경은 settings_view 및 UI review doc, workbook trigger 해당 없음. 96eb3d34는 DA lib/settings_commands, egui gateway/main/settings_store/settings_view 및 tracker/review doc; b5a9dcd4는 DA settings_commands, egui preview_store/settings_store/settings_view 및 review doc. 공유 DB/업무 관련 경로이므로 적격 무관 혼합 변경 아님. 96eb3d34 XLSX48642922634 failure 메타데이터; b5a9dcd4 XLSX48643426538/job149498918204 신규 원본: scope true related-or-unknown/boundary false, exact cache hit444MB, 110.57s 실패(첫 정상 XLSX 단계에서 production E0433 automatic_full.rs:59, 이후 정상/정밀 검사는 실행 성공 증거 없음). 실패 시간을 성능 개선으로 계산 금지. 기존 관련/full 정상8+정밀2 성공 증거 재사용, 무관 혼합 scope false+정상8 PASS+정밀2 skip 증거0, D05 PARTIAL 유지. 신규 적격 commit을 인위적으로 생성하지 않음.

MC-01-E 신규 완료 관련 warm 2개:
| SHA / 기존 run / job | actual debug1 결과 |
|---|---|
| 06559eef / 48638345599 / 149485056099 | SUCCESS, recognition149485056953 기존 성공 재사용. scope true/boundary false/opt1/debug1, exact hit346MB, compile행3, Cargo Finished296+115=411s, learning19/0/0 129.55s, job649.220s, 125 결과행/517 합산 pass, egui25/DA6 warnings. |
| 51f5089d / 48640615038 / 149492645751 | SUCCESS, recognition149492645096 SUCCESS metadata. scope true/boundary false/opt1/debug1, exact hit346MB, compile행3, Cargo Finished431+173=604s, learning19/0/0 209.80s, job953.024s, 125 결과행/517 합산 pass, egui25/DA6 warnings. |

두 Job 실제 Worker start62 orders/2 contexts/prior20 및 finish pending0/general_prior20/general_new0/preserved_diagnostic=true/client_reserved0/matched62/revision2/approval=false 출력, 해당 관련 검사 유지. 기존 warm626.323s(400s/128.34s)와 함께 626.323~953.024s 편차 관측. 기존 debug 기본 warm1222.834s 대비 신규 649.220s 46.91% 및 953.024s 22.06% 관측 감소, 관련5분 전부 미달. 다른 SHA/runner/작업량이며 debug1 단독 인과 효과/안정적 개선율 확정 금지. 일반 cold301.036s 재사용, 일반 warm 및 정식 전체20/PR/full boundary 신규 완료 없음. 31b93cdf interaction48639980377 cancelled, compile48639980352/unused48639980425 failure, dependency48639980276 cancelled; 96eb3d34 interaction48642922546 cancelled. b5a9dcd4 interaction48643421685 recognition149503439704/manual149503440344 in_progress, freight48643422099 in_progress(조회 시점). 최신 완료가 아닌 실행은 회수 보류.

별도 E0433 및 Warning: b5a9dcd4 compile48643422240/job149498901768 실제 동일 E0433 automatic_full.rs:59, packager39 pass 별도; unused48643421626 Windows149498897279 동일 production E0433, --bin 0 unused-code diagnostics exit101, --tests 0 selected unused-code diagnostics exit0. 이는 기존 좁은 lint 집계이지 전체 Warning0 아님. DA lib74852c44의 native_rules façade 여전히 settings_accounts 연결 없음, automatic_full74d1fb0d 동일 호출. dependency48643421693 xlsx-resource149499085416 첫 XLSX Step failure metadata, rust3/Python success, exact-SHA 배포 차단. 최신 layout failure 별도 책임; 이전 실패 원본 반복 조회 없음. egui25/DA6 warnings 최신 완료 관련 로그에 잔존; 전체 Error/Warning0 미충족. 운영 연결/공유 경고는 276차 등 기존 담당 범위, 273차 profile/routing 신규 실제 결함0, 중복 수정 없음.

CT-01-E: 정책 확정8a35fb78 이후 실제 96eb3d34 한 커밋8파일(운영6(DA2+egui4), tracker1/review1)로 출고지 관리 목록·편집·이관 구현 및 공식 추적표 포함, 후속 b5a9dcd4 5파일은 참조 조회/격리 충돌 예방 별도 수정. 타 차수 적용 규율 채택/CAS 사용/중간 미반영 횟수는 commit 목록만으로 입증 불가. 실제 push 자동 결과 96eb3d34 13 workflows: success4/failure5/cancelled4; b5a9dcd4 12 workflows: success5/failure5/in_progress2(조회 시점). 후속 변경으로 취소·실패가 잔존, 동일 업무 기존 반영 횟수 및 비교 가능한 시간 근거 없음. 정책 문서 확정 CT-01-C CLOSED 유지, 실제 절감 효과 CT-01-E PARTIAL, 새 단일 multi-file commit을 순감소 또는 정책 효과라고 단정 금지. 273차 본 기록은 기존 문서-only [skip ci] 단일 blob/tree/commit 및 expected_sha CAS force=false, exact SHA 승계 없음.

최종 D01~04 CLOSED 4/5(80%), D05 PARTIAL, D06 기존 유지, MC-01-E PARTIAL, MC-01-D 보류, CT-01-C CLOSED/CT-01-D BLOCKED/CT-01-E PARTIAL. 일반3분/관련5분 목표 미달. 신규 최적화·검증·빌드·수동 CI·성공 원본 반복·다른 차수 수정·Work 없음, 운영/CI 설정 변경0. 기존 적격 자동 신규 완료 증거 없을 때는 추가 조작 없이 보류. 공식 추적표만 갱신.


### 277차 CI 잔여 실행 증거 회수 및 미종결 판정 (2026-12-11)

273차 최신 공식 기록 4c539d08 및 기존 CI-00~06/D01~06/MC-01/CT-01 책임·승인 규율 유지. 신규 증거 기준 b5a9dcd4c09aab686179a26ccb5172807d695201 및 228fd4d20371157cab2f404a687f91adca7ba47a. 이전 성공 원본 및 캐시 적중 검증은 반복하지 않고 신규 완료 opt1 Job 및 기존 성공 opt0 Job의 Cargo Finished 구간만 회수.

**Windows 일반 검사 정상 컴파일 비용 (228fd4d2)**

| 기존 run / job | 실제 Cargo 완료 및 검사 결과 |
|---|---|
| 48645251072 / 149505782761 | SUCCESS, test profile unoptimized + debuginfo. DA 74s, Tauri SQLite 105s, egui Gateway 145s, 주요 세 구간 합324s. 동일 루트 후속 호출 0.13~0.48s. 실제 Gateway SQLite roundtrip 1/0/0, 기존 운임/트랜잭션 검증 성공. 전체 run 생성~종료451s(7m31s). |
| 48645251107 / 149505455162 | SUCCESS, test profile unoptimized + debuginfo. Tauri SQLite 120s, 실제 전체 Rust/SQLite 700 passed / 0 failed / 6 ignored, 테스트74.40s. 전체 workflow 생성~종료249s(4m09s). |

Cargo Finished는 명령 단위 컴파일·링크 등 준비 비용이며 순수 rustc CPU 시간 또는 동일 소스 전후 절감량 아님. 운임의 별도 루트에서 컴파일 비용 집중, target/cfg/profile/격리 계약을 무시한 루트 통합이나 검사 삭제 근거 아님. 위 두 Job은 일반 학습 분류 opt0 warm 성공이나 production egui compile gate 성공 증거가 아님. 일반3분 목표 미달.

**MC-01-E 신규 완료 관련 opt1/debug1 증거 (b5a9dcd4)**

기존 자동 run 48643421685, Windows manual-classification Job149503440344 SUCCESS, Linux recognition-core Job149503439704 SUCCESS(별도 플랫폼). 273차 기록 당시 진행 중이었던 완료 원본만 신규 회수. learning scope true(related-or-unknown), boundary_full=false, 실제 환경 CARGO_PROFILE_TEST_OPT_LEVEL=1 / CARGO_PROFILE_TEST_DEBUG=1 / CARGO_PROFILE_TEST_DEBUG_ASSERTIONS=true / CARGO_PROFILE_TEST_OVERFLOW_CHECKS=true, Cargo test profile optimized + debuginfo. compile행3, 주요 Cargo Finished 442s+177s=619s, 핵심 학습19/0/0 212.12s, 125 결과행/517 합산 pass(고유 테스트 수 아님). 실제 Worker start orders62/contexts2/prior_general_consumed20, finish pending0/general_prior20/general_new0/preserved_diagnostic=true/client_reserved0/matched62/revision2/approval=false. 관련 검사 유지 입증. Windows 로그 시작20:51:42.778Z~마지막 경고21:07:47.100Z 약964.3s 관측 구간(정식 job duration 아님). 전체 workflow 생성~종료1394s(23m14s; 대기 포함), 관련5분 목표 미달. 주요 컴파일+핵심 학습 합831.12s 중 컴파일 비중74.5%(전체 Job 비중 아님).

| 기존/신규 관련 warm | 주요 Cargo 완료 합 | 핵심 학습 |
|---|---:|---:|
| 기존 273차 기록 | 400s | 128.34s |
| 06559eef | 411s | 129.55s |
| 51f5089d | 604s | 209.80s |
| b5a9dcd4 신규 | 619s | 212.12s |

기존 273차 수치는 공식 기록 재사용. 다른 SHA/runner/작업량으로 debug1 단독 인과 효과 또는 성능 퇴행률 확정 금지. 일반 cold301.036s 기존 증거 유지, 일반 학습 opt0 warm 및 정식 전체20/PR/full boundary 신규 완료 증거 없음. 신규 228fd4d2 interaction48645251227은 회수 당시 in_progress(최종 성공 주장 없음). opt1 실제 적용/관련 학습 성공 자체 이미 입증, 동일 증거 반복 수집 금지.

**미종결 및 별도 차수 책임**

228fd4d2 compile48645251460/job149505456348 및 XLSX48645251153/job149505454522 production E0433 cannot find settings_accounts in rules, 정상 컴파일 성공 및 실패 소요 시간의 개선률 계산에서 제외. test cfg PASS를 production PASS로 승계 금지. 신규 opt1 egui25/DA6 warnings, 일반 SQLite Tauri69 warnings, 운임 egui25/DA6 warnings 관측; Error/Warning0 미충족. 기존 276차 등 소스/공유 경고 담당 경계 유지, 중복 수정 금지. D05 적격 무관 혼합 scope false+정상8 PASS+정밀2 skip 신규 증거 없음. CT-01-E 실제 MAIN 업무 단위 반영 절감 비교 근거 신규 없음.

판정: 기존 CI-00~06 상태 유지. D01~04 CLOSED 4/5(80%), D05 PARTIAL, D06 기존 보안 유지. MC-01-D 보류, MC-01-E PARTIAL(관련 opt1/debug1 성공 및 정상 컴파일 비용 신규 확보, 일반 warm/full/시간목표/Error·Warning0 미충족). CT-01-C CLOSED / CT-01-D BLOCKED / CT-01-E PARTIAL. 일반3분/관련5분 목표 미달, 실제 컴파일 비용 절감 미입증. 기존 검증 책임·정식 전체 검사·정확한 SHA 보안 승인 유지. 새 적격 자동 완료 없으면 추가 조작 없이 보류.

이번 변경은 docs/ci-test-routing.md 말미 신규 증거 추가만 수행. 기존 기록 보존, 기존 blob/tree/commit 및 expected_sha CAS force=false 사용, [skip ci] 문서 전용 반영. 운영 소스/CI 설정/검사 삭제·완화/신규 검증·빌드·수동 CI/타 차수 변경/Work 모두0. 이 문서 커밋에 이전 SHA의 exact 보안 또는 배포 승인을 승계하지 않음.


### 277차 MC-01-D 구현 승인 및 최종 재감사 (2026-12-11)

**승인 및 적용 범위:** 사용자가 MC-01-D 패키지 단위 opt0 적용을 승인. 기존 CI 설정 한 파일만 최소 수정, 기존 테스트와 전체 검사 경계 보존, 추가 빌드·수동 CI 금지. 기존 MC-01-A/B 구조 감사 및 MC-01-C debug1 정책 유지. 운영 공유 엔진 소유권, cfg(test) 직접 포함, 내부 계측 및 실제 Worker current_exe 경로 변경 금지. 신규 crate/workspace/feature/Job/workflow/검증/캐시 구조/실행 래퍼 신설 없음. 이전 보류 기록은 당시 상태로 보존하며 본 절과 MC-01 상태표의 D 행만 승인 이후 최신 판정으로 갱신.

**적격성 감사:** 기준 bcbe0aa39abcb6da640323a4a3f113e69c7ffca0, 기존 Windows manual-classification Job149503440344(48643421685/b5a9dcd4) 결과와 실제 대상 테스트 본문 대조. DA manifest 독립 호출 16개 정적 명령, 보존 상품 4개 필터 순회 포함 정상 경로19회(발견2/실행17), 기존 합산52 pass. 문서 승인 재현1, history7, order_edit6, operational_backup13, 상품 보존/모델 그룹2, 보존 상품 참조4, client CAS3, management CAS8, workbook delta3, 운임2, VAT2, undo1. 테스트 발견2회는 실행 건수 아님. 정적 명령15 적격/1 조건부 적격(backup). 대상 테스트 본문에 최대 실행시간 assertion, elapsed 비교, 성능 benchmark, 실제 대량 학습 적합 실행 미발견; 모든 간접 호출의 시간 독립성까지 입증한 것은 아님. backup_service.rs copy_entire_db의 run_to_completion(128, Duration::from_millis(20), None)은 백업 단계 대기 설정이지 20ms 완료 제한 아님. 실제 SQLite backup/restore/WAL/rollback/CAS/이력·DB 보호 계약 그대로 유지. 백업13건만 별도 opt1로 분리하면 추가 harness 컴파일 가능성이 있으므로 독립 호출 전체에 동일한 명령별 설정 사용. 기존 DA 컴파일 Cargo Finished177s, 테스트 결과 표시 합계 약4.10s(backup4.08s, 문서 재현0.01s, 추천 상품 상태0.01s, 그 외0.00s는 반올림 표시), DA 단계 준비 대비 실행 비용 작음. 순수 rustc CPU 및 절감률 예측 아님.

**실제 구현:** main baf7ca8303b2d0a362215e34a94d5fba9c07851d, parent 1da3aa32e2857603f0a25dfd62ea6b0f4e754f78. 변경 파일 .github/workflows/egui-manual-classification-check.yml 하나, +25/-16, 원본 blob832785024c68f3fdd515536b3f90f8b5fa9f53a6 → 4e0bc55995a57e1edafb4ce8a3cd5f33fa47383f. 초기 CAS는 동시 MAIN 갱신으로 실패, 최신 HEAD 및 대상 blob 불변 확인 후 기존 tree/commit/expected_sha CAS(force=false)로 정상 단일 반영. 타 차수 이력 보존, 강제 push0. 실제 CI 설정 변경에는 skip ci 미사용. 기존 자동 interaction48652681586 및 UI terminology48652680607/Git secret48652680716/dependency48652680517 발생(구현 직후 조회 시 미완료, 성공 판정 아님). 추가 빌드/수동 CI 없음.

기존 Windows selector(401~426행)의 LEARNING_FULL/level/debug1 설정 유지, 기존 scope 출력 LEARNING_SCOPE 추가. push AND main AND BOUNDARY_FULL == false AND LEARNING_SCOPE == true AND level == 1일 때만 DA_TEST_PROFILE_ARGS에 고정 문자열 --config profile.test.package.bando-data-access.opt-level=0 설정, 그 외 빈 문자열을 GITHUB_ENV에 기록. DA manifest 호출16곳(508,515,517,519,596,600,605,609,739,741,743,747,749,751,753,757행)만 cargo 뒤에 GitHub Actions env 표현식 삽입. PowerShell 실행 전에 표현식 치환되므로 고정된 두 인수로 전달되며 빈 값은 기존 cargo test 명령과 동등. 외부 입력을 명령 문자열에 넣지 않음. Job 전체 CARGO_PROFILE_TEST_OPT_LEVEL 재설정 없음; DA 독립 호출의 지정 패키지만 override하고 egui 호출 및 다른 패키지 기본 프로파일 유지. 해당 호출 내 DA의 다른 빌드 대상/제네릭 코드 생성까지 단일 테스트 함수에 한정되는 것은 아님. --lib 유무, --locked, --list, 필터, --nocapture, 발견 개수, loop, LASTEXITCODE, 순서 전부 기존 그대로. 실제 Windows 인수 전달 및 컴파일 수준의 실행 입증은 아직 없음.

| 기존 실행 경계 | egui / DA 독립 호출 |
|---|---|
| 일반 MAIN (scope false, boundary false) | opt0 / opt0 (기존 유지) |
| 관련 MAIN (scope true, boundary false) | opt1 / 패키지 opt0 (승인 변경) |
| 정식 전체 경계, PR, 명시적 전체, 비교 실패/누락, 분류 출력 불명확 | 기존 opt1 / opt1 (override 없음) |

**최종 재감사:** baf7ca83 원본과 parent 대조, 감사 시 최신 workflow 내용 동일. 새 selector/인수만 역변환하면 기존 파일 전문과 정확히 일치. 신규 구조 결함0/과잉설계0/추가 수정 대상0(정적 판단, 런타임 무결성 PASS 아님). 기존 일반18/관련19/전체20 학습 분류와 실제 Worker, PR/stage/release/full 경계, debug_assertions=true/overflow_checks=true, Linux 인식, 운영 release, security/경고 gate, 기존 trigger/concurrency/timeout 모두 유지. 정확한 SHA 보안 승인 승계 없음. 기존 단일 target 및 cache key 유지. 고정 rust-cache d1527c8f67ef9af357290475d4af4b0fab8f12e0의 action.yml/README 확인: cache-workspace-crates 기본 false, 환경 키 기본 접두사 CARGO CC CFLAGS CXX CMAKE RUST, DA_TEST_PROFILE_ARGS는 해당 없음. Cargo profile fingerprint 구분과 기존 외부 의존성 재사용을 기대하되 실제 재컴파일 비용 미입증, 새 cache key를 선제적으로 추가하지 않음. 단순 전체 Cargo Finished의 optimized 표시 또는 selector 출력만으로 DA 패키지 실제 opt-level을 확정하지 않음.

**미종결 및 다음 증거:** MC-01-D PATCH(구현 반영·정적 재감사 완료), MC-01-E PARTIAL. 실제 혼합 프로파일의 적격 기존 자동 완료, DA52 합산 pass/backup13/0 fail, egui 관련 학습19 및 실제 Worker 검증 유지, 실제 DA 컴파일 비용·추가 의존성 재컴파일 및 전체 Job 순절감 증거 필요. 일반 opt0의 CI 설정만 변경한 push는 혼합 프로파일 효과 증거가 아님. 이전 b5a9dcd4 DA177s/검사 약4.10s, egui442s/학습212.12s 및 기존 여러 관련 warm 기록 재사용; 서로 다른 SHA/runner/작업량에 대한 단독 인과 확정 금지. 일반 warm 및 정식 전체 검사의 기존 미종결 증거, D05 적격 무관 workbook 및 Error/Warning0, 일반3분/관련5분 목표 모두 이번 문서 기록으로 종결하지 않음. 기존 CI-00~06 및 D01~04 CLOSED 4/5(80%), D05 PARTIAL, D06 보안 유지, MC-01-C PATCH, CT-01-C CLOSED/CT-01-D BLOCKED/CT-01-E PARTIAL 유지. 새 증거 없으면 보류, 이미 입증된 캐시 적중/opt1 성공 반복 수집 금지, 별도 시험용 commit/빌드/수동 CI/운영 구조 재설계 금지.

이번 갱신은 기존 docs/ci-test-routing.md 상태표 MC-01-D 한 행 갱신 및 본 절 추가만 수행. 과거 보류 및 실행 증거 기록 보존, 운영/CI 설정 변경0, 신규 검사/빌드/수동 CI/Work 없음. 최신 HEAD의 기존 blob/tree/commit과 expected_sha CAS(force=false) 사용, [skip ci] 문서 전용 반영. 기존 SHA의 exact 보안/배포 승인 승계 금지.


### 277차 MC-01-D 혼합 프로파일 실행 증거 및 종결 (2026-12-11)

사용자 승인: 실제 혼합 프로파일 성공 및 DA 컴파일177s→40.06s 증거를 공식 추적표에 반영하고 MC-01-D 종결, MC-01-E PARTIAL 유지. 앞선 baf7ca83 구현·정적 재감사와 5f7f7422 기록 재사용. 과거 보류/PATCH 판정은 당시 이력으로 보존; 본 절 및 MC-01 상태표 D/E행이 최신 판정. CLOSED는 승인된 독립 DA 호출 패키지 opt0 개선 범위에 한정하며 미승인 테스트 소유권 변경/엔진 재설계까지 완료했다는 뜻 아님.

**신규 적격 완료 증거:** e9d6a51d2ec5515c760b781801237e1900fd03a3(278차 기존 관련 소스 변경), 자동 push run48654354786 SUCCESS, Windows manual-classification Job149537975829 SUCCESS / Linux recognition-core149537976369 SUCCESS(메타데이터). Windows 실제 scope true(related-or-unknown), boundary_full=false, Windows test optimization level1, debug information1, Independent Data Access test package optimization level0. 실제 실행 스크립트에서 cargo --config profile.test.package.bando-data-access.opt-level=0 test --locked ... 전달 16개 정적 호출 확인, DA 바이너리 호출19회(발견2/실행17) 모두 동일 실행 파일, DA52/0/0, 백업13/13, 기존 필터 및 목록 확인 성공. 개별 rustc -C opt-level 인수 직접 출력은 없으므로 명령 전달 및 성공 증거와 기계어 수준 직접 계측을 구분. 기존 Cargo 패키지 override 계약과 실제 실행을 근거로 승인 범위 종결; 추가 verbose 빌드 금지. 전체 Cargo Finished의 optimized 표시는 전체 profile이며 DA override 실패 근거가 아님.

DA 검사 결과: 문서 승인 재현1, history7, order_edit6, backup13, 상품 보존/모델 그룹2, 보존 상품 참조4, client CAS3, management CAS8, workbook delta3, 운임2, VAT2, undo1. 총52 pass/0 fail/0 ignored. Windows 전체 결과행125/합산517 pass/0 fail/0 ignored(고유 함수 개수 아님). 관련 핵심 학습19/0/0 173.03s. 실제 Worker start orders62/contexts2/prior_general_consumed20; finish pending0/general_prior20/general_new0/preserved_diagnostic=true/client_reserved0/matched62/revision2/approval=false. 기존 학습·업무·SQLite 검사 책임 보존.

| 측정 항목 | 기존 b5a9dcd4 / 149503440344 opt1 | 신규 e9d6a51d / 149537975829 혼합 | 관측 감소 |
|---|---:|---:|---:|
| egui 및 DA 의존성 Cargo Finished | 442s | 361s | 81s / 18.33% |
| DA 독립 Cargo Finished | 177s | 40.06s | 136.94s / 77.37% |
| 주요 컴파일 합 | 619s | 401.06s | 217.94s / 35.21% |
| DA 검사 결과 표시 시간 합 | 약4.10s | 약3.85s | 약0.25s |
| DA 컴파일+검사 표시 시간 합 | 약181.10s | 약43.91s | 약137.19s / 75.75% |
| 백업13 검사 | 4.08s | 3.84s | 0.24s |
| 핵심 학습19 | 212.12s | 173.03s | 39.09s / 18.43% |
| 주요 컴파일+핵심 학습 합 | 831.12s | 574.09s | 257.03s / 30.93% |

신규 compile행3(egui1/DA lib1/DA lib test1), 외부 의존성 추가 Compiling 행0, 이후 동일 DA 실행 파일 재사용19회. 신규 DA 실행 비용 증가나 추가 독립 harness 컴파일 관측 없음. Cargo Finished는 명령 준비/컴파일/링크 포함 구간, 결과행 시간은 반올림 표시 합으로 전체 Job 시간과 다름. Windows 로그 시작21:42:36.444Z~마지막 경고21:54:07.623Z 약691.18s(11m31s), 이전 약964.32s(16m04s) 대비 약273.14s/28.33% 관측 감소(정식 job duration 또는 전체 workflow wall clock 아님). 전체 workflow 생성21:42:24Z~종료21:54:09Z 705s(대기 포함). SHA/Runner/변경 소스가 다른 단일 비교이며 MC-01-D 단독 인과·고정 절감률·반복 안정성 확정 금지. egui361s 및 학습173.03s 변화는 MC-01-D 직접 변경 효과로 귀속하지 않음. 기존 기준 기록 재사용, 캐시 적중 재검증 없음.

구현 커밋 baf7ca83의 자동 run48652681586 SUCCESS(기존 CI-only 변경, 혼합 효과 비적격), 동일 e9d6a51d의 별도 run48654412900 cancelled/jobs[]로 성능·PASS 증거 제외. 신규 egui test27 warnings, DA lib test8 warnings, DA lib2 warnings, Node20 deprecation 관측. 반복 warning 출력 합산 금지; 다른 차수 소스 변경 포함으로 MC-01-D 신규 경고 인과 미입증. 이 관련 test 성공으로 production compile/security/XLSX/일반 warm/정식 full 경계 성공을 확대 판정하지 않음.

**최종 판정:** MC-01-D CLOSED(승인된 구현/정적 감사/실제 혼합 명령 실행·검사 보존·관측 순절감 확인), 추가 구조 수정 불필요. MC-01-E PARTIAL 유지: 일반3분/관련5분 목표 미달, 일반 warm 및 정식 전체20/PR/full 경계 적격 증거와 전체 Error/Warning0 기존 미종결 조건 유지; 반복 재현성/동일 조건의 인과 분리 계측 없음. 새 검증이나 수동 CI로 이를 강제 충족하지 않음. D01~04 CLOSED 4/5(80%), D05 PARTIAL, D06 기존 보안 유지, MC-01-C PATCH, CT-01-C CLOSED/CT-01-D BLOCKED/CT-01-E PARTIAL 및 기존 CI-00~06 별도 상태 유지. 277차 이번 종결은 MC-01-D만 해당, 다른 차수 결함 및 배포 승인 승계 없음.

이번 갱신은 docs/ci-test-routing.md MC-01 상태표 D/E 두 행 갱신 및 본 절 추가만 수행. 과거 기록 보존, 운영/CI 설정 변경0, 추가 빌드/검사/수동 CI/Work 없음. 기존 blob/tree/commit 및 expected_sha CAS(force=false), [skip ci] 문서 전용 반영. 이전 SHA exact 보안 및 배포 승인 승계 금지.


### 277차 통합 종결 심사 — 일반 debug1 warm 신규 증거 (2026-12-11)

사용자 승인: 일반 opt0/debug1 warm211.28s 성공 및 통합 종결 심사 결과 기록, 이미 입증된 항목의 오래된 상태 설명만 최신화, 기존 이력 보존, 문서-only [skip ci]. 심사 증거 기준 MAIN59f8873a122861bb9c63f35fe8a857503a76cd57. 앞선 MC-01-D CLOSED와 기존 D01~04/CT-01-C 종결 근거 재사용, 새 검사/빌드/수동 CI 금지. CI-00~06 상위 표와 MC-01-C/E의 현재 설명만 갱신(상태 등급 변경 없음); 과거 미확보 판정은 당시 이력. 기존 dispatcher 관련 push owner handoff 실행 증거 등 이번 심사에서 확인하지 않은 조건은 그대로 보류.

**MC-01-E 신규 일반 warm:** 기존 자동 push baf7ca8303b2d0a362215e34a94d5fba9c07851d / run48652681586 / Windows manual-classification149532867471 SUCCESS, Linux recognition149532868134 SUCCESS metadata. 이전에는 혼합 효과 비적격으로 분류했으나 일반 warm 미확보 증거에는 적격. 실제 Windows scope false(only-known-unrelated-paths), boundary_full=false, opt0/debug1, exact cache hit v0-rust-test-opt0-single-root-v2-debug1-manual-classification-Windows_NT-x64-b7e769fd-85961968. 기존 DA override 전달0, test profile unoptimized + debuginfo. compile행3, Cargo Finished87+29.89=116.89s, 일반 학습18/0/0 5.09s, 전체124 결과행/합산515 pass/0 fail/0 ignored(고유 함수 수 아님). 로그 시작21:34:48.1517303Z~마지막 경고21:38:19.4271290Z=211.2753987s(211.28s, 정식 job duration 아님). 기존 성공 단계 보존. 일반 warm 증거 조건 충족, 이미 입증된 관련 warm·MC-01-D 혼합 결과 및 다른 캐시 성공 원본 반복 회수 없음.

| 일반 Windows debug1 | 기존 cold 3c578935 / 149461185457 | 신규 warm baf7ca83 / 149532867471 |
|---|---:|---:|
| egui 및 DA 의존성 Cargo Finished | 156s | 87s |
| DA 독립 Cargo Finished | 38.67s | 29.89s |
| 주요 컴파일 합 | 194.67s | 116.89s |
| 일반 학습18 | 5.27s | 5.09s |
| 전체 합산 pass | 515 | 515 |
| Runner 로그 구간 | 301.036s | 211.28s |

일반 cold→warm 로그 구간 관측 감소 약89.76s/29.8%, 일반180s 목표 초과31.28s. 서로 다른 SHA/runner이므로 단독 캐시 효과 또는 고정 절감률 아님. 관련 혼합 e9d6a51d 기존 로그691.18s/관련300s 목표 초과391.18s 및 DA177→40.06s 기존 공식 증거 재사용. 일반/관련 모두 시간목표 미달. 신규 일반 Rust warning: egui test27/DA lib test9/DA lib3, Node20 deprecation; 전체 Error/Warning0 미충족. 반복 출력 합산 금지, MC-01-D 원인으로 귀속 금지. 해당 run SUCCESS를 production/security PASS로 승계 금지. baf7ca83 dependency48652680517 FAILURE metadata, edfee279 compile48655564601 FAILURE metadata; 이번 범위에서 실패 원본 재조사/타 차수 수정 없음. 기존 적격 full/PR/dispatch 신규 증거 미발견(조회한 자동 push/PR/dispatch 이력 기준). 일반/관련 cold·warm 성공과 최신 정식 full/전체20 경계 실증 구분, 이전 full 성공 이력 보존.

**D05:** 후속 변경 228fd4d2/4f64bfb9/67ad62a5/1da3aa32/e9d6a51d/edfee279 실제 파일 경로에 공통 DA·업무 규칙·앱 관련 변경 포함, 기존 분류상 적격 무관 혼합 아님; baf7ca83 CI-only XLSX run 없음. 관련 XLSX e9d6a51d run48654413349 및48654354592 SUCCESS, edfee279 run48655564493 SUCCESS metadata. 관련 성공은 기존 정상8+정밀2 PASS 증거 재사용, 새 원본 반복 회수 없음. 무관 혼합 scope false+정상8 PASS+정밀2 skip 신규 적격 증거0, PARTIAL 유지. 기존 workflow/path/검사 경계 유지.

**CT-01-E:** 실제 후속 MAIN 업무 단위 커밋 4f64bfb9(판매 경로8파일),67ad62a5(기본 출고지17파일),1da3aa32(참조·견적6파일),baf7ca83(MC-01-D1파일),e9d6a51d(공통 규칙·UI5파일),edfee279(A01~A04 통합7파일) 확인. 단일 커밋에 복수 파일/결함 반영 사실은 관측, 같은 업무의 기존 반영 횟수/감소된 실제 CI 요청 및 Runner 비용/타 차수 규율 채택의 비교 근거는 없음. 동일 e9d6a51d 복수 자동 run과 취소(48654412900 cancelled/jobs[] 포함) 관측, commit 수와 CI 실행 수를 동일시하지 않음. CT-01-C CLOSED / D BLOCKED(누적 검사 계약 미확립) / E PARTIAL 유지. 추가 실험용 커밋/trigger 축소/새 시스템 금지.

**추가 최적화 적격성:** egui Codegen Units32는 기존 Windows egui manifest 정적 Cargo test 명령92곳(직접89/변수3, 모두 동일 --bin 대상) 및 발견/실행 일관성 유지 시 기술적으로 가능하나, LLVM/링크 단계별 병목·CPU 사용률·순절감 미계측, 실제 Worker600s 완료 계약과 current_exe 실행 성능 위험. 현 근거에서는 구현 보류, 신규 공식 업무 ID 없음. MC-01-D CLOSED 재개방 금지.

**통합 판정:** CI-00/03 CLOSED, CI-01/02/05/06 PARTIAL, CI-04 PATCH. D01~04 CLOSED(4/5,80%), D05 PARTIAL, D06 보안 유지. MC-01-A/B DESIGN DONE, C PATCH, D CLOSED, E PARTIAL(일반 warm 미입증 조건 해소; 최신 full·전체 Error/Warning0·일반3분/관련5분 목표 잔여). CT-01-C CLOSED/D BLOCKED/E PARTIAL. 추가 구현이 필요한 확정 최적화 결함0(전체 운영 무결함 아님). 277차 승인 구현은 마감 가능, 전체 CI 최적화 종결 보류. 기존 성공 반복 수집 금지, 다음 적격 완료 증거만 회수; 실제 결함 근거 없으면 수정하지 않음. 현재 기록은 차수 마감 자체를 실행하거나 다른 차수의 업무/보안 승인까지 종결하는 것이 아님.

이번 갱신은 docs/ci-test-routing.md 상위 CI-01/02/04/05/06 및 MC-01-C/E 상태표 설명7행 교체와 본 절 추가만 수행, 기존 상세 이력 보존. 운영/CI 설정 변경0, 기존 검사 반복 실행/신규 검증/추가 빌드/수동 CI/Work 없음. 기존 blob/tree/commit 및 expected_sha CAS(force=false), [skip ci] 문서 전용 반영. 이전 SHA의 exact 보안·배포 승인 승계 금지.


### 279차 CI 잔여 증거 인수 — Dispatcher owner handoff (2026-12-11)

인수 기준 c6e15a819eaa4eecfccd3570eba37e4fd0325cc6(277차 최종 기록), 반영 기준 MAIN ed51cc6aec51207bf3ee4adb5519e6058e63b0f2. 기준 추적표 blob d6637bedac4700b47209ff206d8f325e43fbaee7 동일 확인. 277차에서 미회수였던 owner handoff 증거만 기존 자동 완료 원본에서 신규 회수. 실행 자체는 인수 기준 커밋 이전이며, 기준 이후 새로 완료되었다고 주장하지 않음. 기존 성공 원본 반복 회수 없음.

**CI-04 / CI-01 owner handoff:** 278차 edfee2793c5ac2c5311c14a6c33acf4ad7b349a0 MAIN 자동 push. DA reception_manual, 공통 rules/manual_classification·shipping 등 7파일 변경으로 별도 recognition gate trigger 대상. 양쪽 동일 SHA/자동 push, 각 완료 SUCCESS.
- Dispatcher run 48655564684 / job 149542295922: 실제 scope recognition=false (only-known-unrelated-paths), boundary_full=false, recognition_owner=true. 독립 output 31/0/0(513 filtered, 0.20s), integrated dispatcher 581/0/3(39.65s), 독립 rules 55/0/0(496 filtered, 0.03s). Hongcheon, native documents20, recipient regressions, weight experiments, institution boundary 등 기존 recognition 위임 대상 5 Step은 실제 skipped, 남은 필수 Step 성공.
- 별도 recognition-core run 48655564746 / job 149545672851: 실제 recognition_owner=true, recognition=false, boundary_full=false, quick. 기존 discovery, 고정 MAIN 대조, 독립 field truth, 보고서 및 일반 recognition regression 성공; sourceLinks 17→18/18, suite 362/0/3/5 filtered(6.77s). sender diagnostic은 기존 quick 정책에 따라 skipped. 같은 workflow의 Windows manual-classification 149545673494도 SUCCESS metadata(원본 미회수, 전체20 또는 성능 증거로 승격하지 않음).
- 별도 gate trigger 관련 업무 변경에서 실제 owner=true와 양쪽 성공이 함께 입증됨. recognition 정밀 scope는 false인 일반 quick 사례이며 true/deep 또는 정식 full handoff의 추가 실증으로 확대하지 않음. 기존 CI-03 CLOSED 재개방 없음. CI-04 owner handoff의 ordinary MAIN 증거 조건 충족, CI-04 PATCH 및 CI-01 PARTIAL 유지(최신 정식 full 잔여).

**기준 이후 증분:** c6e15a81→ed51cc6a 비교 ahead1, 278차 UI-16F 한 커밋 4파일(settings_commands.rs, settings_view.rs, business-generalization tracker, channel-management audit). 공유 DA/업무 변경이므로 D05 무관 혼합 비적격. 조회 시점 기존 자동 push 12 workflows 중 success3(terminology/history/release projection), failure1(layout 48671325597), in_progress8. XLSX48671325724, interaction48671326066, dispatcher48671325672, compile48671325657 등 미완료를 PASS로 취급하지 않음. layout 실패는 메타데이터만 확인, 최적화 결함으로 귀속하지 않으며 다른 차수 중복 조사·수정 없음. 조회한 PR/dispatch 최신 이력에도 신규 적격 정식 full 완료 없음.

**잔여 판정:** D05 PARTIAL(무관 혼합 정상8 PASS 및 정밀2 skip 미확보). MC-01-E PARTIAL: 기존 일반 warm211.28s(목표180s 대비 +31.28s), 관련 혼합691.18s(목표300s 대비 +391.18s), DA177→40.06s 기존 공식 증거 재사용. 최신 정식 전체20 및 전체 Error/Warning0 미입증. CT-01-E PARTIAL: UI-16F 단일 다중파일 반영 관측만 추가, 같은 업무의 비교 가능한 이전 MAIN 반영 수/실제 CI 비용 및 완료 효과 미확보. CI-06 PARTIAL, 전체 최적화 종결 금지. D01~04/MC-01-D/CT-01-C CLOSED 유지. Codegen Units32, 엔진 소유권 재설계, 신규 캐시 및 CT-01-D BLOCKED/보류 유지. 신규 확정 최적화 결함 없음(전체 운영 무결함 주장 아님).

이번 반영은 docs/ci-test-routing.md 상위 CI-04 설명 1행 및 본 절만 갱신, 기존 이력 보존. 기존 blob/tree/commit 및 expected_sha CAS(force=false), [skip ci] 문서 전용 반영. 운영/CI 설정 변경, 검사 재실행, 추가 빌드, 수동 CI, 시험용 커밋, 신규 검증 시스템, Work 모두 없음. 이전 SHA의 exact 보안/배포 승인 승계 없음.


### 279차 후속 — UI-16F 자동 CI 완료 및 MC-01-E 실측 증분 (2026-12-11)

직전 기록 ecca89c814b040c2a6335f976b0e5313510e31ed 이후 ed51cc6aec51207bf3ee4adb5519e6058e63b0f2의 진행 중이던 자동 push8개가 모두 완료. 기존 완료 성공 원본 반복 회수 없음. 신규 완료 7 SUCCESS: unused48671325785, dispatcher48671325672, reception48671325981, freight48671326008, dependency48671325709, XLSX48671325724, interaction48671326066. compile48671325657 FAILURE. 해당 운영 SHA 전체12개 success10/failure2/cancelled0/in_progress0. 기존 layout48671325597 실패 포함.

**MC-01-E 최신 관련 혼합:** interaction48671326066 / Windows149597850536 SUCCESS, Linux149597850978 SUCCESS metadata(quick 관련 단계 skip, 원본 미회수). 실제 learning scope true related-or-unknown, boundary_full=false, opt1/debug1, debug_assertions=true/overflow_checks=true, DA_TEST_PROFILE_ARGS=--config profile.test.package.bando-data-access.opt-level=0. 기존 cache hit 약346MB. 주요 Cargo Finished egui/DA 의존성299s + DA 독립31.67s =330.67s, compile행3. 핵심 학습19/0/0 138.44s, 전체125 결과행/517 합산 pass/0 fail(고유 함수 수 아님). 실제 Worker start orders62/contexts2/prior_general_consumed20, finish pending0/general_prior20/general_new0/preserved_diagnostic=true/client_reserved0/matched62/revision2/approval=false. 로그 시작23:20:06.2418298Z~마지막 경고23:29:36.5989103Z =570.3570805s(570.36s, 정식 job duration 아님). 전체 workflow 생성~종료576s(대기 포함). Rust warnings egui test27/DA lib test8/DA lib2, Node20 deprecation 잔존.

| 관련 혼합 | 기존 e9d6a51d 공식 기록 | 신규 ed51cc6a |
|---|---:|---:|
| egui/DA 의존성 Cargo Finished | 361s | 299s |
| DA 독립 Cargo Finished | 40.06s | 31.67s |
| 주요 컴파일 합 | 401.06s | 330.67s |
| 핵심 학습19 | 173.03s | 138.44s |
| Windows 로그 구간 | 691.18s | 570.36s |

기존 대비 로그 구간 관측 감소120.82s/17.48%, 관련300s 목표 초과270.36s. 다른 SHA/runner/변경 소스이며 특정 최적화 단독 인과 및 안정 절감률 아님. 기존 DA177→40.06s 및 일반 warm211.28s 공식 증거 유지. MC-01-D CLOSED 재개방 금지, MC-01-E PARTIAL 유지.

**최신 전체 및 Error/Warning0:** compile48671325657/job149597849715의 Compile current Windows egui source 단계 SUCCESS, Mandatory popup geometry and editor placement contracts 및 Mandatory shared design ownership and rendered control contracts FAILURE, 후속 필수 검사 다수 skipped. 전체 게이트 실패이며 compile 자체 성공과 구분. unused48671325785 Windows149597849551/Linux149597849809 success metadata는 좁은 기존 진단 게이트 성공으로 전체 Warning0 아님. layout 실패 기존 기록 유지. 소스 결함 상세 원본 감사 및 수정은 타 차수 책임, 이번 최적화 결함으로 귀속하지 않음. 최신 정식 전체20/full/PR/dispatch 성공 신규 미발견(조회 이력 기준).

**D05 / CT-01-E / CI-06:** UI-16F 공유 DA 변경은 무관 혼합 비적격이므로 XLSX 성공 metadata만 추가, 관련 성공 원본 반복 회수 없음. 정상8 PASS+정밀2 skip 신규 증거0. UI-16F 단일 업무 반영의 실제 자동 결과12개 success10/failure2 확정, 이전 동일 업무 반영 횟수/비교 가능한 실제 CI 비용 부재로 절감효과 미확인. CI-01 PARTIAL, CI-04 PATCH(ordinary owner handoff 기존 증거 유지), D05/MC-01-E/CT-01-E/CI-06 PARTIAL. CI-00/03, D01~04, MC-01-D, CT-01-C CLOSED 및 보류 구조 개선 유지. 신규 확정 최적화 결함 없음. 최신 전체 성공 및 Error/Warning0 미달, exact-SHA 보안/배포 승인 승계 없음.

이번 갱신은 docs/ci-test-routing.md MC-01-E 상태표 설명1행 및 본 절만 추가, 기존 이력 보존. 기존 blob/tree/commit 및 expected_sha CAS(force=false), [skip ci]. 운영/CI 설정 수정, 검사 재실행, 추가 빌드, 수동 CI, 시험용 커밋, 신규 검증 시스템, 타 차수 수정 및 Work 없음.


### 279차 후속 — CT-01-E 신규 자동 취소 비용 증거 (2026-12-11)

직전 증거 커밋69a3b6b2 이후 실제 MAIN 순서 89666687ef4cf6ef128277b8c495cc62089523fe(UI-16G, 7파일, 23:42:11Z 자동 run 생성), 247ddd88f235fc140775e0e35b6d0240108e52db(UI-16H 일괄 연결/해제, 7파일, 23:50:45Z), 74143b4de51c51ebfb3af055d232c766f8a5d2eb(UI-16H 보완, 3파일, 23:52:06Z). 각 SHA별 push workflow metadata 조회 결과(시점 스냅샷, UTC):

| SHA | 실행 | success | failure | cancelled | pending/in_progress |
|---|---:|---:|---:|---:|---:|
| 89666687 | 13 | 11 | 1 | 0 | 1 |
| 247ddd88 | 13 | 4 | 1 | 6 | 2 |
| 74143b4d | 9 | 5 | 0 | 0 | 4 |

**CT-01-E:** UI-16H 두 실제 push의 run 생성 간격81s. 앞선 247ddd88 취소 workflow6개의 jobs metadata에서 runner 배정 및 cancelled 결론의 실제 start~completed 경과를 집계(과금 또는 CPU 시간 아님).

| Workflow / run | 취소 Job ID | 경과초 |
|---|---|---:|
| unused / 48676219731 | 149614834447 | 76 |
| interaction / 48676219639 | jobs[] | 미확인(합계 제외) |
| cell navigation / 48676219747 | 149614833691 | 95 |
| compile / 48676219806 | 149614834990 | 73 |
| release projection / 48676219902 | 149614834521 | 95 |
| dependency / 48676219775 | 149614833997,149614834455,149614834522,149614834531 | 95+94+82+95 |
| 취소 Job8 합 | | 705 |

추가로 취소 workflow 내 이미 성공한 Job3(8+14+14=36s), 실패 Job1(unused Ubuntu149614833935,66s)은 취소 비용705s와 분리. skipped 및 runner 미배정 제외. 취소 원인과 비용 회피 가능성/같은 업무의 단일 반영 대안 비용은 입증하지 않음. 기존 5116be66 취소223 runner-seconds는 과거 별도 관측으로 재사용하되 직접 비교/절감률 산정 금지. 실제 원자적 업무 반영 규율의 순절감 효과 미확인, CT-01-E PARTIAL. CT-01-C CLOSED, CT-01-D BLOCKED 유지. 타 차수 반영 방식 자체를 결함으로 확정하지 않음.

**나머지:** 89666687/247ddd88은 공유 DA 및 업무 변경으로 D05 무관 혼합 비적격. 89666687 XLSX48674893723 SUCCESS와 247ddd88 XLSX48676219762 FAILURE는 metadata만, 원본 미회수; 최신74143b4d에서는 XLSX run 없음. 신규 일반/관련 성공 실측 원본은 interaction48674893655 in_progress, 48676219639 cancelled, 48676428952 pending으로 미확보. 최신 compile48676428973 in_progress, 이전89666687 compile48674893793 failure. 최신 정식 full/PR/dispatch 신규 없음. 이전 layout 실패와 다른 SHA의 success를 동일 SHA 복구나 배포 승인으로 승계하지 않음. 기존 211.28s/570.36s/DA31.67s 유지. D05/CI-01/MC-01-E/CT-01-E/CI-06 PARTIAL, CI-04 PATCH 및 기존 종결/보류 유지. 신규 확정 최적화 결함 없음; 타 차수 실패 원본/수정 범위 제외.

docs/ci-test-routing.md CT-01-E 설명1행 및 본 절만 갱신, 기존 이력 유지. 기존 blob/tree/commit, expected_sha CAS(force=false), [skip ci]. 신규 검사/빌드/수동 CI/시험용 커밋/기존 성공 원본 반복/운영 및 CI 변경/Work 없음.

### 279차 후속 — UI-16G 신규 완료 혼합 프로파일 편차 (2026-12-11)

직전 ece6e234 이후 운영 SHA 추가 없음. 89666687ef4cf6ef128277b8c495cc62089523fe interaction48674893655 23:55:31Z SUCCESS 신규 완료. Windows149610226565 SUCCESS 원본 최초 회수, Linux149610226730 SUCCESS metadata(sender diagnostic skipped). learning=true related-or-unknown, boundary_full=false, opt1/debug1, 독립 DA opt0, 기존 cache exact hit 약346MB. compile행3, 결과125행/합산517 pass/0 fail(고유 수 아님), 핵심 학습19/0/0. 실제 Worker start62 orders/2 contexts/prior20; finish pending0/general_prior20/general_new0/preserved_diagnostic=true/client_reserved0/matched62/revision2/approval=false. 로그 첫23:42:16.1027547Z~마지막23:55:29.4435181Z =793.3407634s(정식 job duration 아님).

| 관련 혼합 | 기존 ed51cc6a | 신규 89666687 | 차이 |
|---|---:|---:|---:|
| egui/DA 의존성 Cargo Finished | 299s | 412s | +113s |
| DA 독립 Cargo Finished | 31.67s | 45.04s | +13.37s |
| 주요 컴파일 합 | 330.67s | 457.04s | +126.37s |
| 핵심 학습19 | 138.44s | 207.64s | +69.20s |
| 기타 미분리 | 101.25s | 128.66s | +27.41s |
| 로그 구간 | 570.36s | 793.34s | +222.98s |

관측 +39.10%, 관련300s 목표 +493.34s. 기존691.18/570.36s 및 DA40.06/31.67s 증거 보존. 동일 cache/profile이나 다른 SHA/runner/source/작업량이므로 최적화 퇴행 또는 인과 단정 금지. Rust egui test27/DA lib test8/DA lib2 warnings 및 Node20 deprecation 잔존. MC-01-D CLOSED(177→40.06s 기존 근거), MC-01-E PARTIAL(일반211.28s 유지, 3/5분/full/Error·Warning0 미충족).

신규 metadata: 247ddd88 reception48676219687 SUCCESS, freight48676219729 FAILURE; 74143b4d cell48676428924 SUCCESS, interaction48676428952 in_progress. 89666687 전체13 success12/failure1; 247ddd88 전체13 success5/failure2/cancelled6; 74143b4d 전체9 success6/in_progress3. freight 실패 상세 원인 미회수/타 차수 수정 제외. D05 무관 혼합/최신 정식 full/PR/dispatch 신규 없음. CT-01-E 기존705 runner-seconds 유지, 순절감 근거 없음. D05/CI-01/MC-01-E/CT-01-E/CI-06 PARTIAL, CI-04 PATCH, 기존 CLOSED/보류 유지. 신규 확정 최적화 결함 없음. exact-SHA 보안/배포 승인 승계 없음.

문서 MC-01-E 설명1행 및 본 절만 갱신, 기존 원자적 commit/CAS(force=false)/[skip ci]. 기존 성공 원본 반복, 추가 빌드, 수동 CI, 신규 검증, 운영/CI 설정 수정 및 Work 없음.

### 279차 후속 — UI-16I 신규 자동 취소 비용 (2026-12-11)

직전 공식 기록945caa5a 이후 MAIN edfe652c7e0fb30d0f87a404da6edc813fb0c9e1(UI-16I 자동 귀속 및 견적 저장 연계,12파일, 자동 run 생성00:00:55Z), b4642026f7491184751840e3e21bb06944152702(UI-16I 직접 선택/견적 비교 범위 정적 보완,6파일,00:02:38Z) 반영. 간격103s. 조회 시 edfe652c 전체13 success3/failure2/cancelled2/in_progress6; b4642026 전체12 in_progress6/pending5/queued1. 이전74143b4d 전체9 success7/failure1/in_progress1(48676428952), compile48676428973 source compile PASS, popup geometry/shared design rendered contracts FAIL, 후속 필수 검사 skipped, dependency48676428925 SUCCESS metadata.

**CT-01-E 신규 증거:** edfe652c compile48677703068/job149620006674 runner 배정, cancelled, 00:01:08Z~00:02:43Z=95s. 같은 workflow 성공 Job149620006265 7s 및149620006758 11s는 취소 비용과 분리. skipped 제외. interaction48677702854 cancelled/jobs[] 비용 미확인 제외. UI-16H 기존 취소8/705s와 합산 관측 취소9/800 runner-seconds(별개 SHA/업무, 중복 없음), 과금/CPU 시간 또는 회피 가능 비용 아님. 후속 보완 push와 시간상 일치하나 취소 원인 및 단일 반영 대안 비용 미입증. CT-01-E PARTIAL, CT-01-C CLOSED/D BLOCKED 유지.

**나머지:** 신규 두 SHA 모두 공유 DA/rules 변경이 있어 D05 무관 혼합 비적격, XLSX 미완료. edfe652c dispatcher48677703011 및 release projection48677702906 FAILURE metadata만 확인, 원인 감사/수정은 타 차수 범위. 신규 성능 성공 원본 및 정식 full/PR/dispatch 없음. 기존 일반211.28s/관련793.34s 및 이전570.36s/DA 기존40.06s·최신45.04s 재사용. D05/CI-01/MC-01-E/CT-01-E/CI-06 PARTIAL, CI-04 PATCH 및 기존 CLOSED/보류 유지. 신규 확정 최적화 결함 없음. exact-SHA 보안/배포 승인 승계 없음.

문서 CT-01-E 설명1행 및 본 절만 갱신, 원자적 commit/expected_sha CAS(force=false)/[skip ci]. 기존 성공 원본 반복, 추가 빌드, 수동 CI, 신규 검증, 운영/CI 설정 변경, Work 없음.

### 279차 후속 — UI-16I 추가 완료 취소 Job 증거 (2026-12-11)

직전58392400 이후 운영 SHA 추가 없음. edfe652c7e0fb30d0f87a404da6edc813fb0c9e1의 신규 완료 취소 workflow3개 jobs metadata 최초 회수. 기존 compile149620006674(95s) 및 interaction jobs[] 재회수/중복 합산 없음.

| Workflow / run | 신규 취소 Job | Runner 경과초 |
|---|---|---:|
| unused / 48677702817 | 149620005771 | 106 |
| reception / 48677702849 | 149620006298 | 106 |
| dependency / 48677703115 | 149620006218,149620006583,149620006677,149620006710 | 117+117+105+117 |
| 신규 합계 | 6개 | 668 |

모두 runner 배정 및 cancelled 결론, 실제 start~completed 기준. 추가로 위 workflow의 성공 Job3(80+9+18=107s), 실패 Job1(52s)은 취소 비용 제외. UI-16I 총 취소 Job7/763s(95+668), UI-16H 기존 Job8/705s와 누적15/1468 runner-seconds. 과금/CPU/회피 가능 시간 아님. 원자적 업무 단위 반영의 순절감 비교 및 취소 원인 미입증, CT-01-E PARTIAL, CT-01-C CLOSED/D BLOCKED 유지.

조회 시 edfe652c 전체13 success3/failure5/cancelled5/미완료0; b4642026 전체12 success4/failure6/in_progress1/pending1(운임48677959608, interaction48677959617); 이전74143b4d 전체9 success7/failure1/in_progress1(48676428952). b4642026 신규 실패 release48677959267, unused48677959208, compile48677959252, XLSX48677959262, dispatcher48677959188, dependency48677959227; 원인 원본 미회수, 타 차수 상세 감사 및 수정 제외. 최신 보안 전체 PASS 및 full 성공 증거 없음, exact-SHA 승인 승계 없음. 신규 적격 일반/관련 성능 성공 원본 없음, D05 무관 혼합 비적격 및 full/PR/dispatch 신규 없음. 기존 일반211.28s/관련793.34s/DA45.04s 등 유지. D05/CI-01/MC-01-E/CT-01-E/CI-06 PARTIAL, CI-04 PATCH 및 기존 CLOSED/보류 유지. 신규 확정 최적화 결함 없음.

문서 CT-01-E 설명1행 및 본 절만 갱신, 원자적 commit/expected_sha CAS(force=false)/[skip ci]. 기존 성공 원본 반복, 추가 빌드, 수동 CI, 신규 검증, 운영/CI 변경 및 Work 없음.

### 279차 후속 — UI-16H 보완 신규 완료 혼합 프로파일 (2026-12-11)

74143b4de51c51ebfb3af055d232c766f8a5d2eb interaction48676428952 00:09:21Z SUCCESS 신규 완료. Windows149617398524 SUCCESS 원본 최초 회수, Linux149617399218 SUCCESS metadata(sender diagnostic skipped). learning=true related-or-unknown, boundary_full=false, opt1/debug1, DA 독립 opt0, 동일 cache exact hit 약346MB, compile행3. 결과125행/합산517 pass/0 fail/0 ignored(고유 검사 수 아님), 핵심 학습19/0/0. 실제 Worker start62 orders/2 contexts/prior20, finish pending0/general_prior20/general_new0/preserved_diagnostic=true/client_reserved0/matched62/revision2/approval=false. 첫 로그23:55:35.4752401Z~마지막00:09:19.7348191Z=824.259579s(정식 Job duration 아님).

| 관련 혼합 | 이전89666687 | 신규74143b4d | 관측 차이 |
|---|---:|---:|---:|
| egui/DA 의존성 Cargo Finished | 412s | 415s | +3s |
| DA 독립 Cargo Finished | 45.04s | 45.77s | +0.73s |
| 주요 컴파일 합 | 457.04s | 460.77s | +3.73s |
| 핵심 학습19 | 207.64s | 232.09s | +24.45s |
| 기타 미분리 | 128.66s | 131.40s | +2.74s |
| 로그 구간 | 793.34s | 824.26s | +30.92s |

관측 +3.90%, 관련300s 목표 +524.26s. 기존 혼합691.18/570.36/793.34s 및 DA40.06/31.67/45.04s 보존. 동일 cache/profile이나 다른 SHA/runner/source/작업량으로 인과 및 최적화 퇴행 단정 금지. egui test27/DA lib test8/DA lib2 warnings 및 Node20 deprecation 유지. MC-01-D CLOSED(기존177→40.06s), MC-01-E PARTIAL(일반211.28s 유지, 3/5분/full/Error·Warning0 미충족).

74143b4d 전체9 success8/failure1 완료. b4642026 조회 시 전체12 success4/failure6/in_progress2(운임48677959608, interaction48677959617). 문서 CAS 준비 중 새 운영 MAIN19ac9a4ad520f0824b6726619babab794d5b5b4c(UI-16J,9파일) 확인, c3d474a4와 비교해 추적표 변경 없음. 해당 SHA 신규 자동13 success1/failure2/in_progress8/pending2, dispatcher48679258959 및 release48679259388 failure metadata만 확인. rules 변경으로 D05 무관 혼합 비적격. 신규 정식 full/PR/dispatch 증거 없음. 실패 상세 원인 및 타 차수 수정 제외. CT-01-E 기존 취소15/1468 runner-seconds 유지, 순절감 신규 근거 없음. D05/CI-01/MC-01-E/CT-01-E/CI-06 PARTIAL, CI-04 PATCH 및 기존 CLOSED/보류 유지. 신규 확정 최적화 결함 없음, exact-SHA 보안/배포 승인 승계 없음.

최신 MAIN 기반 문서 MC-01-E 설명1행 및 본 절만 갱신, 원자적 commit/expected_sha CAS(force=false)/[skip ci]. 기존 성공 원본 반복, 추가 빌드, 수동 CI, 신규 검증, 운영/CI 변경 및 Work 없음.

### 279차 후속 — UI-16J 신규 취소 Job 증거 (2026-12-11)

직전955125b0 이후 운영 MAIN b94356228cfaf8baf8f270ea824215b988fb92d4(UI-16J 상품 확인 우선순위 및 기존 내부 문의 보호 재사용,4파일). 최초19ac9a4ad520f0824b6726619babab794d5b5b4c 자동 run 생성00:10:57Z, 보완00:13:12Z, 간격135s. 기존 추적표 변경 없음 확인. 신규 완료 취소 workflow2개 jobs metadata 최초 회수.

| Workflow / run | 신규 취소 Job | Runner 경과초 |
|---|---|---:|
| reception / 48679259153 | 149625436098 | 135 |
| dependency / 48679258863 | 149625434869,149625435287,149625435487,149625435519 | 136+135+147+149 |
| 신규 합계 | 5개 | 702 |

runner 배정 및 cancelled 결론, 실제 start~completed 기준. 위 workflow의 성공 Job3(84+17+16=117s)은 취소 비용 제외. 기존 UI-16H 8/705s, UI-16I 7/763s와 중복 없는 누적20/2170 runner-seconds. 과금/CPU/회피 가능 시간 아님. 업무 단위 반영의 순절감 비교 및 취소 원인 미입증, CT-01-E PARTIAL, CT-01-C CLOSED/D BLOCKED 유지.

조회 시 b4642026 전체12 success4/failure8/미완료0(신규 interaction48677959617 및 freight48677959608 FAILURE); 19ac9a4a 전체13 success3/failure6/cancelled2/in_progress2; b9435622 전체11 success3/failure4/in_progress3/pending1. 최신 dispatcher48679597768, release48679597802, compile48679597738, XLSX48679597688 failure metadata만 확인. 원인 원본 미회수, 타 차수 상세 감사 및 수정 제외. rules 변경으로 D05 무관 혼합 비적격. 신규 적격 일반/관련 성능 성공 원본 및 정식 full/PR/dispatch 없음. 기존 일반211.28s/관련824.26s/DA45.77s 유지. 최신 full/Error·Warning0 미충족, exact-SHA 승인 승계 없음. D05/CI-01/MC-01-E/CT-01-E/CI-06 PARTIAL, CI-04 PATCH 및 기존 CLOSED/보류 유지. 신규 확정 최적화 결함 없음.

문서 CT-01-E 설명1행 및 본 절만 갱신, 원자적 commit/expected_sha CAS(force=false)/[skip ci]. 기존 성공 원본 반복, 추가 빌드, 수동 CI, 신규 검증, 운영/CI 변경 및 Work 없음.

### 279차 MC-01-E — 승인된 관련 Windows test LTO 최소 개선 (2026-12-11)

사용자 승인: 기존 Windows 관련 검사 분기에서만 LTO off 및 cache 접미사 구분. 기준 MAIN eaa8f6ddaaf6d95e05d3be045ab4e6937a88ee0f, 기존 workflow blob 4e0bc55995a57e1edafb4ce8a3cd5f33fa47383f. 일반 warm211.28s(87+29.89+5.09+89.30), 관련 최신 warm824.26s(415+45.77+232.09+131.40), DA177→40.06s 종결 및 취소20/2170s 기존 증거 재사용. Cargo Finished 구간은 명령 준비/컴파일/링크를 포함하며 LTO 단계 자체 비용은 미계측. Cargo test 기본 lto=false는 opt1/복수 codegen unit에서 local Thin LTO 가능, off는 비활성화. 최적화 수준1을 유지하고 LTO 비용만 줄이는 후보이며 실제 순절감과 Worker 성능 미확정.

기존 Select existing Windows test profile의 DA 혼합 분기(일반 MAIN push AND boundary_full=false AND learning scope=true AND level1)에 CARGO_PROFILE_TEST_LTO=off를 GITHUB_ENV로 추가하고 debug_cache_suffix=-debug1-ltooff 및 명시 출력 추가. TEST_DEBUG_CACHE_SUFFIX 기록 위치만 해당 분기 뒤로 이동. 일반 opt0/debug1 기존 key, 관련 opt1/debug1-ltooff 별도 key, PR/명시/full/stage/release/unknown 기존 key 및 profile 유지. LTO는 패키지별 override가 아닌 해당 Job의 test profile 전체에 적용(egui 및 의존성, DA 독립 호출도 해당; DA package opt0 유지). 기존 cache action/target/workspace, Cargo fingerprint 및 fallback 정책 유지. 새 key 최초 miss/fallback과 후속 hit 구분; 새 외부 의존성 재컴파일 비용 가능. Linux recognition 및 독립 compile/security/workbook 등 다른 Job/Workflow, manifest/release profile, 운영 소스, debug assertions/overflow, 기존 일반18/관련19/전체20 및 모든 Cargo 명령/필터/발견/실패/순서/fixtures/Worker current_exe 및 600s 완료 계약 불변. scope classifier 및 trigger/concurrency/timeout 불변. 기존 selector 블록만 역변환 시 workflow 전체 원문 일치. 별도 실행·신규 검사 없음.

MC-01-E PARTIAL/LTO PATCH: 관련 개발 test LTO off 소스 반영, 최초 적격 관련 자동 CI와 후속 warm의 실제 profile/cache/기존 검사/학습 Worker/컴파일+전체 시간 및 오류·경고 증거만 회수하여 순절감과 무결성 판정. CI-only 구현 커밋 자체는 기존 classifier상 일반 opt0 경로이며 관련 LTO off 실증 아님. 기존 목표 관련300s 대비 최신824.26s, egui 구간415s 전부 제거 가정에도 나머지409.26s로 LTO 단독 목표 충족 보장 없음. 순절감 없거나 검사/Worker 악영향 확인 시 기존 설정 원복 검토. D01~04/MC-01-D/CT-01-C CLOSED, D05/CI-01/CT-01-E/CI-06 PARTIAL, CI-04 PATCH, 보류 구조 개선 유지. 기존 exact-SHA 보안/배포 승인 승계 없음. 두 파일만 단일 정상 commit, 기존 자동 CI만 발동. 추가 빌드/수동 CI/신규 검증/기존 검사 반복/운영 소스 변경/Work 없음.

### 279차 MC-01-E — 승인된 기준 송하인 중복 분석 제거 (2026-12-11)

사용자 승인: replay_common_profiles_with_current 기존 sender 분기에 !include_trace && profile == weights::BASELINE 조건만 추가. 기준 MAIN 6100485f1285adc2541e5140ff7585979954fcfe, recognition/mod.rs blob dd60a5111d969d62986a0335d0b00bf4e8f58f56. 기존 관련 학습19개 그룹232.09s 및 Worker62주문/2문맥/기존 소비20/신규 소비0/미승인 증거 재사용. 그룹 전체 경과시간이며 송하인/Worker 단독 시간 아님. 기존 최초 prepare_sender(raw,state,client,false,BASELINE,&official) 결과를 같은 원문·동결 state·client·공식 주소 근거·전체 Profile·trace=false일 때에만 재사용. 기존 prior.is_some() 분기 불변. Profile의 기존 PartialEq/Eq에 테스트 전용 sender_direction_trial 포함. 동일 baseline 준비 2→1회(해당 평가 1회 기준), 송하인 대상 없는 자료는 기존 조기 반환으로 시간 절감 제한 가능. 개별 호출 감소는 전체 학습 시간 감소율 아님.

기존 sender=None 출력 분기 재사용: senderContext clone 및 원문 UTF-16 senderIsolationSpans 계산 동일, trace=false의 audit 빈 배열, 그룹/fields/headings는 기존 attach에서도 직접 출력하지 않음. 다른 profile 및 trace=true의 기존 독립 분석, 격리 범위 불일치 guard, 공통 후보/정책별 평가/좌표 복원/실패 후 pool 정리/observe, 기존 학습 정답·cohort·원장·승인·Worker/current_exe/600s 완료 계약 및 모든 검사 의무 유지. 기존 계측 참조 정적 대조에서 해당 중복 호출 수를 고정한 검사 계약 발견되지 않음(완전한 실행 증명 아님). 한 조건만 역변환하면 Rust 파일 전체 원문 일치. 신규 함수/캐시/엔진/테스트 없음. CI 설정 변경 없음. LTO off PATCH 유지; line-tables-only, Codegen Units32, 링커 변경, 직접 실행/교차 Step 목록 공유 보류. 주문 내역 중복 후보 별도 미승인, 기존 D03/D04 CLOSED 범위 변경 없음.

MC-01-E PARTIAL/송하인 개선 PATCH: 실제 결과 동일성, 전체 시간 및 학습 구간 순절감 미실측. 기존 자동 CI만 발동; 이번 변경은 인식 엔진 관련 범위이며 LTO off와 송하인 개선이 함께 적용될 수 있으므로 관측 순효과를 두 변경의 개별 인과 효과로 귀속하지 않음. 최초 캐시 miss/fallback과 후속 hit 구분. 기존 180/300s 목표, 최신 full/Error·Warning0 및 exact-SHA 보안 계약 유지. D05/CI-01/CT-01-E/CI-06 PARTIAL, CI-04 PATCH, D01~04/MC-01-D/CT-01-C CLOSED 유지. 운영 소스 한 줄과 공식 추적표만 단일 정상 commit, 추가 빌드/수동 CI/신규 검증/기존 검사 반복/Work 없음.

### 279차 MC-01-E — 승인된 고정 정규표현식 8개 반복 컴파일 제거 (2026-12-11)

사용자 승인 범위: recognition/mod.rs 기존 고정 regex 8개만 OnceLock 재사용. 기준 MAIN c8d86a391e4e12032e35089ad82af0813b54d8b0, 기존 source blob 79316968c5a3f19cb84e5399636e271704c25563. phone_regex, recipient_label은 기존 Regex 반환 타입과 호출부를 유지하며 get_or_init 후 clone(컴파일된 읽기 전용 내부 상태 공유); address_begin의 prefix/postal marker, non_recipient_field_prefix의 other field label, collect_document_view의 note_label/detail/field_marker는 기존 함수 내 OnceLock 참조 사용. 총 8개 기존 컴파일 지점만 변경. format!의 송하인 라벨은 동일 상수이며 초기화는 기존 평가 위치에서 lazy 수행, 기존 단락 평가 순서/조건부 marker 접근 유지. 패턴 및 expect 문구 그대로; 동적 읍면동 패턴과 explicit_recipient_span/address_info 등 추가 후보 미변경. 프로세스 수명 동안 고정 compiled regex 보유, 주문/카탈로그/학습 데이터 보관 없음. 기존 OnceLock 관례 재사용, 신규 캐시 시스템/의존성/함수 없음.

8개 변경 블록 역변환 시 Rust 파일 전체 원문 일치. 기존 sender BASELINE 재사용, 원문 UTF-16 좌표·판정·정답·원장·Worker·기존 검사/CI/profile/cache 정책 불변. 정적 소스 대조이며 실제 실행 결과 동일성·순절감 미확정. 232.09s는 기존 학습19개 그룹 전체 시간, regex 단독 시간 아님. 각 패턴 최초 접근 시 한 번 컴파일 후 재사용(별도 프로세스/Worker는 독립 초기화); clone 비용 및 상주 메모리와 동시 검색 영향 가능. 기존 자동 CI에서 LTO/송하인/regex 변경 합산 효과만 판정 가능, 개별 인과 절감량 미확정. 원문 좌표·상품 인덱스·동결 자료 변환 및 기타 보류 후보 미구현.

MC-01-E PARTIAL/regex PATCH, 기존 LTO·송하인 PATCH 유지. D01~04/MC-01-D/CT-01-C CLOSED, D05/CI-01/CT-01-E/CI-06 PARTIAL, CI-04 PATCH 유지. 기존 180/300s 목표와 최신 full/Error·Warning0, exact-SHA 보안 의무 유지. 운영 소스 및 공식 추적표 두 파일만 단일 정상 commit, 기존 자동 CI만 발동. 신규 검증/기존 검사 반복/추가 빌드/수동 CI/Work 없음.

### 281차 CT-01-D — MAIN 직접 반영과 자동 checkpoint 분리 (2026-12-11)

사용자 B안 승인: MAIN 직접 반영 유지. 중간 단일 commit push에 [ci defer] 표시, 완료 [ci checkpoint] 또는 무표시 MAIN push는 안전 기본값 전체 검사. 기존 14개 자동 개발/보안 workflow와 ci-precision-scope.sh, 본 추적표만 변경. 기준 MAIN eece2cbdd66f9b0c7c1873f77916595630682568, 병렬 문서 반영 009c81df462276315829e39385d939354a249a1c 보존. 별도 branch/queue/ledger/신규 workflow/신규 검사/추가 빌드/수동 CI/Work 없음.

MAIN push의 기존 path filter를 제거하여 최종 push의 파일만으로 앞선 변경의 검사 의무가 사라지지 않게 함. PR path filter/dispatch/기존 job·step·실제 검사 명령/fixture·DB 격리/기존 퇴역 경계 유지. [ci defer]는 MAIN 단일 commit push(첫 commit ID=HEAD, 두 번째 commit 없음), force push 아님, checkpoint 표시 없음일 때만 보류. 불확실한 payload, 다중 commit, 무표시 및 checkpoint 우선은 전체 실행. 기존 문서-only [skip ci] 유지, 운영/CI 변경에는 금지. 중간 push는 compile, interaction, unused, dispatcher, reception/SQLite, projection, workbook, freight, cell, client, dependency security 총 16개 job 정의를 보류(매트릭스 포함 실제 job 수와 다름). Git history, UI terminology, conditional layout, category assignment, design ownership 기존 정적 job 유지. 기존 별도 연구/승인/운영 schedule workflow는 범위 밖.

기존 concurrency 그룹에서 defer push는 SHA별로 분리해 실행 중 또는 pending checkpoint를 취소하지 못함. checkpoint 간에는 기존 취소 정책 유지; 이전 취소/실패를 PASS로 처리하지 않고 동일 checkpoint SHA의 필수 job 성공이 종결 조건. 기존 경로별 자동 trigger를 제거한 checkpoint는 분류기의 직전 diff 대신 full=true/boundary_full=true를 사용. recognition-core가 같은 SHA에서 별도로 반드시 실행되는 MAIN checkpoint에서 기존 recognition_owner=true를 재사용해 dispatcher의 중복 인식 fallback을 제거; PR/dispatch 및 기존 classifier의 비-checkpoint 동작 유지. 학습 full 및 연구 경계 기존 검사 그대로, 기존 opt0/debug1/관련 opt1/LTO off/DA 명령 override 코드는 제거하지 않으나 MAIN checkpoint에서는 기존 full 프로파일 선택에 따라 개발용 경량 분기가 활성화되지 않음. 이는 승인된 전체 checkpoint 정책의 비용 tradeoff이며 순절감 미확정.

Packager security.rs source_ci의 exact SHA 및 같은 attempt의 history+RustSec3+Python+xlsx-resource 6개 실제 성공 계약 유지. 중간 push의 skipped Job/전체 workflow success 표시만으로 배포 승인 또는 업무 종결 금지. 최초 적용 커밋은 정상 [ci checkpoint] 자동 CI 대상; 이후 다른 차수도 명시 defer 규율을 채택해야 발동 횟수 감소. 무표시 커밋은 기존보다 더 많은 workflow를 실행할 수 있음. 신규 검사/수동 CI/성공 검사 반복 회수 없이 실제 후속 자동 defer 및 checkpoint 증거만 판정. CT-01-D PATCH, CT-01-E PARTIAL, MC-01-E PARTIAL, 기존 CLOSED/보안/기타 담당 상태 유지. 기존 경고·시간목표·exact-SHA 승인 승계 없음.

### 281차 CT-02-B — Windows compile / workbook MAIN 컴파일 소유권 통합 (2026-12-11)

사용자 승인: Compile gate의 기존 Windows compile Job에 Workbook MAIN 자동 검사 이관. 기준 MAIN c70069b904d4f11dabd6c2eecc564259139a59de. 기존 두 workflow와 로컬 composite action 한 파일 및 본 추적표만 변경. 신규 workflow/검사/별도 캐시/운영 Rust/DB 변경 없음.

Compile gate 및 Workbook은 Windows, 동일 stable toolchain pin, egui/DA manifest 및 lock, 기본 test profile(opt0), egui-app/target 조건 일치. Compile gate의 DA 명시 --target-dir과 Workbook의 CARGO_TARGET_DIR은 동일 루트. MAIN checkpoint의 기존 compile Job 말미에서 같은 Runner/checkout/target으로 Workbook을 호출; 별도 Workbook MAIN trigger 제거, PR/dispatch의 native-xlsx 이름·toolchain·기존 cache·precision 유지. shared local composite action(.github/actions/native-workbook-checks/action.yml)에 기존 정상8/정밀2/퇴역1 step의 Cargo 명령 및 순서를 그대로 이관, Windows 기본 shell을 pwsh로 명시, precision full 입력만 치환. PR action 변경 경로 추가. MAIN은 full='true', 기존 D05 PR/dispatch 분류 유지. 독립 native_workbooks harness, portable_ocr, production cargo check, packager, opt1 interaction, security exact-SHA 및 기타 workflow는 유지.

기존 compile_source가 실제 성공/실패한 경우 MAIN Workbook 호출은 !cancelled()로 앞선 실패에도 실행 가능; compile Job 실패를 성공으로 덮지 않음. 기존 workbook 내부 단계의 순차 실패 조건 유지. checkout/toolchain 실패, 취소/timeout 등으로 미실행이면 종결 불가. MAIN compile Job timeout은 기존45+Workbook25=70분 상한, PR/dispatch는 45분 그대로. 순차 통합으로 wall clock 증가 가능; 같은 target이라도 Cargo fingerprint/feature 및 production/test/integration harness 차이에 따른 추가 컴파일 가능, 실제 절감 미확정. 별도 native-xlsx MAIN 성공이 아니라 동일 SHA compile Job 내 workbook step 실제 성공 증거로 판정; PR/독립 실행 체크 이름 유지. 브랜치 보호 조회는 연결 권한403, 실제 required-check 계약 미확인; 사용자 설정 변경 없음. 이전 B안의 정적 gate 및 defer 규율 유지, 독립 보안 변경 없음.

CT-02-A DESIGN DONE / CT-02-B PATCH / CT-02-C Windows Tauri·DA 후속 설계 / CT-02-D Linux 후속 / CT-02-E PARTIAL(실측 대기). CT-01-D PATCH, CT-01-E/MC-01-E PARTIAL. 기존 D05 PARTIAL 등 종결/미종결 상태 유지. 기존 자동 CI에서 실제 compile/workbook 전체 실행 및 재컴파일 횟수/순효과만 회수. 이번 승인 단위 정상 [ci checkpoint] 커밋, 추가 빌드/수동 CI/신규 검증/기존 검사 반복/Work 없음.

### 281차 CT-02-C — Windows freight / client / backup / SQLite MAIN 컴파일 소유권 통합 (2026-12-11)

사용자 승인: 기존 Windows 4 Job을 verify-tauri.yml windows-native-sqlite MAIN checkpoint 한 Job으로 통합. 기준 MAIN 2d14080b4178a5eb754a0729b37e19d775db0fd0. 기존 workflow 3개, 기존 검사 실행부를 공유하는 로컬 composite action 3개 및 본 추적표만 변경. 운영 Rust/DB, 새 workflow/검사/별도 캐시 시스템/수동 CI/추가 빌드/Work 없음.

기존 Windows stable pin, 기본 test opt0, 명령 및 fixture 유지. Freight 12 steps, Client 3 steps, Backup 정상1/퇴역1(항상 false), Native SQLite 전체 lib 검사1 유지. 기존 실행부를 각 composite로 그대로 이관(Windows 기본 pwsh 명시 외 원래 run/순서/env/실패 조건 동일, 정적 역대조). MAIN 기존 Native SQLite 전체 lib 실행 후 freight/client/backup 3묶음 순차 호출, 각 호출은 !cancelled() 및 native_sqlite 실제 success/failure 조건으로 다른 묶음 실패에도 실행 가능하고 Job 실패를 성공으로 덮지 않음. 개별 묶음 내부의 실패 시 후속 step 미실행 및 freight fixture 생성 실패 시 Gateway 미실행 유지. runner.temp의 BANDO_EGUI_SHIPPING_FIXTURE_DB 및 BANDO_EGUI_BUSINESS_DB 기존 동일 파일 경로/step 범위 유지. I09 benchmark 비활성 유지. 독립 Linux receipt, 실제 SQLite 초기화/권한/이력/CAS/rollback/정답/테스트 명령 변경 없음.

MAIN에서 freight/client 별도 push trigger 제거, verify-tauri shared-native-backup은 push 제외. PR/dispatch의 기존 workflow·job 이름/기존 cache·timeout 유지, 해당 action 변경 경로만 PR filters에 추가. 통합 MAIN은 기존 freight의 separate-roots-v2 정책 및 기존 SQLite cache-targets=true 사용, src-tauri/target(DA 독립 및 Tauri), egui-app/target(명시 target-dir egui) 분리, 각 target 정리 1회. MAIN backup의 독립 DA manifest 유지, CARGO_TARGET_DIR만 기존 DA 공통 src-tauri/target으로 지정. PR/dispatch backup 독립 target 유지. 동일 fingerprint 재사용/캐시 용량 및 순절감 미확정. MAIN concurrency cancel-in-progress=false로 기존 freight 실행 중 취소 방지 보존(새 pending 대체 가능; 미실행/취소를 PASS로 취급 금지), PR cancel true, dispatch false 및 defer SHA 분리 유지. MAIN 통합 제한 시간 기존 35+30+45+25=135분 상한, 독립35/30/45/25 유지. 순차 wall clock 증가·단일 Runner timeout/취소 영향 확대 가능. 기존 branch protection 조회403로 실제 required-check 미확인, 설정 변경 없음.

CT-02-A DESIGN DONE / CT-02-B PATCH / CT-02-C PATCH / CT-02-D Linux 후속 / CT-02-E PARTIAL. CT-01-D PATCH 및 CT-01-E/MC-01-E PARTIAL, D05 및 기존 종결 상태 유지. 대상 MAIN Windows Job 4→1(CT-02-B 합산6→2 설계상), 실제 컴파일 횟수·순절감·검사 성공은 신규 적격 자동 CI에서만 회수. 통합 후 Windows egui target이 Compile gate와 여전히 별도 Runner인 점은 미종결 후보, 이번 승인 범위 외. 보안 exact-SHA 6 Job, opt1 학습, Release projection 및 기존 검사 책임 보존. 이번 승인 단위 정상 [ci checkpoint] 커밋, 신규 검증/추가 빌드/수동 CI/기존 검사 반복/Work 없음.

### 281차 CT-02-F — Windows 기본 프로파일 MAIN 컴파일 소유권 단일화 (2026-12-11)

사용자 승인: CT-02-B/C의 Windows Compile 및 SQLite 두 MAIN Job을 기존 egui-compile-gate.yml compile Job으로 통합. 기준 MAIN ac224c724a45cca8654c081403f653c645c504e2. 기존 workflow 2개, 기존 freight/client composite action 2개 및 본 추적표만 변경. 새 workflow/action/검사/의존성/캐시 시스템/운영 Rust/DB 변경 없음.

MAIN compile Job에서 기존 production check/Packager/Compile/Workbook에 이어 기존 Tauri 전체 lib 및 freight/client/backup 그룹 호출. 기존 native-workbook/freight/client/backup action 재사용, 모든 기존 Cargo 명령·순서·fixture env 보존. 기존 compile_source가 실제 success/failure이고 !cancelled()인 경우 각 그룹 호출, 앞선 독립 묶음 실패에도 시도하며 실패를 성공으로 덮지 않음. freight 내부 fixture 생성 실패 시 Gateway 미실행 유지. verify-tauri는 MAIN 독립 Linux receipt 유지, Windows native-sqlite 및 shared-native-backup PR/dispatch 기존 이름·검사·cache·timeout 유지. 별도 freight/client/workbook PR/dispatch 계약 유지. 보안 exact-SHA 6 Job, opt1 Interaction, Linux Release, lint 별도 유지.

MAIN DA 독립 manifest의 CARGO_TARGET_DIR을 egui-app/target으로 통일; freight/client action 내 Tauri manifest 전용 step의 CARGO_TARGET_DIR만 src-tauri/target으로 명시(각 8/1 step, 원래 환경과 동일). 해당 action의 독립 실행은 기존 상위 src-tauri/target 그대로, egui 명시 target-dir 및 runner.temp SQLite 파일/step 환경 보존. 기존 command 및 action 역대조 결과 target env 추가만 존재. Tauri/egui/Packager 의존성 그래프 분리, MAIN rust-cache 1회에 기존 세 root를 각각 지정, 기존 cache-targets=true 유지 및 새 조합 key 사용. PR/dispatch Compile 기존 cache key 및 45분 유지. 실제 fingerprint 재사용, cold miss, cache 크기/디스크 여유 및 순절감 미확정.

MAIN compile concurrency cancel-in-progress=false로 이관한 freight의 실행 중 취소 방지 유지; defer SHA 분리, PR cancel true, dispatch false 유지. pending 대체 가능성 및 취소/미실행은 PASS 아님. MAIN timeout 상한 기존 70+135=205분, 실제 runtime 아님. 단일 Runner의 디스크·장애·순차 wall clock/대기 증가 가능성 기록. branch protection 조회403 기존 제한 유지, 사용자 설정 변경 없음. 대상 Windows MAIN Job 2→1(CT-02-B/C/F 합산6→1, 전체 CI나 컴파일 절감률 아님). 기존 자동 CI의 실제 실행 및 순효과 확인 전 종결 금지.

CT-02-A DESIGN DONE / CT-02-B,C,F PATCH / CT-02-D Linux 후속 / CT-02-E PARTIAL. CT-01-D PATCH, CT-01-E/MC-01-E PARTIAL 및 기존 종결/미종결 상태 유지. 이번 승인 단위 정상 [ci checkpoint] 커밋, 기존 자동 CI만 발동. 신규 검증/추가 빌드/수동 CI/기존 검사 반복/Work 없음.

### 281차 CT-02-D — Linux receipt boundary MAIN 컴파일 소유권 통합 (2026-12-11)

사용자 승인: Linux 접수 경계 검사만 기존 migration-output.yml rust-core-batch MAIN checkpoint에 이관. 기준 MAIN 0e743beb2f925c0bcbe7050892737f4edc336349. 기존 workflow 2개 및 공식 추적표만 변경. reception-rust 기존 Cargo 명령 그대로, 기존 .cargo-target과 rust-cache shared-key 재사용, cache workspace에 reception manifest 경로 추가. 새로운 action/workflow/검사/캐시 시스템/운영 Rust/DB 변경 없음.

MAIN dispatcher의 기존 출력/integration/rules/recognition_owner 계약 및 PR/dispatch fallback 그대로. receipt 실행은 MAIN push, !cancelled(), 기존 Rust toolchain 설치 실제 성공 조건으로 앞선 독립 업무 검사 실패에도 시도; 기존 실패를 성공으로 덮지 않음. verify-tauri는 모든 Windows Job이 이미 PR/dispatch 전용이므로 MAIN push trigger 제거, 기존 receipt/backup/SQLite PR/dispatch Job 이름·명령·독립 target·cache·timeout 보존. 기존 PR path filters 유지. 이관된 receipt의 MAIN 실행 중 취소 방지를 위해 dispatcher cancel-in-progress는 PR만 true, MAIN/dispatch false. 기존 defer SHA 그룹 유지; pending 대체 가능, 취소/미실행 PASS 금지. MAIN timeout 상한 기존35+8=43분, PR/dispatch35분 그대로. 공통 cache workspace 추가는 PR/dispatch cache 구성에도 적용되며 검사 실행은 MAIN만 추가.

Linux recognition opt1 및 pinned reference engine, Release projection, egui cell navigation 및 force-warn lint, security exact-SHA 6 Job 독립 유지. 출력/integration/rules의 기존 동일 target 통합 재작성 금지. reception manifest 의존성 serde_json만 확인, 각 독립 Cargo.lock은 저장소에서 조회되지 않아 실제 해석 버전·feature·fingerprint 일치 미확정. 개별 receipt harness는 계속 컴파일. 대상 Linux MAIN Runner 2→1이며 순수 컴파일 절감률 아님. 순차 실행, cache miss/정리 효과, 실제 비용 및 완료 시간 미확정. branch protection 조회403 기존 제한 유지, 설정 변경 없음.

CT-02-A DESIGN DONE / CT-02-B,C,D,F PATCH / CT-02-E PARTIAL. CT-01-D PATCH, CT-01-E/MC-01-E PARTIAL 및 기존 종결/미종결 상태 유지. 기존 자동 CI 결과로만 실행·순절감·무결성 판정. 이번 승인 단위 정상 [ci checkpoint] 커밋, 추가 빌드/수동 CI/신규 검증/기존 검사 반복/Work 없음.

### 281차 AUD-02-B — MAIN 전체 검사와 독립 DA 컴파일 프로파일 분리 (2026-12-11)

사용자 승인: 전체 검사 범위 유지, 기존 MC-01-D 독립 DA opt0를 MAIN checkpoint에 재사용. 기준 MAIN 6d05b91f38f51b17ccc15b4792fbe0dd9802027f. 기존 egui-manual-classification-check.yml 프로파일 선택부 및 본 공식 추적표만 변경. ci-precision-scope.sh의 full/boundary_full/recognition_owner, 전체 학습 20개 및 실제 Worker/대량 A1000_B30/원장·감사 계약, egui opt1, debug assertions/overflow checks=true, 기존 DA 명령 및 PR/dispatch full 프로파일 유지. 운영 Rust/DB 변경 없음.

기존 관련 개발 Debug1/LTO off 조건과 기존 DA 명령별 --config profile.test.package.bando-data-access.opt-level=0 선택을 분리. MAIN push opt1/full boundary에서 동일 DA override 활성화, 기존 관련 개발 opt1 조건 유지. 일반 opt0는 기존대로 별도 override 없음. DA 단독 호출에만 기존 DA_TEST_PROFILE_ARGS 사용; egui 및 일반 의존성 전역 package override 없음. 전체 MAIN checkpoint는 기존 test-opt1-single-root-v2 키에 -daopt0 suffix 추가, 기존 관련 개발 -debug1-ltooff 및 PR/dispatch 키 유지. 기존 target/캐시 시스템 유지. 기존 Cargo 명령 정적 대조 동일. AUD-02-C Debug1/LTO off 전체 확대 및 egui opt0는 이번 승인 범위 밖.

MC-01-D 이전 관련 혼합 개발 관측 177s→40.06s는 재사용 근거이며 전체 checkpoint의 실제 절감량 아님. full에서 cache miss/compile/link/실행 시간, 실제 20개 학습 및 DA 성공, 기존 Error·Warning0/180·300s 목표, exact-SHA security 증거 미확정. AUD-02-A DESIGN DONE / AUD-02-B PATCH / AUD-02-C 설계 대기 / AUD-02-D PARTIAL. CT-01-D 및 CT-02-B/C/D/F PATCH, CT-02-E/CT-01-E/MC-01-E PARTIAL 및 기존 CLOSED 상태 유지. 직전 push diff로 검사 범위 완화 없음. 원자적 단일 정상 [ci checkpoint] 커밋, 기존 자동 CI만 발동; 신규 검증/기존 검사 반복/추가 빌드/수동 CI/Work 없음.

### 281차 AUD-02-C1 — MAIN 전체 검사 Debug1 재사용 (2026-12-11)

사용자 승인: 기존 Windows Interaction test Debug1을 전체 MAIN checkpoint까지 확대. 기준 MAIN 1412ac4040d3699dae04192ff920475527bd46db. egui-manual-classification-check.yml의 기존 Debug1 조건 한 줄 및 본 추적표만 변경. MAIN push에서 boundary_full 여부와 무관하게 기존 CARGO_PROFILE_TEST_DEBUG=1 설정 사용. 기존 cache suffix 조합 재사용으로 전체 MAIN key test-opt1-single-root-v2-debug1-daopt0. 기존 일반/관련 개발 key 및 PR/dispatch full profile 유지. 기존 LTO off는 관련 개발 boundary_full=false 분기에만 유지; 전체 checkpoint LTO 확대 금지. 기존 AUD-02-B 독립 DA opt0, egui opt1, debug assertions/overflow checks=true 및 전체 학습 20개, 실제 Worker current_exe/600s 완료 계약, A1000_B30, 원장/감사, 모든 검사 명령/범위/순서, CI trigger/concurrency/timeout 및 Release 불변.

정적 대조에서 Debug1과 cfg(debug_assertions)는 별개. 디버깅 정보 축소에 따른 진단 정보 감소 및 최초 cache miss/실제 compile/link/전체 실행 시간 미확정. 전체 Worker/학습 성능 및 무결성 실제 성공은 기존 자동 CI 증거로만 판정. 기존 279차 LTO off 단독 순절감 및 전체 적용 효과 미실증, AUD-02-C2 확대 보류. 기존 180/300s 목표, Error·Warning0, exact-SHA 보안 의무 유지. AUD-02-A DESIGN DONE / AUD-02-B,C1 PATCH / AUD-02-C2 BLOCKED(확대 근거 부족) / AUD-02-D PARTIAL. CT-01-D, CT-02-B/C/D/F PATCH, CT-02-E/CT-01-E/MC-01-E PARTIAL 및 기존 종결 상태 유지. 신규 검사/추가 빌드/수동 CI/기존 검사 반복/운영 코드 변경/Work 없음. 정상 단일 [ci checkpoint] 원자적 커밋, 기존 자동 CI만 발동.

### 281차 AUD-04-B — 동일 Windows egui test binary 컴파일 실패 재시도 최소 차단 (2026-12-11)

사용자 승인: 기존 최초 egui --bin bando-hub-egui --list 발견 명령으로 동일 대상 컴파일 실패만 판정, 별도 build/no-run/검사 추가 금지. 기준 MAIN 783ce8bed08b3e5b03016740ba697135ac4b05c7. 기존 compile workflow, workbook/freight/client composite 3개 및 본 추적표만 변경. 기존 명령 순서 및 Cargo 실행 횟수 정적 대조 동일(최초 list의 --message-format=json 출력 옵션만 추가). Cargo JSON 공식 계약 https://doc.rust-lang.org/cargo/reference/external-tools.html 활용. 기존 discovery는 MAIN에서 production check의 실제 success/failure 이후에도 시도, PR/dispatch는 기존 success 조건 유지. 정확히 egui-app/Cargo.toml manifest, bin target bando-hub-egui, rustc compiler-message error 및 E코드, build-finished success=false, Cargo nonzero가 모두 확인된 MAIN 동일 Job에서만 기존 GITHUB_ENV로 CI_EGUI_BIN_COMPILE_FAILED=true 설정 후 원래 실패 exit code 반환. 진단 rendered 로그 보존, 기존 test list 문자열/이름 대조 유지. 네트워크/의존성/링크/기타 미분류 오류, --test integration, production check 자체, assertion 실패 또는 다른 프로파일/Runner는 차단 근거 아님. 모호하면 기존 실행 유지. Job 초기 false, 다음 SHA나 Runner/PR/dispatch로 실패 상태 승계 금지.

기존 popup/shared design 및 Workbook egui 정상4+정밀1, Freight Gateway1, Client tag1 단계만 해당 flag에서 제외. 기존 full 조건/퇴역 false/fixture 생성 및 사용 순서 유지. 기존 portable_ocr integration 명령은 동일 순서의 별도 step으로 이동해 확정 egui bin 실패에도 독립 실행, 기존 DA 9개 step도 해당 실패 때 실행 가능(다른 검사 실패를 PASS로 처리하지 않음). 기존 brand deletion의 production/packager 명시 선행 성공 조건 유지. 기존 Tauri/Packager/Workbook integration/backup/보안/opt1/Linux 계약 유지. 각 composite 내부 기존 success 조건 및 독립 검사 간 기존 선행 실패 제약 유지; Workbook integration 자체가 실패하면 내부 후속 단계가 기존대로 생략될 수 있음. egui 첫 discovery 이후 발생한 실패/의존성 자체 실패는 이번 제한된 판정 범위 밖. 추가 분류 엔진/실패 DB/영구 캐시/신규 검증 없음. 차단된 step은 성공 실행으로 간주 금지, 최초 실패 유지.

AUD-04-A DESIGN DONE / AUD-04-B PATCH / AUD-04-C PARTIAL. 실제 JSON 진단/환경 전달/Composite skip 및 기존 자동 CI 전체 무결성/순절감 미실증. 최초 discovery 확대 및 독립 DA/OCR 실행으로 실패 Job 총시간 증가 가능, 컴파일 감소 보장 금지. AUD-02-B/C1 PATCH, C2 BLOCKED, CT-01-D 및 CT-02-B/C/D/F PATCH, CT-02-E/MC-01-E PARTIAL 및 이전 종결/미종결 상태 유지. 운영 Rust/DB/다른 차수 변경 없음. 단일 정상 [ci checkpoint] 원자적 커밋, 기존 자동 CI만 발동. 추가 빌드/수동 CI/신규 검증/기존 검사 반복/Work 없음.

### 281차 AUD-01 / AUD-05 — 공통 커밋 운영 규율 (2026-12-11)

사용자 승인: 전체 설계수집 차수에 적용할 기존 CT-01-C/D 운영 규율 확정, OCR exact-SHA 충돌 방지. 기준 MAIN abf34d4c3bab13a6d30d6270d228e1b472a57b32. 본 추적표가 상세 정책 단일 원본, AGENTS.md 공통 계약에서 참조 및 핵심 규칙 명시. 신규 정책 파일/자동 분류기/워크플로/보안 우회/운영 코드 변경 없음.

**커밋 선택 (모든 차수):**

| 표시 | 허용 범위 | 책임 |
| --- | --- | --- |
| `[ci defer]` | 동일 승인 작업의 불가피한 중간 MAIN 단일 비강제 push, checkpoint 표시 없음 | PATCH로 기록; 다음 실제 checkpoint에서 누적 변경을 검사 |
| `[ci checkpoint]` | 승인된 독립 작업의 실제 최종 변경, 통합 검증 경계 및 아래 예외 | 기존 전체 자동 CI 실행, 실제 최신 SHA의 검사 결과 회수 |
| `[skip ci]` | 코드/빌드/검사/보안/배포 입력을 전혀 변경하지 않는 순수 문서 및 증거 기록 | CI 증거 생성/승계 없음; 아직 검증할 누적 작업의 checkpoint 대용 금지 |
| 무표시 | 예외적인 안전 fallback | 전체 실행; 일상 운영 기본값으로 습관적 사용 금지 |

한 승인 작업은 소스와 공식 추적표를 가능한 한 한 원자적 commit으로 묶는다. 파일별/함수별/증거별 중간 commit을 만들기 위해 작업을 분할하지 않는다. 실제로 여러 변경이 필요한 동일 승인 단위에서만 defer를 사용한다. 한 번의 최종 commit으로 끝낼 수 있는 독립 작업은 checkpoint. 별도 승인 경계를 무단 합치거나 다른 차수 작업을 가져오지 않는다. 최신 MAIN/승인 범위 확인 및 expected_sha CAS(force=false), 충돌 시 재조회·양쪽 계약 보존. 다중 commit/force/불명확 event의 기존 full fallback 및 checkpoint 우선 유지. 기존 PR/dispatch/브랜치 정책 그대로.

defer 상태는 해당 작업 ID와 변경 SHA, 다음 남은 완료 경계를 기존 추적표 및 인계에 기록한다. 마지막 실제 변경 또는 필요한 미종결 상태/근거 정리를 포함한 명시 checkpoint에서 누적 변경 검사를 수행한다. 불필요한 빈 commit이나 단순 CI 재실행을 위한 반복 commit 금지. 다른 차수의 checkpoint가 실행되면 해당 SHA가 기존 defer 변경을 실제 포함하고 필요한 Job이 모두 실제 성공했는지 확인한 뒤 그 SHA와 검증 범위를 기록해 중복 실행하지 않는다. 사용자 승인·업무 종결·보안·배포 승인 자체를 자동 승계하지 않는다. 최종 변경이 아직 검증되지 않았으면 PATCH/PARTIAL 유지.

**보류 금지 및 exact-SHA 예외:** security/**, OCR 검토·승인 요청(특히 security/ocr/reviewed-runtime-request.json, reviewed-input-request.json), .github/workflows/** 및 검사/CI 라우팅·Action 계약, Cargo.toml/Cargo.lock 및 기타 의존성·감사 잠금/도구체인 변경, egui-app/packaging/**, PACKAGE_WINDOWS_EGUI.cmd 및 실제 배포/Release/승인 입력 변경은 실제 변경 commit에서 checkpoint. 단순 승인 기록도 승인 트리거/입력으로 사용되면 순수 문서 아님. 해당 경로가 포함된 혼합 변경도 checkpoint. 미분류 보안/승인 영향은 보수적으로 checkpoint. OCR portable 비교는 파일 경로 트리거와 비교 commit의 exact-security-ci를 요구하므로 이후 다른 SHA의 checkpoint로 해당 승인 실행을 대체할 수 없다. 승인 실행이 실패하면 보안 계약을 완화하지 않고 원인 및 승인 범위의 후속 경계를 사용자에게 보고한다.

Packager의 기존 exact-SHA history + RustSec 3 + Python + xlsx-resource 6 Job 실제 성공, 동일 저장소/attempt 및 최신 적격 실행 검증을 유지. PR PASS, 이전 SHA PASS, skipped job, defer commit 또는 문서-only skip의 전체 성공 표시로 승인 금지. 패키징/배포 대상은 실제 보안 증거가 있는 정확한 소스 SHA여야 하며, 최종 문서 skip 후 최신 HEAD를 그대로 패키징하려면 해당 HEAD의 별도 적격 증거 없이는 BLOCKED. 기존 보안 자동 취소로 승인 SHA가 성공하지 못한 경우도 BLOCKED; 새 승인/수동 실행 등 기존 보호 경계 변경은 별도 사용자 승인 필요. 중간 defer push의 기존 SHA별 concurrency 분리 유지. 보안/승인/Release checkpoint를 실행 중인 경우 무관한 후속 checkpoint로 취소시키는 병렬 작업을 피하고 해당 담당 범위와 조율. 기존 정적 gate 및 별도 예약/연구/승인 workflow는 현행 계약 유지.

**검증 비용 및 판정:** 기존 자동 CI만 회수, 이미 회수한 동일 성공 로그/완료 업무 반복 금지. 신규 검사/추가 빌드/수동 CI/수동 재실행은 별도 명시 승인 없이는 금지. 실패, 취소, skipped, pending을 PASS로 취급하지 않는다. 실제 정적/단위/CI/Windows/배포 증거를 분리한다. 다른 세션이 규율을 자동 준수하게 하는 강제 장치는 추가하지 않음; 모든 세션이 최신 AGENTS.md를 읽고 적용해야 한다. branch protection 실제 설정 조회403 및 기존 CI의 전역 적용 한계 유지.

기존 실증: c70069b9 전체14 workflow 성공, 0e743beb defer는 무거운 7 workflow skipped 및 compile job skipped(정적 job 성공), 0f033318의 Dispatcher48700671802 실제 receipt step success. 위 증거 재사용, 기존 실행 결과 재조회하지 않음. AUD-01 및 AUD-05 정책 확정(DESIGN DONE / DOC), 전체 차수 준수 및 특수 승인 실효성은 미실증. CT-01-D PATCH / CT-02-B,C,D,F PATCH / CT-02-E,CT-01-E,MC-01-E PARTIAL, AUD-02-B/C1 PATCH, C2 BLOCKED, AUD-04-B PATCH/C PARTIAL 및 기존 CLOSED 유지. 이번 변경은 실제 CI 설정/승인 입력을 바꾸지 않는 순수 문서 2개, 원자적 [skip ci]. 추가 빌드/수동 CI/기존 검사 반복/신규 검증/Work 없음.

### 281차 최종 실측 및 제한 종결 — 기존 자동 CI 증거 회수 (2026-12-11)

사용자 승인: 앞서 회수한 실제 CI 성과와 제한만 공식 추적표에 기록하고 종결 가능한 구현 책임만 종결. 문서 반영 기준 MAIN a25fe20aa12e03a788c29c1f151c98de2ead1357; 증거 SHA는 아래 실제 실행과 독립. 추가 실행/성공 로그 반복 회수/신규 검사/빌드/수동 CI/운영 코드 변경/Work 없음. 기존 역사적 PATCH/PARTIAL 행은 당시 기록으로 보존하고 본 절 및 상위 현황을 최신 판정으로 사용한다.

**동일 전체 MAIN checkpoint의 비교:** 기준 c70069b904d4f11dabd6c2eecc564259139a59de(14 workflow SUCCESS), 후속 783ce8bed08b3e5b03016740ba697135ac4b05c7(10 SUCCESS), 1dcd84a9aceab31f96ab705ec0ccf6251a11a88e(10 SUCCESS, 최종 조회에서 interaction48704123870도 완료 SUCCESS). 1412ac40은 8 success/2 cancelled 이력 보존, 이전 취소를 PASS로 변경하지 않음. 기존 defer 0e743beb heavy workflow7 skipped, compile job skipped 및 정적 성공 증거 재사용.

| 대상 | 이전 Job ID / 로그 초 / Compiling 행 | 이후 Job ID / 로그 초 / Compiling 행 |
| --- | --- | --- |
| Windows compile | 149686532203 / 336.651 / 7 | 통합 149712345350 / 802.677 / 10 |
| Workbook | 149686530812 / 413.035 / 4 | 통합에 포함 |
| Freight | 149686531428 / 359.440 / 5 | 통합에 포함 |
| Client | 149686531141 / 374.555 / 5 | 통합에 포함 |
| Backup | 149686532059 / 94.065 / 1 | 통합에 포함 |
| Windows SQLite | 149686532300 / 221.496 / 2 | 통합에 포함 |
| Windows 대상 합계 | 1799.242 / 24 | 802.677 / 10 |
| Linux dispatcher | 149686531226 / 170.437 / 102 | 149710829409 / 164.548 / 119 (receipt 포함) |
| Linux receipt | 149686531809 / 7.977 / 6 | 통합에 포함 |
| Linux 대상 합계 | 178.414 / 108 | 164.548 / 119 |
| Windows Interaction 전체20 | 149686531069 / 993.368 / 3 | 149716529500 / 673.482 / 3 |
| 위 3개 대상 합산 | 2971.024 | 1640.707 |

Windows 대상6→1 Job의 로그 시간 합계 996.565s(16m36.565s), 55.39% 관측 감소; Compiling 행24→10(58.33% 감소). 최신 48704123862/149712345350 성공: 기존 production, Packager/CMD, security/Portable OCR, mandatory UI/DA, Workbook, Tauri SQLite, Freight, Client, Backup 실행 묶음 success. 783ce8be/48702545861/149706592206도 success, 로그804.269s, compile행10. 두 실행 동일 cache key windows-native-checkpoint-roots-v1, 약1212MB exact hit 및 복원 성공. 이전 6 Job 모두 각 cache hit. 단일 통합 Job 로그 구간802.677s는 이전 병렬 6개 Job 최장413.035s보다 길며 대기 포함 전체 push wall clock/병렬 스케줄 비용 아님. 독립 compile/check/test/release/manifest/feature fingerprint 유지. Linux 대상2→1 Job 13.866s(7.77%) 관측 감소이나 compile행108→119 증가; cache key/용량도 달라 Linux 컴파일 자체 감소로 단정 금지. 0f033318/48700671802 receipt step 성공 증거 재사용. 최신 dispatcher48704123868 success. Linux recognition/reference opt1 및 독립 Release/lint/security는 비교 대상 밖.

Windows Interaction 전체20 동일 범위 비교: 이전 149686531069 full/opt1, debug 기본, DA override 없음, exact cache 약442MB, 주요 Cargo Finished535+213s, 학습85.78s, 로그993.368s. 783ce8be/48702545949/149709906985 full/opt1/debug1/DA opt0, 최초 cache miss, Compiling283행, 주요 Cargo Finished639+74s, 학습20/0/0 83.71s, 로그927.891s. 1dcd84a9/48704123870/149716529500 full/opt1/debug1/DA opt0, exact cache hit 약344MB, Compiling3행, 주요 Cargo Finished397+45.47s, 학습20/0/0 113.09s, 로그673.482s. 신규 두 실행 실제 Worker62 orders/2 contexts/prior20, pending0/general_new0/preserved_diagnostic=true/client_reserved0/matched62/revision2/approval=false 및 A1000_B30 A=1000 B=30 ledger_equal/source_equal/fit_equal=true 확인. 기존 600s Worker 계약 및 전체20 유지. Warm 전후 주요 egui 준비/컴파일535→397s(-25.79%), DA213→45.47s(-78.65%), 전체993.368→673.482s(-319.886s, -32.20%). cold→warm 관측 -254.409s. 학습 실행 자체85.78→113.09s 증가. LTO off 전체 확대 없음. 기존 MC-01-D 177→40.06s는 별도 과거 혼합 근거로 보존.

개선 대상 합산 로그 시간2971.024→1640.707s, 관측 감소1330.317s(22m10.317s)/44.77%. 이는 각 Job 첫/마지막 로그 timestamp 차이 합계이며 실제 Runner 배정 start/end, 청구, rustc CPU, 전체 CI 총비용/완료 시간 아님. API job 시작·종료 필드 미제공으로 정식 runner-seconds 계산하지 않음. 서로 다른 SHA/runner/소스/캐시 조건이며 단일 변경 인과·통제된 벤치마크/고정 절감률 아님. 전체3/5분 목표 미달, 주요 회수 Job compiler errors0이나 egui bin9/test29, DA lib2/test8, Tauri lib test77 및 기타 Linux warning 잔존; 중복 warning 합산 금지. 이전 LTO/송하인/regex 개별 효과 귀속 금지.

1dcd84a9 exact-SHA 기존 security workflow48704123864 Rust3+Python+xlsx-resource 및 history48704131397 6 Job metadata success 확인(기존 감사 증거 재사용). 해당 SHA의 실제 성공 기록이며 Packager의 전체 승인/독립 OCR/runtime/배포 가능 상태를 새로 판정하거나 이후 문서 skip/다른 소스 SHA로 승계하지 않음. branch protection 권한403 제한 유지. 기존 skipped retired path는 실행 성공 아님.

| ID | 최신 판정 및 종결 범위 |
| --- | --- |
| CT-01-D | CLOSED: 승인 MAIN defer/checkpoint routing 정상 작동 실증; 강제 준수/특수 승인/전체 비용은 별도 |
| CT-02-A | DESIGN DONE 유지 |
| CT-02-B/C/F | CLOSED: 승인된 MAIN Windows 통합 책임, 정상 실행/cache 적중/기존 검사 묶음 성공 실증; 별도 PR/dispatch 및 보호 설정 실증으로 확대하지 않음 |
| CT-02-D | CLOSED: 승인된 MAIN Linux receipt 이관 실행 성공; Linux 컴파일 절감 보장 아님 |
| AUD-01/05 | CLOSED (공통 문서 정책 확정 책임만): 기존 AGENTS.md/추적표; 강제 준수 및 특수 승인 실제 실행 미실증 |
| AUD-02-A | DESIGN DONE |
| AUD-02-B/C1 | CLOSED: 승인된 MAIN DAopt0/debug1 full20 cold/warm 실제 성공 및 cache/관측 개선 확인 |
| AUD-02-C2 | BLOCKED: LTO off 전체 확대 근거 부족, 기존 관련 개발 설정 유지 |
| AUD-02-D | CLOSED (이번 full 프로파일 관측 회수 책임만); MC-01-E 전체 시간목표/별도 경계는 PARTIAL |
| AUD-04-B/C | PARTIAL: PATCH 및 정상 경로 성공, 동일 bin 확정 실패 flag/Composite 차단 실제 실패 분기 미실증 |
| AUD-07/08 | 후속 후보/OPEN: 실패 flag가 DA 후속 실패에도 계속 실행시키는 조건 및 기존 Workbook 통합 첫 실패가 독립 DA를 막는 한계; 거짓 PASS/실제 발생 증거 없음, 추가 구조개편 보류 |
| CT-02-E / AUD-03 / AUD-06 | PARTIAL: 위 개선 대상 실측 확보, 전체 CI 비용/완료 시간/독립 PR·dispatch 및 미실증 경계 남음 |
| CT-01-E | PARTIAL: 전체 차수 준수, 비교 가능한 승인 업무별 push 횟수/취소 비용/순효과 미확정 |
| CI-01/02/05/06, D05, MC-01-E | 기존 PARTIAL 유지; CI-04 PATCH 유지, 기존 D01~04/MC-01-D/CT-01-C CLOSED 유지 |

추가 CI 구조 개편 중단. 과거 완료 범위 재개방이나 미실증 항목 강제 종결 금지. 남은 실제 자동 결과 또는 사용자 별도 승인 범위에서만 이어간다. 이번 변경은 추적표 단일 파일 [skip ci] 원자적 commit/CAS, 기존 업무/CI/보안 설정 변경 없음.

### 281차 / 279차 인식 성능 후속 — 원문 및 투영 SourceGeometry 재생성 제거 (2026-12-11)

사용자 승인: 기존 SourceGeometry를 동일 발주 분석/공통 프로파일 재실행 내부에서 참조 재사용, 원문·투영 좌표 독립, UTF-16, 상품 ID, 하이라이트, 학습 근거, 기존 검사 계약 유지. 기준 MAIN 4e4d86b61f28d34d1bd243b13d84e6b409372ad1. recognition/mod.rs 및 recognition/recipient_projection.rs와 본 추적표만 변경. 기존 prepare_sender/Projection::new/attach_sender_preparation은 호출자 원문 geometry 참조, Projection::restore는 기존 local/original geometry 참조 수신. 분석 및 replay 진입부에서 원문 1회, 격리 span이 비어 있지 않을 때 투영 1회, 비어 있으면 원문 geometry 참조 재사용. 원문 문자열은 geometry.raw에서 빌림. 별도 소유 구조/Arc/전역 캐시/새 의존성/좌표 엔진 없음. 두 인덱스는 주문 호출 범위에서만 생존하고 원문은 투영보다 먼저 생성. Projection의 Cow/조각 매핑 그대로 유지; 투영 인덱스는 Projection.text()보다 오래 생존하지 않음.

기존 SourceGeometry 내부 생성/UTF-16 scalar boundary, 공식 주소 원문 검증/투영, sender review/heading release, 송하인 원문 근거, 엄격 span 연속성/원문 텍스트 검증, item/anchor/target ID 재작성, SKU 상대 trace 제외, 투영 학습 line/scalar/paragraph, structuralSource/nested 및 learningSourceEvidence 좌표, competitionInputs/trace 복원, 기존 BASELINE sender 재사용/다른 profile 및 trace 독립 판정/격리 범위 불일치/후보 pool 복구/observe/기존 8 regex 재사용 불변. 기존 테스트는 Projection 호출부 3곳 및 restore 호출 인자만 적응; 기존 assertion 행 및 span/trace/id 재작성 함수 원문 보존. 신규 테스트 없음.

정적 생성 횟수: 일반 격리 있고 sender prepass 수행 및 attach 격리 span 남는 경로 7→2; 송하인 판정 불필요·격리 없음 2→1. 공통 replay 격리 있는 경우 기존 준비 3회(+공식 주소 근거 있으면 1회), 각 성공 trial restore2+sender span 출력1 및 별도 sender prepass가 실행될 때 1회 추가(즉 trial당3~4회); 개선은 원문1+투영1로 고정. 이전 대화 replay 4+3N은 모든 경로를 나타내지 않는 조건부 계산이므로 이 정확한 조건별 계산으로 정정. 격리 해제/빈 span/조기 실패/별도 sender 판정 생략에 따라 실제 생성 횟수 상이. 인덱스 생성 횟수 감소는 시간 절감 실측 아님; caller scope와 Rust 참조 수명 정적 설계, 실제 컴파일 및 실행 결과는 아직 미확정.

MC-01-E PARTIAL/SourceGeometry PATCH. 기존 281차 CI 구조 종결 범위, 이전 sender/regex PATCH 및 LTO 확대 BLOCKED, 기존 시간목표/Warning0/보안 조건 유지. 상품 검색 인덱스, 동결 자료 반복 변환 및 다른 후보 보류. 승인 작업 단일 정상 [ci checkpoint] 반영, 기존 자동 CI만 발동. 신규 검증/기존 검사 반복/추가 빌드/수동 CI/Work 없음.

### 281차 / 279차 인식 성능 후속 — 상품 Catalog 생성 책임 재사용 (2026-12-11)

사용자 승인: 기존 model::Catalog의 동일 발주 분석/공통 프로파일 replay 내 재사용, 기존 상품 후보/거래처 별칭/상품 ID/프로파일 평가 독립성 유지. 기준 MAIN a209d0b1389022f88810007ad2a8837969fa248c. recognition/mod.rs와 본 추적표만 변경. 기존 ProductSearch의 catalog 필드는 기존 import Arc를 이용한 Arc<model::Catalog<'s>>로 변경; 기존 생성자 new는 기존 독립 테스트에서만 유지하고 동일 with_catalog 생성자에 위임. analyze_with_sender_review_bound 및 replay_common_profiles_with_current에서 공식 주소 검증 이후 현재 동일 state로 Catalog 1회 생성, prepare_sender에는 동일 Arc 참조 전달, sender ProductSearch는 Arc::clone, 일반 수취인 ProductSearch에는 소유권 이동, replay 수취인 ProductSearch와 별도 sender trial은 Arc::clone. 세 번째 참조 수명 인수 도입 시 기존 다수 ProductSearch 함수 및 테스트 호출 계약이 연쇄 변경되므로 기존 호출 범위 내 공유 소유 선택. 기존 Arc 사용 관례 재사용, 단일 Catalog heap 할당/참조 카운트만 추가, Mutex/새 캐시/전역 상태/의존성/unsafe/스레드 공유 없음. Catalog의 기존 state 참조 및 상품 포인터 키 유지. 호출 종료 후 다른 주문/상품 수정/별도 state에 재사용하지 않음. Arc가 Catalog의 raw pointer 포함 타입을 Send/Sync로 바꾸지 않음.

model.rs, Catalog::new/with_membership/collect_prepared/alias_entries, 카테고리/브랜드, 모델 term 순서, by_id 최초 ID 우선, configuration_terms, 상품 및 variant ID, 기존 production reception_state 등록 상품 필터, 독립 추천 CatalogIndex/단독 match_products 경로 불변. ProductSearch의 state/client, probes, quantity_cache, source, official_addresses, source_ranges, truncated/512 제한, trace/profile 및 평가 초기화/실패 복구는 각 기존 검색 객체마다 독립 생성. 상품 후보/프로파일 판정/원문·투영 후보 pool을 공유하지 않음. BASELINE sender 재사용 조건 및 별도 trial 격리 범위 일치 검증, SourceGeometry 참조 재사용 및 기존 regex8 유지. 기존 test module 원문 동일, ProductSearch quantities 이후 모든 검색 메서드 원문 동일; test-only new 경로는 이전과 같이 각 독립 검색에 별도 Catalog 생성. 신규 테스트/검사 기대값 변경 없음.

정적 생성 수: 정상 일반 발주(sender 생략) 1→1, sender prepass 수행 후 수취인 분석 2→1, replay sender prepass 수행 시 준비2+추가 실제 sender 재판정 K회→1; sender 불필요한 replay는 기존에도1회. 조기 오류/격리 검토 불일치에서 기존보다 Catalog가 앞서 생성될 가능성 및 일반 경로 Arc 할당/참조 카운트 비용 존재. 위 수치는 호출 단위 Catalog 생성 횟수이며 발주 전체/Worker 전체/순수 인식 시간 감소율 아님. 별도 추천/단독 상품 매칭/다른 주문/동결 자료 반복 변환 범위 제외. 실제 Rust lifetime/coercion 컴파일 및 동일 결과/순절감은 기존 자동 CI로만 판정.

MC-01-E PARTIAL/Catalog PATCH, SourceGeometry/BASELINE sender/regex PATCH 유지, 기존 CI 종결 및 미실증 경계/LTO 확대 BLOCKED 유지. 기존 시간목표/Warning0/exact-SHA 보안 유지. 독립 승인 단일 정상 [ci checkpoint] commit, 기존 자동 CI만 발동. 신규 검증/기존 검사 반복/추가 빌드/수동 CI/Work 없음.

### 281차 / 279차 인식 성능 후속 — 동결 state 불필요 복제 제거 (2026-12-11)

사용자 승인: 기존 reception_state 상품 제외 조건/원본 지문/학습 무결성 유지, Cow 기반 최소 재사용. 기준 MAIN a206e69d6009897389dac11cb6f51d23bcb76507. recognition/mod.rs의 reception_state 단일 함수 및 본 추적표만 변경. 기존 products 배열 유효성 확인 후 모든 상품이 기존 catalog_membership::registered_product를 만족하면 std::borrow::Cow::Borrowed(state), 하나라도 제외 대상이면 기존 전체 state.clone 및 동일 retain 조건으로 Cow::Owned 반환. 배열 누락/비배열은 기존 오류 문자열로 반환, 유효하지 않은 입력의 복제 이전 검증(비객체 입력의 기존 mutable indexing panic 가능성도 오류 반환으로 제한). 빈 상품 배열은 기존 결과와 동일한 원본 참조. 등록 여부와 active/sale eligibility 구분, 삭제/대체/DEMO/DEMO variant 제외 및 상품 순서 유지. 원본 state 변경/데이터 삭제 없음.

기존 일반 인식/실험 4곳 및 학습 collect_order/probability_order_current 2곳의 &state/&reception 읽기 참조 및 기존 타입 deref 사용, 호출부 변경 없음. 필터 이전 원본에 대한 SHA-256 catalog_input_digest, revision/confirmedTitleCounts 제외 계약, FrozenCatalogs 지문 검증, inline legacy, 정정 이력, 학습/보정/검증 분리, 승인 독립성/holdout/Worker, 기존 SourceGeometry 및 Arc Catalog, sender BASELINE/regex8, recommendationTextEvidence 및 별도 상품 매칭 경로 유지. 신규 캐시/필터 엔진/의존성/테스트 없음. 해당 함수 외 recognition 소스 원문 일치; 다른 차수 변경 및 기존 검사 계약 보존.

정적 비용: 호출마다 기존 전체 JSON clone 1회, 등록 상품만 있는 입력은 clone 0회와 membership 1회 순회; 제외 대상이 있는 입력은 기존 clone1+retain 및 추가 사전 all의 첫 불일치까지 순회. 실제 동결 자료의 적격 비율/Worker 호출 수/성능 개선 미측정. 제외 대상 입력의 복제 자체 제거, 여러 주문 간 state 공유, 지문/동결 캐시 재설계는 보류. 이번 변경은 실제 실행 검증 전 PATCH; MC-01-E PARTIAL 및 기존 SourceGeometry/Catalog/sender/regex PATCH, 281차 CI 종결 범위 및 다른 차수 CI 오류의 기존 책임 유지. 단일 정상 [ci checkpoint] 원자적 반영, 기존 자동 CI만 발동. 신규 검사/추가 빌드/수동 CI/기존 검사 반복/Work 없음.

### 283차 MC-01-E — 인식 최적화 5개 실제 증거 및 제한 종결 (2026-12-11)

사용자 승인: 279/281차 인식 최적화 다섯 항목의 기존 자동 CI 증거만 공식 추적표에 반영하고 구현/회귀 검증 책임을 제한 종결한다. 기존 PATCH 기록은 당시 역사로 보존하며 본 절을 해당 다섯 항목의 최신 판정으로 사용한다. 증거 SHA 9680d5c613cd8e282dbb41ed90b32e9e92b7206e; 문서 반영 SHA와 구별한다.

기존 interaction run 48715827297: Linux recognition-core job 149754154549 SUCCESS, 실제 회귀 364 passed/0 failed/3 ignored/3 filtered out, 47.45s. 고정 기준 독립 필드 정답 비교 addressAnchor20/20, contacts20/20, itemCount20/20, name20/20, quantity22/22, quantityConfirmed22/22, recipientCount18/18, sku19/19 유지, sourceLinks17→18/18. 합계178→179/179, 이 표본에서 기존 정답 퇴행 미발견; sourceLinks 개선의 개별 변경 인과 미확정. 기존 baseline/linear/reciprocal/exponential 각 179/179, 송하인 방향 grid 보존, 승인 false 및 fullAddressTruth/independentPatternTruth false 유지. 전체 운영 정확도 또는 가중치 승인으로 확대 금지.

같은 run Windows manual-classification job149754154428 SUCCESS, opt1/debug1 기존 cache hit, 실제 학습20/0/0 89.80s. 기존 공식 full20 기록85.78s/113.09s 대비 각각 +4.02s(+4.69%)/-23.29s(-20.59%); 서로 다른 SHA/runner/환경이며 개별 또는 합산 최적화의 통제된 인과/안정 절감률 미확정. Job 첫/마지막 로그 timestamp 구간 683.784s(정식 runner duration 아님), 기존 full warm673.482s 대비 증가, 300s 목표 미달. 실제 Worker orders62/contexts2/prior_general_consumed20, pending0/general_prior20/general_new0/preserved_diagnostic=true/client_reserved0/matched62/revision2/approval=false. A1000_B30 A=1000 B=30 ledger_equal/source_equal/fit_equal=true, 기존 패턴 격리 및 승인 독립성 유지. 실제 운영 DB 또는 모든 입력의 완전 동일성을 입증한 것은 아님.

같은 SHA release projection run48715827155 및 dispatcher48715827230 SUCCESS; dispatcher 인식 fallback은 skipped, 독립 recognition-core 실제 결과로만 인정. Windows compile run48715827164 job149754256217: 실제 Compile current Windows egui source success, mandatory shared design ownership and rendered control contracts failure. ui_regressions::general_screen_geometry_tests::actual_catalog_subtabs_render_populated_records_and_recover_from_errors (ui_regressions.rs:2016), 그룹41 passed/1 failed, 13.12s. 뒤따르는 mandatory business transition 등 일부 검사 skipped; workbook/SQLite/freight/client/backup 묶음 success. 전체 compile Job failure를 PASS로 승격하지 않음. 상품관리 하위 탭 렌더링 영역으로 확인했으나 원인/담당 차수 미확정, 이번 범위에서 수정하지 않음. 기존 경고 및 전체 Error/Warning0, exact-SHA 보안/배포 승인 조건 유지.

| 기존 최적화 항목 | 최신 제한 판정 | 정적 비용 개선 근거 |
| --- | --- | --- |
| BASELINE sender 준비 재사용 | CLOSED | 기존 동일 조건 중복 판정 제거 |
| 고정 regex8 | CLOSED | 패턴별 최초 컴파일 후 재사용 |
| SourceGeometry | CLOSED | 정상 격리 경로7→2, 원문/투영 독립 |
| Catalog | CLOSED | sender prepass 및 수취인 분석2→1, 추가 sender trial 재사용 |
| Frozen reception_state | CLOSED | 적격 입력 전체 JSON clone1→0, 제외 대상은 기존 clone/retain 및 추가 사전 순회 |

CLOSED는 승인 구현/정적 대조 및 다섯 변경이 포함된 SHA의 기존 인식/학습 회귀 검사 통과 책임만 해당. 생성/복제 수치는 정적 경로 계산이고 실행 계측이 아니며 다섯 항목 개별 시간 및 순수 인식 성능 절감량은 미확정. 실제 학습20은 기존 검증 범위만 유지. MC-01-E PARTIAL 유지(전체 시간목표, Warning0, 전체 통합 성공 및 기존 독립 경계 미충족); 다른 CI/보안/승인 업무 기존 상태 유지. 추가 구조 개편이나 새 계측을 강제하지 않는다. 공식 추적표 단일 파일 [skip ci] 반영, 운영 소스/CI 설정 변경0, 신규 검사/기존 검사 재실행/추가 빌드/수동 CI/Work 없음.

### 283차 MC-01-E — 추가 인식 엔진 최적화 중단 (2026-12-11)

사용자 승인: 기존 5개 인식 최적화의 제한 CLOSED 및 MC-01-E PARTIAL을 유지하고, 실제 병목 근거가 없는 추가 운영 인식 엔진 최적화를 중단한다. 279/281차 정적 대조 기록 및 283차 기존 자동 CI 증거(9680d5c6)를 재사용한다. 학습20 실행89.80s는 이전85.78/113.09s 사이의 관측값이며 개별 최적화의 인과적 절감량 또는 실제 발주 한 건의 지연시간이 아니다. 기존 회귀364/0 및 학습20/0, Worker62, 원문/원장/적합 결과 보존 범위를 확대 해석하지 않는다.

| 추가 후보 | 최신 결정 |
| --- | --- |
| 제외 대상이 있는 Frozen State 복제 제거 | 보류: 기존 Cow Borrowed/Owned 및 동일 필터 조건 유지 |
| 주문 간 Catalog 공유 및 동결 자료 반복 변환 재사용 | 보류: 주문별 state/버전/지문/학습 격리 유지 |
| 상품 검색 전역 캐시 신설 | 현 설계 기각: 무효화 및 소유권 복잡성 대비 실측 근거 부족 |
| 프로파일 간 판정 결과 공유 확대 | 현 설계 기각: 기존 독립 평가 및 승인 경계 보호 |
| 인식 엔진 추가 구조 분리 | 현 설계 기각: 실제 병목 근거 부족 |
| LTO off 전체 확대 | 기존 AUD-02-C2 BLOCKED 유지 |

추가 엔진 구조 변경, 전역 캐시, 신규 계측/벤치마크, 이미 종결한 구현 및 성공 검사 반복 금지. 향후 실제 업무 지연 또는 기존 자동 CI에서 새로운 구체적 병목/결함 근거가 확인될 때에만 해당 범위를 선별 재검토하며 별도 사용자 승인 없이 구현하지 않는다. 최신 전체 소스 전수 재감사나 신규 실험을 수행한 것은 아니며 미발견 병목 부재를 보장하지 않는다. MC-01-E 전체 180/300s 목표, Error/Warning0, 전체 통합 검사 및 독립 경계 미종결 유지. 기존 UI 검사 실패 원인/담당 차수 미확정 및 다른 차수 책임 유지. AUD-07/08 등 나머지 CI 업무 판정 불변. 공식 추적표 한 파일만 [skip ci] 갱신, 운영 소스/CI 설정 변경0, 신규 검사/추가 빌드/수동 CI/Work 없음.

### 283차 AUD-07/08 — 실패 전파 현행 유지 및 추가 개선 보류 (2026-12-11)

사용자 승인: AUD-07/08 현행 유지 및 추가 구조 개선 보류. 기존 281차 승인 설계와 현재 MAIN .github/workflows/egui-compile-gate.yml (blob 8cef747558f1aa94c05ef9c24c79c2d7f4c17d90), .github/actions/native-workbook-checks/action.yml (blob 5d22bef2cb32836cbffa924ff4a587a77104ca2b)를 정적 대조한 결과를 기록한다. 이전 OPEN 기록은 당시 이력으로 보존하고 본 절을 최신 판정으로 사용한다.

AUD-07: 기존 CI_EGUI_BIN_COMPILE_FAILED=true는 확정된 동일 egui test bin 컴파일 실패 차단용이며, 독립 DA 후속 검사 조건 !cancelled() && (success() || env.CI_EGUI_BIN_COMPILE_FAILED == 'true')는 DA 자체 실패 이후에도 실행을 허용할 수 있다. egui와 DA의 복합 컴파일 실패 시 동일 DA 컴파일 재시도 가능성은 있으나 실제 발생 및 반복 비용 증거 미확보. 최초 실패를 PASS로 바꾸는 조건은 확인되지 않음. DA 전용 실패 플래그/진단 분류 추가 및 첫 DA 실패 후 무조건 전체 차단은 현재 채택하지 않는다. 기존 독립 검사 책임과 실패 판정 유지. AUD-07 DEFERRED(현행 유지, 구체적 발생/비용 증거 있을 때만 재검토).

AUD-08: 기존 Workbook composite 첫 native_workbooks integration 실패가 후속 DA 및 egui 검사를 생략시킬 수 있는 순차 실패 조건은 통합 이전의 기존 계약을 유지한 결과. 독립 검사 추가 결과를 확보할 여지는 있지만 실패 은폐/거짓 PASS/검사 의무 삭제 증거 없음. 새 실패 전파 구조나 단계별 실행 상태 관리 도입 없이 현행 유지. AUD-08 DEFERRED(실제 문제 근거 있을 때만 재검토).

기존 9680d5c6 자동 CI run48715827164/job149754256217 증거 재사용: production compile success, 상품관리 하위 탭 렌더링 관련 mandatory shared design 검사 failure, 후속 DA 업무 검사7 skipped, brand deletion 및 Workbook/SQLite/freight/client/backup success, 전체 compile Job failure. 최초 실패 은폐 없음. 단 이 사례는 AUD-07 복합 컴파일 실패 또는 AUD-08 Workbook 첫 검사 실패의 실제 분기 실증이 아니다. skipped를 PASS로 취급하지 않으며 UI 실패 원인/담당 차수는 미확정. 전체 운영 무결함 또는 배포 승인으로 확대 금지.

AUD-04-B/C PARTIAL 유지(확정 bin 컴파일 실패 flag 및 composite 차단 실제 실패 분기 미실증), MC-01-E 및 다른 미종결/종결 책임 불변. 추가 실패 관리 시스템/신규 검증/기존 검사 반복/추가 빌드/수동 CI/Work 금지. 새 구체적 문제 근거와 사용자 승인 없이 구조 개선하지 않는다. 공식 추적표 단일 파일 [skip ci] 갱신, 운영 소스 및 CI 설정 변경0.

### 283차 — CI 최적화 유지관리 단계 전환 (2026-12-11)

사용자 승인: CI 최적화의 적극적 추가 구현 단계를 종료하고 유지관리 단계로 전환한다. 기존 업무별 최신 CLOSED/PATCH/PARTIAL/BLOCKED/DEFERRED 및 DESIGN DONE 판정과 모든 기존 검사/보안/배포 승인 의무를 그대로 유지한다. 본 절은 관리 정책이며 미종결 업무의 강제 CLOSED 또는 성능 목표 변경/달성을 의미하지 않는다. 283차 공식 추적표 전체 상태 기록 검토 결과 즉시 추가 구현할 CI 최적화 후보 0건(최신 워크플로 전체 재감사/재실행 또는 모든 신규 CI 결과 재수집을 수행한 것은 아님).

| 관리 대상 | 유지관리 방침 |
| --- | --- |
| CT-01-E | 기존 AGENTS.md의 업무 단위 MAIN defer/checkpoint 및 문서-only skip 규율 지속 적용. 보안/승인/Release exact-SHA 예외 유지. 별도 강제 시스템 추가 금지. |
| CI-01/02/04, D05 | 기존 검사 책임, 정밀 분리 및 PR/dispatch/무관 혼합 경계 유지. 실제 개발 중 새 적격 자동 증거 발생 시에만 회수. |
| CT-02-E, AUD-03/06 | 비교 가능한 새 자동 CI 비용/완료 증거만 회수. 기존 성공 로그 반복 분석 및 실험용 commit 금지. |
| AUD-04-B/C | 기존 PATCH/PARTIAL 유지. 실제 동일 egui bin 확정 실패 분기 발생 시에만 기존 차단 및 독립 검사 보존 확인. 인위적 실패 유도 금지. |
| CI-05, MC-01-E | PARTIAL 유지. 추가 캐시/엔진/CI 구조 개선 중단. 기존 성능 목표 및 Warning0 조건 유지. |
| CI-06 | PARTIAL 유지. 다른 미종결 책임 및 기존 성공 기준에 종속. |
| MC-01-C | 기존 PATCH 유지. 제한 종결은 별도 승인 대상이며 이번 정책 반영에서 상태 변경하지 않음. |
| D06-C, AUD-02-C2 | 기존 BLOCKED 유지. 보안 도구 설치/전체 LTO off 확대 금지. |
| D03-E, D04-E, D05-E, AUD-07/08 | 기존 보류/DEFERRED 유지. 구체적 문제 증거와 별도 승인 없이는 재개하지 않음. |

기존 관측 증거만 재사용: Windows 통합 대상 Job 합계1799.242→802.677s(-55.39%), 독립 DA full warm213→45.47s(-78.65%), 개선 대상 합산2971.024→1640.707s(-44.77%). 서로 다른 SHA/runner/cache 조건의 로그 구간 또는 Cargo 기록이며 전체 CI wall clock/청구/통제된 인과 절감률이 아니다. 기존 일반 warm211.28s, 관련 혼합570.36s, 9680d5c6 full Windows interaction 로그683.784s 기록으로 180/300s 목표 미달 유지. 목표 미달만으로 추가 구조 개편하지 않는다. 기존 상품관리 하위 탭 렌더링 실패와 미실행 검사, Warning0 및 exact-SHA 보안/배포 계약은 해결/승인으로 간주하지 않으며 별도 책임 유지.

유지관리에서는 실제 업무 변경의 기존 자동 CI를 사용하고 새 적격 증거 또는 구체적인 결함/병목이 확인된 경우에만 해당 범위를 선별 검토한다. 재개/구조 변경은 별도 사용자 승인 필요. 종결 업무 반복, 신규 계측/검사, 실험용 commit, 추가 빌드, 수동 CI, 기존 검사 재실행, Work 금지. 공식 추적표 단일 파일 [skip ci] 갱신; 운영 소스 및 CI 설정 변경0.


### 284차 — MC-01-C 제한 종결 및 유지관리 범위 확정 (2026-12-11)

사용자 승인: MC-01-C를 입증된 구현 범위에서 공식 종결하고 D05-C, CI-04, AUD-04-B는 기존 유지관리 대상으로 존치한다. 283차 유지관리 정책 중 MC-01-C의 PATCH/별도 승인 대기 행은 본 최신 판정으로 대체하고 과거 기록은 이력으로 보존한다.

- MC-01-C CLOSED(승인 구현 범위 한정). 기존 Windows 일반 opt0/debug1 cold 3c578935 job149461185457 및 warm baf7ca83 job149532867471, 일반 학습18/0 및 합산515 pass, 관련 cold/warm 및 실제 Worker 성공의 기존 공식 기록 재사용. 일반 로그 구간301.036→211.28s는 서로 다른 SHA/runner의 관측값이며 debug1 단독 절감률 또는 목표 달성 증거가 아니다. 기존 MC-01-D CLOSED와 중복 작업 없음.
- MC-01-E PARTIAL, CI-05/06 PARTIAL 유지: 일반180s/관련300s 목표, 전체 Warning0, 별도 정식 full/PR/dispatch 미확인 경계 및 exact-SHA 보안/배포 의무 불변. 전체 CI 최적화 또는 최신 SHA 전체 PASS로 확대 금지.
- D05-C PATCH / D05-D PARTIAL, CI-04 PATCH: 실제 적격 workbook 무관 혼합 및 PR/명시 full 등의 기존 미확보 책임만 향후 실제 자동 실행 증거 발생 시 회수. AUD-04-B PATCH / C PARTIAL: 동일 egui bin 확정 컴파일 실패 시 기존 flag/Composite 차단과 독립 검사 보존의 실제 증거만 회수. 인위적 실패/시험 커밋 금지. D01~04 상위 CLOSED 유지.
- 본 사용자 지정 8개 구현 항목 중 5개 종결(상위 종결 승계 4, 제한 종결 1), 3개 PATCH 유지관리. 추가 구현 대상 없음(기존 기록 기준). 다른 상위 업무의 종결률과 합산하지 않는다. REM 기존 업무로 복귀하며 별도 CI 최적화 재착수 없음.
- 공식 추적표만 [skip ci] 갱신. 운영 소스, CI 설정, DB 변경 없음. 신규 검증, 이전 성공 로그 재조회, 기존 검사 반복 실행, 추가 빌드, 수동 CI, Work 없음.


### CT-03 — MAIN 일반 CI 진입점 통합 (2026-12-12)

사용자 승인: CT-03-B/C 최소 통합 설계 및 MAIN 검사 식별자 변경, CT-03-D 구현. 기준 MAIN 5e9f7f0e8320a518fbde1a8669648ce4bef29952. 283/284차 유지관리 정책의 예외는 이번 최상위 실행 기록 정리만 해당하며 기존 컴파일 최적화/검사 종결 판정을 변경하지 않는다.

| ID | 내용 | 판정 |
| --- | --- | --- |
| CT-03-A | 저장소 Workflow 정의 36개 및 일반 MAIN Push 10개 감사 | CLOSED (소스 범위 한정) |
| CT-03-B | 일반 개발 검사 8개 진입점 통합 설계 | DESIGN DONE |
| CT-03-C | 상태 검사 식별자 및 동시 실행 계약 | PARTIAL (정적 대조, 실제 취소 격리 미실증) |
| CT-03-D | native-ci.yml 및 기존 8개 Workflow 진입점 반영 | PATCH (실제 자동 실행 증거 별도) |
| CT-03-E | 동일 SHA 기존 자동 결과 및 실행 기록 감소 증거 | OPEN |

- 일반 MAIN Push 진입점은 native-ci.yml 하나. egui-compile-gate, egui-state-layout, ui-terminology, egui-unused-code, cell-navigation-contract, egui-manual-classification-check, migration-output, workflow-performance의 직접 push만 workflow_call로 교체. PR 경로, workflow_dispatch 입력, permissions 및 모든 jobs 본문을 문자열 단위 보존. 원래 설정을 역변환하면 원본과 일치. 신규 판정 Job, 검사, 스크립트, Rust/SQLite, 캐시 시스템 없음. 퇴역 I09 Job도 그대로 둔다.
- 호출자에 기존 Workflow별 MAIN concurrency group/cancel-in-progress 표현식을 그대로 이전. 호출된 Workflow의 기존 group 앞에 push에서만 run_id/run_attempt 기반 고유 native-ci-inner 접두사를 붙여 호출자와 이중 잠금 충돌을 방지. PR/dispatch group 및 취소 정책은 기존 그대로. layout은 기존대로 concurrency 없음. 상위 Workflow 전체 잠금/needs 없음. 기존 defer SHA 그룹, checkpoint 보호 및 기존 pending 교체 정책 유지 목표; 실제 호출 Job 취소의 다른 Job 전파 여부는 미실증.
- github 이벤트 컨텍스트 및 기존 defer 판정, CI_MAIN_CHECKPOINT/recognition_owner/precision scope 그대로. native-ci.yml은 기존 미분류 경계에서 보수적 full 처리. 기존 compile/Workbook/freight/client/backup 및 dispatcher receipt 소유권 유지. Artifact 두 이름 중복 없음(정적 확인), cache key 자체는 보존하되 기존 warm cache 적중을 보장하지 않는다.
- security-dependency-audit/security-gitleaks 및 기타 Workflow 변경 없음. OCR exact-SHA 승인 6 Job 실제 success와 기존 보안/Release 계약 불변. 정상 일반 Push의 최상위 실행 기록은 10→3 예상(70% 산술값, 실행 실증 아님), 특수 경로 trigger 및 문서 skip 별도. 내부 skipped 표시 잔존 가능. MAIN 표기/실행 ID 통합은 승인 범위이며 기존 PR/dispatch 및 과거 증거는 변경하지 않음.
- 공개 MAIN branch 보호 응답 protected=false, required_status_checks off/contexts[]/checks[]; rulesets[] 기존 조회. 상세 보호 API 403, 서버 전체 등록 workflow 목록 endpoint 미지원, 저장소 밖 외부 소비자 미확인. 검사 성공은 통합 run conclusion만으로 인정하지 않고 동일 SHA의 각 실제 내부 Job/필수 step 증거로 판정. 이전 SHA success 및 skipped/cancelled 승계 금지.
- 이번 CI 계약 변경은 [ci checkpoint] 단일 MAIN 원자적 반영 대상. 새 브랜치/수동 CI/재실행/추가 빌드/신규 검사/Work 없음. 기존 자동 증거로만 CT-03-E 심사; 실행 중/미확보는 PARTIAL/OPEN 유지. 다른 차수 업무 및 종결 상태 변경 금지.


### CT-03 — 첫 통합 자동 실행 증거 및 유지관리 전환 (2026-12-12)

사용자 승인: CT-03 실행 증거를 기록하고 주소 인식 엔진 및 UI 검사 결함은 해당 업무 담당 차수에 인계 대상으로 남기며 CI 진입점 통합을 유지관리 상태로 전환한다. 기존 283/284차 정책 및 모든 검증/보안 의무 유지. 증거 대상 0848b650020640088f4e138c88d9714e459193ac (첫 native-ci checkpoint), 최신 MAIN과 구분.

| Workflow | Run ID | 완료 결과 |
| --- | --- | --- |
| Native CI | 48965600163 | failure |
| Native dependency security audit | 48965600114 | failure |
| Git full-history secret audit | 48965600154 | success |

동일 SHA push 실행 기록 3개 확인(이전 일반 push 10개 대비 70% 감소, 최상위 기록 수만 해당). Native CI의 8개 호출 그룹 및 Matrix 포함 13 Job 모두 생성, 최종 success 2/failure 10/skipped 1. 퇴역 I09만 Job 단위 의도적 skipped. 실제 실패에 따른 후속 step 미실행은 PASS 아님.

| Native CI Job | Job ID | 결과 |
| --- | --- | --- |
| compile / category-assignment-contract | 150604554448 | success |
| terminology / terminology | 150604554381 | success |
| compile / design-ownership | 150604554342 | failure: explicit placement 1 violation, API inventory 및 drag/drop 성공 |
| layout / state-layout | 150604553882 | failure: shared UI self-test, conditional layout 단계 성공 |
| compile / compile | 150604554345 | failure: production compile, native security, workbook, Tauri SQLite, freight, client-name, backup 실패; packager candidate 및 CMD dispatch 성공 |
| unused / unused-code (Windows) | 150604554309 | failure: Cargo 오류 |
| unused / unused-code (Ubuntu) | 150604554369 | failure: Cargo 오류 |
| navigation / egui-contract | 150604554108 | failure: Cargo 오류 |
| interaction / recognition-core | 150604554380 | failure: Cargo 오류 |
| interaction / manual-classification | 150604554375 | failure: Cargo 오류 |
| output / Native Rust output and integrated dispatcher | 150604554373 | failure: Cargo 오류; 독립 reception-rust 단계 success |
| performance / native-projection | 150604554590 | failure: Cargo 오류 |
| compile / integration-release-build | 150604556077 | skipped: 기존 if false |

- 주소 인식 컴파일 결함: recognition/mod.rs:7959~7963 unique_candidate의 usize 계약과 DocumentSpan 반환 불일치(E0271/E0308). 첫 통합 SHA 및 직접 부모 5e9f7f0e의 해당 파일 blob 36c071265008ab711138842741a7e4358c0509a6 동일. Windows compile의 후속 독립 7 실패 단계 로그 및 Windows/Linux 여러 Job에서 동일 오류 확인. unused 검사에서 0 unused diagnostics라도 Cargo exit 101이므로 PASS 아님. 주소 자동분석 담당 차수(290차 후속 294차)의 업무 범위에 인계 대상 기록; 이 SHA의 결함이 최신 HEAD에도 남았는지 또는 수정 완료인지는 본 업무에서 판정하지 않음.
- UI 담당 업무에 인계 대상: check-egui-layout-placement.py explicit placement 1 violation; check-egui-shared-ui.mjs:2026 enforcementPolicySelfTest assertion actual4/expected0. 후자는 검사 자체 self-test 실패로 운영 화면 위반 4건이 아님. 이전 a5e22aba의 compile/layout gate도 failure였으나 동일 UI 원인 여부 미확정. 담당 차수에서 원인/최소 수정 범위를 확인하며 본 업무에서 UI/검사 코드 변경하지 않음.
- 독립 보안 6 Job 중 history 150604553731, Python 150604553663, RustSec packager 150604553377 / egui 150604553566 / data-access 150604553631 success; xlsx-resource 150604553683 failure(동일 주소 컴파일 오류, 후속 보안 step skipped). exact-SHA 6/6 미충족, 배포 승인 불가. 보안 취약점 발견으로 단정하지 않음.
- 8개 호출 및 13 Job 생성, 실제 push 분기/컴파일 시도, 별도 보안 경로, 개별 실패 표시 및 일부 독립 후속 step 실행 확인. 기존 검사 전체 성공, 모든 필수 step 실행 완료, PR/dispatch, 적격 defer의 실동작 및 후속 checkpoint 간 취소 격리는 미실증. 신규 구조 결함을 현재 증거에서 확인하지 못했으나 부재 보장 아님. 전체 CI 성공이나 최신 SHA 보안 통과로 승계 금지.

| ID | 유지관리 판정 |
| --- | --- |
| CT-03-A | CLOSED (정의 감사) |
| CT-03-B | CLOSED (승인 설계 범위) |
| CT-03-C | PARTIAL (실제 취소 격리/외부 참조 등 미확인 유지) |
| CT-03-D | PATCH (진입점 반영 및 10→3 실제 확인, 전체 검증 미종결) |
| CT-03-E | PARTIAL/BLOCKED (첫 완료 결과 회수, 기존 소스/UI 실패로 전체 검사 미충족) |

적극적 구조 개선 종료. 실제 업무 수정으로 발생하는 기존 적격 자동 checkpoint에서만 미확보 증거를 증분 회수. 새 구체적 CI 구조 결함 및 별도 사용자 승인 없이 추가 구조 변경 금지. 주소/ UI 업무 인계는 본 추적표에 기록한 것이며 별도 차수의 소스, 추적표, 채팅을 직접 수정하거나 실행하지 않음. 이전 종결/미종결 CI 업무 상태 불변. 공식 추적표 한 파일만 [skip ci]로 갱신, 운영 소스/CI 설정/DB 수정0, 새 브랜치/추가 빌드/수동 CI/재실행/신규 검사/Work 없음.


### CT-03 유지관리 — 적격 defer 실행 분기 증거 회수 (2026-12-12 20:38 KST)

사용자 요청 CI 회수. 조회 시 MAIN 797e8e8f2ac9bded441b02712a7f8867f7082b03. 첫 통합 checkpoint 0848b650의 기존 기록은 재실행/재수집하지 않음. 89cb26a6 이후 확인한 운영 변경 push는 아래 6개 모두 [ci defer]; 새 적격 전체 checkpoint 성공 증거 없음.

| SHA | Native CI run | 의존성 보안 run | Git 이력 run |
| --- | --- | --- | --- |
| 155b453e | 48966419034 failure | 48966418966 skipped | 48966418980 success |
| af0777b5 | 48966705038 failure | 48966705054 skipped | 48966705040 success |
| 3e993969 | 48967752411 failure | 48967752229 skipped | 48967752210 success |
| 54ccd0a6 (F1) | 48968729870 failure | 48968729827 skipped | 48968729800 success |
| e40b25e3 (UI 검사 강화) | 48968749942 failure | 48968749949 skipped | 48968749948 success |
| 6113d174 (F2) | 48969156609 failure | 48969156546 skipped | 48969156589 success |

- 각 push 최상위 실행 3개. F1/UI 검사 강화/F2 세 실행의 내부 Job 직접 조회: 각 success2/failure2/skipped8 (defer로 unused matrix 미확장, I09 포함 총12). 카테고리 및 용어 성공, layout/design-ownership 실패, production compile/recognition/manual/navigation/unused/output/performance 생략. 따라서 CT-03의 기존 defer 실행 분기 동작 증거 확보; 생략된 Job 및 주소 F1/F2 실제 컴파일/회귀 성공으로 인정하지 않는다.
- 최신 F2 layout Job 150615743031 원본 로그: check-egui-shared-ui.mjs:2270 enforcementPolicySelfTest actual4/expected0, 운영 화면 위반4건으로 해석 금지. design-ownership Job 150615743574: explicit placement 1 violation, drag/drop 0 violation, API inventory 73 advisory. 두 실패 여전히 존재하며 담당 UI 업무 책임 유지. 주소 F1/F2는 담당 추적표에서 PATCH/STATIC; 본 업무에서 수정 검증 완료로 승계하지 않음.
- e40b25e3의 검사 계약 변경에 [ci defer] 사용은 AGENTS.md의 CI/검사 계약 변경 checkpoint 규율과 불일치하는 것으로 확인. 해당 차수의 수정/실행에 개입하지 않음. 새로운 적격 checkpoint에서 필요한 실제 결과를 회수하며 기존 보안 exact-SHA 의무 유지.
- CT-03-C PARTIAL(적격 defer 분기 실증 추가, 취소 격리/PR/dispatch/외부 참조 미확인), D PATCH, E PARTIAL/BLOCKED 유지. 전체 성공/배포 승인/최신 SHA PASS 없음. 유지관리 단계 유지, 다른 업무 상태 변경 없음. 본 문서만 [skip ci] 갱신. 운영 소스/CI 설정/DB 수정0, 신규 검사/추가 빌드/수동 CI/재실행/신규 브랜치/Work 없음.

### CT-04 — 297차 후속 컴파일 비의존 검사 전수 경로 감사 및 이관 후보 선별 (2026-12-13, 사용자 Q2)

- 기준 MAIN 57c1c7e80c72387fa8c34128c5e6dda5cebec8d8. 36개 .github/workflows YAML의 trigger/step 수준 목록 및 Native CI 8개 reusable 호출의 실행 명령 조사; 13개 job으로 확장되는 기존 구조 유지. 주 대상 egui-compile-gate.yml(487행, popup 29 exact tests / shared design 41 groups), egui-manual-classification-check.yml(743행), cell-navigation-contract.yml, egui-unused-code.yml, migration-output.yml, workflow-performance.yml, egui-state-layout.yml, ui-terminology.yml. 이미 회수한 49015330354(13m40s) 로그의 실패 근거만 재사용. security 6 jobs 별도, PR/수동/특수 승인/공식 자료 갱신 workflow는 별도 책임. 전체 workflow 경로 수준 조사와 주요 소스 텍스트 검사 후보 직접 검토를 수행했으나 모든 Rust test 함수 본문/간접 helper의 전수 의존성 분석 및 동등성 실증은 아직 아님. 아래는 확정 이관 가능 책임과 후속 후보군이지 전체 test 개수/삭제 목록 아님.
- 기존 빠른 소유자: egui-state-layout.yml의 check-egui-shared-ui.mjs/tokenizeRust(check-egui-state-layout.mjs) 및 조건부 레이아웃 advisory, compile/design-ownership의 audit-egui-design-api.py(인벤토리)/check-egui-layout-placement.py/check-egui-drag-drop.py, compile/category-assignment-contract의 기존 Python, terminology의 check-ui-terminology.py. 신규 workflow/job/검사 엔진 대신 기존 소유자 강화. Native CI의 compile/layout/terminology/unused/navigation/interaction/output/performance 8 호출은 현재 상위 needs 없이 시작; 단순 빠른 검사 실패만으로 무거운 job이 시작되지 않는 구조는 아님. Native CI 결과/보안 exact SHA 의무/PR, dispatch trigger 및 CT-03 명칭·외부 참조를 임의 변경하지 않음.
- CT-04-A [우선 이관 권장] structural_divider_contract_tests::production_has_no_unreviewed_compact_divider_calls(ui_regressions.rs 2651~2685): production source 읽기/호출 count/금지 호출 문자열뿐. Rust의 file/count와 JS의 file/function/argument/count 불일치. JS audit 995~1000, main 2416~2422의 review 배열로 미승인 호출이 advisory로 떨어짐. 기존 token 기반 빠른 gate에서 hard fail로 승격하고 실제 승인된 compact 사용의 범위와 raw rule 금지 책임을 같은 원본으로 일치. 기존 차단 기대값/우회 사례/테스트 제외 범위/허용 상한/공통 owner 검증을 대조해 동등 이상 검증을 확보한 이후에만 기존 Rust lexical 책임을 제거. structural_divider_counts_implicit_spacing_only_once(실제 0/8/12 spacing에서 Rect 측정)는 반드시 Rust 유지. 주소 팝업 위반의 기존 수정 승인 절차 별도.
- CT-04-B [우선 이관 권장] typography.rs 1143~1152 billable_row_totals_are_not_kpi_totals_at_call_sites의 RowTotal 호출 개수(주문내역2/결산1)는 소스 읽기로 확인 가능. 기존 호출 문맥/필수 개수/금지 정책을 token 기반 gate로 이관. 그러나 RowTotal.emphasized() 실행 검증 및 실제 font/color/render/geometry는 Rust 유지. 1154~1173 management_tables_do_not_reintroduce_bool_emphasis_renderers는 10개 파일의 금지 helper 문자열만 검사하므로 빠른 owner로 이관 후보. 기존 count가 최신 승인 구조에 맞는지 타 업무 담당과 구분해 감사(통과를 위해 기대값 자동 수정 금지).
- CT-04-C [우선 이관 권장] ui_regressions.rs 375~482의 management_async_renderers_keep_table_slots_invariant, pending_states_preserve_actions_and_error_channels, async_placeholders_keep_slots_and_manual_edit_evidence는 source contains/split/matches만 수행. 특히 실제 실패한 settings.save_bar 호출 assertion은 source contract이며 비동기/저장 실행 성공을 검증하지 않는다. 기존 shared-ui의 composite ownership 및 layout placement에 맞는 필수 호출/금지/문맥/개수 규칙으로 이관 검토. 현재 계약이 새 승인된 구조와 충돌하는지는 별도 소유 업무에서 확인. 실제 pending/error/loaded transitions, 클릭, SQLite, CAS, native callback/작업 수명, 화면 Rect 불변성 테스트는 유지.
- CT-04-D [우선 이관 권장] manual_workspace.rs 4011~405x manual_cards_reuse_the_real_reception_renderers: source의 show render 구간 및 main intake 비교, 공통 section/cell/item/freight 등 호출의 존재/횟수/금지/문맥만 검사. 기존 shared-ui composite owner와 중복되는 범위 일치 후 기존 빠른 gate로 이동. 3946~398x shipment_count_is_one_date_selector_segmented_control, 3990~400x manual_scroll_surface_owns_quantity_and_freight_controls, 4092~410x source_drag_feedback_starts_on_press_and_uses_a_cursor_following_preview, 4825~487x popup_columns_and_outer_chrome_have_one_explicit_geometry_owner는 같은 source-contract 후보. every_nested_manual_dialog_uses_the_real_foreground_window(4282~)는 nested_modal_id 실제 결과도 비교하므로 source 부분만 분리 가능. 후속 manual 실제 입력/IME/gesture/quantity/address/save/렌더러 및 routing 기능 실행은 이관하지 않음.
- CT-04-E [다음 이관 후보, 세부 대조 후 승인]: (1) ui_regressions.rs 499~600 standard_screens_do_not_rebuild_shared_controls/migrated_screens_keep_their_shared_component_entrypoints, 1218 tag chip, 1280~1310 primitive ownership source scan 및 해당 기존 synthetic negative fixtures, 2692 composite owner, 2721 raw label scan, 2787/2815 inline/editor/geometry owner, 2931/3114 source scans. (2) table/regression_tests.rs 597~697 managed_table_screens_use_shared_scroll_constructor/all_live_table_surfaces_use_common_container/registry_tables_share_fixed_column_geometry/standard_text_cells_and_history_header_use_shared_painters: source routing 검사, JS 111~113/1089~1099 기존 registry/shared painter 규칙과 실제 겹침. (3) popup/regression_tests.rs 682/1065/1146/1209/1270/1306/1476 source 계약: input margin 호출, shared workspace/scroll height/공통 modal 진입, freight 구성, confirmation 호출 count. (4) button/regression_tests.rs 31, checkbox/regression_tests.rs 31, card/regression_tests.rs 36/285, scrollbar/regression_tests.rs 31, input/regression_tests.rs 32/51/98, dropdown/regression_tests.rs 118/139/311, category_dropdown.rs 822, item_editor.rs 479, model_group_manager.rs 529 및 ui_regressions.rs 210/761/776 등 source-read 후보 확인. 일부 함수/그룹은 혼합 또는 기존 gate와 중복 범위 다르므로 전체 본문/간접 helper, 실제 CI selector 및 기존 경고/허용표를 대조한 뒤 source-only assertion 단위로만 결정. ui_regressions 1311은 실제 theme 상수 검증 포함, 2502는 실제 geometry 포함; popup 1521은 실제 footer Rect와 source regex/negative fixture가 혼합; category_dropdown 789는 실제 palette 함수 포함; client_manager 954는 실제 KPI 포함. 그대로 유지 또는 순수 source 책임만 분리; 파일명/include_str 존재만으로 Rust test 제거 금지.
- CT-04-F [보류/별도 범위]: recognition-core의 retired residual-review git grep은 이미 Rust compile 이전이나 heavy job 내부에서 실행(이동 이득/trigger 영향 미실증), check-recognition-architecture.py는 실제 cargo test --list/ignored 결과 계약도 요구하므로 문자열 대체 금지. 기존 scope classifiers는 이미 compile 전. check-egui-unused.py 본 검사에는 Cargo compiler diagnostics 필요, --self-test는 filter 자체 검증으로 임의 분리 불필요. Windows CMD help/invalid option 테스트는 실제 실행/exit code 확인이므로 정적화 금지. 보안의 lockfile/graph/history/RustSec/Python/Windows PowerShell/ZIP/OCR/XLSX/isolated DB 계약은 별도 기존 exact SHA 6 jobs 책임 유지, 순수 parse 가능 부분이 있어도 이번 UI scope로 이전하지 않는다. PR/dispatch의 egui-targeted-check는 같은 Rust source 후보가 실행되는 경로를 파악하고 이관 후에도 동일 적용 보장 전 삭제 금지. 나머지 workbook/freight/client/backup/verify-tauri, output/dispatcher, navigation, actual geometry, recognition/recommendation/benchmark/image, official data sync, portable/OCR approval/bytecode/export, security/history 및 visual evidence는 실행·특수 보안·외부 자료·증빙 검증이 핵심으로 통째 이관 금지. ui-visual-evidence의 기존 node 검사는 이미 compile 불필요한 별도 승인/증빙 gate. 36 workflow 전체의 일반 CI 통합/trigger 변경은 제안하지 않음.
- CT-04-G [최종 설계 경계, 승인 대기]: 우선 A~D(최근 실패 4개 source 계약 우선, B 혼합 분리)로 범위를 제한. 각 기존 assertion의 ID/대상/production 범위/조건/수량/승인 예외/부정 사례/기존 모든 실행 경로를 매핑. 기존 tokenizer의 comment/string/test module 처리와 Rust production_source_for_contract의 범위 차이 확인, CRLF/alias/reexport/이름 겹침/누락/함수 경계 및 검사 스스로의 실패를 우회하지 않도록 기존 fixture 책임 보존. 동일한 기대값을 두 언어에 영구 복제하지 않고 하나의 기존 gate 소유자로 이관, 실제 compile-free 차단과 검사 동등성을 승인된 기존 자동 checkpoint에서 확인한 후 중복 lexical 테스트/selector만 정리(혼합 테스트는 runtime 부분 및 존재 검증 유지). 새 테스트/새 job/새 컴파일/새 검사 엔진 추가 금지. 기존 정적 gate를 통과해야 무거운 컴파일 진입하도록 Native CI 의존성 조정은 별도 후속 승인(독립 보안 workflow 건드리지 않음, PR/dispatch 및 required check/skip 의미, 실제 사용자 승인/외부 참조 미확인). 디자인 실패로 독립 DA 검증 7개가 success()에서 skipped 되는 별도 실패 전파 문제는 Q3 범위로 남김. compile 선행 gate 비용과 병렬성 trade-off, 정상 checkpoint wall time 증가 가능, 실패 시 회피 runner 비용 실측 없음. 13m40s 전체 절감 주장 금지; 실제 비용은 이후 적격 자동 CI에서만 판정.
- 상태: CT-04-A~D PROPOSED/STATIC, E/F 추가 후보 검토 또는 보류, G 설계 승인 대기. 기존 CT-03/C-E 및 모든 이전 CI 업무 상태 유지. ASR 팝업 수정 미승인/ASR-06F PARTIAL/ASR-07 BLOCKED 유지. 사용자 Q2 감사 범위만 수행. 운영/CI/test 소스 변경0, 추가 빌드/수동 CI/재실행/신규 테스트/브랜치/Work0. 공식 CI 원장만 [skip ci].

### CT-05 — 기존 Native CI 실패 전파 및 컴파일 재사용 상세 설계 (2026-12-13, 사용자 Q2)

- 기준 MAIN 0ba497981c7f74b15bba2592dbfe461c2aa27ad5. 직전 CT-04의 36 workflow trigger/step 목록을 재사용하고 이번에는 Native CI 8 호출의 실제 조건/step/manifest/target/profile 및 MAIN composite 4개를 직접 대조: native-ci.yml ea84b5ca, egui-compile-gate.yml 6cabfd76, egui-manual-classification-check.yml bad38dc6c, migration-output.yml 2383813a, cell-navigation-contract.yml 457520b8, workflow-performance.yml 9cb4723e, egui-unused-code.yml a9d1bfd6, scripts/ci-precision-scope.sh, check-egui-unused.py, Cargo manifest, security-dependency-audit.yml/security-gitleaks.yml 및 AGENTS/281차 CT-02-F/AUD-02-B/C1/AUD-04-B. 기존 49015330354 회수 근거 재사용(재조회 없음). 본 범위는 일반 Native CI와 직접 공유 action/보안 경계의 실패 전파 설계이며 수동 연구/특수 배포/OCR 전체 workflow 내부의 간접 fixture 관계 전수 분석을 주장하지 않음.
- CT-05-A [최우선, Compile Job]: production cargo check(121~123)와 egui test binary discovery(191~221), packager candidate/CMD(124~150), DA standalone lib, portable_ocr integration, workbook integration, Tauri lib는 서로 다른 실행 근거. 현재 security 발견 단계는 MAIN에서 production check가 실제 success/failure이면 실행하며, AUD-04-B의 CI_EGUI_BIN_COMPILE_FAILED는 정확한 egui manifest/bin/확정 rustc E-code 및 build-finished false + nonzero 조건일 때만 true. 이 기존 조건은 유지. UI assert 실패/누락 테스트/다른 manifest/네트워크/링크 등 불명 오류를 같은 binary 컴파일 실패로 확대 금지. 기존 discovery의 성공 list 결과를 test-target readiness(발견 성공 시점)에 재사용, 실제 검사 결과와 분리(같은 step의 후속 assert 실패에도 readiness를 잃지 않음). 필수 source/fixture 준비 실패 및 취소는 차단; setup 실패 뒤 무조건 always 실행 금지. 팝업 검사의 success()(259)와 shared design의 packager success 요구(304)는 UI binary 실행의 직접 전제 아님. portable OCR/DA notification/archive(229~257)의 success() || egui compile failure 또한 일반 assertion failure에는 실행 차단. UI 테스트는 같은 binary discovery, 독립 portable/DA는 자신의 기존 대상 준비 조건 기준으로 실행. 기존 production/packager 실패 자체 및 보안 승인 판정 유지. 조건 구체화 시 PR/dispatch의 기존 trigger/검사 범위/프로파일 유지, MAIN부터 적용. 최초 발견이 모호하게 실패한 경우 기존 보수적 정책 유지, 자동 재시도 추가 금지.
- CT-05-B [최우선, DA 7+기타]: compile 374~443의 business transition / legacy defect / validation gate / dependency coverage / field-level changes / category assignment / drag write replay는 모두 동일 standalone DA manifest/--lib/egui target. 현재 조건 success() || egui compile failed라서 UI assertion 실패 시 7개 SKIP(실제 49015330354), 반대로 egui binary 실패 플래그 true이면 선행 DA 자체 실패에도 계속 시도. DA 첫 기존 discovery(243 notification list)를 자신의 대상 준비 증거로 사용하고 이후 DA 필수 검사에 선행 UI/packager 성공 조건 제거. 확정 동일 DA target 컴파일 실패 시 같은 프로파일의 후속 검사만 차단하도록 AUD-04-B의 엄격한 진단 원리를 재사용하는 설계; 기존 first list에 JSON 출력 옵션 등 필요한 최소 변경만 허용, 새 no-run/cargo invocation 금지. 모든 DA 검사 성공이 아닌 컴파일/list 성공과 실제 검사 성공을 구분. brand deletion(444~459)도 DA 자체 준비에 연결. 기존 각 test discovery/필수명/개수/ignored/exit code 검증을 보존하고, 정확히 같은 list를 재사용할 때만 중복 --list 정리. MAIN의 workbook/Tauri/freight/client/backup 5 외부 step(461~487)은 이미 선행 실패와 무관하게 실제 compile_source 시도 후 실행하므로 KEEP. Tauri 및 packager 서로 다른 target/profile/실행 증거 유지.
- CT-05-C [최우선, Manual Windows]: manual-classification 417~511의 검사 21개 step(마지막 source assertion 실패), 뒤 513~743 29 step 전부 SKIP 실제 확인. 일반 success() 기본값에 의존하며 첫 order-history list와 후속 test 결과가 하나의 step에 섞여 있음. 첫 기존 list에 egui test discovery 성공 및 확정 실패 정보 보존, 해당 step 안의 두 test 성공과 분리. 이미 존재하는 최초 DA 명령(489 authoritative replay) 및 이후 list/정확 DA_TEST_PROFILE_ARGS 분기를 사용, DA는 egui assertion과 독립. 기존 test profile opt0/opt1, MAIN debug1, DA package opt0 override, LTO 분기, target, cache key 유지; 다른 프로파일끼리 결과 승계 금지. 후속 독립 step은 !cancelled + 해당 실제 준비/대상 조건으로 실행하고 기존 required exact names, ignored 검증, CLI flags, stdout redaction, 종료 코드 유지. 다중 검사 step(662~743, 30여 명령)의 첫 assertion fail-fast는 동일 target 정상 준비 후 독립 검사별 실패를 기존 배열/exit 방식으로 수집하고 끝에 실패 반환하는 후보. 모든 명령이 독립이라는 전제 금지: fixture 생성/소비, 테스트 발견/실행, learning full/quick 조건은 유지. 기존 50분 timeout 내 실측 없으므로 최초 수정은 실제 skip 원인인 step 간 조건 우선, 큰 step 내부 묶음은 후속 승인.
- CT-05-D [우선, Linux output]: migration-output 59 output standalone 실패 후 64 integrated dispatcher 및 93 independent rules가 기본 success()로 생략됨(실제 49015330354). 서로 다른 manifest이며 output test assertion이 dispatcher/rules의 실행 전제는 아님. 기존 precision classifier + rust_toolchain/checkout 성공, !cancelled 조건으로 독립 dispatcher/rules 실행. 5 recognition step의 MAIN recognition_owner=true에 의한 의도적 중복 생략(66~92)은 KEEP; PR/dispatch의 원래 scope 유지. 이미 독립 실행하는 receipt(98~101) KEEP. 별도 target을 하나로 강제하지 않음; 현재 .cargo-target 재사용 및 standalone output의 --skip output::/rules::/recognition::, integrated suite 기존 책임 보존. 확정 동일 target build failure에만 후속 동일 target 차단, 다른 manifest 실패로 무조건 차단하지 않음. 앞서 실패한 MAIN에서도 필요한 별도 manifest 검사가 새롭게 실행되므로 실패 run 총시간/CPU 증가 가능, 정상 run의 검사/컴파일 신규 추가 0.
- CT-05-E [실제 의존성 유지/부분 개선]: recognition-core의 baseline compare(141~189)가 manifest/case harness/catalog 동기화와 측정 비교를 한 step에서 수행; field truth(190~235)는 동일 준비에 의존. 해당 준비가 실패했다면 비교 금지, 단 정확도 assertion failure 자체는 current-only regression/diagnostic의 전제 아님. 별도 준비 flag를 기존 step 내부에 둘 수 있으나 독립 field truth의 준비/보고/개인정보 마스킹 계약과 scope 확인 후 설계; 우선 수정 보류. navigation의 단일 shell 8개 독립 filter, performance의 benchmark + cache/freight group(3 filter)은 기본 fail-fast로 뒤가 중단 가능. 동일 binary/profile 준비 성공 이후 independent assertion 누적 실행 및 최종 실패 후보, 현재 실제 실패 사례 없고 필터별 결과/측정 간 환경 영향 미확인으로 후순위. unused Python은 이미 production/tests 두 cargo check를 각각 실행, 합산 실패 및 OS matrix fail-fast=false; force-warn 진단용 compiler flags가 다른 실제 빌드와 구분되므로 KEEP. security dependency matrix fail-fast=false/별도 exact SHA 6 jobs, 특수 security/packager approval/release 및 raw-log 보호는 이번 변경 제외.
- CT-05-F [MAIN composite 내부]: workbook action 10 active steps(마지막 I09 retired false 별도)는 workbook integration, DA lib, egui bin 및 ignored benchmark가 같은 composite에서 기본 success()로 전파; client action은 DA/Tauri/egui 3 target의 독립 가능 후보; freight action의 DA/Tauri 검증 다수 뒤 실제 prepare_egui_shipping_gateway_fixture가 runner.temp DB를 만들고 shipping_gateway_direct_roundtrip이 그 DB를 사용. 이 fixture 생성 성공은 진짜 의존성으로 반드시 유지(명시 step id/outcome, 같은 run/DB 경로, 실패/취소/skip이면 소비 금지, 이전 fixture 사용 금지). 다른 선행 검사의 실패가 fixture 성공과 동일 의미는 아님. backup은 실제 PASS 개수/보안 경로 검사 유지; retired false 경로 재활성화 금지. composite는 PR/dispatch 및 MAIN에서 재사용되므로 기존 standalone 범위와 호출별 flag 초기화/출력 스코프를 검토해야 함. 첫 승인 범위에서는 composite 변경을 보류하고 이후 별도 승인(이전 AUD-04-B 범위 유지).
- CT-05-G [preflight / 판정 분리]: CT-04 source-only 검사 이관이 먼저 완료되어 기존 빠른 gate의 실제 hard failure가 되도록 해야 함. native-ci.yml 8 호출은 지금 서로 needs 없음. layout/terminology 및 compile 내부 design/category 정적 job을 활용, egui 관련 무거운 검사의 선행 차단을 별도 검토. 독립 output/recognition/performance/보안까지 모든 UI 정적 실패로 차단하는 전역 needs는 이번 재감사에서 비권장(CT-04 제안 정교화). 비용 절약과 독립 증거 확보 중 정책 선택이 필요: 빠른 실패 시 UI 중심 heavy 작업을 시작하지 않는 fail-fast와, 이미 컴파일 준비 성공 후 assertion 실패 시 해당 target/독립 업무 검사를 계속 수집하는 collect-failures를 구분. Windows compile Job은 UI 외 DA/Tauri/packager까지 포함하므로 전체 Job에 layout needs 추가하면 독립 검사도 차단; 별도 runner/job 분할 없이 단계 단위 gate 또는 기존 책임별 호출 구조에서 적용 범위를 결정해야 함. 기존 13 jobs/이름/trigger/defer predicate/concurrency/required check 계약/보안 exact SHA 유지. branch protection 실제 설정 기존 조회403, 외부 required check 이름 미확인. 새 needs/정적 차단 방식은 이 제약 해소 후 별도 승인.
- 최소 구현 우선순위 CT-05-A/B/D(실제 차단 경로와 명확한 manifest 의존성) → C(동일 egui/DA profile 내 독립 step) → E/F(실제 fixture/공유 composite 간 관계) → G(CT-04 연계). 기존 명령/검사 집합/selector/누락·ignored·exit 검증과 source SHA 동일성 유지. same runner/manifest/target/features/profile/toolchain/flags/inputs 및 필요한 fixture가 동일한 경우만 컴파일/list 증거 재사용. 현재 Windows compile 기본 test profile과 manual의 선택 opt1/debug1/DA override는 서로 다르고 runner도 다름; Linux Release performance, force-warn unused, 보안 exact SHA를 단일 binary로 무단 통합 금지. 각 Job의 기존 Cargo target과 cache 유지, 추가 job/workflow/runner/빌드/검사/테스트/영구 상태 없음. 성공 표시 조작(continue-on-error, exit 0, always green summary, skipped PASS) 금지. 기존 step fail을 유지하면서 이후 독립 step 조건만 정확화; 동일 step 내 independent 결과를 누적한다면 모든 실패를 명시하고 마지막 nonzero. 전체 run은 하나라도 required FAIL이면 FAIL, 의도적 미실행과 차단은 별도 기록. 정상 run 신규 compile 명령 0 목표, 실패 run 독립 검사의 기존 compile이 복구되어 증가할 수 있으며 시간 단축 미보장. 실제 시간/실행 순서/취소/PR/dispatch/동등성 미실증.
- 상태 CT-05-A~D PROPOSED/STATIC, E/F 후속 후보, G 별도 승인 대기. CT-04/CT-03 및 ASR 기존 상태 보존. 이번은 감사 및 설계 기록만, 운영/CI/test 소스 변경0, 기존 CI 재조회/신규 테스트/빌드/수동 CI/새 checkpoint/브랜치/Work0. 실제 적용 시 승인된 최소 CI 변경과 공식 원장을 한 원자적 [ci checkpoint]로 반영해야 함. 이번 원장만 [skip ci].

### CT-04 / CT-05 통합 최소 구현 계획 (2026-12-13, 사용자 Q1)

- 기준 MAIN 47ddd7b687c5849a791ae62d17544fab83e2a123. CT-04(0ba49798), CT-05(47ddd7b6), 281차 AUD-01/AUD-04-B 및 CT-02-F 규율 유지. 기존 결과/감사 재사용, 추가 CI 조회 없음. compile workflow 6cabfd76, manual bad38dc6c, output 2383813a, targeted 60062524, layout 247c88b9, shared-ui 77529964, ui_regressions 51f32b25를 다시 확인. 통합 작업은 별도 대규모 재편/새 업무 ID 생성이 아니라 두 기존 ID의 공통 실행계획이며 기존 상태를 덮어쓰지 않는다.
- 목표 우선순위: (1) 승인된 검사 강도 보존 및 미실행 성공 오인 방지, (2) 기존 소스 전용 검사 책임 단일화, (3) 준비된 동일 대상과 독립 검사의 실패 증거 회수, (4) 안전하게 차단할 수 있는 컴파일만 회피. CT-04는 검사 내용/소유권, CT-05는 실행 조건/실패 전파로 분리; CT-04-G/CT-05-G의 공통 scheduling 설계는 한 번만 수행. CT-05의 독립 실행 설계와 CT-04의 사전 차단 설계가 서로 상충하지 않도록 전역 layout needs는 현 범위에서 제외.
- 1단계(구현 전 계약 매핑, CT-04-A~D + CT-05-A~D): 기존 검사 ID/실행 selector/정확한 assert 및 예외/생산 범위/부정 fixture/PR 및 직접 dispatch를 표로 연결. 추가 확인: compile-gate 310,324,336~345의 broad groups와 352~371의 nonempty group/7개 clipping 필수명 검증은 유지. manual 512 단독 source 검사와 533의 해당 테스트 skip(기존 중복방지) 연결; targeted-check 139 management_async_behavior_regression_tests, 267 typography group, 129 management_async_layout, 123 shared_ broad selector 및 나머지 직접 실행 경로 보존. layout workflow는 workflow_call 및 경로 기반 PR만 존재(직접 dispatch 없음); MAIN static PASS를 다른 경로에 승계할 수 없음. 실제 이관된 책임은 PR/dispatch에서도 기존 동일 source gate로 실행되도록 기존 entrypoint/step을 재사용하거나 최소한 해당 검사의 기존 실행 위치를 보존한다. 새 job/runner 추가 금지; 필요한 경우 기존 non-MAIN step을 같은 gate의 실행으로 교체(정확한 scope/Node 환경/PR 중복 여부를 확인)하는 후보. 기존 직접 실행 경로가 보장되지 않으면 Rust 제거 보류. 전체 test 그룹/파일 삭제 금지.
- 2단계(CT-04-A~D): 기존 check-egui-shared-ui.mjs의 tokenizer/audit/기존 self-test 책임 활용. A compact divider hard fail 및 승인표를 file/function/argument/count로 단일화(두 표의 freight_manager/popup 등 서로 다른 예외는 실제 승인 근거와 callsite 확인 전 합집합/교집합 기계 적용 금지); B RowTotal source count와 금지 helper만 이관, emphasized()/실제 색상/geometry 유지; C async source assert만 이관(기존 settings.save_bar 기대값이 승인 구조에 유효한지 별도 확인; 통과를 위한 운영 변경이나 검사 무력화 금지); D manual renderer source 검사만 이관. 우선 최근 실패 4개 책임 + 이미 확인된 동종 source-only 보조 assert 중 동등성 확인된 것만; E/F 확대 금지. 기존 source 계약의 부정 사례, 테스트/주석/문자열/alias scope, 누락, 실제 호출 수/위치 보존. 기존 Rust assertion 제거와 기존 selector/skip 변경은 모든 기존 경로 동등성과 실제 차단 증거 확보 후에만; 혼합 테스트는 runtime 책임 보존. 동등성 미확인 항목은 기존 hard gate 유지하며 미이관으로 기록. 신규 검사 엔진/새 테스트 업무 없음(기존 계약 및 기존 self-test/부정 fixture 이관만).
- 3단계(CT-05-A/B/D/C): 동일 승인 변경 집합에서 기존 compile/manual/output workflow의 조건을 정리. 기존 checkout/toolchain/profile/cache 준비 및 기존 discovery의 실제 성공, 동일 target의 확정 실패를 분리한다. 이미 존재하는 명령을 사용하며 별도 cargo check/build/test --no-run 또는 재시도 명령 추가 금지. compile: first existing egui list의 readiness 및 AUD-04-B 실패 flag 보존, popup/shared design은 egui target 준비를 기준으로 하고 packager assertion 성공에 묶지 않음. portable_ocr, standalone DA notification/archive, DA 필수 7 및 brand deletion은 자신의 준비/동일 target 실패만 기준. DA 최초 list 재사용, 모호한 실패는 기존 보수적 정책(추가 재시도 없음). 5개 MAIN 외부 composite 호출 조건 KEEP. output: 기존 precision/toolchain/setup 성공 + !cancelled에서 standalone output assertion 이후 integrated dispatcher/rules 실행, receipt 기존 독립 조건 및 recognition_owner skip 유지. manual: 첫 기존 egui list의 실제 성공을 후속 assertion과 분리, 첫 기존 DA 명령의 동일 profile 준비를 별도 판정, 독립 step의 기본 success() 제거 대상만 변경. 내부 다중 명령 fail-fast, 실제 fixture 생성/소비, recognition baseline 비교, navigation/performance, composite 내부, security, targeted의 독립 실패 전파는 별도 후속 후보. 단순 env flag가 false라는 이유만으로 READY 간주 금지. 최초 list 불명확 실패/누락/ignored/비정상 종료 시 해당 필수 검사는 실패 또는 차단으로 남김. 기존 승인 테스트 범위/명령/실제 실행 확인/결과 redaction 및 50분 등 timeout 유지.
- 4단계(CT-04-G/CT-05-G 단일 실행 정책): 기존 layout Job hard-fail을 독립 정적 결과로 승격하고 defer에서 즉시 검출하는 장점을 활용. 다만 Native CI 전체의 무거운 Job을 layout에 의존시키면 Compile Job의 packager/DA/Tauri와 독립 output/recognition/보안까지 부당 차단된다. 현재 승인 후보에서는 native-ci.yml needs 변경 보류, 같은 Runner에서 독립 검증 보존을 우선한다. 따라서 정적 gate 실패를 조기 표시하고 비싼 단계의 중복 문자열 검사를 없애도 이미 병렬 시작한 전체 Windows 컴파일을 반드시 회피하는 것은 아님. 이후 실제 비용 절감을 위해 UI 전용 Job(예: navigation)만 기존 layout gate에 연결하는 선택적 admission, 혼합 Job은 단계별 의존성 또는 기존 defer→최종 checkpoint 경계를 검토. 별도 runner/job 분할, 중복 preflight 실행, 독립 업무/보안 차단 및 검사 실패를 skip PASS 처리 금지. required checks/외부 참조와 직접 경로 보존 및 사용자의 비용 대비 독립 증거 우선순위 승인 없이는 적용하지 않는다. 이 제한은 이전 전역 선행 검사 개념도를 정교화한 것이다.
- 최소 변경 예상 경로: scripts/check-egui-shared-ui.mjs; egui-app/src/ui_regressions.rs, typography.rs, manual_workspace.rs의 기존 #[test] 영역만; .github/workflows/egui-compile-gate.yml, egui-manual-classification-check.yml, migration-output.yml; 동등한 직접 실행 경로 보존이 필요한 경우에만 egui-targeted-check.yml/egui-state-layout.yml; 공식 ci-test-routing.md. 총 기본 8파일(원장 포함), 조건부 최대 10파일 예상. 실제 승인된 assertion/selector 대응에 따라 범위 축소, 추가 파일 필요 시 별도 근거/승인. 운영 UI/주소검색/업무 엔진/DB/보안/CI concurrency/cache/profile/trigger/Job 이름 변경 없음. ASR divider 코드 수정은 별도 미승인 업무로 유지; 이번 변경이 기존 실패를 빨간 정적 gate로 옮길 수 있으나 결함 해결과 혼동하지 않음.
- 반영/검증: 위 1단계 상세 계약 매핑을 먼저 확정하고 사용자 구현 승인 전 운영/검사 변경 금지. 구현 승인 후 동일 작업의 실제 변경을 가능한 한 하나의 원자적 MAIN [ci checkpoint]에 반영(검사/CI 변경은 defer 금지), 기존 자동 CI만 사용. 동등성 확보되지 않은 기존 Rust 검사 삭제를 강행하지 않으며, 실제 증거를 선행 확보해야 하는 정리 항목은 이후 실제 승인된 변경 경계에서만 정리; 단순 확인 목적 추가 checkpoint/빈 커밋/수동 실행 금지. 단일 checkpoint 무조건 전체 완료를 보장하지 않음. 회수 시 static 실제 hard-fail/기존 필수 검사 범위/compile 상태/독립 step 실제 PASS·FAIL·BLOCKED·scope skip/기존 Cargo 명령 수/동일 profile/보안 exact SHA 6 job 및 PR/dispatch 미실증 여부를 구분. 기존 모든 required 실패 유지, 성공으로 덮지 않음. 실제 비용/시간 측정 전 13분 절감 또는 전체 CI 성공 주장 금지. 실패 후 독립 검사 복구로 기존 실행 명령 수와 시간은 늘 수 있음.
- 판정: CT-04-A~D 및 CT-05-A~D 통합 구현 순서 DESIGN PLAN 확정(구현 미승인, PROPOSED/STATIC 유지), 1단계 상세 매핑/조건 확정은 남음. CT-04-E/F, CT-05-E/F, 통합 G scheduling은 후속/보류, CT-03 및 ASR-06F PARTIAL/ASR-07 BLOCKED 기존 상태 유지. 현재 업무는 공식 원장 [skip ci] 기록만. 운영/CI/test 소스 변경0, 신규 검사/추가 빌드/수동 CI/새 checkpoint/브랜치/Work0.


### 299차 — CT-04 / CT-05 통합 계획 1단계 계약·실행 경로 매핑 (2026-12-13)

- 297차 마지막 통합 계획 4378ec814f1678334916a60ccbb4c7e576a10231을 인수. MAIN ref 직접 확인, 57c1c7e8 이후 변경은 이 CI 원장 38행뿐. AGENTS 및 기존 원장, verification-ledger를 확인. 이전 49015330354 회수 기록 재사용, CI 재조회/실행 없음. 사용자 승인된 1단계 정적 조사만 수행하며 ASR 운영 변경 및 타 차수 수정은 제외.
- CT-04-A: ui_regressions.rs 2624~2687. 실제 Rect 0/8/12 간격 검사는 Rust 유지. lexical 검사는 src 바로 아래 .rs, theme 제외, 파일 시작 cfg(test) 제외, production_source_for_contract로 최상위 테스트 모듈 제거, 줄 주석 및 ui_primitives 선언 제외, soft_divider 호출 문자열 수/파일 상한과 theme::soft_rule/theme::divider/.separator 금지. JS 398~436/826/989~1000/1485~1488/2395~2445의 기존 productionTokens/audit/selfTest를 연결. 현재 테스트는 review=null에서만 hard-fail을 확인하며 main은 review=[]를 전달하므로 실제 운영 진입점의 차단 계약 불일치. 다른 advisory는 유지하고 compact 위반만 failures에 귀속. 기존 JS 함수/인자/수량 범위 보존, 직접/별칭 import 및 bare call/재수출/함수명 충돌 및 test-only 분리 검토 필요. 기존 Rust 허용표의 freight_manager(1)는 현 소스 호출 0; JS의 popup/mod.rs:detail_divider:self는 현 소스에 해당 호출/함수 없음. 삭제된 호출에 신규 면제 부여 금지. settings_view 등 실제 위치·승인 근거가 불명확한 예외는 합집합 적용 금지. address_search_popup의 미승인 호출은 두 검사에서 계속 차단해야 한다. 기존 lexical gate 제거는 모든 호출 경로와 실제 hard-fail 동등성 근거 후에만 가능.
- CT-04-B: typography.rs 1143~1173. 이전 RowTotal 문자열 count 2/1과 emphasized()==false의 혼합 검사는 분리 대상. MAIN order_history_manager.rs 527에 table::history_amount_cell 호출 1개, RowTotal 직접 문자열 0개. table/mod.rs 1430~1445에서 RowTotal role 하나를 일반/경고 2개 분기에 사용. daily_settlement_manager.rs 506의 RowTotal 1개 유지. JS 1083/1138은 공통 amount helper 호출/내부 두 painter 경로를 이미 확인. 따라서 count를 단순 0/1로 완화하거나 기존 실패를 새 gate로 복사하지 말고 공통 경로와 role 전달을 검증하는 계약을 별도 승인 근거와 연결해야 함. emphasized()/실제 font/color/geometry Rust 유지. 10개 대상의 retired freight_table_cell_galley/client_table_cell_galley 금지 검사는 독립 source-only 후보이나 이번 4개 실패 계약 우선 범위에서 보조 이관은 보류 가능.
- CT-04-C: ui_regressions.rs 375~482의 3개 함수는 모두 소스 assertion. pending_states...의 freight pending/notice/mutate, product overlay/write 3종/pending, settings pending/save, messages pending/card/tabs/no-align/save/confirmation, workbook show_menu의 enabled, client 캡처 2회, 공통 action과 export/preview dispatch 책임을 유지. settings_view.rs 743~778에서 pending 반환, 일반/기본 페이지 management_save_page, dirty/busy/read_only 조건 및 clicked->self.save 실제 연결 확인. ui_layout.rs 255~270은 공통 body viewport/save reserve/설정 저장 버튼 반환. JS 1104~1113은 이미 공통 helper 및 owner 호출을 검사. 구 save_bar 문자열은 현 소스에 없음. 기존 의도를 대체할 검사는 두 호출부와 활성/저장 조건까지 보호해야 하며 이전 승인 근거 연결 없이 기대값 변경 금지. 같은 그룹의 placeholders와 manual edit evidence(4개 placeholder, scroll/날짜 유효성, writable/dirty, alias diagnostics, main edit history/manual model) 및 layout 계약은 제거 금지. 해당 2개 group이 모두 source-only이므로 비게 되는 Rust group을 기존 nonempty guard에서 삭제하는 작업은 새 gate 및 동일 selector 경로 증명 이후에만 허용.
- CT-04-D: manual_workspace.rs 4011~4079 전체 source-only 본문 확인. 생산 범위(테스트 모듈 경계 및 show~manual_hover_target), 3개 section과 UI/제목, 7 공통 호출, main과 5 공통 계약, 금지 legacy helpers, quote/item/freight 계산 근거, product click/ItemEditor, 편집/blur/삭제/DA 요청, manual table/Grid 금지, navigator feedback과 화살표만 비활성화 계약 유지. 현재 manual 2530의 reception_recipient_fields_with_search는 composite_reception.rs 169~230의 공통 실제 구현; 기존 reception_recipient_fields는 해당 구현에 None 전달하는 wrapper. main 9347도 with_search 사용. 따라서 구 함수 문자열의 실패는 공통 소유권 단절의 확정 증거가 아님. 공통 실제 구현 및 양쪽 현행 호출을 연결하는 수정 후보, 주소 버튼/5개 필드/응답 계약 변경 없음. 위 source-only 테스트 하나가 우선 대상이며 나머지 manual gesture/geometry/quantity/address/quote/routing Rust 유지. 제목/ID/필드/operation literal의 값은 productionTokens가 <literal>로 치환하므로 원본 토큰 literal 값 보존 경로가 필요. 단순 함수명 count로 전체 계약 대체 금지.
- 공통 selector 매핑: compile-gate 310 divider group(A runtime 유지), 324 typography group(B runtime 유지), 344~345 management async 2 groups(C), 351~371 group nonempty + 7 mandatory clipping 이름 확인 및 실패 누적 유지. manual 512 D 단독 실행, 533 그룹에서 D 및 shipment_count source test를 제외하는 기존 중복 방지; D 삭제 시 해당 skip만 정리, 다른 skip/나머지 group은 유지. targeted dispatch 120 shared_ broad selector, 125/139 C 두 group, 267 B group. layout workflow 1~30은 workflow_call/경로 PR만이며 Node22 설정과 기존 full production gate가 있음. compile/manual의 자체 PR 및 dispatch와 targeted 직접 dispatch는 MAIN layout 결과를 승계할 수 없다. 같은 source gate를 기존 실행 경로에서 선택적으로 재사용하는 조건부 최소 범위는 compile/manual/targeted의 기존 job 안에서 해당 책임을 옮기는 방식이며 Node 실행환경·트리거·필터·required check 및 전체 직접/로컬 Cargo 경로 대조가 미확정. 직접 실행 보장 전 Rust 삭제/selector 변경 0. 기존 self-test fixture와 실제 production audit 경로를 모두 검사해야 하며 단순 호출 수 비교는 동등성 근거가 아님. E/F 추가 후보 이관 없음.
- CT-05-A/B: compile 121 production check, 124~150 packager/CMD, 151~228 첫 egui test discovery 및 security exact names, 229 portable OCR, 237 첫 DA notification list, 249 DA archive, 258 popup, 303 shared design, 374~443 DA 7, 444 brand, 461~487 외부 MAIN composite/persistence. 기존 first list 성공과 실제 검사 결과를 별개로 보존. readiness는 nonzero 없는 실제 discovery 및 해당 대상의 유효한 목록에서만 설정, 실제 필수 이름 누락/테스트 실패는 FAIL 유지. AUD-04-B MAIN의 exact manifest/bin rustc E-code + build-finished false + exit nonzero 분류 유지. DA first list는 정확한 DA manifest/lib/target/profile로 같은 분류 원리 적용 후보. egui 준비 성공이면 packager/OCR/DA/이전 UI assertion 실패에 무관하게 popup/shared design 실행; OCR은 독립 test target; DA 후속 8개(7+brand)는 자신의 준비에 종속. 모호한 discovery 실패는 자동 재시도 금지 및 해당 대상 BLOCKED. security 6 job exact SHA와 외부 5 step 조건 KEEP. setup/checkout/toolchain 필수 준비 상태를 explicit step outcome으로 확인해야 함; 단순 !cancelled 또는 실패 flag=false는 readiness 아님.
- CT-05-C: manual 352~416 checkout/learning classifier/opt0/opt1/debug1/LTO/DA override/cache, 417~427 최초 egui exact list와 두 실제 검사, 489 첫 DA authoritative replay, 491~502 혼합 egui+DA, 512 source 계약 실패, 513~743 후속 검사. 최초 egui list를 실제 준비 증거로 기록한 뒤 egui assertion 실패 전파만 제거. DA는 489의 기존 명령에 동일 대상 분류를 연결, 이미 성공한 compile과 실제 replay 실패를 구분. 기존 명령을 더 만들지 않으며 혼합 step 내부 및 662~743 대형 step의 명령별 fail-fast 정리는 이번 제외. 491 등 혼합 단계의 실제 대상 조합을 확인하지 않고 전체 step 조건을 일괄 교체하지 않음. 50분 timeout/기존 scope와 profile 유지. 최초 DA 명령의 test compile 성공을 명확하게 구분할 수 없으면 해당 조건은 보수적으로 유지.
- CT-05-D: output 39 precision, 47 toolchain, 59 standalone output, 64 integrated dispatcher, 66~92 recognition_owner/precision 조건, 93 standalone rules, 98 receipt. 기존 checkout/precision/toolchain/cache 준비를 확인하고 !cancelled에서 독립 dispatcher와 rules 실행. recognition_owner=true intentional skip 및 receipt KEEP. PR/dispatch에서 기존 recognition 선택 조건 그대로 유지하며 해당 branch의 실패 후 독립 실행 범위는 별도 승인 없이는 확대하지 않음. 3개 다른 manifest를 같은 바이너리로 보지 않고 현재 .cargo-target 및 기존 standalone skip을 유지.
- 최소 구현 승인 후보: (1) 기존 JS fast gate의 compact hard-fail 전환 및 4개 계약의 현행 호출 매핑(실제 기존 역할 변경 승인 확인 필수), (2) compile/manual/output step 준비 상태 및 독립 조건 분리, (3) 직접 실행 경로 동등성 미입증 시 기존 Rust 검사/selector 유지. 기존 targeted와 layout 변경은 직접 경로 대체를 승인하는 경우에만. 이번 1단계에서 확정된 삭제 0, 확정된 신규 테스트/컴파일/Job 0. source 이관에 필요한 동등성 및 3개 기존 기대값의 승인된 대체 계약은 구현 전 남은 확인 사항. 운영/CI/test 소스 변경 없음. 새로운 정적 gate도 아직 실행하지 않았으므로 PASS/CLOSED 금지. CT-04/05 A~D PROPOSED/STATIC, E/F/G 보류, ASR-06F PARTIAL/ASR-07 PARTIAL/BLOCKED 유지. 공식 원장만 [skip ci], Work/신규 브랜치/추가 빌드/수동 CI/재실행/새 checkpoint 없음.


### 299차 — CT-04 승인 원본 대조 및 최소 수정/중복 제거 범위 확정 (사용자 Q1, 구현 승인 대기)

- 기준 MAIN 459a52e17cfb72a15459d0d0a38f962170f2c3f8. 이전 1단계 조사와 49015330354 회수 기록 재사용. 이번에는 승인된 설계/구현 커밋의 실제 diff와 최신 호출부를 대조. CT-04-B/C/D의 기존 실패 원인이 승인된 공통 소유권 이전을 반영하지 않은 소스 검사 기대값임을 정적으로 확인. 기능 실행/실화면 PASS 증거는 아님. A는 현재 주소 팝업의 미승인 compact 사용에 대한 기존 검사 FAIL 유지(ASR 수정 별도 승인).
- B 승인 출처: docs/egui-management-ui-reference.md:39 및 docs/management-layout-rules.md:103은 주문내역/일일결산 반복 청구 합계 RowTotal=Regular+TEXT, 별도 KPI 강조만 허용. 291차 OWN-06-F1 사용자 승인 구현 66f7d29ef0dfc49ae9faed68a320bce99012f5fd의 work-tracker 및 실제 diff는 order_history_manager의 RowTotal 두 painter 분기를 table::history_amount_cell로 이동(원래 clip/색/anchor/업무 값 보존). 최신 order_history_manager.rs:527의 공통 호출 1, table/mod.rs:1430~1445의 RowTotal 역할 1과 정상/경고 history_data_text_with_state 호출 2, 해당 helper 1398~1410의 role->galley/color 전달, daily_settlement_manager.rs:506의 기존 RowTotal 1 확인. 기존 JS 1083/1138/ownedCompositionScopes에 이미 있는 위임 개수 강제 재사용. 이관할 것은 기존 테스트의 소스 count 부분만: 주문내역 draw_line의 청구 합계 열/total/state/warning의 실제 helper 전달 및 공통 owner의 단일 RowTotal binding과 두 분기의 동일 role 사용, 결산 report_table의 기존 청구 합계 역할. RowTotal의 역할을 KPI나 Money로 바꾸거나 두 painter 중 하나를 우회하면 실패하도록 기존 owner 계약 강화. Rust의 emphasized()==false 및 실제 폰트/색/geometry 테스트 유지. count 기대값만 2->0으로 변경 금지. 별도 10파일 bool renderer 금지 테스트는 이번 최소 이관 제외(기존 유지).
- C 승인 출처: 291차 OWN-06-C 설계 b8f8467362652295eec53f61ea1fbd78be5095b6 및 사용자 승인 구현 97235756794eb05ede5f990c619ec6410846bf6f의 work-tracker/diff. settings_save_reserve/save_bar의 중복 조립을 management_save_page로 이전, 기존 scroll ID/System no-save/동일 pass dirty/read_only/busy/click->save/gateway/CAS 유지 계약. 최신 settings_view.rs:743~778 및 ui_layout.rs:255~270, 기존 JS 1104~1113의 정확한 scope/call count 확인. pending_states_preserve_actions_and_error_channels 중 save_bar 기대값만 승인된 동등 역할로 갱신: pending guard와 placeholder/return, show_page 및 show_basic 각각 공통 페이지 호출, 일반 탭 System 제외 및 기본 탭 true, body callback의 same-pass !read_only&&!busy&&dirty, clicked->self.save(gateway,ui.ctx().clone()), 공통 owner reserve/viewport/버튼 enabled 연결 및 no-save 반환. 기존 source-only 함수의 freight 3/product 5/settings/messages 6/workbook menu 분기/수량 및 dispatch 등 나머지 assertion 전부 유지. 같은 module의 async_placeholders_keep_slots_and_manual_edit_evidence 및 별도 management_async_renderers_keep_table_slots_invariant는 이번 최소 범위에서 Rust 유지(2개 group 모두 계속 존재). 실제 비동기 동작/오류/저장 및 Rect 검사는 이관하지 않음.
- D 승인 출처: 287차 ASR-06A~F 사용자 승인 9ca420b265a09e21746fdfcb961b0407c270f5ff, 구현 9bc264a09c3e9dad12049d9d81eaf7f72364b2a8의 address-work-tracker 및 diff. E는 기존 5개 response 보존 + 선택적 주소 검색 버튼 variant를 접수/수동에 공통 적용, 확정/잠금/hover preview에는 검색 추가 금지. 최신 composite_reception.rs:169~230의 기존 wrapper->with_search(None), 실제 with_search 공동 owner, manual_workspace.rs:2507~2560 및 main.rs:9333~9369의 직접 호출/5개 필드/응답/검색 click binding 확인. 기존 manual_cards_reuse_the_real_reception_renderers 전체 4011~4079 assertion 중 obsolete reception_recipient_fields 호출 요구만 현행 승인 계약으로 교체: manual show의 실제 5개 field renderer 호출 및 main 활성 접수에서 같은 with_search owner 직접 재사용, no-search wrapper의 실제 위임 유지. 기존 3 section title/UI, 나머지 공통 호출/금지 helpers, indexed quote/item/freight, 편집 및 수취인 navigator 계약 전체 유지. 다른 ASR 동작/검색 적용·저장/7개 호출부 PASS 판단 금지. 기존 literal/ID/제목 및 show 범위를 잃지 않도록 tokenizer가 원래 보유한 literal token value를 productionTokens에서 별도 보존하는 최소 방식; 기존 v의 <literal> 표현과 다른 검사 동작은 불변. 문자열/주석 속 가짜 호출이 충족 근거가 되지 않으며 문맥/토큰 시퀀스/정확한 수량/양쪽 소스 존재 확인.
- A 최소 범위 재확정: 실제 compact 호출 대조 main.rs:10582 show_workflow_dialog:list 1, order_history_detail.rs:142 payment_panel:ui 1, category_dropdown.rs:356 menu_body:menu 1 및 405 explorer_body:menu 1, navigation.rs:404 date_calendar:calendar 1; settings_view/automatic_message_manager/freight_manager/popup/mod의 현재 해당 호출 0; address_search_popup.rs:390 show:list 1 미승인. 현재 사용 중인 5개 승인 fingerprint의 정확한 file/function/전체 첫 인자/상한 유지, 폐기된 위치의 0사용 면제는 제거 후보(호출 재도입 시 새 검토). 주소 팝업 허용표 추가 금지. audit의 단순 마지막 fn 변수 및 첫 argument token을 정확한 기존 functionScopes/delimiterPairs/callPrefix와 연결; 함수 선언/주석/test-only/문자열 제외, bare/alias import/재수출/함수값 참조 같은 우회는 기존 forwarding/role owner 규칙과 동일한 직접 owner 정책으로 차단. 모든 compact 위반을 main의 review advisory와 분리한 hard FAIL, 다른 review 동작 유지. raw divider 금지 및 Rust lexical 기존 scope(최상위 파일)의 모든 책임 보존, 공통 table/theme owner의 정상 painter/선언은 기존 역할 범위만 허용. 현재의 lexical 분석이 임의 Rust 매크로/동적 간접 호출까지 완전 증명한다고 주장하지 않음.
- 최소 이관 단위 최종 후보 4개: A 기존 source-only test 1개, B 혼합 test의 소스 count assertion 2개(함수 자체 및 runtime assertion 유지), C 기존 pending source-only test 1개, D 기존 manual source-only test 1개. 총 3개 test 함수 제거 + 1개 혼합 함수의 source assertion 분리는 최종 동등성/직접 경로 승인 후에만 적용. 이전 CT-04의 나머지 source 검사 후보는 유지/후속 보류(이번에 C group 전체를 없애지 않음). 새 검사 엔진/파일/워크플로/job/컴파일 명령 추가 없음. 기존 shared-ui auditComposite의 ownedCompositionScopes/필수 위임과 실제 실행되는 main/audit/selfTest 재사용, 기존 compact negative fixtures 및 해당 계약 기대값을 이관하는 범위만. MAIN에서 실제 파일 누락/범위 불명확/필수 호출 결여/이름 및 값 drift는 실패. 추가 synthetic 검증 업무는 별도 만들지 않음.
- 이관 절차: 1차 구현은 기존 Node gate에서 4개 책임 강제 및 Rust의 승인된 옛 기대값 B/C/D 갱신, A의 기존 Rust hard fail 유지. 실제 기존 자동 checkpoint에서 source gate 및 기존 Rust의 책임 동등성 회수 전 삭제 0. 이 한시적 중복은 검증 전 사각지대를 방지하기 위한 것이며 영구 이중 규칙은 목표 아님. 기존 승인 후 다음 실제 작업 경계에서만 중복 제거하며 확인 전용 추가 checkpoint/빈 커밋/수동 CI 금지. 최종 MAIN은 기존 layout job의 1회 전수 Node 검사로 소스 책임을 소유; compile의 divider/typography/management async groups는 runtime/나머지 검사가 남으므로 nonempty 및 7개 clipping mandatory name 검증 KEEP. manual 512의 이관 test 실행을 제거할 때 533의 해당 --skip만 같이 정리, 다른 skip 유지.
- 직접 경로: compile/manual 자체 PR 및 workflow_dispatch, targeted 직접 dispatch에는 MAIN의 layout 실행을 전제할 수 없음. 최종 삭제 승인 전 기존 해당 job의 기존 검사 step을 동일 Node gate의 해당 이관 계약만 실행하는 폐쇄 scope로 대체/연결하는 후보. MAIN에는 이 별도 실행을 추가하지 않음. 현재 compile/manual PR paths는 Node checker 수정 자체가 trigger에 없음; layout PR은 egui-app/src 및 두 script 변경에 동작. 정확한 PR trigger/직접 dispatch/Node22 setup 및 required check 계약을 보존하는 구체 승인 필요. 전체 gate를 모든 job에서 반복 실행하거나 관련 없는 static FAIL을 직접 targeted 결과로 전파하지 않음. 로컬 cargo test 단독 실행의 source 계약도 없어지는 점은 실제 미해결 정책 경계: Rust가 Node를 하위 프로세스로 강제 실행하거나 별도 Node 검사 엔진을 생성하는 방식은 비권장. 기존 Node+Cargo 분리 실행 계약으로 전환하는 사용자 승인 및 경로 보존 확인 전에는 Rust 삭제 금지. 기존 source-only 로컬 보장까지 무조건 그대로 유지한다면 중복 완전 제거 불가. 명시 scope의 실제 실행/동등성 및 시간 이득은 미실증.
- 구현 승인 후보: scripts/check-egui-shared-ui.mjs, egui-app/src/ui_regressions.rs/typography.rs/manual_workspace.rs의 기존 test 영역, ci-test-routing.md 총 5파일(1차); 최종 중복 제거에서는 조건부 기존 compile/manual/targeted workflow 수정만 검토, CT-05와 동일 승인 작업의 원자적 checkpoint 결합 가능. 운영 코드/ASR popup/보안/CI profile/Job/trigger의 무단 변경 없음. UI test-only 변경의 기존 visual JSON 적용 범위는 구현 전 check-ui-visual-verification 계약에 따라 판단, 실제 UI 수정 없는데 VISUAL PASS 생성 금지. 상태 CT-04-A~D DESIGN/PROPOSED/STATIC, CT-05 기존 설계 대기, E/F/G 보류. 구현/CI 결과 미확보. 공식 원장만 [skip ci]; 새 브랜치/Work/신규 테스트/추가 빌드/수동 CI/재실행/새 checkpoint 없음.


### 299차 — CT-05 대상별 실행 조건 상세 설계 및 CT-04/05 통합 구현 범위 확정 (사용자 Q1, 구현 승인 대기)

- 기준 MAIN b32e76c91c0ad422bf00fc72f9322319d872656c. 기존 CT-04 승인 원본/계약 매핑과 49015330354 회수 증거 재사용. 이번 compile 93~487, manual Windows 352~743, output 27~101, DA/egui manifest와 DA 디렉터리 실제 대상 구조, AGENTS/281차 운영 계약 및 visual gate를 대조. 새 CI 조회 없음. MAIN부터 대상별 실패 전파를 정상화하고 PR/직접 dispatch의 기존 범위 및 조건은 그대로 유지하는 최소 단계 권장; 직접 경로에 새 continuation 정책 확대는 별도 승인.
- 공통 상태 계약: 같은 job/runner/SHA, manifest, target kind/name, target-dir, toolchain/features/profile/flags 및 실행에 필요한 준비가 동일할 때만 기존 명령으로 확보한 대상 준비 상태 사용. 최초 상태 UNATTEMPTED, 기존 첫 discovery/실행에서 대상 준비 확인 시 READY, 명시 동일 대상 컴파일 실패 또는 준비 불확실 시 BLOCKED(실패 종류 별도 로그). 테스트 assertion 실패/필수 이름 누락/ignored/실행 실패 자체는 해당 step의 FAIL을 유지하며 이미 확인한 READY와 분리. 성공 여부를 !failureFlag 또는 캐시 hit로 추정 금지. 상태는 기존 job의 env/step outcome으로만 전달(영속 상태 없음). 후속 조건은 !cancelled + 해당 준비/대상 조건 + 기존 선택 scope, GH의 implicit success() 전파를 의도적으로 제거하는 경로만 명시. setup 실패/취소 시 강제 실행 금지. 이미 실행된 기존 단계의 실패는 그대로 nonzero, blocked/intentional skip/PASS 구분. ready 확인 전후 모호한 compiler/runner failure는 자동 재시도 금지, 동일 대상 확정 실패는 후속 동일 대상만 차단. 검사 결과가 실패했다는 이유만으로 READY를 해제하지 않음.
- CT-05-A compile: 기존 production check(121)와 packager candidate/CMD(124~150) 조건 KEEP. setup 성공은 compile_source가 실제 success/failure로 종료한 사실(기존 순차 setup/check 경계)을 이용. MAIN security 단계(151~228)의 기존 JSON discovery 및 AUD-04-B exact manifest/bin/target error rustc E-code + build-finished false + nonzero 조건 유지. 해당 list의 성공(exit 0, 유효한 실제 test 목록) 직후, 필수 security name/실행 assertion 이전에 기존 egui test target READY 기록. 누락/실패는 기존 security FAIL 그대로, READY가 확보됐으면 popup(258) 및 shared design(303)은 packager/portable OCR/DA/이전 assertion과 무관하게 실행. 실제 list 실패 또는 불명확하면 READY 설정 금지. 기존 29 exact popup tests, shared design group discovery/누락/7 mandatory clipping tests/누적 실패 및 32 security names 실제 1회 PASS 조건 보존. PR/dispatch 기존 조건은 그대로. portable_ocr(229)는 별개 integration test target이므로 MAIN의 compile_source 실제 시도 이후 독립 실행, 기존 exact one-test result 유지. packager CMD는 기존 candidate success 의존 유지(이번 실제 실패 원인 아니며 배포 검증 경계 변경 금지). 동일 경로의 기존 cargo 명령/옵션 및 timeout 유지, 신규 cargo invocation 0.
- CT-05-B compile DA: notification(237)은 동일 setup 성공 이후 처음 실행, 기존 filtered --list 명령에 기존 egui JSON diagnostic 방식만 재사용(동일 DA manifest 절대 경로, lib target/name, 명시 rustc error, build-finished false, nonzero 조건). 실제 정상 list/discovery 이후 mandatory 2 name 및 실행 이전에 READY 기록; 유효한 0-match list나 누락 이름은 검증 FAIL이며 실제 build 완료/target 확인 여부를 구분, 0 tests 자체를 PASS/READY의 근거로 사용하지 않음. archive(249), validator/legacy/gate/dependency/field/category/drag 7 step(374~443), brand(444~459)의 총 9개 후속 step은 MAIN에서 DA_READY에만 종속. 기존 각 filtered list 및 4개 brand 이름/실행 검증 유지(다른 필터 목록을 무리하게 재사용하지 않음). DA assertion 실패 뒤 다른 DA 검사 실행, 첫 list 불확실 실패 시 후속 DA BLOCKED. 실제 lib compile failure에 egui/portable/packager/Tauri 상태 연동 금지. 461~487의 MAIN workbook/Tauri persistence/freight/client/backup 5개 기존 독립 호출 조건 KEEP, composite 내부의 실제 fixture 의존성과 독립 실패 전파는 후속 CT-05-F. DA 상태를 다른 job/manifest/profile로 승계 금지. 보안 exact SHA 6 jobs/별도 workflow 유지.
- CT-05-C manual Windows: 417~743의 실제 step 50개를 manifest 기준 분류: egui-only 45(417 첫 discovery 포함), DA-only 3(489 최초 replay, 574/584 archive), mixed 2(491 H05, 662 admission/scope). 첫 417 기존 filtered --exact --list에 기존 JSON 판독/유효한 목록/exit code로 manual egui READY를 실제 확인한 뒤 기존 2 tests 실행; 428~631의 나머지 egui-only 44 step은 MAIN에서 READY 기반, 기존 pattern learning scope/skip/phone count/sender ignored/필수 이름 및 test execution 검증 유지. DA 최초 489 replay는 egui 상태가 아니라 checkout/learning classifier/profile/rust-toolchain/selected cache 준비에 종속(필요한 기존 setup step에 id만 부여). DA manifest에 src/lib.rs만 존재하고 별도 bin/tests/examples 없음 확인. 첫 기존 DA cargo test 명령의 selector/DA_TEST_PROFILE_ARGS를 그대로 두고 JSON compiler-artifact(실제 test lib, profile.test 및 executable), build-finished success와 실제 test 실행 출력/exit를 분리 판정하는 방식 후보. compiler-artifact/test-target 확인 없이 단순 build-finished true 또는 assertion 문자열만으로 READY 금지; doctest/추가 대상/형식 불일치 시 해당 증거를 보수적으로 분류. 출력은 기존 redaction 및 exit 보존, raw JSON 로그 무제한 노출 금지. 첫 replay의 실제 test FAIL에도 DA 준비가 확인됐으면 574/584 실행, 불확실 compile이면 후속 차단. 최초 증거 판독이 지원되지 않으면 해당 경로 변경 보류(추가 discovery/재시도 금지). manual opt0/opt1/debug1/LTO/DA package override/cache/profile 동일성 유지.
- C 혼합 경계: 491의 기존 2 egui+3 DA 명령과 662의 39 명령(egui/DA 혼합)은 기존 내부 fail-fast/순서/실행 검증이 존재. 이번 최소 범위는 step 간 전파 개선이므로 두 대상이 모두 READY인 MAIN에서 이전 독립 step FAIL에도 시작하도록 조건만 변경; 한 대상이 BLOCKED면 mixed step BLOCKED로 기록하고 다른 대상의 단독 step은 계속. 혼합 step 내부의 단일 대상별 명령 분리/실패 누적/실제 fixture 의존성 검증은 후속 후보(이번 2개 mixed step에서 준비된 다른 대상 부분까지 독립 실행 보장하지 않음). 전체 50 step의 모든 테스트를 무조건 실행한다는 주장 금지. timeout 50분 그대로, 실패 run에서 되살아난 기존 검사로 추가 실행 시간 발생 가능. PR/dispatch의 기존 기본 success/선택 범위 유지.
- CT-05-D output: checkout/precision/toolchain/cache 성공을 기존 step id/outcome으로 연결. MAIN에서 59 standalone output test assertion 또는 해당 target compile 실패는 다른 manifest인 64 integrated dispatcher 및 93 independent rules의 차단 사유가 아님. 두 step만 MAIN에서 !cancelled + 기존 setup 준비 조건으로 독립 실행, PR/dispatch 기존 success 조건 유지. 66~92 recognition_owner/precision 선택 및 98 receipt 기존 독립 조건 그대로. 기존 .cargo-target/manifest별 selector/standalone skip/timeout(43/35분) 유지. setup 실패나 취소는 우회하지 않음. 서로 다른 manifest의 동일 물리적 dependency cache를 동일 실행 바이너리로 취급 금지.
- 실행 조건 판정표(구현 기준, 실제 결과 아님): setup 실패/취소 -> 후속 대상 진입 차단; egui 첫 discovery FAIL/unconfirmed -> egui 후속 BLOCKED, 독립 portable/DA 및 기존 MAIN composites 계속; egui discovery READY + security/popup/shared assertion FAIL -> 나머지 해당 UI 검사 및 독립 DA 계속; DA READY + validator FAIL -> 이후 다른 DA 검사 계속; DA 최초 compile BLOCKED -> 후속 DA만 차단, 준비된 UI 계속; manual source contract FAIL -> 이후 준비된 egui/DA 단독 step 계속 및 both-ready 혼합 step 진입; output FAIL -> 별개 dispatcher/rules 계속; 모든 기존 required FAIL은 최종 workflow FAIL. 테스트 assertion 후속 검증 재실행이 아닌 원래 실행돼야 했던 기존 검사만 수행. 기존 step 내부 fail-fast, source gate 실패 시 병렬 시작한 전체 compile 회피, composite/recognition/navigation/performance 내부 조건, 외부 required checks와 branch protection은 이번 해결 범위 아님.
- CT-04/05 첫 통합 구현 승인 범위: scripts/check-egui-shared-ui.mjs; egui-app/src/{ui_regressions.rs,typography.rs,manual_workspace.rs}의 기존 test-only 구간; .github/workflows/{egui-compile-gate.yml,egui-manual-classification-check.yml,migration-output.yml}; docs/ci-test-routing.md 총 8파일. A compact hard-fail 및 B/C/D 승인 기대값 수정, Node 4개 source 계약 강제 + 기존 Rust 책임 일시 유지(삭제0), CT-05 A/B/C/D 위 실행 조건/상태 구분. 신규 검사 엔진/새 파일/Job/runner/워크플로/Cargo invocation/프로필/캐시/타임아웃/trigger 변경0. AGENTS UI 검수 계약과 check-ui-visual-verification.mjs:42~85의 양쪽 diff가 전부 cfg(test) module일 경우 기존 제외 기준 확인; 실제 변경 diff가 그 조건 벗어나면 승인 범위 및 필요한 기존 audit JSON 검토, VISUAL PASS 생성 금지. ASR 팝업 수정 및 기존 output/SQLite 등 타 업무 실패 수정 제외. 구현 후 동일 parent CAS 원자적 MAIN [ci checkpoint]. 기존 적격 자동 CI에서 실제 static enforcement/기존 검사/target 준비/독립 step의 실행 및 실패 보존/보안 exact SHA 6 job 회수. 현재는 구현 승인 전이며 실행/검증 수치 없음.
- 최종 중복 제거 단계 별도: CT-04의 3 source-only test 제거 및 B 혼합 assertion 분리는 기존 직접 PR/dispatch/targeted 및 로컬 Node+Cargo 계약 승인과 실제 동등성 확인 후 다음 실제 승인 작업 경계에서만. 기존 MAIN은 layout gate 1회, 전역 native-ci needs 추가하지 않음. 1차는 일시 중복으로 정적 실패를 빠르게 보여주되 전체 CI 소요시간 단축 보장 없음. CT-04-E/F, CT-05-E/F, 공통 G scheduling 보류; CT-03/ASR 기존 판정 유지. 공식 원장만 [skip ci], 운영/검사/CI 변경0, 수동 CI/재실행/추가 빌드/신규 테스트/브랜치/Work 없음.


### 299차 — CT-04/05 통합 승인 구현 및 첫 checkpoint (2026-12-13)

- 사용자 Q1로 6c17c5b6bb6bafc6ee1939cfaacbfcc2b006db1e의 통합 1차 구현 승인. 최신 MAIN 94360f3fb524da488d74b137ada215dde8a2be1c 재확인, 타 차수의 settings_view/업무 원장 2파일 변경 보존. 기존 최신 settings 소스의 저장 계약 재대조. CT-04-A compact 5개 실제 승인 위치만 유지, 함수 scope/완전 인자/수량/직접 owner 사용 강제, main review 배열에서도 hard FAIL. 기존 compact fixture를 실제 review 인자 사용으로 갱신. 주소검색 팝업의 미승인 구분선 수정/면제 없음. 실제 Rect 및 기존 Rust lexical 구분선 검사 유지.
- CT-04-B/C/D: 기존 productionTokens의 원본 literal 보존, 기존 full shared-ui main의 강제 실패 경로에 실제 소스 12파일의 lexical 계약 연결. B 기존 공통 history amount owner/RowTotal/정상·경고 painter·결산 역할/값, C pending freight/product/settings/message/workbook 기존 assertion 및 공통 save-page 조건, D 기존 manual render/섹션/공통 위임/quote/editor/navigator 계약과 현행 접수 active renderer 및 5개 response wrapper 계약. 이전 승인 근거에 맞춰 기존 3개 Rust 검사 test-only 영역의 옛 기대값 수정. 나머지 Rust 검사/실제 geometry/폰트/업무/보안/mandatory name 유지. 이번에는 삭제 0. 기존 Node tokenizer를 사용해 B/C/D 신규 lexical 계약을 현행 실제 소스에 대조한 정적 감사 결과 mismatch 0; 전체 Node audit/selfTest 및 Rust 실행은 이번 세션에서 별도 수행하지 않았음. lexical 분석이며 실제 앱 동작/실화면 PASS 아님. test-only hunk만 변경하므로 기존 visual gate의 cfg(test) 제외 계약 적용, 운영 UI/visual evidence 변경 없음.
- CT-05-A/B: compile job의 egui 기존 discovery가 실제 유효 test 목록을 반환하면 READY, 기존 보안 exact test 실행 및 nonzero 결과/AUD-04-B compiler failure 분류 유지. MAIN portable OCR/첫 DA list의 독립 조건, READY 기반 UI 두 단계 및 DA 후속 9단계 분리. DA 첫 기존 list의 JSON 진단/정확한 manifest/lib/test artifact/build-finished/실제 목록으로 준비 상태 판정. 기존 packager/CMD 및 외부 workbook/Tauri/freight/client/backup 조건 유지. 다른 job, PR/dispatch 기존 실행 선택 유지. 최초 discovery 이후 별도 cargo 명령에서 발생하는 새로운 compile 실패까지 재분류하는 기능은 아님.
- CT-05-C: 기존 Windows manual job의 50단계(45 egui, 3 DA, 2 mixed), 첫 egui discovery/첫 DA replay의 기존 cargo invocation에 JSON 증거 판독만 연결. 실제 target artifact + build success + nonempty discovery 또는 실제 test execution 결과 필요, 모호하면 READY 설정 금지, MAIN에서 증거 없는 exit 0은 실패. 최초 replay의 실제 FAIL은 보존하되 준비 증거가 있을 경우 독립 DA 후속 실행. setup IDs로 DA 독립 준비 조건, 나머지 44 egui 단계/2 DA 단계/2 mixed 단계의 MAIN 조건 구분. mixed 내부의 원래 순서/fail-fast 유지, 한 대상 BLOCKED 시 mixed 전체 차단. PR/dispatch 기존 success 조건 유지. profile/learning scope/skip/timeout 유지.
- CT-05-D: output job 기존 checkout/precision/toolchain/cache outcome으로 MAIN integrated dispatcher/independent rules 두 단계 독립 실행. 기존 recognition_owner/precision/receipt 조건 유지. 워크플로 3개 실제 cargo 명령행 수(기존/변경 32/32, 115/115, 11/11; --message-format=json 및 capture wrapper 정규화 비교) 및 순서/selector 동일, action pinned uses 행 동일. Job/runner/trigger/timeout/캐시/profile/의존성 추가 변경 없음. 후속 검사 활성화로 FAIL run 시간 증가 가능. 실제 실행 상태 판독/경과 시간/보안 exact SHA 결과 미확보.
- 8파일 원자적 MAIN [ci checkpoint] 경계. PATCH/STATIC, 자동 CI/ACTION/Windows NOT_VERIFIED, 기존 ASR-06F PARTIAL/ASR-07 PARTIAL/BLOCKED 유지. CT-04 중복 최종 제거는 직접 PR/dispatch/targeted/로컬 계약 및 동등성 실증 후 별도 승인, E/F/G 보류. 기존 자동 CI 회수 대상만 신규 적격 run, 재실행/수동 CI/추가 build/신규 test 함수/새 브랜치/Work 없음. 주소검색 구분선의 알려진 FAIL 및 타 업무 실패를 무단 해소하거나 전체 CI PASS로 보고하지 않음.


### 299차 — CT-04/05 첫 자동 checkpoint 실제 증거 회수 (2026-12-13)

- 대상 exact SHA 01d5bdcf1f0e81c80e39b3654e1b3fab0a8d9372. Native CI run 49066346487, job 최종 집계 13개 중 9 success/3 failure/1 의도적 skip. 초기 run in_progress 후 compile job 완료 확인. 새 MAIN 2d0ba41c331189a200a5cb2f1fa82a912cf471a8까지 별도 차수 2커밋/5파일 변경(settings/사업자/DA 등) 보존. 이번 증거는 checkpoint SHA 한정, 최신 운영 소스 통합 PASS로 승계 금지.
- CT-04-A layout job 150929456954 실제 Node selftest PASS 161, composite PASS 27 및 기존 나머지 selftest 실행; production 120 files, failures=1, advisories=4, exit1. 유일 hard-fail address_search_popup.rs:390 show:list compact divider 미승인. compile job 150929457478의 기존 Rust structural_divider_contract_tests 실제 1 pass/1 fail, 동일 address_search_popup.rs:1 compact/reviewed maximum 0. 양쪽 동일 위반을 차단함 확인. ASR 수정 승인/실행 증거 없음, 실패를 성공으로 전환하지 않음.
- CT-04-B/C compile job 실제 test 이름 billable_row_totals_are_not_kpi_totals_at_call_sites(04:30:38Z) / pending_states_preserve_actions_and_error_channels(04:31:09Z) 각각 ok, design group 전체 실패는 structural_divider_contract_tests 하나. CT-04-D manual job 150929457180 실제 manual_cards_reuse_the_real_reception_renderers(04:31:46Z) ok, 1 passed/0 failed/0 ignored. 기존 production source 계약 audit에서 B/C/D 오류 없음. 이전 세 stale 계약 실패 해소 증거 확보; 기존 Rust 삭제 및 직접/로컬 경로 이관 승인 전 CT-04 전체 PARTIAL 유지. 정상 B/C/D 결과만으로 모든 부정/우회 경로 동등성을 증명하지 않음.
- CT-05-A/B compile job 실제 Windows cargo check Finished dev 45.28s(04:25:07Z), egui READY 04:27:50Z, DA READY 04:29:54Z. security/portable OCR/notification/archive/popup 성공. design assertion FAIL 04:31:11Z 뒤 기존 DA validator/legacy/gate/dependency/field/category/drag/brand 8단계 모두 success. workbook 성공, Tauri SQLite 실제 698 passed/1 failed/6 ignored 뒤 isolated freight/client/backup 모두 success. CT-05-B 실패 전파 차단의 실제 증거 확보. CT-05-A 정상 target 준비와 egui 검사 실행 확인, packager/OCR/DA 선행 실패 및 egui/DA 실제 컴파일 BLOCKED 분기의 신규 증거는 없음.
- CT-05-C manual job 실제 egui READY 04:29:38Z, DA replay 실제 1 pass 후 READY 04:31:37Z. 50개 기존 검사 단계 모두 success, manual job success. 새 readiness 판독 및 두 target 경로 실증; manual 선행 assertion FAIL 이후의 continuation/한 대상 BLOCKED 조건은 이번 실행에서 발생하지 않아 미검증. mixed 내부 fail-fast 보류 유지.
- CT-05-D output job 150929457303 실제 output 28 pass/3 fail(exit101), 이후 dispatcher 579 pass/1 fail/3 ignored(exit101), 이어 independent rules 55 pass/0 fail 및 receipt 11 pass/0 fail(별도 0-test 부가 결과 존재). recognition 5개 단계 skip 유지. 두 독립 후속 단계가 앞선 실패에도 실제 실행된 증거, 최종 job FAIL 보존. 기존 output 실패 3종(operational_copy_greeting_is_not_duplicated_or_persisted_as_preview, operational_payment_official_links_and_color_visibility, operational_request_model_links_only_from_official_catalog), dispatcher/Tauri 공통 실패 renotice_approval_keeps_formal_notice_and_copy_history_separate. 후자는 이번 회수에서 새로 확인한 실패 증거이지 이번 변경이 원인이라고 확정하지 않음. 별도 업무로 수정 승인 필요.
- 동일 SHA push 보안 run 49066346484 5 jobs success(python 150929456925, xlsx-resource 150929457032, rust packager 150929457053, rust DA 150929457056, rust egui 150929457127), Git full-history run 49066346518 history 150929456928 success. 해당 SHA 기존 6 job 결과 성공, 이후 SHA나 전체 배포 승인 대체 금지.
- 판정: CT-04 A~D 실제 대상 계약 동작 확인(알려진 ASR FAIL 유지), 전체 source migration PARTIAL. CT-05 B/D 실제 실패 후 독립 검사 실행 및 FAIL 보존 확인, A/C 정상 경로 확인; 아직 발생하지 않은 실패/compile BLOCKED 분기 및 PR/dispatch 직접 경로의 실행은 미검증. 전체 CT-04/05 PATCH/STATIC/ACTION PARTIAL, checkpoint FAIL, Windows 실제 앱/visual NOT_VERIFIED, ASR-06F/07 기존 PARTIAL/BLOCKED 유지. 보안 결과 분리 기록. 이번에는 기존 적격 자동 CI의 로그/step 증거만 회수, 원장 [skip ci], 새 테스트/빌드/수동 CI/재실행/브랜치/Work 없음. 다음 승인 후보는 CT-04 최종 중복 제거의 직접/로컬 경로 계약 확정; ASR 및 output/renotice 소스 수정 무단 개입 금지.


### 299차 — CT-04 최종 중복 제거 및 직접/로컬 실행 계약 설계 (사용자 Q1, 구현/운영 계약 승인 대기)

- 기준 MAIN db0d94940d168c151bc22d2684fe68051a347a16; 저장 직전 091c681b16c7b9c1f964c4a8b45d926d9dfde103의 타 차수 원장 변경 1파일 보존. 기존 checkpoint 01d5bdc/run 49066346487 회수 기록 재사용(재조회 없음). native-ci/layout/compile/manual/targeted/package.json/shared-ui 및 navigation/security/portable/workbook/performance/unused/verify-tauri 관련 selector 대조. 전체 55 workflow/action/shell 후보 일괄 조회는 도구 한도로 완결되지 않았으므로 삭제 직전 나머지 참조 확인 필요; 직접 PR/dispatch 실행 및 외부 required-check 설정 실증 없음.
- 제거 후보 정확히 3 source-only test: ui_regressions::structural_divider_contract_tests::production_has_no_unreviewed_compact_divider_calls(A), ui_regressions::management_async_behavior_regression_tests::pending_states_preserve_actions_and_error_channels(C), manual_workspace::manual_workspace_modal_routing_tests::manual_cards_reuse_the_real_reception_renderers(D). typography::management_table_type_roles_tests::billable_row_totals_are_not_kpi_totals_at_call_sites(B)는 include_str/count/owner 소스 assertion만 제거, 실제 RowTotal emphasized==false 유지. 기존 font/color/weight/geometry, 7 mandatory clipping names, management async layout, async_placeholders_keep_slots_and_manual_edit_evidence, bool-emphasis 금지 및 나머지 검사 보존. 기존 assertion 전체 1:1 대조, 최신 source drift 및 잔여 참조 확인 선행.
- 단일 소유자 scripts/check-egui-shared-ui.mjs: compact/raw-divider 공통 함수 추출, full/selected 동일 함수 실행; 기존 5 fingerprint, 실제 function scope/argument/alias/재수출/수량, Rust 최상위 raw theme::soft_rule/theme::divider/.separator 검사 범위 및 Node recursive 범위 유지. ui_primitives owner의 실제 ui 인자만 허용, theme/table 역할과 다른 tooltip/painter/review 불변. address_search_popup.rs:390 위반 면제 금지. auditMigratedSourceContracts B/C/D는 고정 ID와 계약별 고정 필수 소스 목록으로 선택. 일반 명령 전수 검사 및 기존 selfTest, --self-test 유지. 후보 --contracts compile=A/B/C, manual=D, targeted-pending=C, targeted-typography=B; 외부 임의 filter/path 금지, 알 수 없는/중복/누락 인자, 누락 source, 빈 선택/미실행/cfg(test) 전용 필수 소스 nonzero. scope ID/선택·실행·위반 수 보고. 동일 계약 로직, 기존 fixture 재사용; 새 test 파일/함수/별도 CI invocation 금지. lexical 한계 및 B/C/D 정상 로그만으로 전체 부정 경로 증명 불가.
- MAIN native-ci -> layout 기존 Node22 full audit 1회 유지. compile 기존 group 353/367/387/388 및 mandatory 7 names 그대로. manual 617의 D 단독 cargo 명령만 제거, 643 D --skip만 제거(나머지 shipment_count skip 유지). 명령행 32/115/11 -> 32/114/11, test 3개 감소, B source 분리. MAIN Node setup/selected 중복 0, 실제 컴파일 및 시간 절감 미실증, G 별도.
- compile 직접 PR/dispatch: 기존 shared-design step의 non-MAIN 준비 조건과 일치하는 pinned Node22 setup 1회(actions/setup-node@49933ea5288caeca8642d1e84afbd3f7d6820020); 기존 design step에서 scope compile(A/B/C) 결과를 $failed에 합산하고 기존 Rust loop/7 mandatory names 계속 실행 후 기존 throw. setup 실패/누락은 FAIL(임의 preinstalled node로 성공 금지). manual 직접 PR/dispatch는 기존 D step 위치에 non-MAIN Node22 setup과 scope manual(D) 대체, 기존 success/fail-fast/phase_02_admission/recognition/profile/learning 조건 유지.
- targeted dispatch native-data-access-windows-check: 기존 139 C group 및 267 B group에서 각각 scoped Node C/B 결과와 남은 Rust group 결과 합산, 첫 C 직전 pinned Node22 setup 1회. C/B 위치를 앞당겨 무관 단계 차단 금지, 동일 group 내부 Node FAIL에도 나머지 Rust 실행 후 FAIL 보존. targeted 120 shared_와 125 layout group 유지. A/D selector 없으므로 scope 확대 금지, geometry job 불변. MAIN targeted 호출 없음.
- 기존 layout PR paths가 두 Node script와 egui-app/src/** 포함; compile/manual Node 전용 path trigger 확대하지 않음(무거운 compile/recognition 중복 방지). 독립적으로 시작된 compile/manual PR은 각 scope 실행. 별개 PR workflow의 일부 중복은 standalone required check 보존 비용. 기존 trigger/job/runner/timeout/permissions/concurrency/외부 protection 유지. 로컬은 기존 npm test(이미 full checker 포함) 또는 Node full gate + 기존 cargo test, Windows PowerShell 각각 exit code 확인. Node22 기준, 추가 dependency/npm install 불필요. bare cargo test의 A~D 소스 책임은 없어짐을 AGENTS.md에 승인 후 명시. build.rs/subprocess/hook 금지, 배포 앱 Node 의존성 없음. bare Cargo 기존 보장 필수이면 완전 중복 제거 불가.
- 권장 순서: 기존 Node scope/직접 경로 연결 및 기존 fixture/동등성 대조 후 실제 scope 실행/경로 보존 확인 + 로컬 계약 승인 시에만 3 Rust test 제거/B 분리/selector 정리. 검증 전용 checkpoint/수동 dispatch 강제 금지, 가능한 다음 실제 승인 작업 경계에 결합. 직접 실행 증거 자연 확보되지 않으면 삭제/종결 보류; 직접 PR/dispatch 실제 검증 전 삭제 허용은 별도 사용자 선택, 정적 검토를 실행 PASS로 대체하지 않음. 최종 후보 9파일(Node script, Rust test-only 3, compile/manual/targeted 3, AGENTS.md, CI 원장). 운영 소스/layout/native-ci/output/보안/G/E/F/ASR/출력 결함 변경 없음. 현재 설계 문서만 [skip ci], 추가 CI 조회/실행/삭제/브랜치/Work 없음.


### 299차 — CT-04 최종 이관 실행 경로 연결 1단계 (사용자 Q1 승인, 2026-12-13)

- 사용자 Q1로 로컬 책임 분리와 직접 실행 경로 연결 승인. 기준 MAIN 03571e6e025d848bf726916dc50b2903b807ee76, 최종 부모 1e6b5fb40299c42112dacbfdd357baf920565121의 타 차수 settings/사업자 원장 변경 보존, show_page/show_basic/공통 저장 조건 재대조. 직접 실행 근거 확보 전 Rust 제거를 승인했다고 확대 해석하지 않음.
- 기존 shared-ui script에서 A compact/raw-divider 단일 함수로 추출, full audit와 scoped A 공통 사용. 승인 5 fingerprints, exact owner ui 인자, raw theme/divider/egui separator, recursive production traversal 유지. 기존 compact selfTest fixture에서 공통 함수 결과까지 비교하도록 수정(새 test 함수/fixture 없음). B/C/D 기존 assertions 유지, 고정 scope 및 필수 12 source 매핑, 누락/빈 파일/선두 test-only 내적 속성/잘못된 옵션/미실행 fail-closed. 기존 full/self-test 명령 유지. selected CLI는 관계 없는 전체 audit/selfTest 반복 없음. 기존 12파일 정적 대조 B/C/D mismatch 0(03571e6 기준), A 관련 실제 파일의 알려진 address_search_popup.rs:390 위반 및 승인 위치/공통 theme/table/ui_primitives 정상 확인. 전체 실행 및 선택 CLI 실증 미확보; 정적 대조는 ACTION PASS 아님.
- compile shared-design step에 non-MAIN pinned Node22 setup/compile scope 연결(기존 $failed 집계 및 Rust group/7 mandatory 이름 유지). manual D step에 non-MAIN pinned setup 및 manual scope 연결, Rust D 비교 유지. targeted C/B 기존 step 위치에서 각 scope 및 Rust 결과 집계, 최초 C 전 pinned Node22 setup 1회. setup 실패 시 Node 실행을 preinstalled 환경으로 우회하지 않고 실패 보존. 기존 준비 및 fail-fast 조건 유지, 해당 setup 실패 시 기존 group 비교 실행 및 FAIL 보존. MAIN 추가 Node setup/call 0, layout 기존 full gate 1회. 정규화 cargo 명령행 동일(compile 32, manual 115, targeted 109; output 불변), 순서/selector/skip 유지. 신규 Job/runner/compile/test 함수 없음. 독립 직접 실행 경로에서만 승인된 Node scope 실행 추가, 이관 기간 기존 Rust 검사는 의도적 유지.
- AGENTS.md 승인된 Node/Rust 책임 및 이관 단계 명시. bare Cargo의 기존 소스 책임은 삭제 반영까지 유지, 이후 전체 검증 Node+Rust. npm 설치/앱 의존성/CI trigger 확대 없음. 6파일(checker 1, workflow 3, AGENTS/원장 2), 기존 Rust 3파일 변경 없음. 실제 CI 계약 변경 [ci checkpoint], 검증 전용 별도 push/수동 dispatch/rerun 없음. MAIN 자동 run은 direct PR/dispatch 경로 미실행이므로 해당 증거가 확보되기 전 삭제 보류. 잔여 55 후보 참조 조사 완결 및 외부 required checks 확인 미확보, 기존 assertion 1:1 최종 대조 필요. G/ASR/output/renotice 업무 개입 금지. PATCH/STATIC 부분 완료, ACTION/CI/직접 경로 NOT_VERIFIED. 추가 build/수동 CI/branch/Work 없음.

### 336차 — Public CI 복구 및 저장소 이전 URL 정정 (2026-12-15)

- 기준 MAIN a1214c3032867aa05f84917e162a24ce1e2d42ca: 동일 저장소 ID 1448233472, Public, 기존 자동 Native 49483337447 12 success/1 intentional skip, history 49483337638 success, dependency 49483337354 5 success. 18/18 실행 대상 성공, 실패 0, Native 종료 16:30:07 KST. 이전 E0425는 production native_rules의 bank_notice_shipments 재수출 누락으로 337차에서 수정, Windows/Ubuntu compile 및 XLSX 회귀 실제 성공. 기존 exact-SHA 보안 6 Job 계약과 Packager URL 수정 d202b786 유지. CI 환경 복구 CLOSED, LCI 신규 구축/서비스 HOLD. 로컬 Runner 정지·실제 패키징은 미검증.
- 공개 데이터 저장소 ID 1495433849의 소유권 이전 확인: ThunderstrikerAsterism/asterism-public-data, main 685ef0049d783b55c313b349920794b26d1f252d. address-data-v1 Release 비초안 및 업로드 자산 25개(전체 ZIP/일별 ZIP/manifest/receipt), data/holidays.json schemaVersion=1/source=KASI/2026·2027 필수 날짜 확인. 공개 데이터 저장소 자체 publisher는 GITHUB_REPOSITORY 사용, 기존 독립 일정 유지. 기존 본계정 Asterism 주소 404, TSBH 및 공개 데이터 이전 주소는 API에서 동일 ID로 redirect. 운영 주소/공휴일 URL 및 구 collector의 명시 publication 대상, 현재 README의 역사 기준 SHA 탐색 링크만 정정. 과거 증거 링크·Packager test fixture·주소/공휴일 파싱/해시/캐시/DB 계약 유지. 구 앱 저장소의 workflow 실행/권한/Secret 설정 변경 없음: 발행은 독립 공개 데이터 저장소 workflow에서만 수행해야 하며 앱 저장소 token으로 cross-repo 쓰기 권한을 부여하지 않음.
- GitHub 인덱스 다중 검색 및 핵심 실제 소스 조회, archive 다운로드는 네트워크 DNS 차단으로 실패. 전체 blob 오프라인 전수 검색 및 실제 raw/Release bytes 수신·이전 배포본 네트워크 호환성 미검증. ci-test ID 1495423935는 현재 connector 404(삭제 또는 권한 문제 구분 불가). 이전 후 공개 데이터 예약 workflow 신규 성공·Secret 활성 여부 미검증. URL PATCH/STATIC, 기존 18/18은 이전 SHA 근거이며 신규 exact-SHA CI와 Windows 데이터 수신은 별도 PARTIAL. 단일 [ci checkpoint], 수동 CI/Work/새 브랜치/운영 DB/검사 완화 없음.


#### 336차 최종 종결 및 후속 인계 (2026-12-15)

- CI 복구 및 주요 운영 URL 수정의 소스/CI 범위 CLOSED. 저장소 ID 1448233472 유지, 현재 canonical 경로 `ThunderstrikerAsterism/7f3c9a82e6d14b50`. 부계정 접근, Public 전환, Packager CI API URL 정정(d202b786), native_rules 재수출 오류 수정(a1214c30, 337차 담당), 주소/공휴일 수신 URL 및 구 collector 발행 대상 정정(e6dbd357) 반영 확인. 기존 exact-SHA 보안/Packager 승인 및 기능 검증 기준 유지.

| 검증 SHA | Native CI | 보안 history | 보안 dependency | 실제 Job 결과 | Native 경과 |
| --- | --- | --- | --- | --- | --- |
| a1214c3032867aa05f84917e162a24ce1e2d42ca | [49483337447](https://github.com/ThunderstrikerAsterism/7f3c9a82e6d14b50/actions/runs/49483337447) SUCCESS | 49483337638 SUCCESS | 49483337354 SUCCESS | 18 success / 0 failure / 1 intentional skip | 34m58s |
| e6dbd3576a0ac45c21419c776f928d7887694d49 | [49498877355](https://github.com/ThunderstrikerAsterism/7f3c9a82e6d14b50/actions/runs/49498877355) SUCCESS | [49498877549](https://github.com/ThunderstrikerAsterism/7f3c9a82e6d14b50/actions/runs/49498877549) SUCCESS | [49498877546](https://github.com/ThunderstrikerAsterism/7f3c9a82e6d14b50/actions/runs/49498877546) SUCCESS | 18 success / 0 failure / 1 intentional skip | 12m33s |

- e6dbd357은 push/attempt1, Native 종료 2026-12-15 17:48:08 KST. 필수 보안 6 Job 실제 success: history 152383923400, python 152383925123, DA Rust 152383925562, egui Rust 152383925627, packaging Rust 152383925661, xlsx-resource 152383925697. Native compile 152383925196(29 step success/4 skip), Windows 및 Ubuntu unused, navigation, layout, output, recognition, manual, category/design, terminology, performance success. integration-release-build의 기존 intentional skip은 실행 성공으로 계산하지 않음. Native 경과 22m25s(64.1%) 감소 관측은 캐시/Runner/변경 범위가 통제되지 않아 개별 최적화 인과 증거가 아님. 실제 Packager/Windows 실행/배포 승인으로 승계 금지.
- 데이터 갱신 책임 일원화 CLOSED: 사용자가 앱 저장소의 juso-address-sync.yml(ID 450572733), kasi-holidays.yml(ID 447867516)을 GitHub UI에서 비활성화했고 API에서 각각 disabled_manually 재확인. 공개 데이터 저장소(ID 1495433849)의 juso-address-sync.yml(ID 452630778), kasi-holidays.yml(ID 452630779)은 각각 active 확인. 기존 Workflow 파일/Release/데이터/Secret 삭제 없음. Native/보안 CI 유지. 공개 데이터 저장소의 이전 전 manual run 49198251948(주소: manifest last, UPDATED through 20261213, firstMissing null) 및 49198022999(공휴일: 2026년 22일, 2027년 24일) 실제 성공 로그 보존. 예약 cron은 17 15 * * *(KST 매일 00:17); 이전 후 예약 실행 성공, PUBLIC_DATA_REFRESH_ENABLED 및 인증키의 현재 설정은 미검증. 기존 Raw URL/Release 자산 HTTP 다운로드 및 배포본 호환성은 API redirect/자산 metadata만으로 PASS 금지.

| 후속 관리 항목 | 상태 및 다음 완료 조건 |
| --- | --- |
| 전체 파일 하드코딩 URL 전수 감사 | PARTIAL — 코드 인덱스 검색/핵심 원본 확인 완료, 전체 텍스트 blob 검사 미완료. 역사적 증거/테스트 fixture/호환 식별자 보존. |
| 공식 명칭 별무리/Asterism 반영 | PARTIAL — AGENTS/README 정책 완료, UI·윈도우 제목·배포물·잔여 문서 및 호환성 검증 남음. |
| 공개 데이터 예약 갱신 및 이전 배포본 호환성 | PARTIAL — 실제 예약 성공 및 구/신 URL Raw/Release 다운로드·Windows 수신 검증 필요. ci-test ID 1495423935는 접근 404로 상태 미확정. |
| 실제 Packager/배포/Windows 화면 | NOT_VERIFIED — exact-SHA 보안 성공은 실행/배포 승인 아님. |
| LCI-07/07-SVC/08/09/10 | HOLD — 기존 설치/캐시/기록 보존, 서비스 전환 및 추가 구축 중단. 로컬 Runner 실제 정지 및 변수 false 확인 OPEN. 기존 설치/캐시 폐기 금지. |

- 종결 기록 작성 기준 MAIN db31f4c1c0491677de833fc26f03694956cedb3d: 별도 차수의 변경 포함. 49502624195(history) 및 49502624276(dependency) success, 49502624208(Native) 조회 시 in_progress. 이 기록은 해당 차수 업무 또는 현재 MAIN 배포 승인에 대한 종결 판정이 아니다. 이전 성공 결과를 문서-only HEAD나 다른 SHA의 exact-SHA 성공으로 간주하지 않는다. 336차의 완료 범위 CLOSED, 미완료/보류 항목은 위 상태 유지. 기존 원장에 증거만 추가([skip ci]); 다른 차수의 checkpoint 취소/수동 CI/신규 브랜치/Work/운영 데이터·설정 변경 없음.
