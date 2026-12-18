# 별무리 — 구버전 운영 의존성 전수감사 업무추적표

> 작성일: 2026-12-16 · 조사 기준: `main` 3caa42fcd2cf3fb76e76bc0f7bc2850fa6fd60d1 · **상태: 1차 정적 파일 조회 완료 / 2단계 R-01~R-07 주요 호출·데이터 경로 확인, 3단계 11차 정적 분류 완료 / 12~13차 P-01·03·06 수정 반영. 일괄 제거 과제 종결(795a94f 기준). 호환 코드 잔존만으로 재등록하지 않으며 36개 전건 실행 검증은 미확인**
>
> 범위: `crates/bando-data-access/src`, `egui-app/src`, `src-tauri/src` 아래 `.rs` 파일 **260개**. Git tree 경로 정렬 순서로 16개씩 조회. 기타 빌드·패키징·테스트·스크립트·문서는 260개 분모 밖이며 별도 의존성 확인이 필요하다.
>
> 기존 [사업 범용화 추적표](../business-generalization/work-tracker.md), [인식 추적표](../rust-migration/recognition-work-tracker.md), [AGENTS.md](../../AGENTS.md)를 대체하지 않는다. 본 문서는 **현행 업무의 구버전 의존성 제거**만 추적한다. 해당 기능의 구현·검증 종결 상태를 임의 변경하지 않는다.

## 사용자 확정 원칙 및 안전 경계

1. 현행 UI·접수·업무 판단·가격·설정·저장은 **현행 스키마와 현행 경로만** 사용한다. 구버전 식별자 또는 필드를 정상 운영의 필수 입력·보완 경로로 사용하지 않는다.
2. 구버전 사용자가 입력한 설정은 **한 번만** 현행 설정 항목에 복사·변환한다. 현행 수정값 우선, 중복·손실 방지. 일반 저장에서 구버전 필드로 역투영하거나 이관을 재실행하지 않는다. 사용자에게 불필요한 수동 연결을 요구하지 않는다.
3. 과거 확정 주문·결산·회신·감사·백업 자료의 **읽기 전용 호환**은 보존한다. SQLite 스키마 업그레이드·백업 복구·안전 fallback·회귀테스트를 구버전 운영 의존성과 혼동하지 않는다.
4. 기존 운영 DB·설정·원본 자료 변경, 검사 삭제·완화, EXE 빌드, 신규 브랜치, Work 모드 금지. 현 단계는 소스 정적 조사이며 실제 실행/Windows/CI 검증은 **미실시**.
5. 발견 위치는 정적 검색의 후보이다. 실제 결함 확정은 호출자·진입 조건·저장 흐름과 사용자 행동을 대조한 후 한다. 코드 수정·삭제는 별도 승인 및 AGENTS.md 작업 계약을 준수한다.

## 진행 상황

| 차수 | 파일 순번 | 수량 | 누적 | 결과 요약 |
|---|---:|---:|---:|---|
| 1 | 1–16 | 16 | 16 | data-access: 카탈로그 구버전 그룹·상품 판매경로 이관, 백업·회신 호환 후보 |
| 2 | 17–32 | 16 | 32 | `settings_commands.rs`의 일반 설정/이관 결합; 구버전 송하인·판매경로 처리 |
| 3 | 33–48 | 16 | 48 | `business_state.rs` 판매경로 이관 호출부; 분류 UI의 기존 루트 표시 |
| 4 | 49–64 | 16 | 64 | 거래처 이름 v2 이관; 과거 회신 기반 Excel 집계 |
| 5 | 65–80 | 16 | 80 | Excel 출고·과거 보관 상태; `gateway.rs` 접수 검토 투영에 구버전 식별자 |
| 6 | 81–96 | 16 | 96 | `main.rs` 접수경로 구성에 구버전 판매경로·카탈로그 키; 시작 시 이관 |
| 7 | 97–112 | 16 | 112 | `pricing_basis.rs` 구버전 상품 ID로 거래처 단가 매핑; 보관 출고 필터 |
| 8 | 113–128 | 16 | 128 | `settings_store.rs` 일반 저장에서 구버전 송하인 보존·역투영; 설정 UI 구버전 편집 |
| 9 | 129–144 | 16 | **144** | UI 공통 컴포넌트·회귀테스트 위주; 신규 운영 의존성 후보 미확인 |
| 10 | 145–160 | 16 | **160** | `catalog_clients.rs` 구버전 분류 명령 디스패치, `categories.rs` 별도 구현; `model_groups.rs` 수동 확인; `workflow_board.rs` 과거 결제 판단·보관 상태 |
| 11 | 161–176 | 16 | **176** | `automatic_full.rs` 구 직접결제에 따른 안내 생성 분기; `export.rs` 택배 출력에서 구 인도 방식·결제 단계 판단; 상품 동기화/검색 테스트 |
| 12 | 177–192 | 16 | **192** | 결산 과거 소매·확정일 호환; OCR 분류·가격에서 구버전 상품 ID/카테고리 추론; 학습 모델 v3 호환 |
| 13 | 193–208 | 16 | **208** | 구 소매 운임 상수·등록 및 현행 계산 fallback; 구 카탈로그 식별자; 과거 이력·공장 회신 호환 |
| 14 | 209–224 | 16 | **224** | 주소 승인 구버전 예외; 명령 디스패처에 과거 workflow 이관 노출; 현행 단가의 `legacyIds` fallback; 혼합 인도 정책 구 분기 |
| 15 | 225–240 | 16 | **240** | 송하인 구 설정 역투영·검증, 판매경로 구 정책 연결, 결제 단계/이관 경계, 과거 운임 보존 |
| 16 | 241–256 | 16 | **256** | 현행 workflow 미리보기 구 정책 분기; DB 초기화/스키마 이관과 상품 이름 정비; 과거 기록 호환 |
| 17 | 257–260 | 4 | **260** | DB 시작 보호·SQLite 통합 테스트의 구 송하인 역투영/판매경로 이관 기대값·현행 접수 독립 저장 |

**진행률: 260/260 = 100.0%.** 지정된 운영 Rust 파일의 **1차 정적 조회율**이며 결함 해결률·호출자 검증률·테스트 통과율이 아니다. 검색 키워드: `legacy`, `migrat`, `compatib`, `senderName`, `senderAddress`, `legacyCatalogKey`, `fallback`, `deprecated`, `retired`. 초기 차수는 일부 확장 키워드가 빠져 있어 최종 단계에서 전체 파일 재검색과 호출자 확인이 필요하다.

## 우선 조사 항목 (미종결)

| ID | 위치 (기준 SHA) | 관찰된 동작 | 분류/상태 | 다음 확인 |
|---|---|---|---|---|
| LD-01 | `egui-app/src/settings_store.rs:192–215,301–335` | 일반 설정 변경 시 `preserve_legacy_sender_import`, `complete_edited_legacy_sender`, `project_legacy_sender` 호출. 구 송하인 필드 읽기/갱신 | **운영 의존성 확인 / 수정 범위 미확정** | 현행 `senderProfiles` 저장과 이관을 분리; 호출자·값 보존·역투영 제거 시 회귀 확인 |
| LD-02 | `egui-app/src/settings_view.rs:43–164` | `LegacyEdit`, `pending_legacy_intake_route`, `prepare_legacy_intake_draft` 및 기존 운임 기본값 분기 | **운영 후보 / OPEN** | 현행 판매경로 편집기 진입 조건과 자동 연결 여부 확인 |
| LD-03 | `egui-app/src/main.rs:217–263` | 접수경로 생성에서 `compatible_legacy_intake_route`, `legacyIntakeRoute`, `legacyCatalogKey`, `legacySalesRoutesMigrated` 참조 | **운영 후보 / OPEN** | 대리발송·대리점납품·직접발송·퀵 경로의 실제 버튼 생성과 현행 `salesChannels` 연결 추적 |
| LD-04 | `egui-app/src/gateway.rs:160–168,423` | 접수 검토/캐시 투영에 구 판매경로·카탈로그 키 포함 | **운영 후보 / OPEN** | `main.rs` 및 native 판매경로 정책과 호출 관계 확인 |
| LD-05 | `crates/bando-data-access/src/settings_commands.rs:166–343,517,793–830,1003–1009` | 판매경로·송하인·상품 경로 이관/보정과 일반 설정 명령 결합 | **운영 후보 / OPEN** | 일회성 가져오기와 일반 변경 분리, 반복 실행·수동 확인 필요성 점검 |
| LD-06 | `egui-app/src/business_state.rs:950–964`, `egui-app/src/main.rs:12131` | 시작 경로에서 `migrate_bound_legacy_sales_routes` 호출 | **이관 경계 / OPEN** | 완료 플래그·재시작·부분 실패·기존 사용자 수정값 보존 확인 |
| LD-07 | `egui-app/src/pricing_basis.rs:111–131`, `src-tauri/src/business_core/rules/pricing.rs` | `legacyIds`로 거래처별 가격 override를 매핑 | **가격 운영 후보 / OPEN** | 단가 산출의 실제 의존성과 일회성 상품 ID 변환 구분 |
| LD-08 | `crates/bando-data-access/src/category_assignment.rs:13–96`, `egui-app/src/category_manager.rs:947–954,1129–1133` | `LEGACY_GROUPS`, `legacyCatalogKey`, 기존 루트 표시 | **카탈로그 운영 후보 / OPEN** | 현행 사업자·상품 카테고리 루트 선택의 독립성 확인 |
| LD-09 | `egui-app/src/settings_store.rs:18–29,478` | 기본 설정에 `senderName` 등 구 필드, `legacyCatalogs` 사용량 제공 | **설정 표면 후보 / OPEN** | 읽는 UI·저장소 소비자 전수 추적 |
| LD-10 | `egui-app/src/settings_layout.rs:668–671` | 기존/현행 판매경로 편집기 높이 계산 구분 | **UI 후보 / OPEN** | 실제 화면 진입 여부와 중복 편집기 필요성 |
| LD-11 | `egui-app/src/preview_store.rs:863`, `crates/bando-data-access/src/reception_commands.rs:95` | `legacy-working-source` 식별자 | **접수 후보 / OPEN** | 현행 원문 입력·재조회·임시 상태의 실제 사용 확인 |
| LD-12 | `src-tauri/src/business_core/rules/reconciliation.rs:122–132,369`, `sender_profile.rs` | 구 송하인 이름·주소 필드 기반 거래처/송하인 선택 | **업무 엔진 후보 / OPEN** | 현행 송하인 프로필만으로 계산·출력되는지 확인 |
| LD-13 | `src-tauri/src/business_core/rules/sales_channel_policy.rs` | `ChannelPolicy::Legacy`, `LEGACY_DIRECT_ROUTE`, 기존 접수 슬롯/템플릿 | **정책 엔진 후보 / OPEN** | LD-02~06과 동일 원인인지 호출 그래프로 통합 |
| LD-14 | `src-tauri/src/business_core/rules/order_edit.rs`, `workflow_issues.rs` | `legacyArchived`, 기존 결제/청구 fallback | **혼합 후보 / OPEN** | 과거 기록 읽기와 신규 주문 편집·청구 경계 분리 |

| LD-15 | `src-tauri/src/business_core/catalog_clients.rs:307–308`, `catalog_clients/categories.rs:292–349` | 현행 디스패처가 `legacy_add_category`/`legacy_rename_category` 명령을 받아 별도 분류 변경 경로 실행 | **운영 명령 후보 / OPEN** | egui UI·외부 명령 호출자를 전수 확인하고 현행 `change_category`와 정책·검증 차이를 비교; 호출 여부 미확인 상태에서 제거 금지 |
| LD-16 | `src-tauri/src/business_core/catalog_clients/model_groups.rs:87–90` | 대표모델·멤버 조건이 비어 있는 기존 그룹에 수동 선택/확인 메시지 생성 | **구 데이터 검증 후보 / OPEN** | 신규 그룹에서도 해당 분기가 실행되는지, 자동이관 대상인지 및 유효성 검사 보존 여부 확인 |
| LD-17 | `egui-app/src/workflow_board.rs:347,396,431` | 보관 배송 제외 및 `legacy_direct_payment(state,order)`로 현재 표시 `_directShipment` 생성 | **혼합 업무/이력 후보 / OPEN** | 현재 주문에서 구버전 결제 판단이 실행되는지, 과거 원장 조회와 현재 UI 투영 분리 검증 |

| LD-18 | `src-tauri/src/business_core/output/automatic_full.rs:155–166,341,377` | 현행 `current_order_terms`가 없으면 구 `order_issues`로 분기하고, 계좌 안내 생성/차단에서 `legacy_direct_payment` 사용 | **현재 안내 생성 후보 / OPEN** | 현행 판매경로가 있는 주문에서 구 직접결제 정책 진입 여부, 결제 완료·직접 인계·계좌 안내와 일치 여부 추적. 구 주문의 읽기 전용 출력은 보존 |
| LD-19 | `src-tauri/src/business_core/output/export.rs:172,190–205` | 택배 Excel 출력 시 `method.is_legacy_pair()`와 `legacy_direct_payment`로 실제 인도 방식·필요 완료 단계 분기 | **현재 출력 정책 후보 / OPEN** | `FulfillmentMethods::Legacy`와 현행 혼합 인도 정책의 실행 조건, 2/4단계 기준·확정 배송 보호 비교. 과거 출고 제외는 보존 후보 |

| LD-20 | `src-tauri/src/business_core/recognition/mod.rs:5369–5427` | 현재 OCR 상품 적용 `apply_registered_item`에서 `legacy_recognition_price` 호출, `legacyIds`를 거래처 가격 override 조회에 사용 | **현행 OCR 가격 의존 후보 / OPEN** | 현행 가격 엔진·단가 결정과 결과 일치 여부, 구 ID 가격 키의 일회성 이관 및 OCR의 가격 표시 책임 확인. LD-07과 중복 원인 통합 검토 |
| LD-21 | `src-tauri/src/business_core/recognition/category_evidence.rs:20–84`, `recognition/model.rs:573,800,902,1608`, `recognition/mod.rs:954` | `categories` 배열이 없으면 상품의 문자열 `category`로 가상 카테고리 구성, 어휘 추론·후보 선택에 반영 | **현행 인식 경계 후보 / OPEN** | 운영 스냅샷에서 구조화 카테고리가 항상 존재하는지, 구 입력만 읽기 전용 호환인지, 현행 등록 카테고리만 인식하는지 확인 |
| LD-22 | `src-tauri/src/business_core/output/settlement.rs:190–255` | 현행 판매경로 판단이 없으면 구 소매 주문의 결제 조건·미수금·작성일을 별도 처리 | **과거 결산 호환 우선 / OPEN** | 기존 주문 읽기 전용 호환과 신규 주문의 판매경로 누락을 구 정책으로 가리는 경우를 구분; 기존 원장·날짜/입금 불변 보존 |

| LD-23 | `src-tauri/src/business_core/rules/amount_freight.rs:7–28,102–106,172–215`, `direct_shipment_policy.rs:25–30,42–62` | 구 소매 운임 `LEGACY_DIRECT_TARIFF`(8만 원 이상 무료/기본 3천 원)를 등록·보호하고, 운임 정책 미선택 시 현재 자동 계산에서 사용 | **현행 운임 fallback 후보 / OPEN** | 현재 `salesChannels`에 연결된 운임 정책이 없는 경우와 과거 소매 주문의 구분, 명시적 정책 연결/일회성 이관, 기존 견적 불변성 확인. 사용자 운임 설정을 임의 변경하지 않음 |
| LD-24 | `src-tauri/src/business_core/rules/catalog_membership.rs:6` | `LEGACY_GROUPS`에 BANDOSTAND/BANDOMALL 고정 식별자 유지 | **카탈로그 호환 후보 / OPEN** | 현행 사업자별 카탈로그가 구 고정 루트를 필수로 사용하는지 LD-08과 통합 조사 |

| LD-25 | `src-tauri/src/business_core/rules/issues.rs:275–288,636–637` | 주소 형식 검사에서 `allowLegacyAddressConfirmation` 또는 `receptionVersion != 1`이면 기존 `CONFIRMED`를 허용 | **주소 검증 경계 후보 / OPEN** | 신규 주문의 `receptionVersion` 누락 시 구 확인으로 통과하는지; 현행 주소 검증과 과거 주문 호환 분리 |
| LD-26 | `src-tauri/src/business_core/rules/mod.rs:226,448`, `legacy_migration.rs:19–105` | 현재 명령 디스패처에 `migrate_workflow` 등록; 과거 주문 상태를 workflow 단계·승인·보관 배송으로 변환하는 쓰기 경로 | **이관 명령 경계 후보 / OPEN** | 시작/수동 호출자·반복 호출·운영 DB 쓰기 범위 추적; 일회성 이관만 허용하고 과거 원장 불변 검증 |
| LD-27 | `src-tauri/src/business_core/rules/pricing.rs:49–80,329–403`, `manual_classification.rs:330–339` | 현행 단가 `resolve_unit_price`가 `legacyIds` override fallback 사용; 현행 견적·운임 편집에 `is_legacy_pair()` 분기 | **현행 가격·인도 정책 후보 / OPEN** | LD-07/20과 가격 중복 원인 통합, 구 `FulfillmentMethods`의 현행 판매경로 진입 여부와 직원 선택 제약 확인 |
| LD-28 | `src-tauri/src/business_core/rules/order_mutations.rs:108,202` | 현재 주문 변경 경로에서 `legacyApproval=false` 기록 | **현행 쓰기 스키마 후보 / OPEN** | 실제 새 주문/기존 주문 호출 경계와 불필요한 구 필드 쓰기 여부 확인 |

| LD-29 | `src-tauri/src/business_core/rules/sender_profile.rs:31–59,126–155,177–213`, `validation.rs:586–600`, `reconciliation.rs:122–139` | 현행 송하인 프로필을 구 설정으로 역투영하고, 회사 주소·연락처 검증/회사 거래처 생성은 여전히 `senderAddress` 등 구 필드 참조 | **현행 송하인 운영 의존성 / OPEN** | LD-01/05/09/12와 호출 관계 통합. 현행 프로필·사업자 설정만으로 검증/생성하고 단발 이관 후 역투영 중단; 주소 없는 이름만 입력된 경우도 안전하게 보존 |
| LD-30 | `src-tauri/src/business_core/rules/sales_channel_policy.rs:241–311,388–476`, `sales_channel_decision.rs:85–87` | 현행 정책 파서·판매경로 연결에 `Legacy` 방식, `legacyIntakeRoute` 및 호환성 검사를 유지. 직접결제 shortcut은 현행 주문 제외 조건 있음 | **현행 정책 경계 / OPEN** | LD-02/03/13/27과 통합해 대리발송·대리점납품·직접발송의 실제 경로 선택/정책 연결 확인. 구 직접결제는 과거 주문에만 적용되는지 검증 |
| LD-31 | `src-tauri/src/business_core/rules/workflow.rs:515,971,1210,1229–1252,1298,1402,1462,1693,1988`, `workflow_issues.rs:326,628` | 처리·입금 안내·실제 운임 입력에서 구 직접결제/승인/구 입력 형식 분기. 일부 구 필드 재기록 | **처리 흐름 혼합 후보 / OPEN** | LD-17~19/28과 통합, 현재 주문은 현행 결제/인도/운임 정책만 따르는지 확인. 과거 확정 배송·결제 기록 보존 |
| LD-32 | `src-tauri/src/business_core/rules/shipping.rs:397–403,692,799,1291–1293` | 배송 계산의 현재 정책 부재 시 기존 초기 운임 fallback, 구 직접결제 참조 및 구 소매 운임 등록 명령 | **운임 경계 후보 / OPEN** | LD-23과 중복 원인 확인, 현행 판매경로 미등록/운임 정책 누락 시 자동 기본값 대체 여부 확인 |

| LD-33 | `src-tauri/src/business_core/rules/workflow_preview.rs:105,124,168,178` | 현재 처리 미리보기에서 구 혼합 인도 `is_legacy_pair()`, 구 직접결제에 따른 운임 면제 표시·단계 점프, 구 도서산간 표식 출력 | **현행 미리보기 정책 후보 / OPEN** | LD-17/19/30/31과 통합해 신규 주문의 `current_order_terms` 경로와 과거 확정 주문 분리, 단계·운임 표시/실제 검증 일치 확인 |
| LD-34 | `src-tauri/src/lib.rs:248`, `src-tauri/src/business_core/rules/workflow_preview.rs:105` | 신규 DB 시 `legacySalesRoutesMigrated=true` 초기화; 현재 미리보기는 구 방식 혼합 인도 여부로 UI 편집 가능 여부 판단 | **현행 초기 상태·UI 경계 후보 / OPEN** | 구 이관 완료 플래그가 신규 설치 설정에 남아야 하는지, 현재 판매경로 생성·표시 정책이 독립적인지 확인; LD-33과 중복 원인 분리 |

| LD-35 | `src-tauri/src/workflow_sqlite_integration_tests.rs:530–566,569–638` | 일반 설정 저장으로 송하인 프로필을 등록하면서 `senderPhone` 구 필드까지 변경되는 결과를 기대하는 테스트 | **회귀테스트 기대값 후보 / OPEN** | LD-01/05/29와 통합해 현행 설정 저장의 구 필드 역투영을 제거할 때 테스트 기대값 재검토. CAS 충돌·이관 멱등성·주문 불변 검사는 유지 |
| LD-36 | `src-tauri/src/workflow_sqlite_integration_tests.rs:191–300,963–1055` | 구 `legacyIntakeRoute`, `legacyCatalogKey` 및 기존 경로 생성/연결을 기대하는 이관 통합 테스트 | **이관 계약 검증 후보 / OPEN** | LD-02/03/05/06/30과 통합해 일회성 현행 경로 이관과 구 운영 경로 의존성 분리; 원본 백업·반복 방지 테스트 보존 |

## 보존/검증 후보 (삭제 대상으로 확정하지 않음)

