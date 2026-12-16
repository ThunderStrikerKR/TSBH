# 별무리 (Asterism)

> 공식 제품명은 별무리(Asterism)로 변경한다. 336차부터 작업 채팅 제목은 '별무리 N차'를 사용한다. 아래 구 명칭 및 실행 파일 이름은 호환 경로나 역사적 안내이며, 실제 소스·배포물 전환은 검증 전까지 미완료다.

> **현행 Windows 정식 배포 (egui v0.8.0):** 저장소 루트의 `PACKAGE_WINDOWS_EGUI.cmd`로 네이티브 EXE와 오프라인 OCR을 포함한 ZIP을 생성한다. 운영 실행은 압축 해제 후 `RUN_BANDO_HUB.cmd`를 사용한다. [Windows 배포 절차](docs/windows-egui-release.md). 기존 DB는 별도 백업 및 유지하며 패키징에 포함하지 않는다.

> **2026-11-26 TypeScript 퇴역:** main에서 TypeScript/TSX/MTS 소스와 npm 패키지 의존성을 제거했다. 과거 TS 비교용 실행·검증은 완전한 이전 소스 `869de27b942928cd0474ef065ee5b91b3a273c3f`의 별도 체크아웃에서만 재현한다. 현행 UI/업무/SQLite는 Rust/egui이며 Node는 외부 패키지 없는 개발용 정적 검사에 한정한다. Tauri Rust 라이브러리 및 현행 native CI는 유지하고, 남은 역사적 JS 검사 정리는 별도 범위다.

