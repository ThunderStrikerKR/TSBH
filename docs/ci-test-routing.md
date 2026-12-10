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
| CI-01 | 가중치 전수 실험·연구용 보고서 실행 분리 | PATCH, 자동 CI 미확인 |
| CI-02 | 기존 검사 목적 분류·XLSX 대규모 실험 분리 | PATCH, 자동 CI 미확인 |
| CI-03 | 동일 소스 중복 컴파일·중복 실행 조사 및 제거 | OPEN |
| CI-04 | 전체 변경 영향 범위 검토 | OPEN |
| CI-05 | 캐시·실행 구조 개선 | OPEN |
| CI-06 | 기존 자동 결과 및 전체 종결 | OPEN |

- migration-output의 4개 기존 recipient 기본 검사(독립 필드 정답 보고서 포함)는 매번 실행한다. baseline_weight_experiment_report, sender_direction_weight_grid_report, sender_direction_failure_audit_report만 명시적으로 분리한다. 인식 엔진·standalone fixture·seed·catalog_membership/postcode/address_relation·공통 설정 또는 불명확한 변경과 명시적 전체 실행은 세 실험도 모두 실행한다. 기존 18건/가중치 정책·보호 검사를 수정하지 않는다.
- native-workbook-boundary의 실제 XLSX/SQLite/백업·복구·5000행 등 기존 기능 검사는 유지한다. 10k/100k 벤치마크 2개만 관련 변경과 명시적 전체 실행에서 수행한다. 거래처 전용 UI 세 경로만 확실한 비관련 변경으로 분류하며 공통 DB·업무 규칙·gateway 등은 정밀 검사 유지. 실제 의존 파일 및 lockfile 변경도 기존 workflow를 실행시킨다.
- 동일 기존 job 이름·workflow 이름·일반 실행 조건·권한·캐시·실패 정책 유지. 새 검증 업무/새 workflow/운영 Rust 변경/수동 CI 없음. 비교 누락·알 수 없는 범위는 full로 복귀한다. 명시적 전체 실행은 기존 workflow_dispatch를 의미하며 이번 업무에서 실행하지 않는다.
- full GitHub branch-protection 세부 endpoint는 연결 권한 403; 공개 branch 응답 protected=false, rulesets 목록 [] 확인. 보호 설정 변경·우회 없음. 실제 새 SHA의 자동 CI는 기존 실행이 완료된 뒤 회수하며 이전 PASS를 승계하지 않는다.