| ID | 위치 | 이유/잔여 |
|---|---|---|
| LC-01 | `crates/bando-data-access/src/backup_service.rs`, `recovery.rs`, `storage.rs` | 백업·SQLite 업그레이드·과거 자료 복원; 안전성과 쓰기 범위 검증 필요 |
| LC-02 | `crates/bando-data-access/src/excel_aggregate_jobs.rs`, `egui-app/src/excel_aggregate.rs:142–234` | 기존 공장 회신 원본 재조회 및 집계; 과거 원장 호환인지 확인 |
| LC-03 | `egui-app/src/excel_manager.rs`, `preview_store.rs`, `order_history_*.rs`, `folder_image_inbox.rs` | `legacyArchived`로 보관/활성 출고 구분; 이력 보존 계약 검증 |
| LC-04 | `egui-app/src/native_workbooks.rs:11,411–430` | 구 거래처 Excel 가져오기 포맷; 명시적 파일 가져오기 호환 |
| LC-05 | `egui-app/src/layout.rs:21–114` | 이전 레이아웃 설정을 현행 배치로 변환; 사용자 저장값 보존 |
| LC-06 | `egui-app/src/product_images.rs:85–239` | 기능 플래그 기반 이미지 이관; 운영 활성 여부 확인 |
| LC-07 | `egui-app/src/client_master.rs:34`, `crates/bando-data-access/src/client_names.rs` | 거래처 이름 v2 스키마 이관 |
| LC-08 | `egui-app/src/ui_regressions.rs:1665`, `test_workspace_init.rs:20` | 현행 판매경로 편집기 이관 UI 비노출 회귀 및 테스트 설정 |
| LC-10 | `src-tauri/src/backup_manager.rs:108,318–489` | 구버전 백업 복원·확정 주문·가격·별칭 보존과 충돌 시 롤백 회귀테스트; 삭제 금지 |
| LC-11 | `egui-app/src/workflow_board.rs:106–120` | 수취인 배송 건 탐색의 일반 안전 fallback; 구버전 의존성 아님 |
| LC-12 | `src-tauri/src/business_core/catalog_clients/product_sync_preview.rs:540,580` | 구 상품 메타데이터 보존 회귀테스트. 상품 변경 시 기존 필드 손실 방지 |
| LC-13 | `src-tauri/src/business_core/catalog_clients/title_clients.rs:497` | `fallback`은 명시적 발주처 우선·모호한 카카오 제목 매칭 방지 테스트로, 구버전 운영 의존성 아님 |
| LC-14 | `src-tauri/src/business_core/recognition/features.rs:607,858–865`, `learning_context.rs:192–213,427–441`, `learning_profile.rs:551`, `observations.rs:993,1208–1213` | OCR 학습 v3 패턴·구 digest·과거 관측 근거 호환. 기존 학습 기록을 변경하지 않는 계약 검증 |
| LC-15 | `src-tauri/src/business_core/recognition/corrections.rs:217`, `learning_evaluation.rs:92–124` | 학습 컨텍스트 스키마 버전·평가 보고서의 `legacyRoute`/baseline 지표. 운영 정책과 혼동 금지 |
| LC-16 | `src-tauri/src/business_core/rules/history.rs:389–391`, `client_change.rs:14`, `factory_reply.rs:111,659` | 과거 소매 주문 입금 증빙과 `legacyArchived` 배송 필터. 역사적 조회·공장 회신 무결성 보존 |
| LC-17 | `src-tauri/src/business_core/rules/factory_reply.rs:973–1097`, `recognition/ts_semantics.rs:111` | 과거 방식 대비 성능 회귀 벤치마크 및 인식 파서 오류 테스트. 구 운영 의존성으로 단정하지 않음 |
| LC-18 | `src-tauri/src/business_core/rules/order_edit.rs:43–73,258,370,411`, `order_save.rs:109`, `message_audit.rs:27` | `legacyArchived` 보관 배송을 활성 주문 편집·감사·저장에서 제외; 기존 출고 기록 불변 확인 |
| LC-19 | `src-tauri/src/business_core/rules/raw_corrections.rs:58–64`, `order_save.rs:215` | 원본 접수 영수증이 없는 과거 주문의 읽기용 `receipt` 투영, 현행 저장에 구 결제 플래그 금지 테스트 |
| LC-20 | `src-tauri/src/business_core/rules/remote_delivery.rs:172–181,302–314`, `reconciliation.rs:514–531,929–948` | 과거 확정 운임을 소급 두 배로 변경하지 않으며 기존 송하인 서명과 과거 증빙 보존 |
| LC-21 | `src-tauri/src/business_core/rules/reply_rules.rs:59`, `workflow.rs:647,733,780,849`, `validation.rs:55,139,186,193–202`, `workflow_issues.rs:228–250` | 과거 보관 배송 제외·구 대기열 정리·기존 청구 총액 보존. 현재 흐름과 분리 검증 |
| LC-22 | `src-tauri/src/relational_store.rs:18–38,208–270`, `sale_unit_migration.rs:17–46`, `lib.rs:211,295–303` | 검증된 원본 DB 백업·SQLite 스키마/상품 단위 변환·과거 receipt 보존. 과거 기록 무결성을 위한 보호된 일회성 이관 |
| LC-23 | `src-tauri/src/product_name_enrichment.rs:283–310,412–537`, `lib.rs:298–303` | 상품명·중복 판매 단위 정리와 원본 ID/확정 주문 보존, 멱등성 테스트. 이관 후 운영 참조와 분리 검토 |
| LC-24 | `src-tauri/src/business_core/rules/workflow_stages.rs:54–75`, `reception.rs:106`, `lib.rs:623–763` | 과거 단계 승인 복구 방지 테스트·보관 배송 제외·기존 상품가격표 출력 형식. 과거 자료 호환과 일반 운영 구분 |
| LC-25 | `src-tauri/src/startup_recovery.rs:1–110` | 기존 SQLite 읽기 전용 사전 검사·원본 덮어쓰기 방지·비파괴 재시도. 유지 |
| LC-26 | `src-tauri/src/workflow_sqlite_integration_tests.rs:191–300,437–530,569–638,3210–3244` | 판매경로 이관 백업·멱등성·과거 receipt/초안·감사 이벤트 보존 회귀테스트. 구 운영 정책 기대값과 분리 |
| LC-09 | `egui-app/src/theme.rs:263,799`, `typography.rs`, `user_error.rs` | UI 색상 기준 및 글꼴/오류 대체 처리. 업무 구버전 의존성과 무관 |

## 사용자 증상과 연결할 회귀 시나리오 (미실행)

- **R-01:** 접수에서 '대리발송' 선택 후 발주서 분석 시 등록된 B2B 판매경로가 있음에도 'B2B 판매 경로 등록 필요'가 출력되는지.
- **R-02:** '대리점납품 (기존)' 중복 버튼이 현행 등록 경로와 동시에 표시되는지. 제거 전 기능/퀵·택배/직접 인계 퇴행 검증.
- **R-03:** 판매경로 이관 뒤 '이관확인 필요' 표시와 누락된 기본 출고지·송하인·운임 정책이 있는지.
- **R-04:** 처리 중 주문 카드에 불필요한 '(부가세 별도)' 문구가 나타나는지. 출력 호출자 전수 확인.
- **R-05:** 구버전 송하인 이름만 있고 주소가 비어 있는 경우에도 현행 프로필에 안전하게 한 번 복사되는지.
- **R-06:** 현행 송하인·판매경로 수정 → 저장 → 재시작 후 구버전 필드에 의한 값 덮어쓰기/역투영이 없는지.
- **R-07:** 과거 주문·결산·회신·백업은 원형 보존되고 읽기 전용 조회가 유지되는지.

## 10차 파일별 분류 (145–160, 기준 `80822ea`)

| 순번 | 파일 | 정적 분류 |
|---:|---|---|
| 145 | `egui-app/src/window_state.rs` | 검색 기준 해당 없음 |
| 146 | `egui-app/src/workflow_board.rs` | LD-17, LC-11; `legacyArchived` 이력 구분, `legacy_direct_payment` 현행 표시 의존 후보. 테스트용 `legacy` 별도 |
| 147 | `egui-app/src/workflow_board_ui.rs` | 검색 기준 해당 없음 |
| 148 | `src-tauri/src/backup_manager.rs` | LC-10; 구버전 백업 복원 회귀테스트 |
| 149 | `src-tauri/src/business_core/address_relation.rs` | 검색 기준 해당 없음 |
| 150 | `src-tauri/src/business_core/business_scope.rs` | 검색 기준 해당 없음 |
| 151 | `src-tauri/src/business_core/catalog_clients.rs` | LD-15; 현재 명령 디스패처에 구 분류 작업 등록. `legacyCatalogKey`는 테스트 |
| 152 | `src-tauri/src/business_core/catalog_clients/aliases.rs` | 검색 기준 해당 없음 |
| 153 | `src-tauri/src/business_core/catalog_clients/brands.rs` | 검색 기준 해당 없음 |
| 154 | `src-tauri/src/business_core/catalog_clients/categories.rs` | LD-15; 구 분류 추가·이름 변경 별도 구현 |
| 155 | `src-tauri/src/business_core/catalog_clients/client_mutation.rs` | 검색 기준 해당 없음 |
| 156 | `src-tauri/src/business_core/catalog_clients/client_preview.rs` | 검색 기준 해당 없음 |
| 157 | `src-tauri/src/business_core/catalog_clients/client_search.rs` | 기존 거래처 이관 완료 검색 테스트만 확인 |
| 158 | `src-tauri/src/business_core/catalog_clients/editor.rs` | 검색 기준 해당 없음 |
| 159 | `src-tauri/src/business_core/catalog_clients/model_groups.rs` | LD-16; 기존 그룹 수동 확인 메시지 |
| 160 | `src-tauri/src/business_core/catalog_clients/official_html.rs` | 검색 기준 해당 없음 |

**10차 결론:** 신규 운영 명령 후보 1묶음(LD-15), 구 데이터 검증 후보 1건(LD-16), 혼합 업무/이력 후보 1건(LD-17). 실제 호출자·실행 검증 전 결함 확정/삭제 불가. 운영 소스·DB 변경 및 테스트·CI 실행 없음.

## 11차 파일별 분류 (161–176, 기준 `af350a0`)

| 순번 | 파일 | 정적 분류 |
|---:|---|---|
| 161 | `src-tauri/src/business_core/catalog_clients/official_import.rs` | 검색 기준 해당 없음 |
| 162 | `src-tauri/src/business_core/catalog_clients/price_tiers.rs` | 검색 기준 해당 없음 |
| 163 | `src-tauri/src/business_core/catalog_clients/product_sync_preview.rs` | LC-12; 상품 메타데이터 보존 테스트 |
| 164 | `src-tauri/src/business_core/catalog_clients/product_url.rs` | 검색 기준 해당 없음 |
| 165 | `src-tauri/src/business_core/catalog_clients/queries.rs` | 삭제·은퇴 상품을 나타내는 테스트 데이터만 확인 |
| 166 | `src-tauri/src/business_core/catalog_clients/queries/resolution_suggestions.rs` | 검색 기준 해당 없음 |
| 167 | `src-tauri/src/business_core/catalog_clients/queries/sale_order_counts.rs` | 검색 기준 해당 없음 |
| 168 | `src-tauri/src/business_core/catalog_clients/queries/selection_history.rs` | 검색 기준 해당 없음 |
| 169 | `src-tauri/src/business_core/catalog_clients/registration.rs` | 검색 기준 해당 없음 |
| 170 | `src-tauri/src/business_core/catalog_clients/registration_preview.rs` | 검색 기준 해당 없음 |
| 171 | `src-tauri/src/business_core/catalog_clients/title_clients.rs` | LC-13; 이름 fallback 테스트 |
| 172 | `src-tauri/src/business_core/mod.rs` | 검색 기준 해당 없음 |
| 173 | `src-tauri/src/business_core/output/automatic_full.rs` | LD-18; 현재 안내·계좌 메시지 생성에서 구 직접결제 판정 사용. `legacyArchived`는 보관 출고 구분, `senderAddress`는 테스트 입력 |
| 174 | `src-tauri/src/business_core/output/automatic_request.rs` | 검색 기준 해당 없음 |
| 175 | `src-tauri/src/business_core/output/corrections.rs` | 검색 기준 해당 없음 |
| 176 | `src-tauri/src/business_core/output/export.rs` | LD-19; 택배 출력에서 구 인도 방식·직접결제 분기. `legacyArchived`는 보관 출고 제외 |

**11차 결론:** 운영 출력 경로에 구 정책 호출이 존재한다는 점은 소스로 확인했으나, 실제 현행 주문 진입 여부와 결함 여부는 미확정. 신규 조사 항목 LD-18~19. 과거 배송·회신·테스트를 보존. 소스·운영 DB 변경, 빌드·CI·실사용 테스트 없음.

## 12차 파일별 분류 (177–192, 기준 `d948628`)

| 순번 | 파일 | 정적 분류 |
|---:|---|---|
| 177 | `src-tauri/src/business_core/output/export_history.rs` | 검색 기준 해당 없음 |
| 178 | `src-tauri/src/business_core/output/factory_review.rs` | 검색 기준 해당 없음 |
| 179 | `src-tauri/src/business_core/output/messages.rs` | 검색 기준 해당 없음 |
| 180 | `src-tauri/src/business_core/output/mod.rs` | 검색 기준 해당 없음 |
| 181 | `src-tauri/src/business_core/output/settlement.rs` | LD-22; 과거 소매 결제/미수금·확정일 없는 주문의 날짜 호환 |
| 182 | `src-tauri/src/business_core/postcode.rs` | 검색 기준 해당 없음 |
| 183 | `src-tauri/src/business_core/recognition/category_evidence.rs` | LD-21; 구조화 카테고리 부재 시 구 문자열 경로 추론 |
| 184 | `src-tauri/src/business_core/recognition/corrections.rs` | LC-15; 이전 컨텍스트 스키마 구분 |
| 185 | `src-tauri/src/business_core/recognition/features.rs` | LC-14; 학습 v3 고정 직렬화 호환, `compatible_delivery_hypotheses`는 인도 방식이 아닌 OCR 텍스트 배열 가설 |
| 186 | `src-tauri/src/business_core/recognition/learning_context.rs` | LC-14; 이전 학습 패턴 고정 사실과 관측 분류 |
| 187 | `src-tauri/src/business_core/recognition/learning_evaluation.rs` | LC-15; 학습 평가용 이전 기준선과 후보 비교 |
| 188 | `src-tauri/src/business_core/recognition/learning_profile.rs` | LC-14; 이전 digest, 학습 모델 fallback/실험 비교. 업무 판매경로와 별개 |
| 189 | `src-tauri/src/business_core/recognition/mod.rs` | LD-20, LD-21; OCR 상품 단가에서 구 ID override 참조, 구 카테고리 분기. 주소 `legacy_detail` 등은 인식 규칙 호환 후보 |
| 190 | `src-tauri/src/business_core/recognition/model.rs` | LD-21; 카테고리 구조 유무에 따라 구 어휘 추론 및 상품 후보 필터 적용 |
| 191 | `src-tauri/src/business_core/recognition/observations.rs` | LC-14; 학습 관측 증거 digest 및 과거 검증 상태 |
| 192 | `src-tauri/src/business_core/recognition/product_text_evidence.rs` | 검색 기준 해당 없음 |

**12차 결론:** LD-20~22 등록. OCR 가격·카테고리 추론은 현재 인식 경로에서 구 필드를 읽는다는 점 확인, 실제 신규 주문/카탈로그의 진입 여부는 미확정. 과거 결산·학습 증거는 보존 우선. 16개 소스 정적 조회만 수행했으며 운영 소스·DB 수정, 빌드·CI·실사용 테스트 없음.

## 13차 파일별 분류 (193–208, 기준 `b93a31b`)

| 순번 | 파일 | 정적 분류 |
|---:|---|---|
| 193 | `src-tauri/src/business_core/recognition/quantity.rs` | 검색 기준 해당 없음 |
| 194 | `src-tauri/src/business_core/recognition/recipient_projection.rs` | 검색 기준 해당 없음 |
| 195 | `src-tauri/src/business_core/recognition/sender_context.rs` | `compatible`는 주소·송하인 증거 일치도 평가. 구버전 호환과 무관 |
| 196 | `src-tauri/src/business_core/recognition/ts_semantics.rs` | LC-17; 파서 테스트의 구 오류 문구 |
| 197 | `src-tauri/src/business_core/recognition/weights.rs` | 검색 기준 해당 없음 |
| 198 | `src-tauri/src/business_core/rules/amount_freight.rs` | LD-23; 구 소매 운임 상수·명시적 등록·보호·변경 경계. 과거 정책 이력은 보존 |
| 199 | `src-tauri/src/business_core/rules/catalog_item.rs` | 검색 기준 해당 없음 |
| 200 | `src-tauri/src/business_core/rules/catalog_membership.rs` | LD-24; 기존 카탈로그 고정 식별자. 과거 상품 판매 상태 표시는 호환 후보 |
| 201 | `src-tauri/src/business_core/rules/client_change.rs` | LC-16; `legacyArchived` 보관 배송 제외 |
| 202 | `src-tauri/src/business_core/rules/correction_rules.rs` | 검색 기준 해당 없음 |
| 203 | `src-tauri/src/business_core/rules/direct_shipment_enabled.rs` | 검색 기준 해당 없음 |
| 204 | `src-tauri/src/business_core/rules/direct_shipment_policy.rs` | LD-23; 현행 자동 운임 계산에서 선택 정책 없으면 `LEGACY_DIRECT_TARIFF` 사용. 과거 소매 주문 고정 견적 보존 테스트 |
| 205 | `src-tauri/src/business_core/rules/document_review.rs` | 검색 기준 해당 없음 |
| 206 | `src-tauri/src/business_core/rules/factory_reply.rs` | LC-16~17; 과거 보관 배송 제외·인덱스 성능 비교 테스트 |
| 207 | `src-tauri/src/business_core/rules/group_operations.rs` | 검색 기준 해당 없음 |
| 208 | `src-tauri/src/business_core/rules/history.rs` | LC-16; 구 소매 주문과 현행 주문의 입금 증빙 구분, 과거 출력 테스트 |

**13차 결론:** LD-23~24 등록. 운임 선택이 없는 경로에서 구 소매 운임이 실제 계산에 쓰인다는 점은 확인. 신규 주문의 해당 경로 진입·오류 여부는 미확정. 이력·공장 회신 및 기존 운임 기록 보존 우선. 소스·운영 DB 수정, 빌드·CI·실사용 테스트 없음.

## 14차 파일별 분류 (209–224, 기준 `b0963f3`)

| 순번 | 파일 | 정적 분류 |
|---:|---|---|
| 209 | `src-tauri/src/business_core/rules/issues.rs` | LD-25; `receptionVersion`에 따라 구 주소 확인 통과 분기 |
| 210 | `src-tauri/src/business_core/rules/kakao_title.rs` | 검색 기준 해당 없음 |
| 211 | `src-tauri/src/business_core/rules/legacy_migration.rs` | LD-26; 기존 workflow 상태를 단계·보관·발송자 정보로 변환하는 명령 구현. 과거 자료 안전성 우선 |
| 212 | `src-tauri/src/business_core/rules/manual_classification.rs` | LD-27; `is_legacy_pair()`에 따라 퀵 배송 수정 허용 분기 |
| 213 | `src-tauri/src/business_core/rules/manual_draft.rs` | 검색 기준 해당 없음 |
| 214 | `src-tauri/src/business_core/rules/manual_structure.rs` | 검색 기준 해당 없음 |
| 215 | `src-tauri/src/business_core/rules/material_states.rs` | 검색 기준 해당 없음 |
| 216 | `src-tauri/src/business_core/rules/message_audit.rs` | LC-18; 보관 배송 제외 |
| 217 | `src-tauri/src/business_core/rules/message_template_validation.rs` | 검색 기준 해당 없음 |
| 218 | `src-tauri/src/business_core/rules/mod.rs` | LD-26; `migrate_workflow` 명령 디스패치 및 구 결제 판정 재수출. 명칭만으로 실행 여부 단정 금지 |
| 219 | `src-tauri/src/business_core/rules/order_edit.rs` | LC-18; 보관 배송 편집/단계 경계. `senderName`은 테스트 입력 |
| 220 | `src-tauri/src/business_core/rules/order_mutations.rs` | LD-28; `legacyApproval=false` 현행 주문 변경 쓰기. 나머지는 테스트 |
| 221 | `src-tauri/src/business_core/rules/order_save.rs` | LC-18~19; 보관 배송 제외, 현행 주문의 구 저장/결제 플래그 금지 테스트 |
| 222 | `src-tauri/src/business_core/rules/pricing.rs` | LD-27; 구 상품 ID 단가 fallback 및 구 인도 방식 견적 분기. 현행 판매경로와 중복 검증 필요 |
| 223 | `src-tauri/src/business_core/rules/product_confirmation.rs` | 검색 기준 해당 없음 |
| 224 | `src-tauri/src/business_core/rules/raw_corrections.rs` | LC-19; 원본 receipt 누락 시 과거 접수 원문으로 읽기용 투영 |

**14차 결론:** LD-25~28 신규 등록. 주소 검증, 현행 단가·인도 정책, 과거 workflow 이관 명령과 현재 주문 쓰기를 구분해 조사할 필요가 있다. 기존 이력·원본 receipt·보관 배송은 보존 우선. 실제 호출자 전수 및 실행 검증 전 결함 확정/삭제 불가. 운영 소스·DB 변경, 빌드·CI·실사용 테스트 없음.

## 15차 파일별 분류 (225–240, 기준 `62f51f3`)

| 순번 | 파일 | 정적 분류 |
|---:|---|---|
| 225 | `src-tauri/src/business_core/rules/reception_merge.rs` | 검색 기준 해당 없음 |
| 226 | `src-tauri/src/business_core/rules/reception_operations.rs` | 검색 기준 해당 없음 |
| 227 | `src-tauri/src/business_core/rules/reconciliation.rs` | LD-29, LC-20; 구 송하인 설정으로 회사 거래처 생성·과거 서명 보존·`legacyApproval` 기록 |
| 228 | `src-tauri/src/business_core/rules/remote_delivery.rs` | LC-20; 과거 운임 소급 재계산 방지 |
| 229 | `src-tauri/src/business_core/rules/reply_rules.rs` | LC-21; 보관 배송 제외 |
| 230 | `src-tauri/src/business_core/rules/retail_operations.rs` | 신규 소매 접수의 `allowLegacyAddressConfirmation:false`, 신규 receipt `legacy:false`; 구 허용을 명시적으로 차단 |
| 231 | `src-tauri/src/business_core/rules/sales_channel_decision.rs` | LD-30; 구 직접결제 판정은 `!is_current_order`로 현행 주문 제외. 별도 결함 확정 아님 |
| 232 | `src-tauri/src/business_core/rules/sales_channel_platform.rs` | 이전 플랫폼 입력을 현행 경로로 잘못 재분류하지 않는 테스트 |
| 233 | `src-tauri/src/business_core/rules/sales_channel_policy.rs` | LD-30; 구 정책·버튼 연결·판매경로 파서의 운영 분기 |
| 234 | `src-tauri/src/business_core/rules/sender_profile.rs` | LD-29; 일회성 이관과 구 설정 역투영이 같은 모듈에 존재 |
| 235 | `src-tauri/src/business_core/rules/settings_accounts.rs` | 검색 기준 해당 없음 |
| 236 | `src-tauri/src/business_core/rules/shipping.rs` | LD-32; 현행 운임 선택 누락 시 초기 운임 fallback 및 구 직접결제/구 소매 운임 등록 |
| 237 | `src-tauri/src/business_core/rules/shipping_read.rs` | 은퇴 카탈로그 식별자 제외 테스트만 확인 |
| 238 | `src-tauri/src/business_core/rules/validation.rs` | LD-29, LC-21; 구 송하인 설정 필드 직접 검증, 구 운임 이벤트·보관 배송 보호 |
| 239 | `src-tauri/src/business_core/rules/workflow.rs` | LD-31, LC-21; 구 직접결제·승인 필드, 구 운임 입력과 과거 대기열 정리 |
| 240 | `src-tauri/src/business_core/rules/workflow_issues.rs` | LD-31, LC-21; 구 직접결제에 따른 입금 알림 제외 및 과거 청구 총액 복원 |

**15차 결론:** LD-29~32 신규 등록. 송하인 구 필드 역투영은 소스상 실제 쓰기 경로이며, 현행 업무 검증도 구 필드를 직접 참조한다. 구 직접결제 함수 자체는 현행 주문을 제외하므로 함수명만으로 결함 확정 금지. 기존 운임·결산·송하인 서명·출고 기록은 보존. 운영 소스·DB 변경, 빌드·CI·실사용 테스트 없음.

## 16차 파일별 분류 (241–256, 기준 `0e18429`)

| 순번 | 파일 | 정적 분류 |
|---:|---|---|
| 241 | `src-tauri/src/business_core/rules/workflow_preview.rs` | LD-33~34; 현행 미리보기의 구 인도·결제 단계 분기, `legacyArchived`는 과거 보관 배송 제외 |
| 242 | `src-tauri/src/business_core/rules/workflow_stages.rs` | LC-24; 과거 승인 단계 회귀테스트 |
| 243 | `src-tauri/src/egui_shipping_bridge.rs` | 검색 기준 해당 없음 |
| 244 | `src-tauri/src/export_file.rs` | 검색 기준 해당 없음 |
| 245 | `src-tauri/src/factory_conflict.rs` | 검색 기준 해당 없음 |
| 246 | `src-tauri/src/factory_reply_watch.rs` | 검색 기준 해당 없음 |
| 247 | `src-tauri/src/kakao_dock.rs` | 레이아웃 테스트의 `legacy vertical split` 설명 문자열뿐; 업무 의존성 아님 |
| 248 | `src-tauri/src/lib.rs` | LD-34, LC-22~24; 신규 DB 구 이관 플래그 초기화, 기존 DB 보호 이관·상품가격표 레거시 출력 |
| 249 | `src-tauri/src/main.rs` | 검색 기준 해당 없음 |
| 250 | `src-tauri/src/notification_store.rs` | 검색 기준 해당 없음 |
| 251 | `src-tauri/src/ocr.rs` | 검색 기준 해당 없음 |
| 252 | `src-tauri/src/order_image_inbox.rs` | 검색 기준 해당 없음 |
| 253 | `src-tauri/src/product_name_enrichment.rs` | LC-23; 기존 상품명 정규화·중복 상품 퇴역 및 과거 ID 보존 |
| 254 | `src-tauri/src/reception.rs` | LC-24; 보관 배송 제외 및 상품 퇴역 상태 검증 테스트 |
| 255 | `src-tauri/src/relational_store.rs` | LC-22; 스키마 이전 전 원본 백업·receipt 복원·상품 인덱스 재구축 |
| 256 | `src-tauri/src/sale_unit_migration.rs` | LC-22; 구 상품 단위를 현행 단위로 전환, 가격·별칭·확정 주문 불변 테스트 |