> **현행 실행 경로 (2026-11-26):** Rust/egui가 단일 운영 UI다. React/TypeScript UI와 Vite 실행·빌드 진입점은 main에서 퇴역했다. 이전 UI 및 전체 과거 검증 환경은 [퇴역 직전 커밋 `869de27`](https://github.com/ThunderstrikerAsterism/7f3c9a82e6d14b50/tree/869de27b942928cd0474ef065ee5b91b3a273c3f)에서만 확인한다. 운영 Rust 및 공통 데이터는 유지하며, 남은 TypeScript 비교 오라클 의존성은 별도 퇴역 범위다. 현행 Windows 실행은 `DEV_WINDOWS_EGUI.cmd`, 컴파일은 `cargo check --manifest-path egui-app/Cargo.toml`을 사용한다. 아래 React/Tauri 운영 안내는 역사 기록이다.

> **현재 개발·검증의 최우선 지침:** [AGENTS.md](AGENTS.md) · [검증표 역사 보관소](docs/rust-migration/verification-ledger.json)(2026-12-17 동결, 현행 판정 원본 아님). 아래 오래된 Tauri v0.0.2/v0.0.4 릴리스 안내는 역사적 문서이며 현재 `main` 기능·배포 절차나 Rust 이전 완료 상태를 대표하지 않는다. 최신 합의는 Rust 업무 처리와 egui 운영 UI, 승인 개선 보존, 테스트·CI·Windows 별도 판정이다. React/TypeScript 동등성 검증 의무는 2026-12-17 승인으로 종료했다.

# BANDO HUB Tauri v0.0.4 (상품 관리 이식 1차)

이 버전의 상품 관리 수정/검증 범위는 **`STAGE2_STATUS.md`**를 먼저 읽어주세요.
이 소스는 기존 v0.0.3이 빌드된 Windows에서 테스트하기 위한 개발판이며, 본 환경에서 Rust 컴파일과 실제 Excel 동작은 검증되지 않았습니다.

---

- Rust 설정 개별 저장 (`settings_patch`)으로 추천 계좌 변경 시 다른 데이터의 버전 충돌 방지
- 반도스탠드/반도몰 추천 계좌 지정 및 검증, 계좌 삭제 시 참조 보호
- 거래처별 주 사용 입금 계좌 지정, 수동 선택 > 거래처 계좌 > 상품군 추천 계좌 우선순위
- 거래처명 / 송장 표시 상호 / 별칭 도움말, 주소 및 전화/휴대폰 필수 검증
- **기존 v0.0.1/v0.0.2 SQLite 저장 경로 및 Tauri 앱 ID 유지**; 프로그램 종료 후 새 EXE로 실행
- 테스트/빌드 환경에서 Rust+Windows 전체 컴파일 검증 전, 기존 실행파일 백업 필수

# BANDO HUB Tauri + Rust v0.0.2

기존 Windows Tauri **v0.0.1의 실제 실행과 상품 가격 수정/재실행 후 저장 유지**는 사용자 기기에서 확인되었습니다. 이번 v0.0.2는 **주문 접수 및 수동 분류의 Rust 저장 경계 보강**을 위한 별도 소스 업데이트입니다. 이 ZIP은 EXE가 아닌 **전체 소스**입니다.

## v0.0.2 변경

- 기존 React **접수 화면, 자동 파서, 수동 분류 UI**를 유지합니다. 이번에 새 UI를 다시 구현한 것은 아닙니다.
- 새 주문은 `주문 확인 완료` 전까지 SQLite의 정식 주문에 기록하지 않도록 Rust에서 추가 검증합니다.
- 확정 시 거래처, 상품/옵션, 수량, 수취인별 배송 건, 확정 이벤트, 스냅샷/원문 일치 여부를 검증합니다. UI에서 수행하는 모든 업무 검증을 Rust로 완전히 이전한 단계는 아닙니다.
- 확정된 원문, 확정 시각, 최초 스냅샷, 주문 유형 및 송하인 스냅샷의 변경을 제한합니다.
- 확정 주문과 이후 접수 정정 내용을 `receipt_archive` SQLite 테이블에 독립적으로 기록하고, 설정의 **접수 원문 감사 보관함**에서 조회하도록 연결했습니다.
- `order_index` 검색용 SQLite 테이블을 추가했습니다. 기존 `app_state` JSON과 같은 트랜잭션에서 갱신합니다.
- 중복 주문 ID 및 기존 정정 기록의 삭제/수정 방어를 추가했습니다.
- 상품 303개/옵션 360개 시드는 그대로 유지합니다.
- Tauri 앱 식별자 `com.bandostand.bandohub.tauri` 및 DB 파일명 `bando-hub-v001.sqlite` **변경 없음**: v0.0.1에서 수정한 상품 가격을 초기화하지 않습니다.

## Windows 빌드

1. 기존 `BANDO-HUB-v0.0.1.exe`와 해당 프로젝트 소스는 백업해 둡니다.
2. 이 ZIP을 **별도 새 폴더에 압축 해제**합니다. 기존 `release` 폴더에 소스파일을 덮어쓰지 마세요.
3. `BUILD_WINDOWS_TAURI.cmd` 실행. Node.js 22+, Rust stable, Visual Studio C++ 빌드 도구 및 WebView2 런타임이 필요합니다.
4. 성공 시 `release/BANDO-HUB-v0.0.2.exe`를 실행합니다.
5. Tauri 실행파일은 실행 때마다 압축을 해제하는 self-extracting Portable 형식이 아닙니다.

**가격 데이터를 유지하기 위해** 기존 Tauri 앱 데이터 폴더를 삭제하지 마세요. 새 버전으로 업데이트할 때 `src-tauri` 아래의 DB 파일을 직접 덮어쓸 필요는 없습니다.

## Windows 수동 기능 검증 순서

1. v0.0.2 실행, v0.0.1에서 변경한 상품 가격이 유지되는지 확인합니다.
2. 거래처 관리에서 테스트 거래처를 등록합니다. 기존 v0.0.1의 거래처 데이터는 별도로 이관할 필요가 없습니다.
3. `접수`에서 발주서 원문을 입력하고 수취인/상품 인식을 확인합니다.
4. 필요한 경우 `수동 분류`에서 수취인, 주소, 연락처, 상품, **수량**을 채웁니다.
5. `주문 확인 완료`를 진행하고, 앱을 종료했다 다시 실행해 주문/배송 건이 유지되는지 확인합니다.
6. `설정`의 `접수 원문 감사 보관함`에서 해당 주문의 최초 원문 기록을 확인합니다.
7. 테스트를 위해 접수 전 초안 저장 시 정식 주문으로 들어가지 않는지, 확정 후 원문을 수정하려 하면 차단되는지 확인합니다.

**주의:** 현 Linux 작업 환경에는 Rust/MSVC/Windows 실행 환경이 없어 실제 `cargo test`, Windows EXE 빌드, 종단 간 UI 시험을 실행하지 못했습니다. 위 절차는 사용자의 Windows에서 확인해야 합니다. `npm test`는 소스/시드 정적 검사를 수행하며 Rust 비즈니스 로직 검사를 대신하지 않습니다.

Rust 단위 테스트는 Windows에서 다음 명령으로 별도 실행할 수 있습니다.

```powershell
cargo test --manifest-path src-tauri/Cargo.toml
```

## 제외/남은 항목

- 카카오톡 Windows 창 도킹, 공장 Excel 내보내기 및 공장 회신, 거래처/상품 XLSX 일괄 가져오기 등 Electron API 의존 기능은 아직 Rust로 이전하지 않았습니다.
- 웹 ChatGPT 전용 브라우저, MCP, AI 발주 분석, OCR AI 보조는 사용자 결정에 따라 **보류**이며 이번 소스에서 손대지 않았습니다.
- `captureReceipt` 및 `recordReceiptCorrection` 직접 IPC 호출은 여전히 미지원입니다. 원문 보관은 **정식 주문 저장 시 Rust의 자동 아카이브 경로**로 처리합니다.
- 완전한 감사 무결성 보장, DB 백업 복구 시 감사 이력 합치기, 보안 검증은 별도 단계입니다.
- 실운영에 투입하기 전 Windows에서 기능별 검증이 필요합니다.