**16차 결론:** LD-33~34 신규 조사 후보 등록. `workflow_preview`의 구 정책 분기는 현재 미리보기 경로에 있지만, 현행 주문 진입과 실제 결함은 추가 확인 필요. `relational_store`/`sale_unit_migration`은 백업·일회성 구조 이관 및 과거 주문 보존을 위한 별도 범주로 분리. 소스·운영 DB 변경, 빌드·CI·실사용 테스트 없음.

## 17차 파일별 분류 (257–260, 기준 `e29fdf8`)

| 순번 | 파일 | 정적 분류 |
|---:|---|---|
| 257 | `src-tauri/src/single_instance.rs` | 검색 기준 해당 없음; 단일 실행 제어 |
| 258 | `src-tauri/src/startup_recovery.rs` | LC-25; 기존 SQLite 비파괴 사전 검사·재시도. 구 업무 정책 의존성 아님 |
| 259 | `src-tauri/src/workflow_sqlite_integration_tests.rs` | LD-35~36, LC-26; 구 송하인 역투영·판매경로 이관 테스트 기대값, 과거 원장/감사·백업 안전성 테스트. 운영 함수 자체가 아닌 테스트 모듈 |
| 260 | `src-tauri/src/working_receptions.rs` | 검색 기준 해당 없음; 현행 접수의 SQLite 독립 저장. 구 의존성 후보 미확인 |

**17차 결론:** 260개 운영 Rust 소스의 1차 정적 조회 완료. 테스트 모듈에서 구 설정 필드 역투영·구 판매경로 생성 기대값을 발견하여 LD-35~36 등록. 호출자 전수 확인·동적 검증·운영 결함 수정은 미완료. 소스·운영 DB 변경 없음.

## 2단계 1차 — LD-01~36 원인 통합 및 호출 경로 확인 (기준 `0126357`)

**범위/증거:** 1단계 LD-01~36 전체를 원인별로 재분류하고, 고위험 호출 경로 12개 파일의 실제 함수 본문 및 일부 호출부를 최신 `main`에서 재조회했다. 아래는 **원인 통합 지도**이지 36건의 호출자 전수 검증 완료가 아니다. 운영 코드는 변경하지 않았다.

| 통합 원인 | 관련 LD | 소스상 확인된 호출/데이터 흐름 | 판정 및 남은 검증 |
|---|---|---|---|
| R-01 송하인 일반 저장의 구 설정 역투영 | 01,05,09,12,29,35 | `egui-app/src/settings_store.rs:192–215,303–335` 일반 변경 → `preserve_legacy_sender_import` → `complete_edited_legacy_sender` → `project_legacy_sender`; `crates/bando-data-access/src/settings_commands.rs:990–1009` 권위 저장에서도 동일 호출. `src-tauri/src/business_core/rules/sender_profile.rs:141–155` 현행 프로필 → `senderName/senderAddress/senderPhone` 역투영. `validation.rs:586–600` 구 주소·연락처 검증, `reconciliation.rs:122–139` 구 필드로 회사 거래처 생성. `workflow_sqlite_integration_tests.rs:530–566` 구 필드 동시 변경 기대. | **현행 운영 의존성 소스상 확인**. 현행 `senderProfiles`/사업자 설정으로 단일화하되 이관·주소 CAS 검증·과거 주문 증빙 보존. 모든 호출자 및 실제 UI 동작은 미검증 |
| R-02 판매경로 구 접수 슬롯과 시작 시 이관 결합 | 02,03,04,06,13,30,34,36 | `egui-app/src/main.rs:217–263` `intake_routes` → `compatible_legacy_intake_route`, `legacyIntakeRoute`, `legacyCatalogKey`, `legacySalesRoutesMigrated`로 고정 버튼 생성/대체. `main.rs:12131` → `business_state::migrate_bound_legacy_sales_routes` → `bando_data_access::migrate_legacy_sales_routes` (`business_state.rs:950–964`). `settings_view.rs:131–138` 구 운임 연결. `workflow_sqlite_integration_tests.rs:191–300,963–1055` 기존 경로 생성·연결 기대. | **현행 접수 구성의 구 식별자 의존 확인**, 일회성 이관 자체는 보호 경계. 대리발송·대리점 납품·직접발송·퀵 선택별 실진입/이관 후 중복 확인 미완료 |
| R-03 가격 override의 구 상품 ID 사용 | 07,20,27(가격 부분) | `src-tauri/src/business_core/rules/pricing.rs:49–80` `legacyIds` 조회, `recognition/mod.rs:5369–5427` OCR 적용 가격 별도 경로, `egui-app/src/pricing_basis.rs:111–131` 가격 근거 투영(1단계 확인). | **현행 가격 의존 후보**, 동일 override 매핑 원인 통합. 현행 상품 ID로 일회성 변환 및 OCR/견적/저장 결과 비교 필요 |
| R-04 인도·결제·운임의 구 정책 분기 | 14,17,18,19,23,27(인도 부분),28,31,32,33 | `workflow_preview.rs:104–124,178` `current_order_terms`·`is_legacy_pair`·`legacy_direct_payment` 분기. `direct_shipment_policy.rs:25–30,42–62` 선택 운임이 없으면 `LEGACY_DIRECT_TARIFF` 적용. 단 `sales_channel_decision.rs:85–87` `legacy_direct_payment`는 `!is_current_order`를 조건으로 현행 주문을 제외한다. | **혼합 판정**: 구 운임 fallback은 계산 경로에 존재, 구 직접결제 함수 자체는 현행 주문 방어 확인. 실제 신규 주문의 조건·결제/출력/단계·과거 고정 운임 보존을 별도 추적 |
| R-05 카탈로그/분류 구 고정 루트 | 08,15,16,21,24 | `LEGACY_GROUPS`, `legacyCatalogKey`, `legacy_add_category/rename_category`, OCR 분류의 구 문자열 근거 등 1단계 증거를 동일 영역으로 묶음. | **호출 관계 추가 확인 필요**: 구 분류 명령 운영 진입, 현행 사업자 카탈로그, 과거 카테고리 추론 분리 |
| R-06 접수·주소·원장 이관 경계 | 11,22,25,26 | `legacy-working-source`, `receptionVersion` 구 확인, `migrate_workflow`, 과거 결산 fallback 등 1단계 증거를 묶음. | **혼합/보존 우선**: 신규 접수 입력과 과거 확정 주문·결산·백업 읽기 경계 호출자 재검증 |
| R-07 UI 잔존 구 편집/레이아웃 | 10 | 기존 판매경로 편집기 높이 및 구 편집 상태(1단계 증거). | **UI 실진입 미확인**. R-02 수정 단위와 연결하되 독립 결함 확정 금지 |

**36개 LD 배정 확인:** R-01=6, R-02=8, R-03=3, R-04=10, R-05=5, R-06=4, R-07=1로 표시한 중복 소속(LD-27은 R-03/R-04에 공통)을 감안하면 고유 36개. 단일 LD를 둘 이상 원인에 연결한 경우 수정 작업은 호출 단위로 중복 제거한다.

### 실제 함수 호출 확인에 따른 판정 보정

- **확인:** `settings_store.rs`의 화면 저장과 `settings_commands.rs`의 권위 저장이 모두 `project_legacy_sender`를 실행한다. `sender_profile.rs`가 프로필에서 구 필드로 쓰며 `validation.rs`는 구 필드를 읽는다. **구버전 → 현행 일회성 이관**과 **현행 → 구버전 역투영**은 다른 책임이다.
- **확인:** `main.rs::intake_routes`는 현행 `salesChannels`를 순회하지만 `compatible_legacy_intake_route`로 구 버튼 대체 자격을 판단한다. 시작 시 이관은 `business_state.rs`에서 승인된 기존 DB와 백업 경로를 사용하므로, 이관 명령을 무조건 삭제하는 결론은 부적절하다.
- **확인:** `sales_channel_decision.rs::legacy_direct_payment`는 `!is_current_order`로 현행 주문을 제외한다. 반면 `workflow_preview.rs`의 `is_legacy_pair`와 `direct_shipment_policy.rs`의 기본 운임 fallback은 별도 진입 조건을 검증해야 한다.
- **보존:** `startup_recovery.rs`의 비파괴 DB 검사, `relational_store.rs`의 원본 백업, 과거 결산·receipt·이력·회신·OCR 학습 호환 및 관련 테스트는 LC 보존 항목으로 유지한다.
- **미확인:** LD-01~36 모든 호출자의 전수 조회, 신규 주문 실사용 재현, 동적 테스트, Windows/CI 검증, 실제 결함 수정. 정적 소스 증거와 실행 결과를 혼동하지 않는다.

### 2단계 후속 확인 순서

1. R-01의 송하인 화면 입력 → 미리보기 → `patch_settings_v2` → 검증/거래처 생성까지 호출자를 완성하고, 구 필드 쓰기 제거 시 영향 테스트를 목록화한다.
2. R-02의 대리발송·대리점 납품·직접발송/퀵 버튼 선택 → `salesChannelId` → 발주서 분석 → B2B 판매경로 검증을 추적하고, 일회성 이관 후 구 버튼 의존성을 분리한다.
3. R-03/04의 가격·운임·인도·결제 경로를 현재 주문과 과거 주문으로 나눠 추적한다.
4. R-05~07의 분류·주소·이력·UI 호출 관계를 검증하고 LC 보존 범위를 유지한다.

**2단계 현재 판정: 원인 7개 작업군으로 예비 통합, 일부 핵심 호출 관계 소스 확인. LD-01~36 호출자 전수 감사 미완료 / 실제 결함 수정 0건 / 운영 DB·코드 변경 없음 / 테스트 미실행.**

## 2단계 2차 — R-01 송하인 설정 호출·저장·검증 추적 (기준 `41ee547`)

**범위:** 최신 `main`에서 `settings_view.rs`, `gateway.rs`, `settings_store.rs`, `settings_commands.rs`, `sender_profile.rs`, `validation.rs`, `reconciliation.rs`의 함수 본문과 호출부를 직접 대조. LD-01/05/09/12/29/35의 **동일 원인 R-01**을 구체화. 운영 소스·DB 변경 없음. 아래 '전수'는 **확인한 송하인 설정 저장의 두 갈래와 관련 업무 함수** 범위이며, 저장소 전체의 모든 간접 호출자·동적 실행 증명은 아님.

### R-01-A — 화면 입력 → 미리보기 → 일반 저장 → 권위 SQLite

1. **화면:** `egui-app/src/settings_view.rs:2069–2110`의 `sender_registry_view_rows`가 `senderProfiles`에 등록된 항목을 보여주면서 미등록 구 필드로 `legacy_sender_row`를 생성해 가상 행을 추가. 이 행을 클릭하면 `SenderModalKind::LegacyEdit`. `settings_view.rs:2326–2332`는 `prepare_legacy_sender_correction`로 구 필드 보정 후 초안에 반영. 정상 `SenderModalKind::Edit/Transfer`에서도 `settings_view.rs:2333–2378`의 `project_legacy_sender`를 호출해 **초안 단계부터 구 필드로 역투영**한다.
2. **변경 감지:** `settings_view.rs:763–799` `EDIT_KEYS`에 `senderName/senderAddress/senderPostcode/senderPhone/senderMobile/senderOfficialAddress`가 일반 편집 대상으로 남음. `diff`는 최초 구 송하인 연결/보정 시 구 필드와 `senderProfiles`를 한 CAS 묶음으로 구성.
3. **UI 저장:** `settings_view.rs:1018–1042` `save_keys` → `gateway.patch_settings(changes,expected)`; `gateway.rs:729–730` → `settings_store::patch`. `settings_view.rs:935–982`는 성공한 결과의 `settings`를 `source`와 `draft`에 재반영; 실패 시 에러 유지.
4. **저장 전 검증/주소 증빙:** `settings_store.rs:298–341` `verify_sender_changes`는 기존 주소/우편번호/공식 주소 증빙을 확인하며 일부 구 필드도 `project_legacy_sender`로 다시 투영. `settings_store.rs:345–368` `patch`에서 호출 후 운영/격리 경로 분기.
5. **격리 미리보기 저장:** `settings_store.rs:162–260` `patch_local`은 격리 `egui_settings` 트랜잭션에서 필드 CAS → `preserve_legacy_sender_import` → `reconcile_sender_address_metadata` → `complete_edited_legacy_sender` → `project_legacy_sender` → `validate_business_directory` → revision 조건 UPDATE/COMMIT. **격리 설정 DB**이며 운영 SQLite와 동일한 권위 저장소는 아님.
6. **운영 저장:** `settings_store.rs:265–296` `patch_business` → `bando_data_access::patch_settings_v2_with_working_refs` → `settings_commands.rs:1041–1064` `update_v2_entity_if_changed` 트랜잭션 → `apply_settings_changes_with_working_refs:948–1037`. 권위 CAS는 `settings_commands.rs:960–977`에서 변경 키별 `expected`와 실제 값 비교. 이후 `settings_commands.rs:989–1009`에서 `preserve_legacy_sender_import`, `reconcile_sender_address_metadata`, `complete_edited_legacy_sender`, `project_legacy_sender`를 **운영 스냅샷에 실행**.
7. **구 설정 역투영 구현:** `src-tauri/src/business_core/rules/sender_profile.rs:141–155`의 `project_legacy_sender`는 `legacyDefault=true` 송하인 하나를 골라 `senderName/senderAddress/senderPostcode/senderPhone/senderMobile/senderOfficialAddress`에 기록. `sender_profile.rs:126–138`의 `preserve_legacy_sender_import`는 첫 연결 시 원본 신원/주소 증빙 검증. **첫 이관의 보호와 일반 저장의 반복 역투영은 분리해야 한다.**

### R-01-B — 현행 업무 검증·회사 거래처·송하인 출력

- `src-tauri/src/business_core/rules/validation.rs:586–600` `company_sender_missing`은 **구** `settings.senderAddress/senderPhone/senderMobile`을 읽고 '반도스탠드 주소/연락처' 메시지를 구성. 이 함수의 실제 신규 주문 호출 여부는 별도 확인 필요.
- `reconciliation.rs:122–139` `company_client`는 `legacy_company_sender_name`과 구 주소·연락처·우편번호로 회사 거래처를 생성. `directory_company_party`는 `company_client`를 생성한 뒤 현재 `businessProfiles`의 `name/address/phone/mobile/postcode`로 덮어쓴다. **현행 사업자 경로가 정상 선택되면 최종 필드가 현행 값일 수 있으므로 구 필드의 결과 영향은 조건부**.
- `reconciliation.rs:356–385` `resolve_sender`는 `current_draft_sender`를 우선하고, `DEALER/RETAIL`에서 `directory_company_sender`가 없으면 `company_client`로 fallback. `reconciliation.rs:389–452` 확정 송하인/배송 송하인 스냅샷을 우선하고, `sender_for_export`는 **현행 주문에서 가변 구 기본 송하인 차용을 금지**한다. 따라서 현행 신규 주문의 전체 출력이 구 필드에 의존한다고 일반화하지 않는다.
- `validation.rs:648–655,706–724` `snapshot_sender`는 `sender_for_confirmation`을 사용하고, 소매 주문 `clientSnapshot`은 `directory_company_party` 우선·과거 직접발송 조건부 `company_client` fallback. 기존 확정 `senderSnapshot`, `senderSnapshotsByRecipient`, `clientSnapshot`의 의미와 불변성을 보호한다.

### R-01-C — 정확한 수정 대상 및 보존 계약 (구현 전 설계)

| 구분 | 수정 지점 | 현행 대체/안전 조건 |
|---|---|---|
| **현행 화면** | `settings_view.rs:763–799,2069–2110,2326–2378` | 일반 송하인 목록은 `senderProfiles`만 표시/편집. 구 필드 가상 행과 `LegacyEdit`는 **일회성 이관 검토 UI로만 격리**하거나 성공 후 제거. 일반 수정에서 구 필드 CAS·`project_legacy_sender` 호출 금지 |
| **화면 저장 전 검증** | `settings_store.rs:298–341` | `senderProfiles`의 `address/detailAddress/postcode/officialAddress`로 검증. 현재의 주소 증빙 유효성·변경 시 우편번호/증빙 초기화·기존 동시 수정 충돌 감지 유지. 구 필드로 역투영하는 분기는 일반 저장에서 제거 |
| **격리 저장** | `settings_store.rs:162–260` | 일반 `patch_local`은 현행 프로필만 검증/저장. 원본 기반 첫 이관 검증은 별도 명시적·멱등 처리; revision CAS, rollback, 격리 DB 분리 유지 |
| **권위 저장** | `settings_commands.rs:948–1064` | `patch_settings_v2_with_working_refs`의 필드 CAS/SQLite 원자성·기존 사용중 참조 보호는 유지. `senderProfiles` 수정에서 구 필드 쓰기 금지. 첫 이관은 별도 단발 경로, 일반 설정 변경 중 자동 재실행 금지 |
| **공유 송하인 규칙** | `sender_profile.rs:126–155,177–213` | `prepare_legacy_sender_import`·`preserve_legacy_sender_import`의 **원본 신원/공식 주소 증빙 보호**는 이관 한정 보존; `project_legacy_sender`의 일반 운영 역투영 호출 제거. 기존 데이터의 주소/상세주소 분리와 이름 보존 검증 |
| **업무 검증/거래처** | `validation.rs:586–600,648–655,706–724`; `reconciliation.rs:122–139,356–385,389–452` | 신규 주문은 선택된 `salesChannelId` → `businessProfiles/senderProfiles`의 현재 ID·스냅샷으로 검증·회사 거래처/송하인 결정. 구 회사 필드는 **과거 주문의 읽기 전용 보완에만 제한**. 현행 주문이 구 fallback을 타면 명시적 등록/설정 오류로 판정하되 과거 주문은 보존 |
| **테스트 계약** | `workflow_sqlite_integration_tests.rs:530–638`, `sender_profile.rs:220–299`, `reconciliation.rs:1117–1185` | 일반 저장 시 구 `senderPhone` 동기화 기대는 현행 단독 저장 기대값으로 전환. 최초 이관/주소 증빙/CAS/멱등성, 기존 확정 주문·결산·Excel 출력 불변 검사는 삭제하지 않음 |

### R-01-D — 최소 회귀 시나리오 (미실행)

1. 신규 설치: 구 송하인 필드가 비어 있어도 현행 `senderProfiles`만 등록하면 일반 저장/재실행/접수 검증 성공.
2. 기존 사용자: 구 `senderName`만 입력했거나 주소·전화가 일부 비어 있어도 **입력 원문 보존**, 완전하지 않다는 이유로 자동 삭제/기본 이름 대체/수동 재입력 강요 금지. 현행 필드에 복사할 수 있는 정보만 안전하게 이전하고 부족한 필드는 운영 단계에서 명시적으로 확인.
3. 기존 구 주소·전화·우편번호·공식 주소 증빙: 동일 송하인 식별/중복 방지, 공식 주소 증빙 유효성 유지, 상세주소 분리, 재실행 시 추가 생성 없음.
4. 이관 이후 현행 송하인 이름/주소/전화 변경: 현행 프로필만 바뀌고 구 필드 값은 변하지 않으며, 새 접수/송하인 스냅샷은 현행 값 사용.
5. 다중 송하인·사업자·판매경로·출고지: 선택한 `senderId/businessId/salesChannelId`에 따라 서로 다른 송하인 검증·출력, 임의의 구 기본 송하인으로 대체 금지.
6. 동시 설정 수정: `expected` 필드 CAS 및 SQLite revision/트랜잭션 충돌 처리 유지. 실패 시 구/현행 필드 모두 부분 갱신 없음.
7. 확정 주문/결산/회신/백업: 고정 `senderSnapshot`·배송별 스냅샷·원장·기존 Excel/공장 회신은 수정 없이 읽고 재현. 현행 신규 주문은 구 기본 송하인 차용 금지.

**R-01 판정:** 두 일반 저장 경로의 구 필드 역투영은 **소스상 확정된 운영 의존성**. 신규 주문의 모든 간접 호출자와 실제 실행 재현은 미완료. 원인 R-01을 단일 수정 단위로 유지하되 이관 안전성·주소 증빙·CAS·과거 원장은 보호. 운영 소스·DB 수정 0건, 테스트 실행 0건.

## 2단계 3차 — R-02 판매경로 시작·접수 버튼·분석·B2B 판정 추적 (기준 `e22ed40`)

**조회 범위:** 최신 `main`의 `egui-app/src/main.rs`, `business_state.rs`, `reception_service.rs`, `reception_jobs.rs`, `crates/bando-data-access/src/settings_commands.rs`, `src-tauri/src/business_core/rules/sales_channel_policy.rs`, `sales_channel_decision.rs`를 직접 조회. LD-02/03/04/06/13/30/34/36의 R-02 호출 경로 확인. 실행 테스트·운영 DB 접근·코드 변경 없음.

### R-02-A — 부팅 시 구 경로 이관과 보존

1. `egui-app/src/main.rs:12123–12138` 운영 DB 바인딩/쓰기 권한 확인 후 `business_state::migrate_bound_legacy_sales_routes` 호출. `business_state.rs:950–964`는 `bando_data_access::migrate_legacy_sales_routes`로 위임.
2. `settings_commands.rs:793–851`는 `legacySalesRoutesMigrated`, 송하인/출고지 보정 필요성, 백업 원본 증빙, 기존 상품 연결을 판단하고 변경 시 **백업 후 권위 revision CAS**로 이전. 실패 시 `main.rs`는 경고를 띄우고 구 접수 버튼을 유지한다. 과거 원본 보호는 LC 유지 대상.
3. `settings_commands.rs:360–495`는 실제 사용 흔적을 검사하고 `LEGACY_GROUPS` 사업자별 `AGENCY/DEALER` 및 직접발송 구 슬롯을 생성할 수 있다. 새 행은 `active:false`, `showInReception:true`이며, 송하인·사업자 근거가 부족하면 완성된 v2 정책 없이 남을 수 있다. **이관 행이 존재한다는 사실은 사용 가능한 활성 판매경로의 증거가 아니다.**
4. `settings_commands.rs:360–385`에서 이관 완료 플래그가 이미 있어도 `legacy_sender_registry_upgrade` 또는 pending 구 경로가 있으면 보정이 다시 실행될 수 있다. 따라서 현행 일반 시작 경로에서 구 이관을 반복 확인하는 구조와 **실제 1회 완료 계약**을 분리해야 한다.

### R-02-B — 접수 버튼 생성에서 구 슬롯 의존

- `egui-app/src/main.rs:216–279` `intake_routes`는 현행 `salesChannels` 중 활성·v2 정책·`compatible_legacy_intake_route`·명시적 `MANUAL` 판정 조건을 만족한 행을 `IntakeRoute{directory:Some((businessId,salesChannelId))}`로 생성.
- `sales_channel_policy.rs:416–462`의 `legacy_intake_route` 및 `compatible_legacy_intake_route`는 `legacyIntakeRoute` 슬롯, `B2B/B2C`, 송하인 정책, **택배+퀵의 특정 조합**을 확인. 대리점 납품은 직접 인계가 추가된 3개 조합도 허용. 현행 판매경로가 유효하더라도 구 슬롯/인도 조합이 맞지 않으면 고정 버튼 대체 자격을 잃는다.
- `main.rs:243–279`는 `legacySalesRoutesMigrated`와 `legacyCatalogKey` 등을 확인하고, 구 슬롯이 유효하게 대체되지 않았거나 사업자별로 일부 누락되면 `대리발송`, `대리점 납품`, `직접발송` 고정 버튼을 `directory:None`으로 추가한다. 이름 충돌 시 `(기존)`을 붙인다. **현행 등록 경로와 구 버튼이 공존하는 실제 UI 생성 경로가 확인됨.**
- `main.rs:13923–14076` 테스트는 `대리발송 (기존)`, `대리점 납품 (기존)` 공존 및 `directory:None`을 기대한다. 현행 경로가 일반 등록됐더라도 `legacyIntakeRoute`가 없으면 구 버튼이 유지되는 시나리오가 명시됨.
- `main.rs:7998–8018` 화면은 `intake_routes` 반환 버튼을 그대로 표시하며 클릭 시 `start_intake_route`로 전달. **구버전 버튼이 단지 표시만 남은 비활성 UI가 아니라 실행 가능한 진입점**임을 확인.

### R-02-C — 버튼 선택 → 작업 중 접수 → 발주서 분석

1. `main.rs:5002–5045` `start_intake_route`는 버튼을 재검증하고 작업 중 접수를 만든 뒤 `route.directory`가 `Some`이면 `business_id/sales_channel_id`를 함께 저장한다. **`None`인 구 고정 버튼이면 두 ID를 모두 `None`으로 설정**하여 이전 접수의 선택 ID도 물려받지 않는다.
2. `main.rs:5105–5170` `source_analysis_key`에는 두 ID가 포함되어 재분석 작업 식별에 사용되지만, `start_source_analysis` → `reception_service::analyze_raw_with_sender_review`의 인자에는 ID 자체가 직접 전달되지 않는다. 분석기는 `order_type`, 거래처 선택, `explicit_sales_selection` 등으로 인식 작업을 수행한다.
3. `reception_service.rs:232–310`은 `gateway.load_reception_catalog` 후 `analyze_reception_order`에 `raw/state/client`를 전달한다. **이 호출 자체는 `salesChannelId` 명시 전달이 없다.** 이후 작업 중 접수·주문 생성 경계에서 `attach_directory`가 명시적 선택을 전달하는지와 정확한 오류 메시지 발생 지점은 추가 조회 필요.
4. `main.rs:7185–7211` 사용자가 판매경로를 명시적으로 변경하면 `apply_reception_directory_choice`가 `business_id/sales_channel_id`를 갱신하고 저장·가격 재확인을 예약한다.
5. `sales_channel_decision.rs:138–169`의 `reception_sales_channel_decision`은 명시된 현재 v2 `salesChannelId`가 있으면 해당 행의 활성 상태, 사업자 ID, 플랫폼 식별, 정책 유효성을 확인하고 `MANUAL` 또는 `INVALID_SELECTION`을 반환한다. **명시된 유효한 현행 경로는 구 상품 연결 fallback을 사용하지 않는다.**
6. 같은 파일 `sales_channel_decision.rs:171–273`에서 **명시된 현재 v2 경로가 없으면** 구 플랫폼·상품 `salesChannelIds` 연결을 사용하는 자동/모호/미등록 판정 경로로 들어간다. 따라서 구 고정 버튼의 `directory:None`은 신규 B2B 접수에서 `NO_CHANNEL`/`UNREGISTERED`/`INCOMPLETE` 등으로 이어질 수 있는 **구조적 원인 후보**. 사용자가 본 'B2B판매 경로 등록 필요' 문구의 정확한 호출 지점·동적 재현은 미확정.

### R-02-D — 업무 유형 및 상품 인도 방식 구분

| 구분 | 확인된 코드상 정책 | 수정 시 요구 |
|---|---|---|
| 대리발송 (`AGENCY`) | 구 슬롯 대체 조건: B2B + `RECOGNIZED_CLIENT` + 택배/퀵 호환 조합 | 현행 등록 경로의 `businessId/salesChannelId`를 버튼에 직접 결합. 송하인 인식 정책과 판매경로 선택은 독립 검증 |
| 대리점 납품 (`DEALER`) | 구 슬롯 대체 조건: B2B + `REGISTERED_SENDER` + 택배/퀵 또는 직접 인계 포함 조합 | 현재 정책이 유효하면 구 슬롯/특정 조합 불일치만으로 `(기존)` 버튼 생성 금지 |
| 직접발송 (`DIRECT_SHIPMENT_V1`) | 구 슬롯 대체 조건: B2C + `REGISTERED_SENDER` + 택배/퀵 호환 조합 | 현재 판매경로에 직접 연결. 구 직접발송 ID는 과거 접수 복원 전용 |
| 퀵 배송 | `sales_channel_policy.rs:215–283`의 `PARCEL_QUICK`은 구 표현이며 현행 v2는 `fulfillmentMethods` 배열의 `PARCEL`, `QUICK` 지원 | **퀵은 별도 판매경로/구 버튼으로 고정하지 않고 인도 방식으로 선택**. 택배·퀵·직접 인계는 현재 정책과 출고지 지원 범위에서 검증 |

### R-02-E — 수정 지점·보존·검증 계약 (설계만, 미구현)

1. **`main.rs:216–279`:** 현행 버튼 목록을 `active && showInReception && valid v2 policy && valid businessId` 기반으로 생성하고 선택 ID를 필수화. 구 `legacyIntakeRoute`, `legacyCatalogKey`, `legacySalesRoutesMigrated`는 **정상 UI 버튼 구성에서 제거**. 구 고정 버튼·`(기존)` 경로는 과거 기록 조회 외 운영 진입 금지. 표시 이름 충돌은 등록 경로 ID로 구분.
2. **`main.rs:5002–5045`:** 신규 접수에서 `directory:None`을 허용하는 구 경로를 제거하고 선택한 `businessId/salesChannelId`를 원자적으로 접수에 연결. 현재 버튼에서 ID를 잃으면 묵시적 구 경로로 진행하지 말고 명시적 현행 경로 오류를 반환.
3. **`main.rs:5105–5170`, `reception_service.rs:232–310`:** 분석 직전/이후 `salesChannelId`가 유지되는지, 인식과 주문 확정 경계에서 `attach_directory`가 적용되는지 후속 추적. 분석기 입력에 무조건 ID를 추가하기 전에 인식 책임과 판매경로 확정 책임을 구분.
4. **`settings_commands.rs:360–495,793–851`:** 구 사용자가 입력한 사업자/판매경로/송하인 설정을 **한 번만** 현행 레지스트리로 이관. 이미 완성된 현행 값 우선, 중복 생성·구 ID 재생성 금지. 미완성/충돌 근거는 보존하되 구 접수 버튼을 다시 활성화하지 않음. 원본 백업·revision CAS·과거 주문 참조·실패 시 롤백 보존.
5. **`sales_channel_policy.rs:416–462`:** 구 슬롯/구 복합 인도 방식 판정은 과거 이관·읽기 전용 호환으로만 제한. 현행 B2B/B2C 정책과 인도 방식은 현재 v2 규칙으로 검증.
6. **`sales_channel_decision.rs:138–273`:** 신규 접수는 명시적 현행 `salesChannelId` 기준으로 판정. 과거 주문의 고정 `confirmationSnapshot`, 기존 상품·주문·결산·회신·백업 읽기 호환 및 테스트 보존.
7. **최소 회귀 시나리오(미실행):** 신규 설치에는 구 버튼 0개; 대리발송/대리점 납품/직접발송의 각 버튼은 실제 현재 ID 보유; 택배·퀵 및 납품 직접 인계가 정책대로 선택; 일반 등록 경로가 구 슬롯 없이 표시; 구 경로와 이름이 같아도 `(기존)` 중복 없음; 버튼 클릭→발주서 분석→가격→확정에서 ID 일치; 미등록 경로는 접수 시작 전 차단; 구 DB 이관은 단발·멱등·백업 보존; 확정 주문/Excel/결산의 고정 식별자 불변.

**R-02 판정:** **운영 구 고정 버튼의 `directory:None` → 작업 중 접수의 판매경로 ID 없음**은 호출 관계로 확인된 구조적 결함. 이 상태가 실제 'B2B판매 경로 등록 필요' 메시지의 유일한 원인인지는 아직 미확정. 현행 등록 경로를 구 슬롯 호환 조건으로 대체하는 설계 자체가 정상 운영 의존성. 구 이관의 안전장치는 보존. 운영 소스·DB 수정 0건, 동적 테스트 0건.

## 2단계 4차 — R-03 가격·OCR 단가·legacyIds 호출/데이터 흐름 (기준 `6f1e8d5`)

**조회:** `egui-app/src/pricing_basis.rs`, `main.rs`, `gateway.rs`, `src-tauri/src/business_core/recognition/mod.rs`, `rules/pricing.rs`, `rules/mod.rs`, `rules/manual_classification.rs`, `crates/bando-data-access/src/product_commands.rs` 원본 직접 조회. R-03은 기존 LD-20/27 및 관련 가격 근거 중복 후보를 하나의 **현행 특수단가의 구 ID 조회 제거 + 인식/견적/캐시 동기화** 작업군으로 통합한다. 실행 검증은 미실시.

### R-03-A — 호출 관계와 구 ID의 가격 개입 조건

| 경로 | 근거 | 확인된 조건·영향 |
|---|---|---|
| OCR 품목 선택 | `recognition/mod.rs:5390–5427,6823,8917` | `apply_registered_item`이 상품/단일 판매 변형을 찾으면 `legacy_recognition_price`로 `item.unitPrice`를 기록. 기본 사업자 추천/일반 인식 선택 모두 호출 가능 |
| OCR 구 단가 함수 | `recognition/mod.rs:5369–5388` | 거래처 `id` 존재 및 `tier=special`일 때 `client.overrides[current variantId]` 우선, 없으면 `variant.legacyIds[]`에 대응하는 override, 없으면 `variant.wholesale`. 그 외 등급은 변형의 해당 가격 필드. 0은 `null` |
| 현행 단가 함수 | `rules/pricing.rs:47–78` | `resolve_unit_price` 역시 `tier=special`일 때 **현행 variant ID → 구 legacyIds override → wholesale**. `rules/mod.rs:336–352`의 `resolve_unit_price(s)` 업무 연산으로도 직접 노출 |
| 현행 견적·재가격 | `rules/pricing.rs:299–319,160–241` | `calculate_reception_quote` → `workflow::resolve_reception_sales_channel` → `reception_quote_resolved` → `reprice_order(explicitEdit=true)` → `finish_reception_quote`. `CLIENT_TIER` 또는 현행 정책 부재 시 `resolve_unit_price` 사용. `RETAIL_PRICE`/등록가격단계는 별도 가격 경로 사용 |
| 견적 캐시 | `rules/pricing.rs:438–462` | 현행 v2 `salesChannelId`가 선택된 경우 수취인별 캐시 최적화 대신 전체 `reception_quote`를 실행. 가격 단일 엔진 경로 보호 |
| UI 가격 기준 | `egui-app/src/pricing_basis.rs:55–134,178–203`; `main.rs:1890–1940` | `pricing_basis::snapshot`은 `special`이고 해당 변형에 자동가격 품목이 있으면 `legacyIds`와 구 ID별 override를 캐시 변경 감지 입력에 포함. 화면은 저장된 `pricingBasis`와 재계산 스냅샷 비교로 미리보기 재견적 여부 판단 |

**확정된 운영 의존성:** 현행 `special` 거래처의 현행 `variantId` override가 없고 `legacyIds`에 해당하는 override가 있으면 **구 상품 ID 가격이 신규 주문 단가를 결정할 수 있다**. 인식 단계와 현행 Rust 견적 엔진에 **각각 별도의 구 ID 가격 함수**가 존재하며, UI 캐시도 구 ID에 의존한다. 이는 단순 과거 주문 읽기 호환이 아니다.

**주의:** OCR이 기록한 `unitPrice`는 인식 결과의 임시 값이며 최종 확정 가격과 동일하다고 단정할 수 없다. 현행 견적은 미확정 주문을 다시 가격 계산한다. 실제 오류 금액 재현 및 UI 모든 호출자의 실시간 상태는 미검증.

### R-03-B — 정확한 수정 지점 (운영 코드 미수정)

1. **`rules/pricing.rs:47–78`:** 현행 `resolve_unit_price`에서 `legacyIds` override 검색을 제거하고 현행 변형 ID 기반 특수단가/명시적 가격 단계만 사용. 이미 현행 ID로 이전된 override를 우선하며 구 ID를 가격 조회 fallback으로 사용하지 않는다.
2. **`recognition/mod.rs:5369–5427`:** `legacy_recognition_price`의 독립 가격 계산과 `legacyIds` 참조를 제거. 인식 엔진은 상품·변형 식별 및 원문 근거를 담당하고, 가격은 **동일 Rust 현행 가격 정책/견적 경계**에서 계산하도록 책임 분리. 단순히 `unitPrice=null`로 고정하는 방식은 기존 UI/수동검토 영향 확인 없이 채택하지 않음.
3. **`egui-app/src/pricing_basis.rs:105–134`:** 특수단가의 구 `legacyIds`·구 override 캐시 키 제거. 현행 `variantId`, 현행 override, 가격 단계, 정책·상품 가격 변화만 무효화 기준으로 사용. 캐시 schema 버전과 기존 미리보기의 안전한 재견적 경로 확인.
4. **`rules/pricing.rs:160–241,299–319,438–462`:** `CLIENT_TIER`, `RETAIL_PRICE`, `REGISTERED_TIER`, 수동단가의 우선순위 유지. 현재 v2는 전체 authoritative quote를 실행하는 계약 보존. 잘못된 선택 판매경로가 구 기본 가격으로 자동 보완되지 않도록 유지.
5. **일회성 이관 경계:** 구 거래처 `overrides[legacyId]`를 현행 변형 ID로 옮기는 작업은 이관 시점에만 수행하고 현행 override가 이미 있으면 덮어쓰지 않음. 중복·충돌·변형 매핑 불명확 시 원본 보존 및 명시적 확인. 구 상품 ID는 과거 원장/증빙 조회 전용으로 제한.
6. **보존 대상:** 확정 주문 `unitPrice`, `manualUnitPrice`, `clientSnapshot`, `confirmationSnapshot`, `pricesLocked`, 과거 상품·거래처 단가 증빙, 결산/회신/Excel 및 백업의 기존 금액을 재가격하지 않음. `rules/pricing.rs:160–165`의 확정/가격 잠금 조기 반환, `rules/pricing.rs:127–140`의 동결 금액 처리 유지.

### R-03-C — 최소 회귀 시나리오 (모두 미실행)

1. `special` 거래처: 현행 ID override만 존재하면 그 금액 사용; 현행/구 ID가 모두 있으면 현행 ID 우선; **구 ID에만 override가 있으면 신규 주문에서 구 값을 조회하지 않음**(이관 완료 후 현행 ID 값만 사용).
2. 최초 이관: 구 override를 현행 변형 ID에 한 번 복사하고 원본·현재 사용자 수정값 보존. 재실행 멱등, 다중 구 ID가 하나의 변형에 충돌하는 경우 무단 가격 선택 금지.
3. 인식 단계: OCR/발주서 분석에서 상품·변형 매칭과 가격 정책을 분리. 인식 가격/현행 견적이 서로 다른 출처의 구 override를 선택하지 않음.
4. 현행 판매경로별 `CLIENT_TIER`, `RETAIL_PRICE`, `REGISTERED_TIER`, 수동단가 0, 누락된 상품/변형 및 가격 단계 비활성 상태를 각각 검증.
5. UI 캐시: 구 `legacyIds` 값만 바뀌어도 현행 가격 스냅샷은 변하지 않음. 현행 단가/override/판매경로/거래처 등급 변경 시 견적 무효화. 구 캐시 스키마를 가진 미확정 접수는 안전하게 재견적.
6. 다중 배송·택배/퀵·직접 인계·운임·부가세: 단가 변경이 수취인별 소계/총액에 반영되되 운임·부가세 규칙은 변경하지 않음.
7. 확정 주문/결산/회신/Excel: `confirmedAt` 또는 `pricesLocked`가 있는 주문은 가격 재계산 금지. 원장/스냅샷과 이전 수출 금액 불변. 백업·CAS·실패 시 롤백 검증 유지.
8. 기존 `rules/pricing.rs:920–960`의 v2 가격/수동단가/잠금 테스트 및 `ReceptionEditQuoteCache` 대 전체 견적 동치성 검사는 삭제·완화하지 않고 추가 테스트로 강화.

**R-03 판정:** `legacyIds`가 신규 단가에 영향을 주는 실제 소스 호출 경로 **확인**. OCR 독립 가격 계산, 현행 Rust 가격 엔진, UI 캐시의 3곳을 단일 수정 단위로 관리해야 함. **과거 확정 가격 보존은 별도 안전 경계**. 운영 소스 수정 0건, DB 변경 0건, 테스트 실행 0건.

## 2단계 5차 — R-04 구 운임 기준과 현행 운임 계산 (기준 `00dae11`)

**조회 범위:** rules/amount_freight.rs, direct_shipment_policy.rs, direct_shipment_enabled.rs, shipping.rs, sales_channel_decision.rs, crates/bando-data-access/src/settings_commands.rs. LD-23/32 및 관련 LD-02/30 통합. 정적 호출 확인이며 운영 재현 미실시.

### R-04-A — 실제 호출 및 조건

- rules/pricing.rs:362 부근 finish_reception_quote → shipping::reception_recommend_for_client (shipping.rs:682) → reception_recommend (706) → recommend (394). current_order_terms(state,order,Null)로 정책 결정.
- sales_channel_decision.rs:15–65: 선택 ID와 v2 행이 존재하면 현행 정책 검증, 잘못된 명시 선택은 오류. 해당 v2 행이 없으면 None. 확정 주문은 confirmationSnapshot/salesChannelTerms 우선, 현행 행인데 스냅샷이 없으면 오류.
- shipping.rs:397–403: shipping 원장이 없고 current=None이면 initial_shipping() 사용. 현행 정책이면 빈 원장으로 처리하여 구 악기 운임을 상속하지 않는다. 별도의 구 배송그룹 fallback 후보.
- shipping.rs:407–420: REGISTERED_TARIFF 및 실제 PARCEL 수취인 존재 시 tariffId로 등록 운임 조회. 신규는 selectable_amount_tariff, 확정/잠금은 registered_amount_tariff. 누락/비활성 신규 정책/버전 누락은 오류. 등록 운임의 ID가 legacy-direct-amount여도 **명시적으로 선택된 현행 등록 데이터 조회 자체는 구 상수 fallback과 다르다**.
- shipping.rs:624–637: 등록 금액 운임이 있으면 apply_recipient_amount_freight(Some(tariff),Some(methods)) 및 amountTariff:id/version 기록. 그렇지 않고 current=None && direct_shipment_policy::enabled(order)이면 apply_base_freight.
- direct_shipment_enabled.rs:4–7: enabled는 orderType=RETAIL && directShipmentVersion=1. confirmedAt 여부를 검사하지 않는다.
- direct_shipment_policy.rs:27–75: apply_base_freight → apply_recipient_amount_freight(None,None) → automatic_fee → LEGACY_DIRECT_TARIFF. 수취인별 품목 소계 산출 가능, quickDelivery=false, 배송 bundle 존재, 모든 해당 출고지가 STORE/FACTORY인 경우 자동 적용. 80,000원 미만 3,000원, 이상 0원. 소계 불명은 null. 수취인당 1회 배분하고 도서산간 배수 적용. source=DIRECT_RETAIL. 등록 원장의 수정된 금액과 무관한 상수 사용.
- **판정:** 현행 정책 미연결 신규 RETAIL 접수가 위 조건을 만족하면 구 상수 운임이 적용되는 호출 관계 확인. R-02 구 버튼의 ID 누락과 구조적으로 연결되나 실제 UI 재현은 미실시. 유효 v2 정책이 있으면 이 fallback은 차단됨.

### R-04-B — 인도 및 청구 경계

| 방식 | 현행 동작 |
|---|---|
| PARCEL + DELIVERY_GROUP | shipping.rs:440–445 그룹 운임, 등록 상품/출고지/유효 그룹 검증 |
| PARCEL + REGISTERED_TARIFF | 수취인 소계 기준 명시 등록 운임, 선택 ID 및 버전 기록 |
| QUICK | 그룹/금액 운임 제외, 직접 운임 확인; 수동 금액 적용 |
| DIRECT_HANDOVER (및 기존 PICKUP 호환) | 기본 고객 운임 0, 명시 수동 청구 허용 |
| 혼합 인도 | 실제 수취인 인도 방식별 판정; 비택배에 금액 운임 적용 금지 |

shipping.rs:709–738: 수동 운임 우선, 비택배는 manual_freight, 택배는 applied_manual_freight. 659–703: 청구와 원가/추천 분리, 착불 020/거래처 면제 및 퀵 예외. 기존 도서산간 배수 1회 적용 보존. legacy_direct_payment에 따른 DIRECT_EXEMPT 표시는 별도 구 정책 의존 후보.

### R-04-C — 이관 및 수정 지점 (미구현)

1. shipping.rs:394–420,624–637: 신규 접수에 유효한 현행 정책을 필수화하고 구 직접발송 상수 fallback 및 원장 부재 시 initial_shipping 자동 상속 차단. R-02와 함께 수정. 과거 기록 읽기와 신규 견적 구분.
2. direct_shipment_policy.rs:27–75: 신규 자동 운임은 명시 등록 AmountTariff만 사용. 공통 수취인 배분/도서산간 계산 유지. 상수는 필요한 일회성 이관 근거로만 격리.
3. settings_commands.rs:186–255: 미사용 pending 구 직접발송 행이 있고 ID/동일 이름 운임이 없을 때 save_amount_tariff를 ID 없이 호출하여 기본 운임 등록. pending_legacy_candidate는 등록 운임이 상수와 정확히 같아야 자동 완성 가능. 이미 수정한 정상 현행 운임을 구 상수와 비교해 미완성으로 남기는 조건을 재검토. 일회성 이관에서 실제 기존 설정과 명시적 등록 정책 연결, 현행 수정값 우선, 중복 생성 금지.
4. shipping.rs:793–801 및 amount_freight.rs:205–215: ID 없는 save_amount_tariff는 구 전용 저장 경로. 일반 현행 저장은 명시 tariffId 필수; 이관 전용 호출과 분리. 실제 UI 호출자 전수 확인 후 변경.
5. amount_freight.rs:101–118,163–195: legacy-direct-amount ID 자체에 의한 영구 사용중/삭제·비활성 금지와 실제 참조/이력 보호를 구분. 구 ID 특례 제거 여부는 실제 참조와 이관 완료 확인 후 결정. 이력 삭제 허용으로 변경하지 않음.
6. 보존: 등록 운임 ID/current/history/version, 확정 판매경로 스냅샷, 이미 승인된 배송 운임/청구/결산/회신/Excel, 백업/CAS. shipping.rs:1602–1625 테스트가 보여주듯 최초 운임 승인 전에는 동결된 선택 tariffId의 현재 버전을 사용하며 이미 승인된 금액은 별도 배송 승인 기록 소유. 주문 확정만으로 모든 운임 금액이 동결된다고 가정하지 않음.

### R-04-D — 회귀 시나리오 (미실행)

- 구 DB 이관 1회 및 재실행 멱등, 기존 등록 운임 수정값 보존, 이름/ID 충돌 시 임의 중복 금지.
- 신규 RETAIL/directShipmentVersion=1인데 현행 정책 없음: 3,000원/무료 자동 계산 금지. 원장 누락 시 구 그룹 운임 상속 금지.
- 현행 등록 운임 4,200원/100,000원 기준 예시에서 99,999원/100,000원/100,001원 경계 확인. 구 80,000원 상수 변경과 무관.
- 명시 등록 legacy-direct-amount 행은 정상 현행 정책으로 사용 가능; 누락/비활성/버전 오류는 신규 견적 차단.
- 택배·퀵·직접 인계 혼합, 복수 출고지 수취인당 1회 금액 운임, 수동 운임 0, 착불/면제, 도서산간 배수 1회 검증.
- 최초 승인 전 동결 tariffId의 현재 버전 사용, 다른 판매경로 운임으로 바뀌지 않음. 승인 후 원장 금액/버전/결산 불변. 기존 frozen_channel_freight_tests 유지 및 강화.
- 구 운임 등록/수정 UI와 startup 이관의 실제 호출자 및 승인 후 reconciliation 전체 추적은 후속 검증 필요.

**판정:** 구 상수의 신규 접수 개입 조건 소스상 확인. 현행 등록 데이터와 구 상수는 별개. 운영 코드/DB 변경 0건, 테스트 미실행.

## 2단계 6차 — R-05 카탈로그·분류 구 고정 루트 (기준 `bf5292b`)

범위: LD-08/15/16/21/24. 최신 main의 category_assignment, category_manager, product_manager, product_commands, catalog_clients/categories/model_groups, recognition/category_evidence/model/mod, gateway, business_state, reception_service를 직접 조회. 운영 코드 변경 없음.

### R-05-A — 현행 카탈로그의 구 식별자 의존 (확인)

- category_assignment.rs:13–29 business_catalog_key는 businessProfiles 행의 legacyCatalogKey가 BANDOSTAND/BANDOMALL이면 현행 id 대신 반환. product_catalog_key는 catalog 누락 시 DEMO 변형 외에는 BANDOSTAND 반환. 즉 현행 사업자 등록 여부와 별개로 구 키가 카탈로그 식별에 사용됨.
- 같은 파일 31–96 catalog_roots → catalog_categories: 기존 상품/분류가 참조하는 구 루트를 합성하고 사업자별 루트를 같은 키로 덮어씀. registered_catalog_groups도 business_catalog_key를 사용. resolve_catalog_group의 구 이름 fallback은 businessProfiles 필드 자체가 없는 입력에 한정. 신규 빈 DB에 무조건 두 루트를 생성하는 것은 아님.
- egui-app/src/category_manager.rs:166–175 및 product_manager.rs:141은 catalog_categories를 표시/선택에 사용. product_manager.rs:1161 신규 상품 catalog=선택 group. category_assignment.rs:107–123 신규 상품은 등록 그룹 검증, 기존 상품 catalog 변경 금지. 따라서 구 키가 붙은 현행 사업자의 신규 상품도 구 키를 사용할 수 있음.
- product_commands.rs:670–727 change_category/delete_category → catalog_categories(before) → catalog_clients::execute → candidate → 사용 루트 보존. 기존 BANDOSTAND/BANDOMALL 루트의 별도 보존 조건도 존재. category_assignment.rs:130 이후 CategoryGraph는 등록 활성 그룹과 루트 유효성 검증. category_manager.rs:947–954,1129–1133의 상위 분류 확인은 미연결 분류의 진단 UI로, 그 자체를 결함으로 보지 않음.

### R-05-B — 구 변경 명령과 모델군 (판정 구분)

- catalog_clients.rs:307–308 → categories.rs:340–349에서 legacy_add_category/legacy_rename_category 실행 가능. legacy_add(292–309)는 한글 이름/중복 검사 및 validate; legacy_rename(310–333)은 루트 이름 변경 금지 후 상품 category 문자열 치환, 해당 함수 내부에 최종 validate 호출 없음.
- 현행 category_manager.rs:503–550은 change_category/delete_category 요청 생성, 권위 product_commands.rs:670–727도 이 두 명령을 처리. 조사한 egui main/gateway 및 해당 UI에서 구 명령 직접 호출 확인되지 않음. **노출된 별도 변경 명령 후보**이지 신규 UI가 실제 호출한다는 증거는 없음. 전체 외부/공유 dispatcher 호출자 확인 전 삭제 금지.
- model_groups.rs:7–29,110–120 신규 validate_model_group_products는 최소 두 개의 유효 단일 변형 상품 및 명시 대표 상품 ID 요구. diagnostics:55–90은 대표 ID가 없는 그룹을 별도 분기하며 representativeColor가 있으면 대표 ID 누락 자체를 오류로 만들지 않음. 신규와 구 그룹을 생성 시점으로 구분하지 않는 진단 분기. gateway.rs:745 → catalog_query_bridge.rs:45–52 → validate_model_groups 및 product_commands.rs:13–16 공유 진단 경로 확인. 실제 신규 저장이 구 형태를 허용하는지는 추가 확인 필요. 대표 선택 요구 자체는 정상 유효성 검사이며 임의 대표 자동 선택 금지.

### R-05-C — OCR 구 문자열 분류 경계

- reception_service.rs:241 → gateway.rs:700–707 → business_state.rs:1098–1100 ReadScope::ReceptionCatalog → gateway.rs:367–397 management/reception_catalog_projection. categories를 full.get 그대로 전달하므로 배열이면 현행 ID 기반, 누락/null이면 구 모드가 가능. 실제 운영 SQLite reader가 항상 배열을 보장하는지는 미검증.
- recognition/model.rs:961–977 Catalog::with_membership → CategoryEvidence::with_membership → terms/model index. category_evidence.rs:20–53 categories가 배열이 아닐 때만 상품 category 문자열을 >로 분리해 가상 노드 생성. 71–84 product_ids도 동일 조건에서 문자열 사용. 빈 배열은 구 모드가 아님.
- model.rs:573,800,902,1608 및 recognition/mod.rs:954의 is_legacy 분기는 구 어휘/후보 판단에 관여. 따라서 신규 분석 입력의 배열 누락이 구 인식 경로를 열 수 있지만 정상 운영 데이터에서 발생했다는 증거는 없음.
- category_evidence.rs:45–48은 구 루트 ID 존재 시 고정 브랜드명을 추가하며 model.rs:907은 별도의 반도 브랜드 어휘를 사용. 실제 상품 별칭/브랜드 인식은 필요한 도메인 데이터일 수 있으므로 단순 문자열 일괄 제거 금지. 구 조직 ID 의존과 등록 브랜드 어휘를 분리.

### R-05-D — 수정 지점 및 보존 계약 (미구현)

1. category_assignment.rs:13–96,107–140: 현행 사업자 id 기반 카탈로그 식별 및 루트/상품 참조 일원화. 구 키→현행 id 매핑은 일회성 이관에서만 수행. 기존 상품 catalog 변경 금지 규칙은 일반 편집에서 유지하고 이관 전용 원자적 참조 변환만 허용. 기존 상품/변형 ID, 분류 ID, 이름, 부모 연결, 주문 참조 보존. 구 키를 현행 저장 식별자로 계속 사용하는 방식 제거. 충돌/다중 사업자 매핑 불명확 시 원본 보존, 임의 연결 금지.
2. product_commands.rs:670–727 및 category_manager.rs:166,503–550: 현행 루트 합성/검증 및 분류 변경을 단일 경로로 유지. 구 루트 특례는 이관 완료 및 참조 검증 이후 제거 검토. 미분류/미연결 진단, 분류 깊이, 중복, 순환, 타 카탈로그 이동 제한, 기존 CAS 보존.
3. catalog_clients.rs:307–308, categories.rs:292–349: 구 변경 명령의 모든 호출자 확인 후 현행 change_category로 통합. 과거 자료 조회는 변경 명령을 필요로 하지 않음. 현행 검증 우회 경로 금지.
4. model_groups.rs:55–90: 현행 대표 ID 및 유효 멤버 검증을 단일화하고 기존 representativeColor만 있는 그룹은 이관 검토 대상으로 분리. 기존 명확한 대표 매핑만 자동 이전; 불명확한 경우 원본 유지 및 명시 확인. 신규 그룹의 실제 권위 저장 경로 추가 확인.
5. gateway.rs:367–397, category_evidence.rs:20–84, model.rs:573/800/902/1608, recognition/mod.rs:954: 현행 분석 입력의 구조화 categories 계약을 명시적으로 검증. 누락/형식 오류를 구 문자열로 자동 보완하지 않음. 과거 학습 재현/평가용 입력의 구 파서는 명시적 호환 경계로 격리. 기존 학습 digest 및 원문, 과거 주문/결산/상품명 스냅샷 불변.

### R-05-E — 회귀 시나리오 (미실행)

- 신규 빈 DB에 구 루트 자동 생성 없음; 신규 사업자 두 곳의 카탈로그/분류/상품은 각 현행 ID로 독립.
- 기존 두 구 카탈로그의 명확한 사업자 매핑 이관 1회, 재실행 멱등, 현행 사용자 편집 보존. 상품/변형 ID 및 분류 연결 유지, 누락 catalog를 신규 업무에서 BANDOSTAND로 추정 금지.
- 분류 추가/이름 변경/이동/삭제는 현행 명령으로만 처리; 중복/순환/깊이/타 사업자 이동/상품 연결 보호 유지. 구 명령 호출자 전수 확인 후 차단 테스트.
- 대표 상품 ID가 있는 정상 모델군, 대표 누락, 구 대표색만 존재, 중복/비활성/다중 변형 멤버, 다중 그룹 소속 검증. 대표 임의 선택 금지.
- OCR categories 정상 배열/빈 배열/누락/null/잘못된 형식 비교. 신규 입력은 구 문자열 분류 추론 금지; 등록 분류명·브랜드·별칭 기반 매칭 유지. 과거 학습 재현은 명시 호환 경로에서 동일 결과.
- 기존 확정 주문, 결산, 회신, Excel, 학습 digest, 백업/CAS 보존. 운영 SQLite projection 배열 보장 및 전체 dispatcher 호출자 추가 검증.

**판정:** LD-08/24 현행 카탈로그 구 키 의존 소스상 확인. LD-15 구 변경 명령 노출 확인, 실제 운영 호출 미확정. LD-16 진단 분기 확인, 신규 저장 우회 미확정. LD-21 배열 누락 조건의 구 인식 경로 확인, 운영 입력에서 발생 여부 미확정. 운영 코드/DB 변경 0건, 테스트 미실행.

## 2단계 7차 — R-06 접수·주소·원장 이관 경계 (기준 `6ad7219`)

범위 LD-11/22/25/26. main의 실제 함수 본문과 주요 진입점을 조회. 운영 변경 및 실행 검증 없음.

### R-06-A — 미확정 원문 복원 (LD-11)
- main.rs:12167 → gateway.rs:1321–1327 load_working_source → PreviewStore::load_initialized_source. preview_store.rs:830–880은 저장된 drafts를 복원하고, drafts가 비어 있고 기존 raw가 비어 있지 않을 때 legacy-working-source 가상 작업본을 생성. business_id/sales_channel_id/working_version 및 인식 근거는 None. 원본 SQLite 행은 이 시점에 변경하지 않음.
- reception_commands.rs:85–115는 egui- ID 외 legacy-working-source를 권위 미확정 접수 저장에서 명시 허용. raw/direct 입력 검증 및 Immediate 트랜잭션 유지. 260–300은 수동 모델 또는 판매경로 ID 존재 시 현행 견적 실행, 결과 receptionVersion=1 및 미확정 여부 검증, capture_order_directory, 작업 버전/authority revision/hash 기록.
- 판정: 과거 미완성 원문 보존 자체는 필요. 다만 구 고정 ID가 현행 쓰기 경계까지 허용되고 판매경로 없는 작업본이 복원되는 것은 확인. 실제 복원 후 UI의 저장/ID 재발급 전체 호출은 미확정. 원문 없는 신규 접수에 구 ID를 생성하는 증거 없음.

### R-06-B — 주소 확인 (LD-25)
- issues.rs:275–288 address_format_ok는 비어 있지 않은 주소에 대해 allow_legacy && addressStatus=CONFIRMED이면 valid_address를 생략. delivery_requirements는 payload.allowLegacyAddressConfirmation=true일 때 허용하며 명시 승인 ADDRESS도 별도로 인정. 305–325 UI 메시지 projection은 같은 함수를 호출.
- rules/mod.rs:415–417 두 배송 검증 연산 노출. retail_operations.rs:10–12 신규 소매 검증은 allowLegacyAddressConfirmation=false 명시. reception_commands.rs:277 신규 권위 미확정 저장 결과 receptionVersion=1 강제.
- issues.rs:620–645 주문 이슈 생성은 receptionVersion != 1이면 구 주소 확인 허용. 누락/null/다른 버전도 포함하고 이 조건 자체는 확정 여부를 검사하지 않음. 신규 미확정 주문이 버전 누락 상태로 이 함수에 도달하면 형식 불완전 주소가 CONFIRMED만으로 통과할 수 있음. 정상 권위 저장에는 위 버전 보호가 있어 실제 신규 우회는 미확정.
- 판정: 구 확인을 버전 누락으로 추론하는 조건은 신규/과거 경계가 불명확. 명시 사용자 승인, 공식 주소 증빙, 복수 후보, 우편번호 충돌 및 비택배 예외는 별도 현행 규칙으로 보존.

### R-06-C — 결산 읽기 (LD-22)
- rules/history.rs:145–177 list_scoped/list_filtered는 삭제 주문 및 receptionVersion=1인 미확정 주문 제외, confirmedAt 없으면 createdAt 날짜 사용. 따라서 버전 누락 미확정 행은 이 제외 조건만으로 걸러지지 않음.
- output/mod.rs:49–57 prepare_settlement → settlement::prepare/prepare_scoped(state,date,historyRows). settlement.rs:190–255 current_order_terms가 없고 RETAIL이면 구 소매로 분류하여 paymentTerms=소매, outstanding=null, cashEvidenceMissing 제외. confirmedAt 없으면 createdAt 및 legacyDate 경고.
- 결산은 입력 historyRows를 읽고 결과 JSON을 생성하는 경로로 원장 쓰기 없음. 입금 배분과 승인 금액은 배송별 max로 중복 인식 방지, 입금 완료 플래그만으로 현금 수입 추정 금지. 이 규칙 유지.
- 판정: 과거 결산 호환은 보존 대상. 신규 주문의 현행 정책/버전 누락이 동일 구 분류로 들어갈 가능성은 조건부 확인. 실제 historyRows 생산→UI 결산의 모든 호출자 및 운영 데이터 발생 여부 미확정.

### R-06-D — workflow 이관 (LD-26)
- rules/mod.rs:448 migrate_workflow → legacy_migration.rs:25–끝 migrate. 입력 state에 reconciliation 실행 후 모든 배송을 순회. legacy_step(19–23)은 paid/postpaidApproved/QUEUED/EXPORTED→4, notified→3, 그 외 0.
- 48–82 단계 reset, legacyApproval, sender, 수동 운임, confirmedFreightVersion, billingSignature, EXPORTED의 transferred/legacyArchived 변경. 83–120 구 queue에서 배송별 Excel snapshot 생성/추가. 121 이후 이관 이벤트 추가 및 state 반환.
- 함수 자체는 JSON 변환이며 SQLite 직접 쓰기 없음. 전체 배송 순회에 명시 이관 완료 marker나 현행 배송 제외 조건이 보이지 않으므로 반복 적용 시 단계 재설정/queue·이벤트 추가 위험. 동일 이벤트 ID는 오류. 실제 운영 저장/부팅 호출은 조사한 main/gateway/business_state에서 확인되지 않음. 현재 운영 DB가 반복 변경된다는 결론 금지.
- 과거 원장/입금/회신 원본을 보호하는 의도와 실제 이관 결과의 동치성은 구분. 기존 큐 스냅샷을 재사용하지 않고 totals를 계산하는 부분은 이관 전후 금액 검증 필요.

### R-06-E — 수정 지점 및 회귀 계약 (미구현)
1. preview_store.rs:860–880 및 reception_commands.rs:95,260–300: 기존 원문을 현행 작업본 ID로 단발 이전하는 명시 경계 검토. 원문/입력 유형/기존 작업 버전 보존, 근거 없는 판매경로 자동 선택 금지. 신규 작업본은 현행 ID와 판매경로 검증 사용. 기존 참조와 CAS/원자성 확인 후 구 ID 쓰기 특례 제거.
2. issues.rs:275–288,636–637 및 rules/mod.rs:415–417: 신규 주소 검증에서 버전 누락을 구 확인 허용 근거로 사용하지 않음. 과거 읽기 호환은 명시 출처/이관 경계로 분리. 승인 및 공식 주소 검토를 삭제하지 않음.
3. history.rs:145–177 및 settlement.rs:190–255: 신규 미확정/현행 정책 누락 행을 과거 주문으로 분류하지 않도록 현행 출처·확정 상태 검증. 실제 과거 확정일 없는 주문의 작성일, 소매 미수금 미확인, 원장·스냅샷·배분·승인 증빙 보존. 없는 과거 결제 근거를 생성하지 않음.
4. legacy_migration.rs:25–끝 및 rules/mod.rs:448: 전체 호출자/권위 저장 경계 확인 후 일회성 이관으로 격리. 대상 범위, 백업, 완료 marker, CAS, 실패 롤백 및 재실행 멱등 검증. 기존 현행 배송의 단계/승인/큐/이벤트 변경 금지. 이관 완료 후 일반 명령 진입 제거 여부 결정.
5. 회귀(미실행): 구 단일 원문 복원→현행 ID 이전→재시작 중복 없음; 신규 버전 누락/잘못된 버전/CONFIRMED 불완전 주소 차단; 정상 공식 주소 및 명시 승인/직접 인계 유지; 신규 미확정 결산 제외; 과거 확정일 없는 소매 결산 날짜·금액·미수금 표시 유지; 입금과 승인 중복 방지; 구 workflow 단발 이관 전후 금액/큐/원장 비교; 재실행 시 현행 배송/이벤트 불변; CAS 충돌 및 실패 롤백.

**판정:** LD-11 구 작업 ID 쓰기 허용 확인, 실제 신규 생성 미확정. LD-25 버전 누락 주소 fallback 확인, 신규 실행 우회 미확정. LD-22 과거 읽기 호환 보존, 신규 오분류 조건부 후보. LD-26 변환 명령 노출 및 반복 적용 위험 확인, 운영 호출/저장 미확정. 운영 코드·DB 수정 0건, 테스트 미실행.

## 2단계 8차 — R-07 구 편집·레이아웃 잔존 (기준 `105d3d8`)

범위 LD-10. settings_view.rs, settings_layout.rs, layout.rs 실제 본문 확인.

- settings_view.rs:1795–1825 판매경로 목록 클릭 → ChannelModal::from_registry_row(row,current,&draft) → from_row(92–113) → prepare_current_policy_draft(150–160). pending 구 이관 행은 구 템플릿으로 현행 policy 초안을 구성하고, 비활성·잠금 없음·ID 존재·policy 필드 없음인 행도 현행 초안으로 변환. 취소 시 저장 행 불변. 반면 활성 구 행 또는 잠긴 구 행, 기타 비현행 policy 행은 이 자동 초안 조건을 충족하지 않을 수 있음.
- settings_view.rs:1829,1871–1881 → settings_layout.rs:301–316 channel_editor_body_height(current_policy). current=true이면 3개 탭 최대 높이, false이면 구 단일 폼 budget(3). 따라서 LD-10은 테스트 전용 잔존이 아니라 실제 운영 렌더링 분기. 단 실제 운영 DB에 해당 행이 존재하는지는 미검증.
- settings_view.rs:1929–1955 구 폼은 연결 사업자·입금계좌·기본 출고지와 '업무 정책: 기존 방식 유지'를 표시. 현행 가격/부가세/배송 정책 탭과 구분. 2017–2054 현행 policy인 경우에만 validate_channel_policy_refs 호출, 공통 sales_channel_error 및 validate_business_directory 이후 draft.salesChannels 갱신. 이 경로는 단순 과거 읽기 전용이 아님. 실제 권위 저장에서 구 행 변경을 허용하는 모든 조건은 미확정.
- 1806–1812 이관 확인 필요/기존 방식 표시, 116–138 및 1845–1849 구 송하인/운임 자동 선택은 R-01/R-02/R-04와 동일 원인으로 중복 수정하지 않음. 구 운임과 일치해야 하는 조건 역시 R-04에 귀속.
- settings_layout.rs:629 이후 cfg(test) geometry 테스트의 legacy_channel/current_channel(668–671)은 위 두 폼의 실제 높이 분기를 검증. 테스트 자체는 결함 아님. layout.rs:109–114의 변경되지 않은 구 기본 패널 비율 이전 및 사용자 수동 비율 보존은 UI 설정 이관이며 구 업무 정책 의존과 무관. 유지.

### 수정 지점 및 회귀 (미구현)
1. R-02 일회성 판매경로 이관에서 현행 policy 완성 후 settings_view.rs:92–173,1806–1812,1829–2017의 구 업무 편집 분기를 제거 대상으로 통합. 정상 현행 등록/편집은 단일 3탭 폼과 현행 정책 검증 사용. 불완전 이관 자료는 원본 보존 및 필요한 실제 정보만 확인; 구 정책 유지 편집기로 운영하지 않음. 기존 정상 현행 값과 취소/CAS/참조 보호 유지.
2. settings_layout.rs:301–316의 current bool 및 budget(3)은 구 폼 호출자 제거 확인 후 정리. 3탭 최대 높이, 스크롤, 여백, 공통 팝업 규격 유지. 기존 geometry 테스트 삭제·완화 대신 현행 폼 회귀로 전환. layout.rs의 사용자 비율 이전은 변경하지 않음.
3. 회귀: 신규 등록 및 기존 현행 행 3탭 동일; 활성/비활성 구 행 및 잠긴 행의 일회성 이관 후 구 폼 진입 없음; 미완성 이관의 원본·취소 보존; 기존 현행 운임/송하인 덮어쓰기 없음; 적용→저장→재시작 ID/정책 유지; 모든 탭 상하 여백·스크롤·최소 창 크기·확대율 및 관리 팝업 복귀 검증; 과거 주문/결산 읽기 및 수동 패널 비율 불변.

**판정:** LD-10 운영 렌더링 및 편집 분기 확인. 실제 구 행 존재 및 권위 저장 성공 여부 미검증. R-02와 동일 수정 단위로 통합, 독립 레이아웃 재설계 불필요. 2단계 7개 작업군 주요 정적 호출 조사 완료(7/7), 간접 호출자/동적 검증 미완료. 운영 코드·DB 변경 0건, 테스트 미실행.

## 3단계 1차 — 통합 수정 단위·과잉설계 감사 (기준 ff57f69)

2단계 R-01~07 상세 기록과 최초 LD-01~36 표를 대조. 아래는 구현 계획이며 운영 결함 확정/수정 완료가 아니다. 기존 R 표의 OPEN은 최초 발견 기록으로 보존하고 이 표를 이후 작업 배정 기준으로 사용한다.

| 단위 | 고유 LD 소유권 | 최소 변경 및 선행 조건 |
|---|---|---|
| P-01 송하인 저장·이관 | 01,05,09,12,29,35 | 기존 settings_commands 이관/저장 경계 분리, senderProfiles 단일 원천, 역투영 중단. LD-05의 판매경로 부분은 P-03과 공동 검증. LD-09의 legacyCatalogs 표면은 P-02에서 확인. |
| P-02 상품군·분류 | 08,15,16,21,24 | 현행 사업자 ID와 분류 참조 일회성 변환, 신규 catalog 누락 추정 금지. 기존 상품/변형 ID 유지. 구 명령·대표 진단·OCR 배열 문제는 호출 증거 확보 후 필요한 부분만 수정. |
| P-03 판매경로·접수·편집 | 02,03,04,06,10,13,30,34,36 | P-01/02 및 P-04 등록 운임 준비 후 기존 이관 트랜잭션으로 현행 경로 완성, 현행 ID만으로 버튼/편집/정책 결정. R-07 독립 UI 작업 폐지. |
| P-04 운임·인도·결제 | 14,17,18,19,23,28,31,32,33 | 등록 운임 준비는 P-03 선행, 신규 정책 필수화와 구 fallback 차단은 P-03과 함께 전환. LD-27 인도 부분 공동 검증. 과거 결제/승인 분기 자체는 삭제하지 않음. |
| P-05 단가 | 07,20,27 | 기존 override 현행 variantId 이전, 가격 엔진/OCR/캐시 일치. LD-27 인도 부분은 P-04에 위임. P-02 상품 참조와 P-03 가격 정책 계약 확인. |
| P-06 접수·주소·원장 | 11,22,25,26 | 현행 작업본/확정 상태 검증, 과거 읽기 보존. 구 workflow 변환 명령은 운영 호출 확인 후 필요시 격리. P-03의 현행 접수 ID 계약과 연동. |

고유 배정 6+5+9+9+3+4=36. LD-05/09/27의 교차 영역은 공동 검증이지 별도 구현 건이 아님. LD-35/36은 테스트 계약이며 독립 운영 결함으로 계산하지 않는다.

### 판정 및 구현 전 증거 게이트
- 소스상 현행 의존 확인: LD-01/03/07/08/10/20/24/29 및 LD-23/32의 조건부 신규 운임 경로. LD-02/05/06/13/30은 이관과 운영 분리 대상으로 묶되 이관 자체를 결함으로 취급하지 않는다.
- 추가 확인: LD-04/09의 실제 소비자, LD-12/29의 회사 송하인 검증 호출, LD-15/16의 실제 변경/저장, LD-21 운영 categories 배열 계약, LD-11 복원 후 ID 저장, LD-25 신규 버전 누락 도달, LD-26 운영 호출·저장, LD-22 신규 결산 유입. LD-14/17/18/19/27(인도)/28/31/33은 현행 주문 제외 조건 및 실제 출력/단계 호출을 재검증. LD-34 완료 marker는 이관 안전장치로 유지 가능. LD-35/36 기대값은 해당 구현 시 변경하고 기존 안전 검사는 유지.
- 위 목록은 삭제 승인 목록이 아니다. 구 명령/필드/함수 폐기 및 구조 삭제는 호출자와 보존 범위 확인 후 사용자 승인. 운영 재현이 없는 조건부 후보는 실제 결함과 구분.

### 실행 순서 (계획 확정, 구현 미승인)
1. 기존 main의 미확정 호출자를 좁혀 확인하고 현행 저장/읽기 경계 및 이관 대상 실제 필드를 확정. 신규 프레임워크나 별도 감사 프로그램 없음.
2. P-01, P-02의 참조 준비 및 P-04 등록 운임 준비를 기존 이관 경계에서 처리. 기존 사용자 값 우선, 원본 백업·CAS·원자성·멱등성 유지. 부분 입력도 손실 금지. 별도 이관 시스템/DB/중간 스키마 신설 금지.
3. P-03과 P-04 신규 업무 전환을 함께 검증. 현행 판매경로 ID, 택배/퀵/직접 인계, 결제/운임 정책을 연결한 뒤 구 버튼/편집/운임 fallback 제거 승인. 준비와 전환 사이 구 정책이 신규 업무를 계속 지배하는 배포 금지.
4. P-05 현행 override 변환과 가격 조회/캐시 변경을 같은 수정 단위로 검증. OCR 전체 재설계 금지. P-06은 신규 접수 검증과 과거 결산 읽기를 분리하되 기존 원장 재작성 금지.
5. 기존 회귀 테스트에 최소 사례 추가, 기존 LCI 검사와 Windows UI 검증 사용. 승인된 운임/단가/입금/결산/회신/Excel 원본 불변 비교. 이관 완료 후 구 운영 코드 제거 여부 승인 및 확인. 과거 읽기 호환은 유지.

### 과잉설계 제외
- 새로운 업무 엔진·가격 엔진·정책 레지스트리·UI 편집기·이관 관리자·추가 사용자 확인 절차 신설 없음. 현행 필드로 기존 입력값을 옮기는 데 필요한 변경만 수행.
- legacy 명칭만으로 정상 등록 ID, 브랜드, 상품 별칭, 과거 증빙, 백업, 사용자 레이아웃, SQLite schema migration, 참조 보호, 완료 marker를 제거하지 않음.
- 확정 주문과 운임 승인 시점의 차이 유지. 구 데이터에 없는 값을 임의 생성하지 않음. 실제 기존 값이 명확하면 자동 연결하고 불명확한 값만 원본 보존.
- LC-01~26은 보호 후보로 유지. 별도 26개 구현 업무를 만들지 않음.

**3단계 1차 결과:** 36개 후보를 6개 고유 수정 단위로 배정. 구현 순서는 위 선행 조건 기준으로 확정하되 미확정 호출 조사와 삭제 승인이 선행되어야 함. 운영 코드/DB/테스트 변경 및 실행 없음.

## 3단계 2차 — 미확정 호출 관계 감사 (기준 `41f6455`)

**조회 기준:** `main` 41f6455b9f12a8d2f9d3c7a146447d13d432ba57 (이전 검증 `7f3c6b2` 대비 1커밋 선행). 선행 커밋은 UI 레이아웃·관련 문서/검사 변경 10개 파일이며 본 업무추적표 변경 없음. Git tree의 운영 Rust 260개 정렬 목록 재확인. 기존 16개 파일 단위로 **정적 호출 관계 표본 2묶음(각 16개 파일)** 조회하고 관련 권위 함수 본문을 추가 재조회함. 기존 260/260은 1차 정적 조사 수치 그대로 유지; 이번 조회를 새로운 전수 완료율로 계산하지 않음. 동적 재현, Windows/CI/단위 테스트는 실행하지 않음.

### 2차-A — LD-15 구 분류 변경 명령: 호출 여부와 권위 저장 경계

- `src-tauri/src/business_core/catalog_clients.rs:306–309` → `catalog_clients/categories.rs:338–348`: `legacy_add_category`·`legacy_rename_category`는 여전히 순수 JSON 디스패처의 실행 가능한 명령이다. `legacy_rename`(310–333)은 기존 `category` 문자열을 첫 일치 이름으로 교체하나 그 함수 내부에서 `validate(Some(before),next)`를 재실행하지 않는다. 따라서 **명령 표면상의 검증 차이**는 실재한다.
- `egui-app/src/category_manager.rs:503–550`의 실제 UI 요청은 `change_category`·`delete_category`. `crates/bando-data-access/src/product_commands.rs:670–727`의 권위 상품/분류 수정 저장 매처도 그 두 명령만 허용하며, 구 명령은 해당 일반 저장 매처에 없다. `src-tauri/src/business_core/mod.rs:10–19` → `src-tauri/src/lib.rs:313–319`의 `business_core_call(domain,operation,payload)`은 범용 순수 명령 경로로 노출되지만 **성공한 계산 자체는 DB 저장이 아님**. Tauri `state_save`(src-tauri/src/lib.rs:322–336)는 별도 권위 저장 단계다.
- 저장소 기본 브랜치 코드 검색의 두 구 명령 일치 위치는 해당 디스패처·구 구현이며, 조사 범위에서 현행 egui UI/명시된 운영 호출자는 확인되지 않았다. 검색 부재는 모든 외부 호출자 부재의 증명이 아님. **판정: 현행 egui 분류 관리에서는 미사용에 가까운 공개 순수 명령 후보; 운영 쓰기 결함 확정 보류.** 실제 외부/과거 React 호출 및 일반 `state_save` 연계가 확인되기 전 제거·차단하지 않음. P-02 소유, 추가 수정 단위 없음.

### 2차-B — LD-16 모델군: 구 대표색상 및 현행 저장 검증의 조건부 교차

- `egui-app/src/model_group_manager.rs:167–184` → `gateway.rs:739–759` → `catalog_query_bridge.rs:45–55` → `catalog_clients/model_groups.rs:32–96` → `crates/bando-data-access/src/product_commands.rs:95–118`의 `patch_model_groups_v2`: 모델군 변경은 백업을 선행하고 실제 저장 직전 권위 SQLite 트랜잭션 안에서 같은 `validate_native_model_groups`를 재호출하며 CAS를 검사한다. 따라서 UI 예비 검증만 있고 권위 검증이 없다는 주장은 기각한다.
- `model_groups.rs:58–96`: `representativeProductId`가 비어 있거나 없으면 `representativeColor`가 비어 있을 때만 대표 누락 진단을 추가한다. 색상이 있으면 2개 이상/중복 멤버 여부는 검사하지만, 해당 분기에서 각 멤버의 등록 유효성이나 명시 대표 ID를 검사하지 않는다. 이 경로에 신규/기존 출처 구분이 없다. 이론상 구 색상만 가진 형식의 현행 저장이 위 검증을 통과할 수 있다.
- `model_group_manager.rs:135–147,329–384`: 신규 UI 그룹은 `representativeProductId:""`로 만들고, 대표 지정 시 구 `representativeColor`를 제거한다. 기존 색상만 있는 그룹은 화면에 재지정 안내를 표시한다. **신규 UI 생성 자체가 자동으로 구 대표색상을 쓰는 증거는 없다.**
- 별도 `src-tauri/src/lib.rs:354–425`의 `validate_color_guidance`는 구 색상만 있는 행을 제한적으로 읽도록 허용하나 현행 v2 `state_save`는 `bando_data_access::write_v2_snapshot`으로 분기한다(`lib.rs:118–122`). 이를 egui 권위 검증의 대체 경로로 간주하지 않음.
- **판정: 조건부 현행 저장 검증 공백 후보 / 구 데이터 보존 혼합.** 구 대표색상만 존재하는 기존 행의 읽기 자체는 보존 대상으로, 기존 행을 현행 모델군 변경으로 다시 저장할 때 명시 대표 ID 강제가 되는지와 새로 같은 형식을 삽입할 수 있는지 확인 필요. 기존 테스트 삭제·완화 금지. P-02 소유.

### 2차-C — LD-21 인식 분류: 현행 관계형 읽기와 과거 학습 입력 구분

- `egui-app/src/reception_service.rs:236–245` → `gateway.rs:699–710` → `business_state.rs:1098–1100,1133–1162` → `bando-data-access/src/lib.rs:323–332`: 운영 DB 접수 카탈로그는 관계형 상품/거래처 및 저장 envelope로부터 읽는다. `gateway.rs:369–397`은 `full.get("categories")`를 별도 정규화/검증 없이 projection에 전달한다.
- `recognition/model.rs:961–970` → `category_evidence.rs:20–53,71–84`: `categories`가 **배열이 아닐 때에만** 상품의 구 `category` 문자열로 가상 분류 노드를 만들고 `is_legacy` 인식 경로를 연다. 현행 배열이면 빈 배열도 구 분기로 들어가지 않는다. `read_v2_catalog_snapshot`은 저장 envelope를 읽어 core 상품/거래처만 채우므로 `categories` 배열을 새로 보장하지 않는다.
- **판정: 현행 `categories` 배열 누락/null/형식 오류가 권위 저장/읽기 경계에서 허용된다면 신규 인식이 구 문자열로 조용히 대체되는 조건부 운영 후보.** 모든 정상 운영 DB에서 누락이 발생한다는 증거는 없음. `gateway.rs:525–553`에서 과거 학습 digest를 기존/백업 카탈로그로 재구성하는 경로는 별도 읽기 전용 호환이며 삭제 대상으로 보지 않는다. P-02 소유.

### 2차-D — LD-26 workflow 변환 명령: 노출과 실제 운영 호출 구분

- `src-tauri/src/business_core/rules/mod.rs:448` → `legacy_migration.rs:25–끝`: `migrate_workflow`은 순수 JSON 계산 명령으로 남아 있다. 모든 배송에 `legacy_step`, `reset`, `legacyApproval`, sender/운임/청구/queue/event를 다시 투영하며, 이 함수 안에서는 DB를 열거나 저장하지 않는다. 기존 단계·큐/이벤트를 가진 상태에 임의 반복 적용해도 멱등이라고 볼 근거가 없다.
- `src-tauri/src/business_core/mod.rs:10–19` 및 `lib.rs:313–319`의 범용 `business_core_call`을 통해 이론상 외부 호출할 수 있다. 하지만 기본 브랜치 코드 검색에서 `migrate_workflow` 실제 호출 텍스트는 디스패처 이외 운영 코드에 발견되지 않았다. `state_save` 또는 시작 시 이 명령 결과를 확정 저장하는 경로도 이번 조사에서는 발견되지 않았다.
- **판정: 일회성 이관용 변환 기능 / 현재 운영 호출 미확정, 실제 반복 DB 변경 결함은 확정 불가.** 변경 명령의 공개 여부와 저장 호출자는 별개의 증거 게이트로 유지하며, 확정 주문·결산·회신 및 승인/큐 원본 불변 검증을 선행한다. P-06 소유.

### 종합 판정 및 다음 증거 게이트

| 항목 | 이번 증거에 따른 분류 | 확정하지 않은 것 |
|---|---|---|
| LD-15 | 구 변경 디스패처 잔존, 현행 egui 일반 분류 저장 경로에서는 미사용 후보 | 범용 Tauri 외부 호출 부재 및 실제 DB 쓰기 위험 |
| LD-16 | 구 대표색상 보존 + 조건부 현행 저장 검증 공백 후보 | 신규 UI가 구 행을 생성한다는 주장, 실제 DB 재현 |
| LD-21 | 현행 카탈로그 배열 계약 누락 시 조건부 구 인식 | 정상 운영 DB에서 배열 누락 발생, 과거 학습 호환 삭제 |
| LD-26 | 일회성 변환 명령 노출, 현재 운영 호출 미확정 | 반복 실행으로 실제 운영 DB 변경 |
| LC/보존 | 관계형 SQLite 이관·과거 학습 digest 복원·기존 모델군 조회/원본 보존 | 구 이름만으로 폐기 대상 판정 |

- 추가 대상: Tauri 외부/React 구 명령 실제 호출 및 저장 경계, `state_save` 경유 형식 변경 승인, 관계형 envelope의 `categories` 초기화/검증 보장, 대표색상-only 기존 행의 수정 재저장 조건. 후속 16개 파일 단위에서 LD-04/09/11/12/22/25 등의 미확정 소비자·도달성 확인.
- 기존 P-01~06 소유권 및 LD-01~36 집계 **그대로 유지**. 별도 수정 단위/업무 엔진/이관 시스템 신설 없음. 운영 소스·운영 데이터·테스트 변경 **0건**, 실행·Windows·CI 검증 **미실시**. 정적 근거만 업데이트하며 실제 결함 해결이나 PASS를 선언하지 않음.

## 3단계 3차 — 접수·설정 소비자 및 과거 기록 경계 (기준 `1a504eb`)

16개 운영 Rust 파일 본문 조회: egui gateway/settings_store/settings_view/main/preview_store/source_autosave/reception_service/daily_settlement_manager, data-access reception_commands/validation, rules reconciliation/sender_profile/history/issues/retail_operations, output settlement. 관련 범위 재조회 포함. 기존 260개 전수 조회 분모와 별개이며 실행 검증 없음.

- **LD-04 (P-03/P-02): 실제 운영 의존 확인.** gateway.rs:153–170 directory_metadata는 legacyIntakeRoute, legacyCatalogKey, legacySalesRoutesMigrated를 전달한다. main.rs:217–267은 현행 policy와 ID를 검증한 등록 버튼을 구성하지만 구 provenance로 historical/uncovered를 판정해 고정 접수 버튼을 유지하는 분기를 연다. 단순 과거 조회 projection이 아니다. R-02와 동일 원인으로 통합; 현행 정책이 없는 실제 DB의 버튼 재현은 미실시.
- **LD-09 (P-02): 실제 UI 소비 확인.** settings_store.rs:467–483 dispatch_location_usage는 구 루트에서 legacyCatalogs를 생성. settings_view.rs:1614–1618,1688–1695 사업자 등록/수정 모달에서 이미 타 사업자에 연결된 항목을 제외하고 기존 상품군 선택을 제공하며 기존 연결은 잠근다. 명확한 기존 참조의 단발 이전과 정상 사업자 등록을 분리할 대상. 참조 보호 및 기존 값 보존 유지. 별도 UI/이관 엔진 불필요.
- **LD-11 (P-06): 이전 판정 보정.** preview_store.rs:830–880의 구 단일 원문 복원은 실제 startup main.rs:12166,12226–12227에서 drafts/active_id로 사용된다. gateway.rs:1321–1331은 PreviewStore 로컬 저장을 호출한다. 반면 gateway.rs:1310–1319의 운영 작업본 commit은 cfg(test) 및 false/오류로 명시 차단되고 main.rs:2693–2712도 허용 여부를 확인한다. reception_commands.rs:95의 구 ID 허용만으로 현행 egui 운영 DB 쓰기를 주장할 수 없다. 구 원문 보존 및 로컬 작업본 호환 유지; 별도 운영 작업본 기능 부활 금지. 정상 접수 확정 시 ID 소비와 다른 호스트 호출은 후속 확인.
- **LD-12 (P-01): 조건부 운영 fallback 확인.** reconciliation.rs:122–145 company_client는 구 송하인 필드를 읽는다. directory_company_party는 사업자 정보로 연락처 필드를 덮어쓴다. 353–393 resolve_sender는 current_draft_sender 우선, DEALER/RETAIL에서 directory_company_sender가 None이면 company_client로 fallback한다. sender_for_confirmation과 sender_for가 이를 호출한다. 명시 현행 senderId/사업자 연결 및 동결 senderSnapshot 보호와 구 설정 fallback을 구분. 정상 현행 정책에서 None 도달 여부와 실제 확정/출력 호출은 추가 확인. 과거 동결 송하인 재작성 금지.
- **LD-22 (P-06): 실제 결산 읽기 호출 확인.** daily_settlement_manager.rs:151–174는 동일 권위 snapshot으로 ListOrderHistory → PrepareSettlement를 호출하고 revision을 검증한다. gateway.rs:1370–1403은 각각 rules/output으로 전달한다. history.rs:146–177은 삭제 및 receptionVersion=1 미확정 제외, 그 외 확정일 없으면 작성일 사용. settlement.rs:187–255는 현행 정책 없는 RETAIL을 구 소매로 분류하고 미수금 미확인 처리. 과거 확정 기록 읽기 보존; 버전 없는 신규 미확정 행이 권위 원장에 실제 유입되는지는 미확정. 입금/승인 중복 방지 유지.
- **LD-25 (P-06): 조건부 주소 검증 경계 유지.** issues.rs:636–637은 receptionVersion!=1이면 구 주소 확인 허용. retail_operations.rs:12는 신규 소매에 false 명시, reception_commands.rs:277은 저장 결과 version=1 강제. 위 LD-11의 비활성 운영 작업본 경로를 신규 우회 증거로 사용하지 않음. 정상 확정 진입 전 버전 부여 및 실제 검증 호출을 추가 확인.
- **LD-21 보강:** validation.rs:8–18 validate_shape는 products/orders/clients/aliases/queue/exports 배열과 settings 객체를 요구하지만 categories 배열을 직접 요구하지 않는다. 전체 전이 검증과 초기화까지 누락을 허용한다는 뜻은 아니므로 조건부 판정 유지.

**결론:** LD-04/09 실제 소비 확인, LD-11 로컬 복원과 비활성 운영 작업본 저장 분리, LD-12/22/25 조건부 경계 유지. P-01~06 및 LD-01~36 집계 유지. 다음은 현행 접수 확정 진입점의 ID/version/송하인 검증, 권위 저장 전이 및 LD-14/17/18/19/27/28/31/33의 결제·인도·출력 호출 확인. 운영 소스/데이터/테스트 변경 0건, 실행 미실시. 별도 감사 프로그램 및 신규 브랜치 없음.

## 3단계 4차 — 최초 확정·권위 저장과 결제·인도·출력 (기준 `a346a22e7a18972d0e57bdeac1101077f85711f9`)

기존 2·3차 후속. 동일 커밋 Rust 27개를 16개 + 11개로 분할 조회(후반은 호출 대상 순차 확인). 아래는 정적 도달성과 조건 판정이며 운영 데이터 발생 건수는 조사하지 않았다.

### 최초 확정과 저장

- **LD-11/12/22/25** — egui-app/src/main.rs:10227–47은 재견적 ID·원문·거래처·유형을 작업본과 대조하고 advance_group으로 전달한다. gateway.rs:1019–58은 비어 있지 않은 ID, group:{id} 일치, 중복 부재, version=1, 미확정·미잠금, 수취인과 주문처를 검사한다. 이 검사 자체는 egui- 접두사를 요구하지 않는다. workflow.rs:975–979 → workflow_issues.rs:555–570,435–445 → issues.rs:636에서 이 신규 초안은 구 주소 허용 대상이 아니다.
- gateway.rs:1246–67 → crates/bando-data-access/src/storage.rs:111–134,571–588,721–733에서 expected_revision 대조, 변경 주문 검증, 쓰기 후 재조회 및 커밋을 수행한다. 실제 저장 검사는 src-tauri/src/reception.rs:172–181,217 → valid_new_order:50–82,111–153이다. 신규 및 기존 미확정→확정 모두 버전 1과 확정 증빙이 필요하다. **이 경로의 버전 누락 신규 미확정 유입 가설은 제외**한다. 기존 기록의 작성일 대체·과거 주문/결산/회신 읽기는 보존한다.
- **송하인 검증 조건부** — workflow.rs:1023–49는 최초 확정 시 주문 및 배송별 송하인을 계산한다. rules/validation.rs:700–713의 독립 재계산은 rules/mod.rs:454의 validate_reception_boundary에 있다. gateway의 validate_workflow(449–451) 및 위 저장 함수와 구분한다. 저장 측은 현행 판매조건과 B2B 귀속을 검사하지만 이 경로에서 송하인 재계산 호출은 미확인이다. 동일 이름만으로 검증 완료 또는 미사용으로 판정하지 않는다.

### 현행 처리와 과거 호환

- **LD-27 현행 의존 확인** — pricing.rs:185–225,47–78에서 수동 단가·동결 건을 제외한 CLIENT_TIER 특가 거래처는 현행 옵션 override가 없으면 legacyIds 순서상 첫 유효값을 도매가보다 먼저 쓴다. 등록 등급·소매가 분기는 제외된다. 구 키만 남으면 현행 견적에 영향을 준다. 실제 오청구는 미확인이다. 기존 사용자 특가만 현행 옵션 키로 일회성 이관 대상으로 두고 현행값 우선, 복수 구 값 충돌 검토, 확정 단가 불변을 검증한다. 이관 실행 없음.
- **LD-17/18/19/31/33 조건부** — sales_channel_decision.rs:14–19,79–87에서 확정 salesChannelTerms 또는 선택한 현행 정책이 있으면 legacy_direct_payment는 거짓이다. receptionVersion만으로는 현행 판매경로가 입증되지 않는다. workflow_board.rs:335,396 → workflow_preview.rs:105,124,178의 표시·단계, workflow.rs:971–979,1462,1693의 처리, automatic_full.rs:155–166,341,377의 안내에 적용한다. workflow_issues.rs:626–631에서 현행 선불은 legacyApproval로 미수 검사를 생략할 수 없다. 정책 없는 직접발송의 단축 처리는 실제 분기이며 신규 유입 여부는 별도다.
- **LD-19** — gateway.rs:829 → excel_service.rs:31–33,165 → output/mod.rs:22–37 → output/export.rs:172,192–208. 현행 조건이 있으면 혼합·선택형 모두 수취인별 실제 PARCEL 여부를 확인한다. 구 직접결제만 2단계, 그 외 4단계를 요구한다. 혼합 방식 판정 자체가 결제 면제 근거는 아니다.
- **LD-14/28** — order_edit.rs:38–55,227–240,558–569에서 보관 배송 제외와 기존 출고지의 MANUAL 금액 복원을 구분한다. 후자는 shippingCharges 객체가 없을 때 편집 결과에 반영되므로 읽기 전용이 아니다. 새 출고지로 전파하지 않는다. order_mutations.rs:35–108,171–202의 false 쓰기는 삭제·원문 수정 단계 하향 처리다. workflow.rs:1210 등에도 초기화가 있어 전부 미사용으로 볼 수 없다. 신규 생성 시 쓰기 증거와 구분한다.

**후속 검증** — validate_reception_boundary와 삭제·원문 수정의 실제 호출자, 정책 없는 신규 직접발송 허용 여부, 구 혼합 방식의 신규 선택 가능성, LD-21 초기화 경로를 확인한다. 최소 회귀는 송하인 단독 불일치, 버전 누락, 현행/구 특가 충돌, 현행 선불+구 승인, 비택배 출력 거부, 과거 확정 기록 불변이다. 미사용 확정·LD 추가·P 분할 없음. 운영 소스·데이터·테스트 변경 및 테스트 실행 없음.

## 3단계 5차 — 최초 확정 검증 호출자와 구 정책 적용 조건 (기준 `4302658`)

main 고정 SHA에서 Rust 35개(16+16+3)와 초기 데이터 state-seed.json 1개 조회. 저장소 검색은 호출 후보 탐색에 사용했다. 검색 결과 부재만으로 미사용을 확정하지 않는다.

### 신규 직접발송과 인도 방식

- **LD-04/17/18/19/31/33 — 조건부 현행 의존.** sales_channel_decision.rs:139–205에서 직접발송의 현행 v2 명시 선택은 활성 사업자·정책 등을 검증하며 잘못된 선택은 INVALID_SELECTION이다. 반면 v2를 제외한 활성 비B2B 경로는 플랫폼·ID·사업자 조건을 충족하면 정책 객체 없이도 후보가 된다. 명시 선택이 없고 후보 하나면 AUTO, 복수면 선택 필요다. workflow.rs:237–250은 무효 v2를 구 AUTO로 바꾸지 않는다. workflow_issues.rs:581–596은 최초 확정 시 미결정 및 귀속 불일치를 차단하지만 AUTO/MANUAL 자체에 v2를 요구하지 않는다.
- rules/mod.rs:183–190은 현행 경로가 없으면 기존 직접발송 주문처를 반환한다. sales_channel_decision.rs:79–87에 따라 확정 현행 조건도 없으면 구 직접결제 판단에 도달 가능하다. **경로 자체가 없음과 정책 없는 등록 경로가 있음은 서로 다른 조건**이다. 실제 운영에 해당 활성 행이 있는지, 다른 검증까지 모두 통과하는지는 미확인이다. 사용자가 입력한 기존 연결값은 일회성 이관 대상으로 구분하고 과거 확정 건에 현재 정책을 소급하지 않는다.
- **LD-02/05/27/33 — 신규 선택과 이관 구분.** settings_view.rs:198–210,1968–1975의 일반 인도 선택 변경은 단일 키를 제거하고 fulfillmentMethods 배열을 쓴다. 같은 파일 91–110,162–172는 미완료 이관 행을 열 때 편집 초안에 기본값을 넣는다. sales_channel_policy.rs:280–284,574–581에서 DEALER는 배열, AGENCY·직접발송은 PARCEL_QUICK 단일값이다. 따라서 v2에도 구 혼합값이 있을 수 있다. 편집창 열기를 저장 완료로 간주하지 않는다. settings_commands.rs:1923–1974의 과거 확정 주문 연결 보호·미확정 사용 중 변경 차단·참조 검증을 보존한다.

### 검증 및 변경 호출자

- **송하인 재검증 — 편집 시 사용 확인.** validate_reception_boundary 명령의 확인된 호출은 business_core/mod.rs:24,127 및 tests/rust-migration/rules/src/lib.rs:397의 테스트다. 별도로 gateway.rs:1076–1083 → order_edit_rules → order_edit.rs:317,430,590에서 출고지·수취인 변경 시 rules/validation.rs:667의 validate_reception을 직접 호출한다. 기존 확정 송하인 불변 검사(695–696)와 신규 주문 재계산(700–713)을 구분한다. 최초 확정 저장에서 후자 호출은 여전히 미확인이다. crates/bando-data-access/src/validation_gate.rs:24 역시 storage::reception 함수를 호출한다.
- **LD-28 — 미사용 후보 범위 축소.** gateway.rs:979,1236 → rules/mod.rs:445 → group_operations.rs:14는 묶음 삭제다. 446–447의 delete_order·apply_order_raw_edit 명령은 별도이며 확인한 운영 호출자가 없다. 단 apply_raw_edit 함수는 apply_raw_correction(426) → raw_corrections.rs:96,132에서도 호출하며 order_mutations.rs:350 → 171–202에서 단계 하향 시 구 승인값을 초기화한다. 정정 명령의 운영 진입은 미확인이다. 함수 전체 삭제 근거로 삼지 않는다.

### LD-21 초기화 및 읽기

src-tauri/src/lib.rs:245–256의 신규 초기 데이터는 categories 32개와 products 360개를 포함한다. crates/bando-data-access/src/lib.rs:230–244,255–264,323–332 → business_state.rs:1138–1140 → gateway.rs:368–384,700–706에서 기존 저장 상태의 categories를 전달하며 이 투영은 누락을 빈 배열로 보정하지 않는다. recognition/category_evidence.rs:20–39는 빈 배열도 구조화 입력으로 처리하고 누락·null·비배열일 때만 상품 category 문자열을 분해한다. 신규 기본 데이터에서는 비활성, 기존 비정형 입력에서는 조건부다. 과거 학습 재현과 현행 접수 입력을 분리해 검증한다.

**다음 검증** — 기존 비v2 경로의 활성화·유지 조건과 직접발송 최초 확정 전 추가 차단, 신규 송하인 불일치 검출 여부, 반복 이관과 정상 설정 저장의 구분을 추적한다. 최소 회귀는 경로 0/1/복수 및 무효 v2, 이관 창 취소/저장, 최초 확정과 편집의 송하인 단독 불일치, categories 누락/null/빈 배열/정상 배열이다. 기존 LD·P 집계 유지. 정적 감사만 수행했고 운영 소스·데이터·테스트 변경과 실행은 없다.

## 3단계 6차 — 재시작 보정·판매경로 활성화·최초 송하인 검증 (기준 `72f031a`)

동일 main SHA에서 Rust 16개씩 2회 조회(32개, 테스트 소스 포함). 운영 상태를 열거나 이관을 실행하지 않았다.

### LD-05 — 시작 시 이관과 완료 후 재진입

- egui-app/src/main.rs:12123–12139 → business_state.rs:950–964. 기존 DB 연결 및 쓰기 권한 확인 후 설정 메타데이터로 선별한다. 실패 시 기존 데이터 유지 경고가 나온다. crates/bando-data-access/src/settings_commands.rs:699–706,793–847은 완료 표시가 있어도 송하인·출고지·직접 인계·미완료 경로·복구 증빙을 다시 확인할 수 있다. 후보 검사, 전체 상태 조회, 실제 쓰기를 구분한다. 변경이 없으면 백업·쓰기 전에 반환한다.
- **조건부 반복 보정** — 366–382,220–270. 완료 후에도 구 송하인 등록과 기존 미완료 행 보정이 가능하다. 비활성·정책 키 부재·예약 식별자가 맞는 행만 대상으로 하며 사용 기록이 있으면 제외한다. 사업자, 송하인, 계좌 및 직접발송 운임 등 조건을 충족하면 v2 정책을 구성한다. 이 분기는 삭제된 판매경로를 재생성하지 않는다.
- **자동 활성화** — 551–603. 접수 표시가 켜진 비활성 예약 v2 행 중 이전 행이 없거나 같은 미완료 행이었고 주문·대기열·출력·업무·회신·보조 참조가 없는 경우에만 진행한다. 비직접발송의 미확인 사업자, 정책 불일치, 운임·참조·경로 오류는 활성화를 막는다. 일반 비활성 행을 모두 재개하는 동작으로 분류하지 않는다.
- **최초 이관 증빙에 한정된 복구** — backup_service.rs:156–175, settings_commands.rs:608–640,815–835. 복원 시점과 직전 수동 백업을 확인한다. 대리점 납품 보정은 이관 표시 전환과 revision +1, 미사용 및 구 기본 정책 일치 등을 요구한다. 변경 시 수동 백업 후 storage.rs:52–86에서 revision·원본·보조 참조를 다시 대조한다. 주문·출력 불변, 기존 상품 연결 및 운임 보존을 유지한다.

### LD-01/02/05/29 — 일반 설정 저장에서의 운영 의존

- **현행 쓰기 확인** — settings_store.rs:275–286 → settings_commands.rs:1049–1063,999–1010. 송하인 관련 필드 변경 시 sender_profile.rs:141–157이 활성 legacyDefault 한 건을 기준으로 이름·우편번호·전화·휴대전화·주소·공식 주소 증빙을 구 설정에 다시 쓴다. 기본 행이 없으면 역투영하지 않는다. 343–353의 수동 보완 등록은 프로필과 구 6개 필드가 함께 제출되고 완전성 조건을 만족할 때만 실행된다. 일반 저장의 역투영과 일회성 입력 이관은 분리 대상이다.
- **5차 보강** — settings_view.rs:1527–1569의 사용 재개 토글과 저장 승인은 별개다. sales_channel_policy.rs:403–438 및 settings_commands.rs:1912–1933에 따라 예약 미완료 행은 단순 활성화만으로 저장할 수 없다. 반면 예약 표식 없는 기존 무정책 행은 정책이 그대로면 109–111의 정책 참조 검사에서 통과한다. 활성 사업자 등 기본 검사는 남는다. sales_channel_decision.rs:171–205의 비B2B AUTO 후보 가능성은 이 조건에서 유지한다. 실제 행 존재·주문 발생은 미확인이다.

### LD-12/29 — 최초 확정 송하인

workflow.rs:1043–1074는 주문 송하인을 계산해 덮어쓰고 배송별 결과가 Some일 때만 해당 필드를 쓴 뒤 최초 스냅샷에 복제한다. reconciliation.rs:305–326에서 현행 비택배 전용이나 별도 출고지별 결정이 없는 경우 None이 가능하다. 이때 기존 배송별 필드를 여기서 제거하지 않는다. 정상 재견적 초안에 이전 값이 남아 전달되는지는 미확인이다.

storage.rs:725–731 → rules/mod.rs:273–275의 업무 검증과 src-tauri/src/reception.rs:50–153,172–217의 신규 주문 검증에서 rules/validation.rs:700–713의 두 송하인 독립 재계산 호출을 확인하지 못했다. 기존 확정 주문의 senderSnapshot 변경 제한과 구분한다. 정상 입력에서 불일치가 실제 저장된다는 판정은 보류한다.

**회귀 및 후속** — workflow_sqlite_integration_tests.rs:191,530,569,737,842의 기존 이관·보완·재실행 테스트를 보존한다. 다음은 배송별 값이 있는 작업본의 비택배 전환·재견적·복원, 무정책 일반 행의 접수 표시와 AUTO 후보 차이, 일반 송하인 저장 후 구 필드 소비자를 추적한다. 동일 상태 재시작 시 revision·백업 불변, 이관 뒤 수동 중지 유지, 과거 주문·결산·회신 읽기 불변을 검증 대상으로 둔다. LD-01~36 및 P-01~06 유지. 실행 테스트·CI 판정 없음.

## 3단계 7차 — 작업본 재견적·접수 표시·송하인 소비자 (기준 `8ed8e9d`)

main 고정 SHA에서 Rust 16개씩 2회, 총 32개를 조회했다. 6차 보류 항목을 정상 egui 접수 진입점 기준으로 재판정했다.

### LD-12/29 — 배송별 송하인 잔존 가설 축소

- preview_store.rs:842–856은 작업본의 수동 모델·견적 표시값·사업자와 경로 ID를 복원한다. 251–254의 attach_directory는 명시 ID 두 개만 주문에 붙인다. main.rs:7185–7203은 경로 변경 시 기존 견적을 비우고 재계산을 요청한다. 10213–10247은 확정 시 native_order_change::prepare를 재실행하고 표시 견적 및 원문·ID·거래처·유형이 일치해야 진행한다.
- 직접 입력(native_order_change.rs:243–268)과 원문 인식(359–414,459–470) 모두 reception_operations.rs:7–24에서 배송별 송하인 필드가 없는 새 주문을 만든다. reception_merge.rs:331–346은 인식 근거를, manual_classification.rs:53–82는 검토 승인·배송 행·배정 정보를 반영한다. pricing.rs:303–333은 확정·가격 잠금 주문 재계산을 거부한다.
- **6차 판정 보정** — workflow.rs:1043–1061이 배송별 계산 결과가 없으면 기존 필드를 지우지 않는 것은 맞다. 다만 정상 작업본 복원→재견적→최초 확정에서 예전 주문 최상위 senderSnapshotsByRecipient를 다시 넣는 경로는 확인되지 않았다. 비택배 전환 시 잔존을 실제 결함으로 집계하지 않는다. 저장 시 독립 재검증 여부는 별도 항목으로 유지한다.

### LD-03/04 — 접수 버튼과 판매경로 후보

- gateway.rs:153–168은 표시 여부·정책·이관 출처를 전달한다. main.rs:216–278,5005,8000에서 등록 버튼은 활성 현행 정책과 MANUAL 판정 및 표시 여부를 요구한다. 이관 완료 표시가 있고 과거 사업자·경로 흔적이 없으면 고정 버튼을 추가하지 않는다. 과거 흔적이 있고 대응 경로가 없거나 사업자가 누락되면 고정 진입점이 남을 수 있다. 숨긴 호환 행도 대응 여부 계산에는 참여한다.
- **조건부 운영 의존** — main.rs:7206–7212,7242–7295의 직접발송 선택창은 판정 결과의 candidates를 그대로 나열한다. sales_channel_decision.rs:159–205에서 v2 명시 선택은 별도 검증하고 v2는 구 AUTO 후보에서 제외한다. 명시 선택이 없는 경우 활성 취급되는 비v2·비B2B 행은 플랫폼·사업자·ID 조건을 만족하면 showInReception 검사 없이 후보에 포함된다. 단일 후보면 AUTO, 복수면 선택이 필요하다. 무정책 행도 가능하다. settings_view.rs:1921–1927의 표시 체크박스는 현행 정책용이다. 따라서 숨긴 v2가 자동 선택된다는 결론은 성립하지 않는다. 경로 미지정 직접발송 진입 및 적격 구 행의 공존이 전제이며 운영 데이터 발생은 미확인이다.

### LD-01/05/09/12/29 — 송하인 구 설정의 실제 소비

- settings_commands.rs:999–1010 → sender_profile.rs:141–157에서 다시 쓰는 구 연락처·주소를 reconciliation.rs:122–132의 company_client가 읽는다. native_order_change.rs:233–235,317–320 → rules/mod.rs:177–190에서 현행 경로가 아닌 직접발송의 주문처로 사용한다. 현행 경로는 directory_company_party(134–142)가 사업자 이름·주소·전화·휴대전화·우편번호를 덮어쓴다. 공통 생성 함수 호출만으로 현행 최종값이 구 설정이라고 단정하지 않는다.
- reconciliation.rs:355–384의 확정 송하인은 현행 결정을 우선하고 대리점·소매는 디렉터리 결정이 없을 때 회사 기본값을 쓴다. 433–454의 출력은 동결값을 우선하며 현행 주문은 구 회사 기본값 보충 전에 반환한다. 과거 불완전 기록의 출력 보완은 별도 보존한다. retail_operations.rs:7–18의 구 주소·전화 검증은 retail_preflight 명령에서 확인했으나 정상 egui 최초 확정 호출은 미확인이다.

**다음 검증** — 비v2 후보가 남는 기존 DB에서 고정 직접발송 진입과 재견적 후 결제·이관 단계까지 같은 주문으로 연결되는지, 과거 출력에서 동결 정보 부족 시 어떤 필드를 보충하는지 확인한다. 최소 회귀는 택배→비택배 변경 후 복원·확정, 숨긴 v2와 비v2 후보 0/1/복수, 구 회사 주소와 등록 사업자 주소가 다른 경우, 과거 출력 원본 불변이다. LD-01~36 및 P-01~06 유지. 정적 감사만 진행했으며 운영 소스·데이터·테스트 변경 및 테스트 실행 없음.

## 3단계 8차 — 직접발송의 결제·이관 단계와 과거 송하인 출력 (기준 `4d2e8c7`)

동일 main SHA에서 Rust 16+16+1개 정적 조회. 실제 DB 행이나 주문을 사용하지 않고 동일 주문의 식별 필드와 호출 조건을 대조했다.

### LD-03/04/17/18/19/31/33 — 신규 접수에서도 가능한 구 2단계 처리

1. **진입 조건** — egui-app/src/main.rs:216–278,5001–5037. 과거 이관 흔적 등으로 고정 직접발송 버튼이 남고 현재 표시 목록에 있을 때, 클릭하면 기존 사업자·판매경로 선택을 비운다. reception_operations.rs:7–24 및 direct_shipment_enabled.rs:4–7에 따라 RETAIL + directShipmentVersion=1이다. 이 값만으로 결제 단계는 정해지지 않는다.
2. **견적과 확정** — pricing.rs:303–333 → workflow.rs:237–254 → sales_channel_decision.rs:159–206. 명시 선택 없이 적격 비v2 비B2B 경로가 하나면 AUTO로 경로·사업자 ID가 설정된다. 0개 또는 복수 미선택은 workflow_issues.rs:581–596이 차단한다. main.rs:10213–10247의 재견적 비교와 workflow.rs:1023–1074의 최초 확정 뒤에도 현행 판매조건 스냅샷과 선택한 v2 경로가 모두 없으면 sales_channel_decision.rs:79–96의 legacy_direct_payment가 참이다.
3. **화면과 저장** — workflow_board.rs:396–398 → main.rs:11077–11087은 이 경우 2단계부터 process_group을 호출한다. workflow_preview.rs:175–183의 5는 이관 가능 여부를 검사하는 미리보기 값이다. validation.rs:76–91,145에서 비현행 직접발송의 저장 단계는 0~2이고 이관은 2에서만 허용한다. 계좌 안내·입금 배분·확인 기록이나 3·4단계 완료 표시는 거부한다. workflow_issues.rs:322–326,514–520,608–631은 재안내를 요구하지 않지만 판매금액·운임 미확정은 차단한다.
4. **이관과 출력** — workflow.rs:1460–1488,1511–1586에서 묶음 전체 단계·차단 사유·출고 방식·금액을 검사한다. 퀵은 별도 스냅샷에 저장하고 택배는 출고지별 대기열을 만든다. 현행 직접 인계는 1490–1508에서 별도 처리한다. output/export.rs:164–216은 이관·보관 여부, 중복 출력, 인도 방식과 같은 2/4단계 조건을 재확인한다.

**판정** — 구버전 분기가 실제 처리 규칙과 저장 제약에 함께 남아 있다. 신규 유입은 위 조건이 동시에 성립해야 하므로 조건부 의존으로 유지한다. 현행 B2C는 sales_channel_decision.rs:103–111에서 선불이다. workflow.rs:404–441의 외부결제 인정은 확정 소비자 주문, 유효 확인 한 건 및 배송별 금액·배분 일치 등이 필요하고 이관은 4단계다. 구 2단계를 외부 결제 입증으로 해석하지 않는다. 실제 미수·오처리 발생은 미확인이다.

### LD-12/19/29 — 과거 출력 보완과 원본 보존

- reconciliation.rs:401–447. 대기열 송하인이 완전하거나 배송별 스냅샷 필드가 있으면 그대로 반환한다. 그 외 주문 senderSnapshot을 우선하고 없으면 최초 확정 데이터의 송하인을 사용한다. 양쪽에 값이 있는 ID·이름이 충돌하면 합치지 않는다. 누락된 이름, 기존 우편번호와 양립하는 주소, 같은 주소의 우편번호를 보충한다. 전화와 휴대전화가 모두 비었을 때만 연락처를 채운다. 현행 주문은 여기서 중단한다.
- 448–486. 비현행 대리점·소매는 디렉터리 연결이 있으면 주문 송하인 스냅샷 부재 시에만 디렉터리 송하인을 조회한다. 연결이 없으면 회사 설정을 참조한다. 대리발송은 삭제되지 않은 거래처와 일치 근거가 있어야 한다. 검토 기록과 주문 송하인 스냅샷이 없고 주소 없이 우편번호만 남았으며 거래처 주소에 우편번호가 없는 경우 복사본의 고립된 우편번호를 비운다. 주문·대기열 원본을 수정하지 않는 보완 로직이다. 다만 현재 등록값을 쓰는 과거 출력은 등록값 변경에 따라 달라질 수 있다.
- output/export.rs:27–45,216–230,266–279. 비현행 대리발송은 회사 설정 안내용 companyMissing 검사에서 제외되지만 실제 출력에서는 상호·주소·연락처 부족 시 거부된다. excel_service.rs:161–183에서 출력 준비가 성공해야 백업·파일 저장·revision 재검사·출력 확정으로 진행한다. 송하인 보완과 출력 확정의 쓰기를 구분한다.

**다음 검증** — 비v2 무정책 행이 일반 설정 저장·재시작 후에도 활성 상태로 유지되는지, 과거 대리발송 안내와 실제 출력 오류가 UI에서 어떻게 구분되는지 확인한다. 회귀 대상은 동일 직접발송의 비v2 2단계/v2 4단계, 외부결제 배분 불일치, 묶음 내 단계 혼재, 독립 송하인 연락처 누락, 우편번호 충돌, 원본 불변이다. export.rs:332,395와 reconciliation.rs:1153의 기존 테스트 보존. LD-01~36 및 P-01~06 유지. 실행 테스트·CI 미실시, 운영 소스·데이터 변경 없음.

## 3단계 9차 — 무정책 행 유지와 대리발송 Excel 오류 안내 (기준 `7e4056f`)

main 고정 SHA에서 Rust 16개를 조회하고 저장소에서 review_export_sender·companyMissing·start_export 호출자를 검색했다. 설정 저장·재시작·출력은 실행하지 않고 정적 경로를 대조했다.

### LD-02/03/04/05/30 — 기존 활성 행의 유지 조건

- **일반 저장 후 유지 가능.** settings_view.rs:115–156,1797–1821에서 일반 기존 행에 v2 초안을 준비하는 조건은 비활성, 정책 키 부재, ID 존재, 사업자 변경 잠금 해제다. 이미 활성인 무정책 행은 열어도 이 전환이 일어나지 않는다. 744–779,1021–1040 → gateway.rs:729–730 → settings_store.rs:345–366,275–286에서 판매경로 배열은 복제하고 변경된 설정 키와 원래 값을 전달한다. 다른 키만 바꾸면 판매경로 배열을 다시 쓰지 않는다.
- **정책 키 부재와 null 구분.** settings_commands.rs:958–987,1025–1027,1912–1934에서 배열 변경 시 원래 설정·작업본 참조·행 전이를 검증한다. 예약 이관 식별자가 없는 일반 행에서 변경 전후 모두 정책 키가 없으면 policy_changed는 거짓이다. sales_channel_policy.rs:462–471은 키 부재를 미설정으로 반환하지만 명시적 null은 지원 버전 검사에서 실패한다. settings_commands.rs:109–111,910–935,1838–1875의 기본 연결·명칭·플랫폼·출고지 등 검사는 남는다. 다른 행을 수정해도 유효한 기존 활성 무정책 행에 v2를 강제하지 않는다.
- **재시작 후 유지 가능.** main.rs:12123–12139 → business_state.rs:950–964 → settings_commands.rs:366–382,408–411,474–518,551–603,699–706,793–847. 최초 이관은 기존 배열을 복제하고 같은 ID·이름 충돌을 건너뛴다. 이후 미완료 행 보정과 자동 활성화 대상은 예약 식별자 등의 조건으로 제한된다. 일반 활성 무정책 행을 일괄 비활성화하거나 정책을 채우는 처리는 확인되지 않았다.
- **8차 결론 보강.** 기존 활성 무정책 행은 저장과 재시작 뒤에도 sales_channel_decision.rs:171–205의 후보로 남을 수 있다. 고정 직접발송 진입점, 명시 선택 부재, 유효한 사업자와 비B2B 후보 단 하나가 함께 성립하면 신규 주문에 구 AUTO가 적용될 수 있다. 실제 DB 존재·발생 빈도는 미확인이다. 신규 설정에서 같은 행을 만든다는 의미는 아니다.

### LC-03 / LD-12·19·29 — 대기열별 출력 가능 여부와 오류 전달

- **표시 전용** — excel_manager.rs:162–206,716–725,1339–1362. 공장 탭의 비DIRECT 조건에서 최상위 queue에만 남은 문자열 주문 ID는 대응 workflow 대기열이 없을 때 legacy=true로 표시한다. 개별 및 전체 선택에서 제외한다. 반면 workflow.queue의 정상 대기 행은 주문이 과거 방식이어도 legacy=false다. 주문 정책과 대기열 저장 형식은 별도 기준이다.
- **실제 출력** — excel_manager.rs:1255–1264,1381–1383,695–702 → gateway.rs:829–830 → excel_service.rs:156–170 → output/export.rs:213–230. 선택한 항목은 직접 출력 준비를 호출한다. 과거 대리발송도 보완 뒤 이름·주소 또는 연락처가 부족하면 “대리발송 송하인의 상호, 주소, 연락처가 누락되었습니다.”로 거부한다. 이 오류는 백업·파일 작성·이력 확정 전에 반환되며 excel_manager.rs:669–671,1066–1069에서 excel.error 알림으로 전달된다.
- **안내 명령의 범위** — output/mod.rs:38 및 export.rs:27–45의 review_export_sender는 비현행 대리발송을 회사 설정 누락 검사에서 제외한다. 현행 egui 출력 버튼 경로에서 이 명령 또는 companyMissing을 소비하는 호출은 확인되지 않았다. 따라서 이 검사 차이만으로 실제 화면의 경고 누락이나 출력 성공을 단정하지 않는다. 전체 저장소 미사용 확정도 보류한다.

**후속 검증** — LD-23/32의 운임 계산에서 정책 자체가 없는 경로와 현행 정책에 필요한 운임 연결이 잘못된 경우를 구분한다. LD-26의 migrate_workflow 호출자·저장 범위도 확인한다. 최소 회귀는 기존 활성 행 유지/정책 null 거부, 예약 미완료 행 구분, 구 대기열 단독·중복·전체 선택, 독립 송하인 연락처 누락 시 파일·이력 불변이다. LD-01~36 및 P-01~06 유지. 운영 소스·데이터·테스트 변경 및 테스트·CI 실행 없음.

## 3단계 10차 — 운임 적용 조건과 업무 상태 이관 명령 (기준 `7e480ac`)

동일 main SHA의 Rust 16개씩 2회(32개) 조회. 저장소 검색으로 명령명·함수 참조·이벤트 문구를 대조했다. 정적 분석이며 실제 주문·DB 이관·테스트를 실행하지 않았다.

### LD-23/32 — 자동 추천과 운임 등록의 경계

- **현행 정책 없는 직접발송에서 구 운임 적용 확인.** pricing.rs:364 → shipping.rs:683–723,395–403,624–644 → direct_shipment_policy.rs:27–73. current_order_terms가 None이고 RETAIL + directShipmentVersion=1이면 구 기본 운임 분기로 간다. STORE/FACTORY로만 구성된 비퀵 수취인의 상품 소계가 80,000원 미만이면 3,000원, 이상이면 0원이다. 우선 출고지 한 곳에 배분하고 나머지는 0원으로 처리한 뒤 도서산간 배수를 적용한다. 사용자 지정 출고지가 섞이면 이 덮어쓰기를 건너뛴다. 수동 운임과 청구 조건을 후속 반영하므로 추천액과 최종 청구액은 구분한다.
- **등록값과 상수 구분.** amount_freight.rs:18–45의 고정값을 직접 사용하므로 같은 이름의 등록 운임을 수정해도 이 분기의 기준은 바뀌지 않는다. 8·9차의 비v2 자동 선택이 이 분기에 연결될 수 있다. 실제 적용 건수와 오청구는 미확인이다. LD-23/32의 이 계산 원인은 한 번만 다룬다.
- **현행 정책 오류의 자동 대체 가설 제외.** sales_channel_decision.rs:25–64, sales_channel_policy.rs:345–363에서 선택된 v2 택배 정책의 운임 누락·잘못된 확정 근거는 거부한다. shipping.rs:407–419는 실제 택배 수취인이 있을 때 선택한 금액별 운임의 ID·버전을 검사한다. 초안은 선택 가능한 활성 운임, 확정·잠금 주문은 비활성도 조회 가능한 등록 운임을 사용한다. 최초 운임 산정은 확정 시 보존한 정책 ID의 현재 버전을 읽는다. 정책 ID 고정과 금액 버전 고정을 혼동하지 않는다. 비택배 전용은 택배 운임 미지정이 정상이다.
- **초기 운임표와 등록 명령 분리.** shipping.rs:395–403의 배송 원장 누락 시 initial_shipping 적용은 비현행 조건에서만 가능하다. 1289–1296은 조합 버전 조회다. 692는 0원 청구 사유 표시다. freight_manager.rs:530–535의 일반 수정은 tariffId를 제공하고 신규는 create_amount_tariff다. 반면 settings_commands.rs:186–198은 미사용·미완료 예약 직접발송 경로에 구 운임이 없을 때 ID 없이 등록을 요청한다. shipping_action.rs:111–122 → shipping.rs:792–801 → amount_freight.rs:205–215에서 규칙 없는 등록은 기존 행을 덮어쓰지 않는다. 이관 보정과 정상 견적 계산을 분리해 유지한다.

### LD-26 — 상태 변환 명령과 DB 저장 구분

- rules/mod.rs:448의 migrate_workflow → legacy_migration.rs:19–144는 입력 상태를 재조정한 뒤 결제·후불 승인·대기/출력 상태에 따라 4단계, 안내만 있으면 3단계, 나머지는 0단계로 설정한다. 승인 표식·송하인·운임 정보를 갱신하고 출력 완료 건은 보관 처리한다. 기존 대기 주문은 출고지별 대기 항목을 추가하고 배송별 이벤트를 생성해 변환된 상태를 반환한다. 함수 자체에 DB 커밋은 없다.
- **운영 호출 미확인 / 미사용 후보.** migrate_workflow, migrateWorkflow, legacy_migration::, 기존 주문 상태 보존 문구 검색에서 시작·수동 실행 후 저장하는 운영 호출자를 확인하지 못했다. 동일 이벤트 ID는 거부하나 새 ID로 재호출할 때 전체 변환을 건너뛰는 완료 표시는 이 함수에 없다. 반복 실행 안전성이나 실제 중복 저장을 확정하지 않는다.
- crates/bando-data-access/src/workflow_state.rs:123–148의 migrate_with_backup은 기존 업무 묶음·배송 저장 구조를 분리하는 별도 함수다. 이미 활성인 경우 반환하며 백업과 트랜잭션 상태를 대조한다. 직접 참조 검색 결과는 workflow_sqlite_integration_tests.rs였다. 이를 LD-26의 운영 호출 증거로 쓰지 않는다.

**후속 검증** — LD-08/24의 고정 카탈로그 루트가 현행 상품 등록·인식 및 판매경로 연결에 필수인지 확인한다. 운임 회귀는 79,999/80,000/80,001원, 복수 출고지·퀵·도서산간·수동값, v2 운임 누락·비활성·버전 변경을 구분한다. amount_freight.rs:268, shipping.rs:1358,1590,1602의 테스트 보존. LD·P 집계 유지. 운영 소스·데이터·테스트 변경 없음.

## 3단계 11차 — 상품·인식·저장 경로와 전체 후보 대조

기준 main `c4a363e`에서 기존 세 경로의 Rust 260개(27+120+113)를 경로순 16개씩 16묶음과 마지막 4개로 다시 조회했다. 업무추적표의 145–260번 경로와 대조했다. 검색 인덱스는 파일명과 호출 후보 탐색에만 사용했다. 조사 중 main이 `e493e2e`로 1커밋 진행되어 차이를 확인하고 변경된 input/mod.rs를 재조회했다. 전화번호 편집과 실행 취소 호환이며 아래 업무 판정에 영향이 없었다. Windows UI·실제 저장·운영 데이터 확인은 수행하지 않았다.

### P-02 — LD-08/15/16/21/24

**고정 상품군의 적용 범위.** category_assignment.rs:17–54,84–119에서 사업자에 유효한 legacyCatalogKey가 있으면 사업자 ID보다 먼저 사용한다. 없으면 사업자 ID를 쓰므로 신규 사업자 모두에 BANDOSTAND/BANDOMALL이 필수인 것은 아니다. catalog 문자열이 없는 상품은 DEMO 변형을 제외하고 BANDOSTAND로 해석한다. 명시적 빈 문자열과 누락은 다르다. 기존 참조가 있으면 가상 루트를 만들며 사업자와 키가 같을 때 사업자 이름을 쓴다. businessProfiles 키가 아예 없는 과거 입력에서만 기존 루트로 상품군을 해석하는 분기가 있다. 빈 배열은 이 예외가 아니다.

- **등록·저장** — product_manager.rs:1152,2453, product_excel.rs:76,144, catalog_clients/editor.rs:25–32, registration_preview.rs:142, product_sync_preview.rs:162 → 공통 상품군 해석. product_commands.rs:373–390,524–541,699–724와 category_assignment.rs:109–119,243–270은 신규 상품의 등록 상품군, 기존 catalog 변경 금지, 분류 트리 변경을 검증한다. settings_store.rs:478 → settings_view.rs:1614–1619,1689–1697은 기존 상품군 선택을 실제 표시한다. settings_commands.rs:1784–1796은 기확정 키와 사용 중인 참조를 보호한다. 상품 키만 일괄 치환하면 분류·사업자 보호 조건과 충돌한다.
- **판매경로 일회성 연결** — product_commands.rs:282–335는 구 키별 활성 사업자 한 곳과 새로 연결된 예약 경로를 확인한다. 상품에 salesChannelIds 키가 이미 있으면 null·빈 배열도 그대로 두며, catalog가 없을 때 위 표시용 BANDOSTAND 기본값을 연결 근거로 쓰지 않는다. 복구 시 백업과 달라진 상품도 제외한다. 현행 명시 v2 선택은 sales_channel_decision.rs:159–170에서 별도 판정한다.
- **인식 결과에 개입하는 조건** — recognition/mod.rs:1001 → recognition/model.rs:1745–1760,1455,1481–1493. 반도 단서가 있고 등록 브랜드·명시 선택·색상 충돌·별칭 등 우선 근거가 없으며 두 구 상품군만 같은 범위·우선도와 분류 조건으로 동률이면 BANDOSTAND 후보만 남긴다. 1777–1789의 사업자 동률 분기에도 예외가 있다. category_evidence.rs:46–49는 구 루트가 존재하면 고정 브랜드 단서를 추가한다. 이는 5차의 categories 누락 시 문자열 분해와 독립적이며 정상 배열에서도 가능하다. 잘못 선택된 실제 주문은 미확인이다.
- **명령과 검증 분리** — category_manager.rs:514–543 → product_commands.rs:670–704의 변경·삭제 명령은 현행 경로다. legacy_add_category·legacy_rename_category는 catalog_clients.rs:307–308과 categories.rs:346–348의 디스패치 외에 260개에서 직접 호출을 찾지 못했다. Tauri lib.rs:313–336의 business_core_call은 계산 결과를 반환하며 state_save는 별도 revision 검사와 storage.rs:36–46,702–731의 전이 검증을 거친다. 임의 외부 호출 또는 이 저장 검사가 모든 잘못된 형식을 막는다고 단정하지 않는다.
- **대표색상만 보유한 그룹** — model_group_manager.rs:335–363은 재지정 안내를 표시한다. model_groups.rs:31–34,57–94에서 대표 ID가 없어도 대표색상이 있고 멤버가 2개 이상·중복 없음이면 해당 두 진단이 생기지 않는다. 다른 충돌 검사는 유지된다. 대표 ID가 있으면 멤버 자격과 대표 포함을 확인한다. gateway.rs:745, settings_commands.rs:1013의 명시 저장 검증과 validation_gate.rs:103–112 → validation_policy.rs:12–26의 전후 비교를 구분한다. 후자는 동일한 고유 진단과 동일 증거만 유지로 인정한다. 대표 재지정 안내가 무조건 저장 차단을 뜻하지 않는다.

### 사용자 증상 7개 교차 판정

| 증상 | 소스 판정과 재현 조건 |
|---|---|
| R-01 등록했는데 B2B 등록 필요 | sales_channel_decision.rs:159–180,211–241은 명시 v2가 없는 경우 v2를 구 자동 후보에서 제외한다. 상품 판별이 끝나고 적격 구 B2B가 0개면 NO_CHANNEL이다. workflow_issues.rs:416–429에서 상품 연결 누락·공통 경로 없음과 다른 문구다. 현행 경로만 등록한 상태에서 고정 버튼과 명시 v2 버튼을 비교한다. |
| R-02 대리점 납품 (기존) | main.rs:246–276에서 대응 행이 불충분하거나 미연결 사업자가 남으면 고정 버튼을 유지한다. 표시 경로와 이름까지 겹치면 (기존)을 덧붙인다. 단순 문자열 중복 제거로 해결하지 않는다. |
| R-03 이관 확인 필요 | settings_view.rs:1806–1811의 표시는 예약 미완료 행 조건이다. settings_commands.rs:220–247은 근거 있는 사업자·송하인·계좌·운임만 보완한다. 표시 문구만으로 기본 출고지 누락이나 특정 실패 원인을 역추정할 수 없다. |
| R-04 처리 카드 부가세 별도 | workflow_board_ui.rs:365–370은 포함 수가 0이면 None, 489–498,560–566도 전부 별도면 None을 넘긴다. 해당 카드에서 문구 노출 근거 없음. main.rs:8954–8960,9323–9331,9926–9939의 상세 합계, workflow_preview.rs:222–224와 output/messages.rs:271의 문구는 별도다. 전체 문자열 삭제 금지. |
| R-05 이름만 있는 구 송하인 | sender_profile.rs:36–49와 settings_commands.rs:291–309는 불완전한 행을 자동 등록하지 않는다. settings_view.rs:2069–2079는 기본 상호와 다른 이름만 있어도 임시로 보여준다. 이름만 반도스탠드이면 다른 근거가 없을 때 표시에서도 빠진다. 원본 삭제 증거는 없지만 부분 입력을 현행 구조로 한 번 옮기는 요구는 충족하지 못한다. |
| R-06 수정 후 역투영 | 6차의 sender_profile.rs:141–157에서 현행 프로필을 구 필드에 다시 쓴다. 재시작 시 구 값이 현행 수정값을 항상 덮는다는 증거는 없다. 두 방향을 별개로 검증한다. |
| R-07 이력 보존 | daily_settlement_manager.rs:157–165 → history.rs:146–177 → settlement.rs:197–254의 과거 결산 보완, excel_aggregate.rs:189,234의 회신 연결 재확인, 8·9차의 출력 보완은 보존한다. 집계 작업 상태와 원본 회신을 구분하고 실제 데이터 불변은 실행 전까지 미검증이다. |

### 3단계 통합 판정 — LD 36개와 P 6개

이 표는 1~11차의 정적 판정을 통합한다. 최초 OPEN 표는 발견 이력이다. 사용자가 겪은 사건의 재현이나 구현 완료를 뜻하지 않는다.

| 단위·소유 LD | 현행 영향 / 조건부 / 보존 | 최소 변경 경계와 필수 회귀 |
|---|---|---|
| P-01 · 01,05,09,12,29,35 | 일반 저장 시 역투영 확인. 구 회사 연락처 소비와 이름만 있는 입력의 미이관은 조건부. 35는 기존 테스트다. | 현행 프로필과 확정 송하인 우선. 입력 일부만 있어도 잃지 않고 중복·충돌 시 임의 병합 금지. 구 연락처와 현행값이 다른 상태에서 저장·재시작·과거 출력 대조. |
| P-02 · 08,15,16,21,24 | 사업자 키·인식 동률 처리에 구 ID 사용. 15는 운영 호출 미확인, 16은 조건부 검증, 21은 배열 유무에 따라 분기. | 기존 상품·변형·분류 ID 및 연결 보존. 동명 모델, 명시 브랜드, 분류 누락/빈 배열, 기존 그룹 재저장, 구 엑셀 읽기 검증. |
| P-03 · 02,03,04,06,10,13,30,34,36 | 고정 버튼·비v2 후보·기존 편집 분기 확인. 06은 시작 이관, 34는 신규 DB 표시, 36은 이관 테스트. 10의 settings_layout.rs:668–671은 테스트이며 실제 높이 분기는 301–314와 settings_view.rs:1871이다. | 사업자·경로 ID를 명시 유지. 이관 완료 전후 버튼 수, 신규 빈 DB, 명시 v2와 미선택, 중지·삭제 후 재시작, 판매경로별 인도 방식 확인. |
| P-04 · 14,17,18,19,23,28,31,32,33 | 비v2 직접발송에서 구 운임과 2단계 처리 가능. 현행 B2C와 구분. 14 기존 수동 운임 보완, 28 삭제·원문 명령은 운영 호출 미확인. 일반 업무의 구 승인 초기화는 31과 구분한다. | 등록 운임·이관·표시를 함께 검증. 79,999/80,000/80,001원, 분할 출고·퀵·직접 인계, 계좌·외부 결제, 2/4단계, 중복 출력, 기존 승인 불변. |
| P-05 · 07,20,27 | 260개에서 legacyIds 직접 참조는 pricing_basis.rs:111–131, recognition/mod.rs:5369–5427, pricing.rs:49–81 세 파일이다. 인식 단가·견적·캐시 근거가 연결된다. | 현행 override 우선. 구 키만 있는 값과 복수 충돌, 수동/자동 혼재, 0원·누락, 등록 등급 단가를 함께 확인. 캐시 무효화와 확정 단가 보존. |
| P-06 · 11,22,25,26 | 11 로컬 복원과 운영 저장 분리. 22 과거 결산 읽기 보존. 25 정상 v1 확정에서 구 주소 허용 제외. 26 상태 변환 명령의 운영 저장 미확인. | 작업본 원문·유형·ID 참조 및 revision 보호. 버전 누락, 과거 작성일 대체, 신규 확정·정정·삭제 구분. 기존 원장 재작성 금지. |

**호출자 재검색.** 260개에서 legacy_add_category, legacy_rename_category, migrate_workflow, apply_order_raw_edit, apply_raw_correction, delete_order 문자열의 운영 호출을 확인하지 못했다. validate_reception_boundary 명령 호출은 테스트에서 확인했으며 내부 함수는 주문 편집에 사용된다. 외부 문자열 조합 호출까지 배제할 수 없어 삭제 근거로 쓰지 않는다. 신규 송하인 독립 재검증은 6~7차 범위를 유지한다.

**LC-01~26 보존 경계.** 백업·복구·원장 및 테스트(01,08,10,17,22~26), 회신·출고·편집·영수증·운임(02,03,16,18~21), 명시 가져오기·레이아웃·이미지·거래처명(04~07), 표시·검색·학습 호환(09,11~15)을 일괄 삭제 대상에서 제외한다. LC-06은 packaging/main.rs:137의 images 옵션과 main.rs:12144–12145의 기능 플래그가 필요하며 product_images.rs:239–265에서 디버그·테스트는 건너뛴다. 설치본 활성 여부는 미확인이다. LC-14의 recognition/features.rs:858–865는 구 레이아웃이 하나일 때 학습 패턴 키를 생성하는 실제 호출이다. 기존 학습 자료 호환과 주문 단가·상품 선택 정책을 분리한다.

**종결 범위.** 기존 260개 대상 재검색과 LD-01~36 정적 분류·수정 단위 배정 완료. 운영 발생 건수, 외부 동적 호출, 설치본 기능, 화면 재현, 원장 불변과 회귀 통과는 미검증이다. 다음은 승인된 경우에만 기존 P 단위로 구현·실행 검증한다. 별도 감사 프로그램·새 엔진·새 브랜치·운영 코드·데이터·테스트 변경 없음.

## 11차 당시 실행 순서 및 종결 조건

1. **260개 1차 정적 파일 조회 완료.** 11차에서 최초 1~9차 고위험 파일을 포함해 재조회했다.
2. 11차의 명령명·분류·인식·판매경로 재검색 결과를 참조한다. 호출 미확인 항목은 실행 근거 없이 삭제하지 않는다.
3. 각 LD 항목에 원인, 현행 대상 필드/함수, 수정 범위, 영향을 받는 호출자, 보존 대상, 최소 회귀 시나리오를 기존 R 기록과 11차 통합표로 연결한다. 중복 원인은 동일 P 단위로 유지한다.
4. **260/260 1차 정적 조회 완료**와 후보별 호출자·원인 검증 및 실제 수정 완료는 서로 별도 판정한다.
5. PATCH/STATIC/UNIT/ACTION/CI/WINDOWS·VISUAL/운영 데이터 안전성을 독립 판정한다. 이 문서 작성만으로 검사 PASS·수정 완료를 선언하지 않는다.

**11차 당시 판정: 1단계 260개 정적 파일 조회 완료(100%), 2단계 원인 7개 작업군 예비 통합, R-01~R-07 주요 호출부 확인, 3단계 1차 통합 계획 완료(36 LD / 6 수정 단위), 3단계 11차 대상 260개 재검색·36개 정적 분류 완료, 외부 동적 호출·운영 재현 미검증, 운영 의존성 제거 미착수, 실제 테스트 미실행.**

## 12차 · 현행 최초 확정 저장과 접수 대체 범위 (기준 a15a4a8)

소스 수정 허용 후 기존 11차 판정을 보완한다. 11차 말미의 미착수 표기는 당시 상태다. 운영 DB와 과거 원장은 열거나 변경하지 않았다.

- P-01/P-06 부분 수정. 현행 최초 확정에서 편집 검증을 거치지 않은 SQLite 저장이 주문·배송별 송하인 불일치를 독립적으로 검사하지 않았다. rules/validation.rs의 기존 계산·비교를 공유하고 reception.rs에서 확정 조건 검사 직후 호출한다. workflow.rs는 배송별 결과가 없으면 작업본에 남은 맵을 제거한다. 기확정 주문의 배송별 스냅샷 변경도 차단한다. 기존 기록을 현행 설정으로 다시 계산하지 않는다. 실제 운영 오기록 발생 여부는 미확인.
- workflow_sqlite_integration_tests.rs에서 현행 최초 확정의 두 필드를 각각 변조해 송하인 오류와 저장 전 전체 스냅샷 동일성을 검사한다. 정상 확정 및 기존 정책·결제 검사 유지.
- P-03/P-04 대체 판정. egui-app/src/main.rs의 intake_routes → start_intake_route에서 입력 수단은 공통이다. 신규 버튼은 사업자·채널 ID를 고정하고 고정 버튼은 둘 다 비운다. sales_channel_policy.rs의 compatible_legacy_intake_route는 거래 유형·송하인과 택배/퀵 지원을 확인한다. 대리점 납품은 직접 인계 추가 가능. 연결이 유효하고 대상 사업자가 모두 포함되면 이미 고정 버튼이 제외된다. 활성 연결의 숨김도 유지된다.
- 직접발송 이관 기본값은 PARCEL_QUICK이다. 택배 전용은 테스트에서 설정을 바꾼 경우이며 실제 운영 차이를 확인한 것이 아니다. settings_commands.rs의 이관은 비활성 행을 만들고 사업자·송하인·기존 운임표가 확인되면 정책을 채울 수 있다. legacySalesRoutesMigrated가 true여도 활성화 보장은 없다. 사업자 누락 검사는 B2B 한정이다. 일부 판매자 누락이나 이관 연결 없는 동명 독립 채널은 귀속이 달라진다. 비v2 직접발송은 운임·결제 절차도 다르다. 따라서 이름만으로 삭제하지 않았다. 신규 초기화 완료·과거 근거 없는 DB에는 고정 버튼이 없다. 정책상 차이가 남은 구 경로의 신규 입력 허용 여부는 별도 판단이 필요하다.
- P-05 미반영. 시작 시 판매경로 이관 오류가 나도 앱은 계속 실행된다. 여기에 특가 이전을 묶고 구 키 조회부터 제거하면 실패 시 도매가 적용 위험이 있다. 미이관·충돌 상태의 자동 가격 확정을 막고 과거 조회를 유지하는 검증이 필요하다.
- P-01 구 필드 역투영(편입 후 구 입력값 유지 불필요, 과거 확정 기록은 보존), P-02 식별·인식 동률, P-03/04 비v2 처리, P-05 특가, P-06 나머지 항목은 완료로 판정하지 않는다. 미호출 후보는 삭제하지 않았다.

검증용 사본에서 최종 후보 데이터 접근 계층 761 통과·5 제외, SQLite 업무 통합 45 통과·1 제외, egui 필터(intake_route, sender_snapshot, first_confirmation) 합계 2 통과. 앞선 특가 시안 포함 egui 전체는 1,628 통과·45 실패·6 제외. 최종 후보 전체 UI, Native CI, 운영 재현은 미판정.

## 13차 · P-03 고정 접수 버튼과 복원 분기 제거 (기준 0562811)

- 사용자 결정에 따라 12차의 조건부 유지 판단을 변경했다. 신규 접수는 이관 표시·과거 사업자 키와 관계없이 등록된 현행 판매경로만 사용한다.
- egui-app/src/main.rs의 intake_routes에서 대리발송·대리점 납품·직접발송 고정 버튼 생성, 동명 (기존) 표기, 미연결 사업자·정책 차이·비활성화에 따른 복원 분기를 제거했다. 활성·표시·현행 정책·사업자/경로 ID와 기존 경로 검증을 통과한 항목만 등록 순서로 표시한다. 비어 있으면 기존 설정 안내를 사용한다.
- start_intake_route에서 경로 없는 클릭 분기를 제거했다. 클릭 시 다시 검증하고 빈 작업본 재사용 시 두 ID를 교체해 단가 미리보기와 동기화 상태를 초기화한다. 클립보드·폴더·캡처·직접 입력이 같은 버튼 목록을 사용한다.
- 기존 테스트를 유지하며 비활성화, 숨김, 삭제, 택배 전용, 일부 사업자 누락, 동일 이름, 동종 경로 전환 및 클릭 직전 비활성화를 검사했다. gateway.rs의 검사는 필수 ID 쌍으로 변경했다. egui 필터 intake / initialized_directory / folder_target / folder_retry 합계 10 통과, 0 실패. 전체 UI와 Native CI는 미판정.
- 이관과 상품·설정 검증에서 쓰는 연결 정보는 유지했다. 과거 기록 읽기, 기존 작업본, 운영 데이터 변경 없음. 비v2 저장·운임·결제 잔여 경로와 P-01 등은 별도 미완료다.

## 14차 · 운임 저장 충돌 안내 문구

- freight_manager.rs에서 운임 저장 충돌 시 원인과 조치 방법을 두 줄로 안내한다. “운임 책정 기준이 변경되었습니다.” / “편집을 취소한 후 다시 시도해 주세요.”
- 문구만 수정했다. 충돌 판정 범위, 입력 유지와 재조회 동작은 동일하다. P-04 운임·결제 의존성 제거는 별도 미완료다.

## 15차 · 토스트 안내 전수 점검과 작성 지침 (기준 957e5a8)

- egui-app/src에서 회귀 검사 파일을 제외하고 floating_notice의 publish·publish_from·sync 호출 114곳과 copy_text 호출 8곳을 검색했다. 갱신·해제·같은 문구의 반복 호출을 포함한 호출 수다. 동적으로 조합되는 문구의 총개수나 화면 재현 횟수가 아니다.
- 접수·주문 확정·자동 저장·거래처·상품·분류·운임·결산·엑셀·설정·복사 알림을 대조했다. 저장 완료 후 후속 처리 실패, 결과 미확인, 자동 진행, 입력 확인을 구분했다. 기존 공통 오류 표시기에서 내부 식별자 노출을 줄이고 실제 알림 출처별 안내를 보완했다. 업무 규칙과 저장 조건은 유지했다.
- AGENTS.md에서 docs/egui-ui-design-contract.md의 ‘토스트 알림 작성 지침’을 연결했다. 기존 문구가 명확한 곳은 유지했다.
- 격리 사본에서 공통 오류 표시 단독 검사 7개 통과. 최종 egui 선별 검사 44개 통과(단독 검사와 중복 포함). 전체 Native CI·실제 화면 배치·모든 동적 오류 조합은 미검증이다. 운영 데이터는 변경하지 않았다.
