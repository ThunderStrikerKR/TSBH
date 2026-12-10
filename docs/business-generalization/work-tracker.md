# 전체 사업 범용화 업무추적표

기준일: 2026-12-10. 이 문서는 반도 전용 업무 프로그램을 독립 사업자가 사용할 수 있는 프로그램으로 전환하는 범용화 작업의 단일 추적표다. 인식·학습 추적표와 별개이며, 범용화의 상위 목표와 잔여 업무를 차수 간 유지한다.

## 운영 규칙

- 상태: 소스 반영 / 진행 / 미종결 / 사용자 보류 / 종결. 소스 반영은 자동 CI 및 실사용 통과를 뜻하지 않는다.
- 각 작업의 실제 커밋, 기존 자동 CI 결과, 실제 잔여 차단 조건을 이 표에 갱신한다. 이미 통과한 검사를 반복하거나 별도 검증 업무를 만들지 않는다.
- 확정 주문, 최초 송하인, 기존 안내·입금·배송·출력 원장 및 원본 파일을 보호한다. 자동 대량 이관 금지. 기존 설정의 명시적 가져오기와 저장 방식을 유지한다.
- 기존 공통 Rust 업무 엔진, SQLite 트랜잭션, egui 공통 컴포넌트를 재사용한다. 수동 CI, 과잉설계 및 Work 모드는 사용자 지시에 따라 금지한다.
- 카페24 운영 코드 통합은 별도 승인까지 보류한다. 독립 주문 입력과 Excel 경로가 쇼핑몰 연동에 의존하지 않도록 한다.
- 기존 계획의 카페24 2-07과 가격 등급 2-07 번호 중복은 별도 CAFE24 항목으로 분리하여 추적한다. 아래 GEN 식별자는 추적용이며 기존 계획 번호를 변경하지 않는다.

## 상위 업무

| ID | 업무 | 상태 | 근거/잔여 |
|---|---|---|---|
| GEN-01 | 독립 브랜드 및 프로그램 정체성 | 사용자 보류 | 사용자 결정 필요 |
| GEN-02 | 복수 사업자·계좌·송하인·판매처 등록 | 소스 반영 | 2-01~2-04, 실제 업무 연결은 GEN-05 |
| GEN-03 | 가격 등급 범용화 | 소스 반영 | 2-07 |
| GEN-04 | 독립 출고지 및 배송 업무 범용화 | 소스 구현 종결 | 265~267차, 2-08~2-11, 2b73a53b; 전체 CI 최종 통과로 간주하지 않음 |
| GEN-05 | 사업자·판매처별 업무 통합 및 기존 데이터 호환 | 소스 반영 | 5/5 소스 반영 및 GEN-05 관련 CI 책임 12/12 증거 확보. 271차 최적화 관련 CI 책임 10/10 증거 확보 및 CI 종결. 기존 실사용 조건 미확정으로 최종 종결 보류 |
| CAFE24 | 인증·복수 쇼핑몰 및 주문·상품·배송 통합 | 사용자 보류 | docs/cafe24/README.md 연구 결과 유지, 운영 코드 통합 금지 |

## GEN-05 세부 업무

| ID | 업무 | 상태 | 근거/잔여 |
|---|---|---|---|
| GEN-05-01 | 주문 사업자·판매처 식별 확정 | 소스 반영 | 08251f3e |
| GEN-05-02 | 접수 선택 및 미확정 주문별 보존 | 소스 반영 | 747ce8d5 |
| GEN-05-03 | 계좌·송하인·자동 메시지·상호 연결 | 소스 반영 | 5effe902; 최초 상호 보존, 기존 계좌·송하인 엔진 유지 |
| GEN-05-04 | 기존 설정·주문 호환 및 기본 사업자 추천 | 소스 반영 | 4816a08e: legacy 기본 계좌 가져오기, 거래처 기본 사업자 인사말/선택 표기, 확정/미확정 잠금 구분. 사용자 명시적 이관만 허용 |
| GEN-05-05 | 사업자별 주문 내역·매출·결산 연결 | 소스 반영 | 423c0891: 저장된 주문 ID 기반 전체/미지정/사업자·판매처 조회, 접수일 청구 및 입금일 배송 배분 집계. 과거 원장과 전체 결산 유지 |

## 자동 CI 및 잔여 조건

- 5effe902 기존 자동 CI 조회: 7 성공, 6 실행 중, 확인된 실패 0. 완료되지 않은 실행은 통과로 판정하지 않는다.
- 본 문서 도입 커밋: 자동 CI 결과 미확정. 기존 자동 CI의 실제 실패만 후속 회수한다.
- 운영 DB의 실제 레코드는 일괄 변경하지 않았으며 실사용 화면은 이 단계에서 확인하지 않았다.
- 271차: GEN-05-05 소스 반영. 기존 단일 날짜/기간 조회와 결산 엔진 재사용. 사업자/판매처 미지정 기록은 현재 설정으로 추정하지 않는다. 입금은 전체 결산에서 원본 전액을 유지하며, 범위별 결산은 입금일 기준 실제 배분액만 배송 건→주문 ID로 귀속한다. 미배분액은 전체 결산에만 남긴다. 동일 입금의 서로 다른 범위 귀속을 전액으로 중복 합산하지 않는다. 조회 전용이며 운영 DB·확정 주문·입금 원장의 변경 없음.
- 271차 최초 회수 시점: 5effe902 성공 9, 실행 중 1, 취소 3, 실패 0; 4816a08e 성공 6, 실행/대기 6, 실패 0. 이번 변경의 자동 CI 및 Windows 실화면 미확정. 별도 신규 검사 또는 수동 CI 미실행.
- 271차 종결 심사: 08251f3e / 747ce8d5 / 5effe902 / 4816a08e / 423c0891 구현 커밋 및 변경 범위를 기존 업무와 대조했다. 5개 소스 반영 상태 유지. 확정 주문/원장 보호는 소스 구현 근거이며 실제 운영 검증 성공으로 승격하지 않는다.
- 423c0891 기존 push 자동 CI 회수: 성공 5 (48507896563, 48507896686, 48507896560, 48507896503, 48507896483), 실행 중 4 (48507896469, 48507896523, 48507896580, 48507896488), 취소 3 (48507896621, 48507896712, 48507896499), 실패 0. 실패 원본 로그 회수 및 결함 수정 대상 없음. 취소는 PASS가 아니다.
- 종결 보류 근거: 최신 대상 커밋의 미완료/취소 자동 CI 및 실제 Windows/운영 검증 증거 미확보. 기존 검증 기준 유지; 신규 검사·빌드·수동 CI·운영 DB 변경 없음. 현재 심사는 커밋 변경 범위 및 확보된 CI 결과 기준이며 실사용 통과를 뜻하지 않는다.
- 271차 잔여 회수: 48507896523 접수/SQLite 및 48507896580 셀 이동 성공 확인. 48507896469 Windows 컴파일과 48507896488 거래처/공장 XLSX 실행 중. 423c0891 누적 7 성공 / 2 실행 중 / 3 취소 / 0 실패. 앞서 성공한 5개는 재조회하지 않았다.
- 취소 검사 후속 증거: 48508099938 egui 상호작용/관리/업무 회귀 대기(c0a9344d), 48508201212 Rust 출력/디스패처 실행 중(0a5ec030), 48508396386 의존성 보안 실행 중(c97d64af). 앞선 보안 후속 48508099910 및 48508201213 취소. 성공 증거 아직 없음.
- 소스 동일성: 423c0891→1f57069a 비교 결과 운영 소스/의존성 파일 변경 없음. 270차 CI 변경(.github/workflows/egui-manual-classification-check.yml, .github/workflows/migration-output.yml, scripts/ci-precision-scope.sh) 및 문서 변경 존재. 후속 검사 성공 시 기존 검사 책임 및 실행 범위의 일치 여부를 확인한 뒤에만 대체 증거로 인정한다. 지금은 대체 PASS 없음.
- 이번 회수에서 실패 원본 로그 대상과 확정 소스 수정 대상 없음. 기존 최종 종결 보류 유지. 신규 검사·수동 CI·추가 빌드·운영 데이터 변경 없음.
- 271차 후속 5개 재회수: 48507896469, 48507896488, 48508201212, 48508396386 실행 중 / 48508099938 대기. 신규 완료·실패 없음. 원본 실패 로그 및 수정 대상 없음. 기존 성공 7개 미재조회.
- 검사 책임 대조: 423c0891→c97d64af 변경은 CI 및 문서뿐이다. 의존성 보안 워크플로와 운영/의존성 소스 동일. egui 회귀의 변경은 recognition 연구 범위 분기 및 관련 보고서 조건이며, Rust 출력/디스패처는 독립 출력·규칙 fixture 유지, 공유 모듈 테스트를 통합 lib로 이관, 인식 중복 실행을 조건부 분리한다. 실제 완료 로그/실행 범위 증거가 없으므로 대체 PASS는 아직 인정하지 않는다. 270차의 검사 책임은 변경하지 않는다.
- 271차 지정 잔여 5개 종료 결과: 48507896488 거래처/공장 XLSX 성공. 48507896469 Windows 컴파일, 48508099938 egui 회귀, 48508201212 Rust 출력/디스패처, 48508396386 의존성 보안 모두 취소. 원래 423c0891 기준 누적 8 성공 / 4 취소 / 0 실패 / 0 실행 중. 기존 성공 7개 미재조회.
- 지정 후속 3개도 취소되어 기존 소스 동일성 및 검사 책임 대조를 재사용하되 대체 PASS는 0개로 유지한다. 실제 실패 원본 로그 및 확정 결함 없음. 운영 소스·DB·검사 정책 변경, 추가 빌드·수동 CI·신규 검사 없음.
- 271차 대체 증거 회수: 48509125388(56c86d67) Rust 출력/통합 디스패처 성공. 완료 Job의 독립 출력 fixture, 3도메인 통합 lib, 독립 가격·운임·부가세·업무 계약 실행 모두 success. 기존 270차 검사 책임 대조 재사용. 423c0891→56c86d67 실제 변경은 CI/문서 및 egui gateway/main/reception_service, recognition learning_profile/mod/recipient_projection; GEN-05의 Rust rules/output/business_scope 및 양쪽 조회 UI 구현 파일, 의존성 파일 동일. 통합 lib의 인식 소스는 변경되었으나 GEN-05 관련 출력·규칙 책임 성공 증거로 인정한다. 조건부 분리된 인식 독립 검사 5단계는 skipped이며 전체 기존 워크플로의 무조건적 대체 PASS로 승격하지 않는다.
- Windows 컴파일/egui 업무 회귀/의존성 보안의 다른 완료 성공 증거는 이번 조회 범위에서 없음. 신규 보안 후속 48509020692는 취소로 확인되었으며 PASS 아님. 이미 종결한 실행 ID와 성공 검사는 개별 재조회하지 않았다. 신규 실패 로그/확정 결함 없음.
- 원래 CI 8/12 성공 유지, GEN-05 관련 대체 책임 포함 9/12 확보(전체 기존 출력 워크플로의 분리 인식 책임 증거는 별도 미확정). 신규 검사·빌드·수동 CI·운영 소스/DB 수정 없음.
- 271차 잔여 3종 기존 완료 목록 회수: Windows 48510350222(cb1c12de), 48509125414(56c86d67), dependency 48509125416(56c86d67), egui 48509020773(bf3f7ebb) 모두 취소. 2026-12-10 08:46:59Z 이후 main push 완료 목록 조회 범위에서 새 성공/실패 없음. 종료 판정한 ID 개별 재조회 없음. 대체 PASS 추가 0.
- 분리 인식 책임 증거 승계(기존 docs/rust-migration/recognition-work-tracker.md 및 docs/ci-test-routing.md): 268차 48494371145(8be00a6c) recognition-core 전체 성공, manual-classification 57/57 성공의 당시 범위 보존. 270차 48508201212(0a5ec030) 원본 로그 기존 기록의 Hongcheon 1, reception 20, recipient 4, baseline experiment 1 성공 및 grid 취소/institution 미실행 구분 재사용(종료 실행 재조회 없음). 기존 48506918340(5c451d75)의 앞서 확인한 recognition-core 17/17 단계 성공 역시 해당 범위 보존. 5c451d75→423c0891 recognition 파일 자체 변경 없음, 단 rules/output/egui 변경 존재; 423c0891→56c86d67 recognition 소스 변경은 이미 대조됨. 이전 성공을 최신 전체 인식/업무 CI PASS로 확대하지 않는다. 분리 연구·인식 잔여 책임은 268/270차 및 주소 담당의 기존 판정 유지, GEN-05에서 신규 업무로 중복 생성하지 않는다.
- GEN-05 관련 CI 책임 증거 9/12 유지(원래 CI 8/12), Windows/egui/보안 3종 성공 미확보 및 기존 실사용 조건 미확정. 실제 실패/수정 대상 없음. 운영 코드/DB/검사 정책 변경 없음. 신규 빌드·수동 CI·신규 검사 없음.
- 271차 추가 완료 증거 회수: 기존 main push 완료 목록(423c0891 실행 시각 이후)에서 신규 대상은 의존성 보안 48510350292(cb1c12de) 취소 1개뿐. Windows/egui 신규 완료 없음, 성공/실패 추가 0. 기존 종료 ID와 성공 검사 개별 재조회 없음. 268·270차 증거 및 기존 소스 동일성 대조 유지; 신규 성공 후보가 없어 추가 소스 대조·실패 로그 회수·운영 수정 없음. GEN-05 관련 증거 9/12, 기존 원본 CI 8/12, 3종 및 실사용 조건 미확정으로 최종 종결 보류.
- 271차 최종 자동 CI 증거 회수: Windows 48511688142(a6256a94) success — category-assignment-contract 5/5, compile 23/23, design-ownership 10/10 단계 성공; integration-release-build skipped(별도 성공으로 간주하지 않음). egui 48510350193(cb1c12de) success — Windows manual-classification 57/57, recognition-core 18/18 단계 성공(고정 기준선 및 일반 인식 회귀 포함). dependency 48511688055(a6256a94) success — Python, 3 Rust lockfile audit, XLSX 자원 5 Job 성공; 조건부 lock mismatch 진단 skipped. 신규 완료 취소 48511234977/48510832117(보안), 48510831994(egui), 48510831941(Windows)는 PASS 아님. 신규 실패 없음. 기존 성공/종료 ID 개별 재조회·재실행 없음.
- 423c0891→cb1c12de/a6256a94 compare ahead: GEN-05 business_scope/rules history/output settlement/두 조회 manager 구현 파일 및 의존성 파일 동일. 별도 주소·인식/gateway/main/reception_service/review_panel/issues/manual_classification 및 CI·문서 변경 존재. Windows workflow 변경은 동일 검사 명령의 target/cache 재사용, egui Windows는 target/cache 재사용, recognition-core는 기존 270차 분리 조건; 이번 실제 recognition-core 전 18단계 success 및 Windows 57단계 success 확보. 보안 workflow 동일. 앞서 48509125388(56c86d67) 출력/통합 성공과 분리 recognition-core의 동일 recognition 모듈 소스(cb1c12de는 CI/cache 변경) 완료 증거를 GEN-05 관련 책임에 승계. 기존 연구 실험 및 별도 주소/인식 책임의 완료 판정은 담당 원장 유지. 전 커밋 전체 CI PASS나 최신 HEAD 전체 PASS로 확대 금지.
- GEN-05-01~05 소스 구현 5/5 및 관련 자동 CI 책임 12/12 증거 확보(원래 423c0891 실행 8 성공/4 취소 불변, 후속 4 책임 대체). 자동 CI 증거 회수 업무 종결, 신규 실패 원본 로그/수정 대상 없음. 기존 실제 Windows 화면(사업자·판매처 선택/조회) 및 실사용 결산 귀속 증거 미확보 상태는 유지. 공식 최종 종결은 기존 실사용 조건 확인 전 보류하며 신규 개발/검증 업무 생성·검사 기준 완화 없음.
- 271차 기존 실사용 조건 정리: 254~255차 접수/분석 저장·정상 종료·재시작·확정 주문 불변(48196550446), 실제 단일 팝업/취소·닫기/이름 정정·감사 저장(48206376738/48210608267/48214178601), 사용자 7/7 및 255차 직접 보고 3/3(다품목 하단 버튼·금액, 여백·정렬·입력, 드래그·호버·키보드) 기존 확인 범위만 승계. recognition-work-tracker.md 기존 기록 사용, CI/원본 캡처 재조회 없음. 기존 공통 조작은 다시 요구하지 않는다. 기존 증거는 271차 새 사업자/판매처 필터·결산 귀속 실사용까지 입증하지 않는다.
- 실제 미확인 조작 1(주문 내역): 이미 보유한 GEN-05 반영 실행본과 기존 주문 자료에서 날짜/검색 조건 유지, 전체→등록 사업자/판매처(필요 시 조합)→미지정→전체. 해당 ID의 주문만 표시, 기존 미지정 주문의 임의 귀속 없음, 이전 선택 결과 혼재 없음, 두 드롭다운 및 기존 표의 표시 정상 여부만 관찰. 해당 데이터가 없는 범위는 미확인으로 남긴다.
- 실제 미확인 조작 2(일일 결산): 같은 기존 실행본에서 입금 자료가 있는 날짜의 전체→사업자/판매처→전체. 기존 주문의 청구액 및 배송 배분 입금이 해당 범위만 표시되고, 미배분 또는 귀속 근거 없는 입금이 전체 결산에만 남으며 전체로 돌아오면 원래 금액 복원/중복 합산 없음과 새 필터/금액 표시 정상만 관찰. 기존 혼합/미배분 자료가 실제 있는 경우만 해당 분기 확인. 조회 전용, 입금 등록·확정 수정·출고·고객 전송 불필요.
- 자료/실행본 부족 시 기존 미확정 조건 그대로 보류. 기존 TEST DB/운영 자료의 읽기 전용 조회를 우선하며 신규 거래처/판매처/운임그룹/발주/입금 자료 생성, 운영 데이터 변경, 신규 빌드·검사·CI 금지. 사용자는 기존 조작 두 범위의 정상/이상/자료 없음만 보고하면 됨(이상 시 해당 화면/증상만). 자료 없음은 실패/성공 아님.
- 기존 order-history-tracking-copy-157.json 및 daily-settlement-90.json의 businessScope271 windowsVisual NOT_VERIFIED 확인. 과거 visualStatus FAIL 및 별도 formal 승인 이력 보존, 기존 사용자 검수나 CI 성공을 신규 화면 승인으로 확대하지 않는다. 현재 실제 결함 확인 0; 개발/관련 자동 CI 증거 회수 종결 유지. 위 두 기존 실사용 범위 미확정으로 전체 GEN-05 공식 종결 보류.
- 다음 작업: 이미 보유한 실행본과 기존 자료로 위 실사용 결과가 제출된 범위만 종결 판정한다. 추가 검증 업무/반복 검사/빌드/수동 CI 없음. 기존 사용자 승인 및 별도 배포 조건 유지. GEN-01/CAFE24 사용자 보류 유지.

## 전체 GEN-01~05 최적화 감사 (271차, 2026-12-10)

기준 소스 7d9a2b4853da4009b497b4fa14a97aea9dff51c3. 정적 비용 구조 감사이며 실측/CI 재실행 없음. GEN-01은 사용자 보류로 구현 최적화 판정 대상 없음. 기존 GEN-05 소스·관련 CI 종결과 실사용 미확정, 별도 주소/인식/카페24 책임 유지.

| 영역 | 확인한 비용 구조 | 우선순위/범위 |
|---|---|---|
| GEN-01 | 브랜드 미결정; 구현 성능 판정 불가 | 보류 유지 |
| GEN-02 | settings_view.rs 700~744: 매 paint 목록 및 연결 목록 clone, 변경 여부와 무관한 재구성. 654~698 출고지 canonical/clone 중복. settings_commands.rs 40~91 저장시 관계 검증 유지 | 낮음; UI 복제만, 검증 삭제 금지 |
| GEN-03 | pricing.rs 47~81 단일 tier 키 참조, 확정 보호 유지. 160~215 기존 재가격 경로 상품/옵션 선형 반복 탐색 | 낮음/기존 공통 비용; 실측 없는 새 가격 엔진/상시 인덱스 금지 |
| GEN-04 | shipping.rs 208~218, 228~292 출고지별 품목 재순회, combination_versions와 본문 상품/운임 규칙 재조회 및 JSON clone | 중간; 단일 호출의 출고지별 분류/참조 재사용 검토, 기존 키·정렬·동결 계약 보호 |
| GEN-05 | history.rs 146~199: 범위 제외 전 only_deleted_groups의 그룹×배송 순회, 포함 주문에서 동일 함수 재호출; 280~283 입금일 범위 active_shipments 중복 | 높음; 값 비교/날짜/삭제 검사 순서와 기존 의미 보존, 불필요 반복만 제거 |
| GEN-05 | settlement.rs 41~68, 70~90, 163~184: 주문마다 전체 입금/승인 및 승인 취소 이벤트 재순회, 운임의 배송 건 선형 탐색 | 높음(기존 엔진 병목, 이번 연결이 노출); 선택 배송 ID에 한정한 요청 단위 집계, 오류/중복 ID/금액 검사 및 max 차감 유지 |
| GEN-05 | daily_settlement_manager.rs 159~166: 한 상태를 두 JSON payload로 각각 복제; order_history_manager.rs 174~181: 전체 snapshot 복제 및 tracking metadata 전량 구성; business_scope.rs 51~69 전체 주문 두 번 순회, history poll 977에서 UI thread 계산 | 중간~높음; 동일 revision·전체 범위/과거 ID 보존, 기존 native 읽기 계약 재사용. 신규 저장소/전역 캐시 금지 |
| GEN-05 | workflow.rs 175~177 전체 draft clone(잠금 판정만 조정); main.rs 6953~6977, 7288~7289 paint마다 소형 directory metadata 두 번 복제/사업자 해석; settings_view.rs 105~146, 639~654 기존 이관 클릭 전 draft clone; automatic_full.rs 271~280 메시지용 settings 전체 clone | 낮음~중간; 필요한 참조/실제 동작 시점에 한정. 확정 상호/추천/이관 정책 유지 |

기존 gateway.rs revision 기반 metadata 갱신 및 LatestJob 단일 실행/최신 대기 교체·구세대 결과 폐기, 범위 필터의 read-only ID 비교, receipt_rows의 HashSet 귀속, 기존 가격·송하인·입금 정책은 보존. 자료 수/실측 시간 및 메모리 개선률 미확정. 실제 소스 수정·신규 검증·빌드·CI 없음. 이번 감사는 각 영역 주요 구현 경로 정적 확인이며 전 프로그램 성능 보증이 아니다. 개선 실행은 별도 사용자 승인 범위에서 기존 비용과 GEN 추가 비용을 분리하여 최소 변경한다.

### 271차 최적화 구현 1 — 결산 및 주문 이력 반복 탐색

- 승인 범위: GEN-01~05 감사 중 최우선 원장/배송 그룹 탐색. 기준 ab3358ce. 결산 대상 배송 ID의 입금·승인 집계를 요청당 1회 수행하고 승인 무효화 이벤트를 요청 내 집합으로 참조; 배송 운임 조회는 첫 일치 배송 건 참조를 재사용. 주문별 합산, 금액 검사, 중복 기록 ID 거절, 승인/입금 max 차감, 날짜 및 미배분 귀속 유지. 주문이 없을 때 누적 원장 검사 생략 동작 유지.
- 주문 이력 삭제 그룹 판정은 요청 내 그룹→주문 집합 1회 구성, 이미 제외된 삭제 그룹 재판정 제거. 입금일 조건은 기존 활성 배송 조건으로 해당 주문 ID 집합 1회 구성. 빈 검색어의 전체 원문 소문자 변환 생략. 기존 삭제/보관/입금 배분/가격/확정 보호 유지.
- 이 변경은 기존 소스/CI 종결 증거를 이력으로 보존하되 신규 수정 SHA의 자동 결과를 아직 성공으로 판정하지 않는다. 신규 검사/수동 CI/빌드 없음. 실측 절감률 미확정. 후속 변경은 아래 기록 참조. GEN-01/CAFE24 보류 유지.

### 271차 최적화 구현 2 — 스냅샷·출고지·접수·설정 비용

- GEN-05-05: 일일 결산은 동일 revision의 단일 스냅샷을 첫 native 읽기 이후 두 번째 payload에 소유권 이동(전체 state 및 historyRows의 추가 직렬화/복제 제거), directory/revision은 이동 전에 확보. 주문 내역 반환 배열 소유권 이동, 과거/등록 사업자·판매처 목록은 단일 주문 순회 및 borrowed ID/name으로 구성하고 기존 background fetch에서 계산. UI poll은 소유권 이동만 수행. 주문 내역의 상세/메모 등 기존 UI가 전체 state를 사용하므로 첫 native read payload 복제는 보존(별도 gateway 계약 변경/전역 캐시 불필요).
- GEN-04: 수취인 품목을 한 번 순회해 출고지별 참조 묶음 구성, 기존 STORE→FACTORY→신규 출고지 최초 등장 순서 및 등록 확인 유지. 운임 그룹 내부의 품목/운임 규칙 JSON 복제 제거. 조합 버전/현재 조합의 독립 일치 검사는 계산·기록 유효성 계약이므로 이번에 합치지 않음; 별도 측정 없이 상품 전역 인덱스 도입하지 않음.
- GEN-02/05-04: 설정 편집 목록의 소유권을 임시 이동·복원하며 참조 목록은 borrow, 기본 출고지의 미등록 기본값 비교 및 저장시 검증 유지. legacy 이관 가능 여부는 작은 조건 확인만 수행하고 클릭 이후에만 설정 복제·기존 검증. 실제 DB 이관 없음.
- GEN-05-01/02/03: 첫 확정용 draft 전체 clone 대신 기존 directory_context의 잠금 해석 옵션만 내부 분리(확정 주문 및 malformed order 거절 유지). 접수 메타데이터는 revision 갱신 시 settings wrapper를 1회 구성하고 paint에서 참조, 명시 선택 시 자동 추천명 계산 생략. 메시지 설정 전체 대신 payment가 실제 소비하는 템플릿만 복제. 인사말/계좌/송하인 기존 계약 유지. GEN-03 가격 엔진과 GEN-01 사용자 보류는 변경 없음.
- 수정 대상 소스의 기존 동작 보존은 정적 대조에 근거하며 새 자동 CI 성공/실측/실사용으로 승격하지 않는다. 이전 GEN-05 구현 및 관련 CI 12/12 증거는 이전 소스 이력으로 보존, 이번 최적화 SHA의 기존 자동 CI 결과 미확정. 신규 테스트 추가, 추가 빌드, 수동 CI, Work 모드, 운영 DB 변경 없음. 기존 테스트 fixture의 HistorySnapshot 필드 호환만 반영. 기존 실사용 2개 조건 그대로 유지.
- 잔여: 전체 업무 state의 첫 payload 복제 및 조합 유효성 중복 참조는 기존 계약과 실제 비용을 고려해 보존. 신규 엔진/전역 캐시/업무 재작성은 하지 않는다. 다음은 최적화 커밋의 기존 자동 CI 결과에서 실제 실패만 회수하며 신규 검증 업무를 만들지 않는다.

### 271차 최적화 무결성 종결 심사 (2026-12-10)

- 대상 6ba9e63a 및 d072f141 변경 전후 대조. 기존 자동 CI 최초 회수: 6ba9e63a 성공 4(48535460788 Release projection, 48535460873 terminology, 48535461200 history secret, 48535460943 unused), 취소 4(48535461208 security, 48535461314 reception, 48535460938 Windows, 48535460906 output), 실행 중 2(48535461769 XLSX, 48535461192 interaction), 실패 0. Release projection 완료 job의 full/scoped projection 및 pricing/message cache/freight 단계 성공 확인. d072f141 성공 3(48536311488 history secret, 48536311551 terminology, 48536311742 conditional layout), 실행 중 9(48536311520 security, 48536311529 freight, 48536311697 Windows, 48536311509 XLSX, 48536311483 cell navigation, 48536311524 Release projection, 48536311494 unused, 48536311710 output, 48536311487 reception), 대기 1(48536311513 interaction), 실패/취소 0. 이전 GEN-05 CI 12/12 재조회 없음.
- 실제 정적 결함 1: 전체 선택 배송 입금/승인 사전 집계가 서로 다른 주문의 복합 오류에서 먼저 표시되는 오류를 변경할 수 있음(첫 주문 승인 배분 오류, 후속 주문 입금 배분 오류 등). 사전 집계 성공 시 그대로 참조, 오류 시 기존 주문별 입금→승인→합산→운임 검증 경로로 돌아가 기존 오류를 반환. 정상 데이터 집계/성능 경로 유지, 검증 완화 또는 오류 무시 없음. 수정 SHA 자동 CI 미확정.
- 무결성: history 삭제 그룹의 모든 동일 ID 그룹 판정 및 배송 보관/입금일 활성 조건 동일, 배송 조합의 STORE/FACTORY/신규 최초 등장 순서와 상품별 규칙 및 JSON 출력 유지. 결산 단일 revision/입금일과 청구일 분리/미배분액/배송 ID 기준/승인 max 차감 유지. 기존 가격 엔진 미변경. 명시 사업자/판매처/확정 이름·잠금과 미확정 기본 추천 순서 유지. 설정 편집 배열 복원·기본값·클릭 승인 이관·템플릿 계약 유지. 기존 테스트 fixture 필드 적응 외 검증 변경 없음. 요청 지역의 임시 집합/참조만 사용, 전역 캐시·신규 엔진 없음. 실측 절감률 미확정.
- 병행 CI 및 주소 문서 변경 보존. 운영 코드 수정 1파일(결산 오류 순서만), 추적표 갱신. 신규 최적화/검증 업무, 추가 빌드, 수동 CI, Work 모드 및 운영 DB 변경 없음. 최적화 최종 종결은 수정 SHA와 기존 미완료 자동 CI의 유효한 완료 증거 전 보류. 이전 성공/취소 ID 재조회 금지. 기존 실사용 2개 조건 및 GEN-01/CAFE24 보류 유지.

### 271차 최적화 후속 자동 CI 증거 회수

- 6ba9e63a 신규 완료: 48535461769 XLSX success(실제 binary XLSX, 거래처 CAS/백업, 공장 원본 보호, 일일 Excel/SQLite, history 및 XLSX 10k/100k benchmark 단계 성공; 조건부 S08 skipped). 48535461192 interaction 실행 중. 누적 5 성공/4 취소/1 실행 중/0 실패.
- d072f141 신규 완료 성공 5: 48536311483 cell navigation, 48536311710 output/dispatcher, 48536311524 Release projection, 48536311494 unused, 48536311529 isolated freight SQLite. 신규 취소 4: 48536311513 interaction, 48536311697 Windows compile, 48536311487 reception, 48536311520 security. 48536311509 XLSX 실행 중. 누적 8 성공/4 취소/1 실행 중/0 실패. Output의 독립 fixture/3도메인 dispatcher/독립 가격·운임·VAT·workflow 단계 모두 성공, 조건부 분리 인식 5단계 skipped(기존 담당 원장 유지). Freight의 scoped hydration/parity, immutable history, confirmed ID, reconciliation/transactional reuse, before-image/full-ledger parity, migration/rollback, native v2 price/history/revision protection, 실제 SQLite gateway roundtrip 포함 12개 업무 단계 성공.
- 6e9f12b5 신규 완료 성공 4: 48536933382 terminology, 48536933407 history secret, 48536933444 unused, 48536933403 Release projection(전체/범위 synthetic projection 비교와 기존 pricing/message cache/freight 단계 성공). 48536933482 dependency security 취소. 48536933451 XLSX, 48536934415 output/dispatcher, 48536933412 Windows compile, 48536933427 reception 실행 중, 48536933392 interaction 대기. 누적 4 성공/1 취소/4 실행 중/1 대기/0 실패.
- 이번 신규 완료 총 15(성공 10/취소 5/실패 0). 기존 성공/취소 ID의 상세/로그 재회수 및 재실행 없음. 앞선 source-diff 무결성 대조 재사용. d072f141의 기존 업무 회귀 성공은 해당 SHA의 계약 증거이며, 결산 오류 우선순위 수정 6e9f12b5의 직접 검증으로 확대하지 않음. 최종 수정 SHA의 Release regression 성공은 확인했으나 복합 오류 순서의 직접 실행 증거 미확인; output/dispatcher 및 나머지 기존 검사 완료 전 최종 종결 보류. 성공 단계만으로 실제 속도/메모리 절감 수치 추정 금지.
- 실제 실패 원본 로그/잔여 확정 결함 없음. 운영 소스/DB 변경 0, 신규 최적화/검증 업무/빌드/수동 CI/Work 없음. 다음은 아직 미완료 기존 실행의 신규 완료 증거 및 취소된 책임에 대한 이미 존재하는 후속 성공 증거만 회수. 이미 종결 ID 반복 금지. 기존 실사용 조건 및 GEN-01/CAFE24 보류 유지.

### 271차 최적화 잔여 증거 추가 회수

- 이전 미완료 7개만 개별 상태 회수. 6ba9e63a의 48535461192 interaction 실행 중 유지(누적 5 성공/4 취소/1 실행 중). d072f141의 48536311509 XLSX 신규 성공(누적 9 성공/4 취소/0 미완료): 실제 binary XLSX, 업무 규칙, 거래처 CAS/backup, 원본 보호, 일일 Excel/SQLite 및 10k/100k 기존 benchmark 단계 성공; 조건부 S08 skipped. 6e9f12b5의 48536933412 Windows, 48536934415 output/dispatcher, 48536933427 reception, 48536933392 interaction 신규 취소 4개. 48536933451 XLSX 실행 중 유지(누적 4 성공/5 취소/1 실행 중). 신규 완료 5개(성공 1/취소 4/실패 0). 세 커밋 합계 18 성공/13 취소/2 실행 중/0 실패(33 실행, 검사 책임 수와 다름).
- 기존 MAIN push success 목록 최신 100개에서 의존성 보안 후속 성공 후보 없음: 최신 확인된 보안 성공 실행 48531830924(0450fb11, 11:05:42Z 생성)는 최적화 및 최종 수정 이전이므로 이번에 신규 대체 PASS로 채택하지 않음. 기존 성공/취소 상세 및 로그 재조회 없음. 후속 보안 성공이 확보된 경우만 동일 의존성/책임 대조 후 인정.
- 기존 업무 계약에 대한 d072f141 출력/운임/가격/SQLite/Release 성공 및 6e9f12b5 Release 성공 증거 유지. 이번 XLSX 성공은 d072f141의 실행 범위만 보강. 결산 복합 오류 우선순위의 직접 실행 증거 미확인 유지, 취소된 output/dispatcher를 PASS 처리하지 않음. 사업자 귀속 및 회계/입금·배송·가격의 기존 정적 대조 유지, 최종 수정본 전체 검증 종결 보류. 취소 자체는 소스 결함으로 보지 않음.
- 실제 실패/실패 로그/추가 수정 대상 없음. 소스 및 DB 수정, 신규 최적화/검증, 추가 빌드, 수동 CI, Work 모드 없음. 다음은 48535461192 및 48536933451의 신규 완료와 취소된 최종 수정 검사 책임에 해당하는 기존 후속 완료 증거만 회수. 기존 성공/취소 ID 개별 재조회 금지. 기존 실사용 조건 및 GEN-01/CAFE24 보류 유지.

### 271차 최적화 후속 대체 증거 회수

- 지정 미완료 48535461192(6ba9e63a interaction), 48536933451(6e9f12b5 XLSX) 모두 실행 중 유지, 신규 완료 없음. 원래 3개 최적화 커밋의 누적 18 성공/13 취소/2 실행 중/0 실패 유지.
- 최종 수정 이후 기존 main push 완료 목록에서 54d66ab7의 48537445032 Rust output/dispatcher 및 48537444840 reception/SQLite 신규 성공 2개. 6e9f12b5→54d66ab7 compare ahead: settlement/history/shipping/pricing/workflow/사업자 UI/의존성 파일 및 output/reception workflow 동일. 별도 recognition, gateway, preview_store, recognition_learning_store 및 보안 workflow/문서 변경 존재. 변경된 gateway를 포함한 후속 실제 Windows SQLite persistence, shared backup/restore, Rust reception boundary 3개 Job 성공; 선택적 image journal benchmark skipped. Output의 독립 fixture, 3도메인 dispatcher, 독립 가격/운임/VAT/workflow 단계 성공; 분리 인식 5단계 skipped, 기존 담당 원장 유지. 최종 수정의 output/reception 관련 검사 책임 대체 성공으로 인정(전 소스 동일/전체 CI 성공 아님). 결산 복합 오류 우선순위의 특정 분기가 실제 실행되었다는 직접 증거는 단계명으로 확인되지 않으므로 정적 보존 판정과 구분.
- 신규 후속 취소 4: 48537444872 Windows, 48537444893 interaction, 48537444864 및 48537255289 security. 보안 workflow에 270차 계열 cache/정확한 binary 선택 변경 존재, 성공 증거 미확보이므로 대체 PASS 불인정. 신규 실패 0, 기존 성공/취소 개별 상세/로그 재조회 없음.
- 6e9f12b5 관련 10개 원래 검사 책임 중 성공 4 + 후속 대체 2 = 6/10 증거 확보. 잔여 Windows compile, interaction, dependency security, XLSX 4개. 앞선 커밋의 성공 증거는 해당 범위에서 유지. 기존 실사용 두 조건 및 GEN-01/CAFE24 보류 유지. 실제 실패 및 소스 수정 대상 없음. 신규 최적화/검증 업무, 빌드, 수동 CI, Work 모드, DB 변경 없음. 다음은 지정 미완료 2개 및 아직 미확보된 최종 수정 책임의 신규 완료 증거만 회수; 이미 판정한 성공/취소 실행 반복 금지.

### 271차 연결 복구 및 최적화 잔여 증거 회수

- GitHub 연결 복구. 지정 미완료 48535461192(6ba9e63a interaction) 및 48536933451(6e9f12b5 XLSX) 모두 신규 성공. XLSX 실제 binary/업무 규칙, 거래처 CAS/backup, 공장 원본, 일일 Excel/SQLite, 기존 10k/100k benchmark 단계 성공; 조건부 S08 skipped. 세 최적화 커밋 자체의 누적 20 성공/13 취소/0 미완료/0 실패(33 실행). 기존 출력/접수 대체 증거 48537445032/48537444840 재사용.
- 6e9f12b5 이후 신규 완료 목록: 48538468109(0344de18) interaction 성공, 48537639270(feef2fe6) XLSX 성공(직접 48536933451 확보로 별도 상세 재회수 불필요). 48538441956/48537639071 Windows, 48538441859/48537639117 security, 48537639060 interaction 신규 취소. 48538468257 XLSX, 48538468340 Windows, 48538468139 security 신규 실패. 0344de18 interaction의 Windows 업무 단계 전체 성공, recognition-core 성공(조건부 sender diagnostic skipped). 6e9f12b5→0344de18 변경 범위 대조: 결산/이력/운임/가격/workflow 및 주요 범용화 화면 유지, settings_view에 별도 주소 연계 변경, 주소/인식/gateway/CI 변경 존재. 해당 후속 interaction 책임 증거 인정; 테스트용 gateway는 실제 운영 공개 경계를 대체하지 않음.
- 실제 실패 3개 Job 원본 로그(149123998102,149124030342,149124026581) 동일 E0425 4개 호출: reception_service.rs:353, manual_workspace.rs:554(2회),659. 공식 도서산간 locality 함수는 rules/mod.rs에서 이미 pub use하고 remote_delivery.rs에서 pub fn으로 존재하나, 비테스트 gateway가 사용하는 bando_data_access::native_rules 공개 목록에서 누락. 테스트 gateway가 직접 rules 모듈을 사용하는 이유로 interaction 성공과 운영 compile 실패가 공존. 기존 함수 re-export 1개만 복원(기존 주소/운임 판정·정책/검증 변경 없음). 별도 주소 차수 소스의 통합 경계 오류이며 271차 결산/업무 최적화 로직 수정 아님. Python 및 세 Rust lockfile 보안 감사 Job은 성공, XLSX-resource는 동일 compile 오류로 미실행; 전체 보안 성공 불인정. Windows 디자인/카테고리 성공, 별도 Release skipped. 기존 패키저 CMD 기대 실패 코드는 정상 PASS이며 별도 결함 아님.
- 6e9f12b5 관련 검사 책임 10개 중 8개 증거(직접 5, 대체 3): XLSX 직접 성공 및 후속 interaction 대체 성공 추가, 출력/접수 대체 유지. 잔여 Windows compile 및 dependency security, 그리고 후속 운영 경계 오류 수정 후 XLSX 책임의 정상 복원 증거 필요(이전 XLSX 성공 이력 보존, 최신 MAIN의 통과로 확대 금지). 결산 복합 오류 분기 직접 실행 증거 미확인 유지. 수정 커밋 자동 CI 결과 미확정. 기존 성공/취소 실행 개별 재조회·재실행 없음. 신규 최적화/검증/추가 빌드/수동 CI/Work/DB 변경 없음. 다음은 수정 커밋 이후 기존 자동 CI에서 세 실패 책임의 신규 완료만 회수; 이미 판정한 ID 반복 금지. GEN-01/CAFE24 및 기존 실사용 보류 유지.

### 271차 공통 함수 공개 수정 이후 잔여 CI 상태

- 0dbb66a0(2026-12-10 17:24:35Z) 기존 자동 CI 대상 3개: 48603763487 Windows compile, 48603763464 dependency security, 48603763577 native client/factory XLSX 모두 in_progress. 해당 시점 이후 MAIN push 완료 목록에서 세 책임의 신규 완료 0개(전체 완료 목록 6개, 대상 외 제외). 기존 성공/취소 상세·로그 및 이미 판정한 실패 로그 재회수 없음.
- 기존 8/10 검사 책임 성공 증거 유지(직접 5, 대체 3). E0425의 기존 함수 re-export 소스 수정 완료 상태 유지, 실제 운영 컴파일 오류 해소 및 XLSX 자원/업무 검사 복원은 완료 증거 전 미확정. 신규 실제 실패 0, 추가 수정 대상 확인 없음. 결산 복합 오류 분기의 직접 실행 증거 및 기존 실사용 조건 미확정 유지. GEN-01/CAFE24 사용자 보류 유지.
- 소스/DB 변경, 신규 최적화/검증 업무, 추가 빌드, 수동 CI 및 Work 모드 없음. 다음 회수는 위 3개 실행의 신규 완료 및 동일 책임의 기존 후속 완료 증거만 대상으로 한다. 미완료 상태이므로 최종 종결 보류.

### 271차 E0425 수정 완료 증거 회수

- 지정 미완료 3개만 신규 종료 회수: 48603763487 Windows compile success(0dbb66a0, 2026-12-10 17:31:54Z), 48603763464 dependency security cancelled(17:35:16Z), 48603763577 native client/factory XLSX success(17:32:18Z). 신규 성공 2/취소 1/실패 0. 기존 성공·취소 ID 상세/로그 재조회 없음.
- Windows compile Job 149356860744: 실제 current Windows egui source 컴파일 및 packager/CMD, native security boundary, image journal/archive, mandatory geometry/design/business transition/legacy/validation dependency/field/category/drag/brand 단계 16개 성공. design-ownership 149356862348 및 category-assignment-contract 149356864877 성공. integration-release-build 149356963348 skipped, 별도 성공으로 집계하지 않음. 운영 native_rules re-export 누락 E0425의 실제 compile 해소 인정.
- XLSX Job 149356862768 성공: precision 분류, 실제 binary XLSX 및 업무 규칙, client CAS/backup, 공통 review/approval UI, factory 원본 보호, daily Excel projection/publication/locking/leading zero/damage recovery, 개별 export/date, SQLite aggregate backup/restore, 기존 10k/100k history 및 XLSX benchmark 총 11 업무 단계 성공. 조건부 S08 skipped. 후속 주소 연계 공개 누락으로 실패했던 XLSX 책임의 정상 복원 인정. 성능 절감률은 실제 비교 수치 미회수 상태 유지.
- 기존 8/10 증거 재사용 + Windows compile 1 = 9/10 검사 책임 성공 증거 확보. XLSX는 기존 8개 중 하나로 중복 가산하지 않음. dependency security 전체 성공 증거만 잔여(기존 Python 및 3 Rust lockfile 성공 보존, cancelled 전체 PASS 아님). E0425 운영 컴파일/XLSX 복원 완료, 실제 잔여 실패 0 및 소스 수정 대상 없음. 결산 복합 오류 분기 직접 실행 증거 미확인과 기존 실사용 두 조건, GEN-01/CAFE24 보류 유지.
- 운영 소스/DB 변경, 신규 최적화/검증, 추가 빌드, 수동 CI, Work 모드 없음. 공식 최적화 CI 종결 보류. 다음은 0dbb66a0 이후 기존 자동 dependency security의 신규 완료 증거만 회수하고 변경 범위 및 검사 계약 보존 대조; 이미 성공/취소 판정한 실행 반복 금지. 추가 작업은 실제 실패 발견 시에만 최소 처리.

### 271차 최종 의존성 보안 완료 증거 회수

- 0dbb66a0 이후 기존 MAIN push 완료 목록에서 미판정 dependency security 실행 2개 신규 종료 확인: 48605967790(50064fc2, 2026-12-10 17:35:11Z 생성, 17:39:27Z 종료) cancelled, 48606805021(6be78c053, 17:39:22Z 생성, 17:43:10Z 종료) cancelled. 신규 성공 0/취소 2/실패 0. 기존 48603763464 취소 및 이전 성공/취소 상세·로그 재조회 없음. 조회 범위 전체 완료 33개 중 해당 책임 신규 2개만 판정. 성공 후보가 없어 대체 성공 인정 및 소스/검사 계약 동일성 대조 대상 없음. 취소를 실제 결함이나 PASS로 간주하지 않음.
- 기존 9/10 성공 증거 유지. E0425 해소 및 XLSX 복원 종결 유지. Python 및 세 Rust lockfile의 기존 성공은 보존하되 전체 dependency security의 후속 성공 증거로 확대하지 않음. 결산 복합 오류 분기 직접 실행 증거 미확인 및 기존 실사용 두 조건, GEN-01/CAFE24 보류 유지. 전체 최적화 CI 종결 보류.
- 실제 실패/추가 수정 대상 없음. 운영 소스/DB 변경, 신규 최적화/검증 업무, 추가 빌드, 수동 CI, Work 모드 없음. 다음은 기존 자동 dependency security의 신규 완료 결과만 회수; 성공 후보가 생기면 0dbb66a0 이후 관련 의존성/검사 계약 및 소스 변경 범위를 대조하여 인정 여부 판정. 이전 판정 ID 반복 금지.

### 271차 전체 GEN-01~05 최적화 CI 공식 종결

- 신규 완료 dependency security 48609594674(7909eda69af5ca2a45fab4f1a89b77e235da937e, 2026-12-10 17:53:21Z 생성, 17:59:38Z 종료) success. 신규 성공 1/취소 0/실패 0. 이전 성공·취소 상세/로그 재조회 없음.
- 기존 5개 Job 완료 증거: Python 149377963980 정확한 OCR inventory/hash-locked scanner 성공; Rust data access 149377964384, egui 149377964390, packaging 149377964538 각각 exact committed lockfile/resolved graph/pinned RustSec 감사 성공, 조건부 mismatch diagnostic skipped. XLSX-resource 149377964579 성공: Windows hash-locked Python scanner, 실제 XLSX boundary regression, isolated DB path/private permissions/factory archive, release security gate parse-only, OCR integrity/candidate preparation/native metadata, isolated packaging bootstrap, normal 5000-row aggregate, error/archive reuse, synthetic backup/restore 모두 성공. 조건부 skip 및 parse-only를 실제 release 실행으로 확대하지 않음.
- 0dbb66a0→7909eda6 compare ahead, 13개 변경 파일: egui compile/manual classification workflow 2개, 주소/거래처 연계 소스 및 문서. security-dependency-audit.yml 및 Cargo manifests/lockfiles, Python lock/inventory, security 감사 관련 파일 변경 없음. lib.rs 변경은 거래처 주소 preview/commit export 추가로 기존 native_rules official_remote_locality export 유지, gateway 변경은 거래처 주소 reconciliation preview 추가. 기존 settlement/history/shipping/pricing/workflow/사업자 scope 구현 보존. 전 소스 동일은 아니며 해당 보안 검사 책임에 한정하여 후속 대체 성공 인정.
- 공식 판정: 최적화 관련 CI 책임 10/10 증거 확보로 CI 종결(CLOSED). 이전 9개 성공 증거 재사용; 의존성 보안 마지막 책임 종결. E0425 수정 및 XLSX 복원 종결 유지. 세 최적화 커밋 자체의 실행 이력은 성공/취소 구분 그대로 보존. 최신 MAIN 전체의 모든 CI PASS나 배포 승인으로 확대하지 않는다.
- 전체 범용화 GEN-05 공식 실사용 종결은 기존 두 조건 미확정으로 보류(기존 실행본의 주문 내역 사업자/판매처 범위 조회 및 일일 결산 귀속). 결산 복합 오류 우선순위는 소스 정적 보존 및 관련 회귀 성공으로 기록, 특정 분기 직접 실행 증거는 미확인으로 보존. 실제 성능/메모리 절감률 미측정. GEN-01/CAFE24 사용자 보류 유지. 신규 검증 업무 생성 또는 기존 검증 의무 완화 없음.
- 실제 실패 및 추가 수정 대상 없음. 운영 소스/DB 변경 0, 신규 최적화/검증, 추가 빌드, 수동 CI, Work 모드 없음. 271차 최적화 CI 반복 회수 종료. 기존 실사용 결과가 제출되는 경우 해당 기존 조건만 판정하며 별도 승인 조건 유지.

### 271차 기존 실사용 조건의 환경 내 확인 범위

- 사용자 요청으로 현재 실행 환경 확인: Linux x86_64, /mnt/data에 기존 실행본·검증 DB 없음, cargo/rustc/Wine 명령 미설치, Windows 운영 화면 직접 실행 불가. 운영 데이터 접근/이관/생성 및 신규 빌드 없음. 실제 GUI 조작 0/2, 실사용 조건 종결 상태 변경 없음. 사용자 요청의 가능한 범위에서만 기존 실행의 상세 증거 및 소스 대조 수행.
- 기존 성공 실행 48537445032(54d66ab7) Job 149120556772의 실제 테스트 출력에서 operational_billing_history_freezes_pre_edit_amount_and_guards_existing_history, operational_history_uses_seoul_confirmation_date_and_frozen_bill, operational_settlement_separates_bank_day_allocation_and_unallocated_cash, operational_settlement_rejects_invalid_or_duplicate_bank_evidence, settlement_does_not_merge_billed_amounts_with_cash_receipts, history::tests::date_range_reception_and_real_payment_allocations_are_distinct, history::tests::read_only_view_preserves_copy_order_and_historical_product_link, settlement::tests::confirmed_components_share_scope_and_approval_does_not_double_count 각각 ok 확인. 동일 Job 기존 31/581/55 통과, 581 통과 묶음 3 ignored, 실패 0. 기존 48536933403 Job 149118621746의 synthetic_full_vs_scoped_workflow_projection ok 확인. 실제 실행은 기존 자동 CI에서 수행된 합성 fixture이며 현재 환경에서 새로 실행한 것이 아니다. 기존 CI 책임 10/10 종결 상태 변경 없음.
- 최종 최적화 SHA 6e9f12b5의 business_scope.rs(공통 Rust 및 egui) 정적 대조: None 전체, Some("") 미지정, 명시 ID 저장값 일치, 사업자/판매처 AND 결합, 과거 ID 유지, 현재 기본값 추정 없음. 기존 history 테스트의 날짜 경계 및 읽기 전용 assert와 settlement 테스트의 승인/입금 이중 합산 방지 assert 확인. 사업자·판매처 드롭다운 실제 전환/복원 및 해당 운영 자료의 귀속 금액을 직접 조작·확인한 증거는 확보하지 못함. 위 증거는 실사용 대체 PASS로 승격하지 않음.
- 기존 실사용 2조건(주문 내역 사업자/판매처 조회, 일일 결산 귀속) 유지. 신규 검증 업무, CI 실행, 추가 빌드, 운영 소스/DB 변경, Work 모드 없음. 실제 성능 절감률 및 복합 결산 오류 분기 직접 실행 증거 미확인 유지. GEN-01/CAFE24 보류 유지.

### 276차 — 출고지 관리 UI 및 명시적 이관

- UI-15A/B/C: 공통 10행 목록, 고정 편집 팝업, 확정 명칭 힌트, 기존 출고 방식 드롭다운, 선택 주소의 공식 일치 조회. 승인되지 않은 상시 안내문 추가 없음.
- UI-15F: 명칭 중복 차단(기존 미변경 중복 보존), 저장 전 연결·기록 확인, 기존 STORE/FACTORY 보호. 사용 정보 조회 불가 시 삭제·중지 비활성. 명칭·주소 변경은 ID 보존.
- UI-15H: 운영 DB의 revision 및 확인 수량을 대조하여 선택한 현재 상품·개별 운임·배송 그룹·기본 송하인만 원자적 이관. 운임 버전 및 기존 이력 보존, 불일치하는 그룹/운임 선택 거부, 송하인 충돌 거부, 기존 주문·출고 이관·회신·조합 기록 변경 금지. 등록된 활성 출고지만 이관 대상으로 사용. 고정 출고지 삭제 제약 유지.
- PATCH: 소스 반영. STATIC: 변경 범위 대조. UNIT/ACTION/CI/WINDOWS: 신규 실행 증거 미회수, 종결 보류. 독립 격리 설정 DB의 업무 이관 미지원. 공식 주소 조회는 입력 주소의 정확 일치 경로 재사용, 별도 후보 검색 UI 없음.

### 276차 — UI-14 사업자 관리

- 승인 범위: 공통 10행 목록 및 고정 편집 팝업, 사업자 정보·주소/연락처·기본 입금 계좌. 사업자 관리 기본 송하인 선택 제거. 신규 일반 등록 시 사업자 senderId 미설정, 기존 등록 및 구형 자료 이관 참조는 보존. 배송 건·출고지 우선 결정 및 기존 판매 경로/사업자 fallback은 호환성 보호로 미변경. 기존 참조 일괄 정리 및 사업자 이관은 별도 합의 전 보류.
- 선택적 등록번호 입력: 공백·하이픈 제외 10자리 비교, 기존 미변경 자료 보존. 새 중복 차단, 연결/기록 존재 시 기존 등록번호 변경·삭제 차단. 사용 중지는 현재 기본값·판매 경로·거래처·미확정 주문·구형 계좌 연결 보호. 과거 주문·정산 정보 수정 없음. 기존 설정 CAS 및 공통 비동기 연결 조회 재사용.
- 주소 검색은 공식 정확 일치 조회 재사용. PATCH 소스 반영, STATIC 변경 범위 대조, UNIT/ACTION/CI/WINDOWS 미확인. 공식 종결 보류.

### 276차 — UI-16 판매 경로 관리 (설정 단계)

- 공통 10행 목록·고정 등록/편집 팝업, 플랫폼 선택/기타 직접 입력, 카페24 전용 입력 활성화, 연결 사업자·선택적 계좌·기본 출고지 저장. 신규 기본 송하인 지정 제거, 기존 값 및 기존 결산 귀속 유지. 카페24 연동 및 상품 매핑/연결 상품 집계 보류(가짜 수량 표시 금지).
- 설정 CAS에서 신규 중복 명칭/카페24 식별자 및 신규 사업자·활성 출고지 연결 확인. 판매 경로 참조 출고지의 삭제/중지/방식 변경 보호. 기존 주문 및 업무 기록과 미확정 주문의 판매 경로 삭제/변경 보호. 출고지 이관 시 판매 경로 연결은 별도 직접 수정(기존 이관 계약 유지).
- 기본 출고지 설정 및 수신 메타데이터 반영. 접수 자동 적용 전체 경로는 미완료: 기존 수취인별 FACTORY 초기화 및 상품 출고지 명시/기본 구분, 사용자 지정 보호, 미리보기·저장 동일성에 대한 직접 연결 필요. 기존 주문 출고지 일괄 변경 금지. PATCH 소스 반영, STATIC 변경 범위 대조, UNIT/ACTION/CI/WINDOWS 미확인. 공식 종결 보류.

### 276차 — UI-16E 기본 출고지 운영 연결

- 공통 Rust 출고지 결정: 기존 비어 있지 않은 출고지(출처 미기록 포함)는 명시 지정으로 보존, 신규 자동 초기화만 AUTO 표시. 선택한 판매 경로의 활성 출고지와 기존 상품 마스터 출고지 사용(상품 우선), 상품 출고지 미지정 시 판매 경로 기본값. 기존 채널 미선택 경로의 FACTORY 호환 기본값 유지. 서로 다른 상품 출고지의 한 배송 건 자동 덮어쓰기 대신 분리/선택 요구. 확정 주문 자동 변경 금지. 기존 상품 일괄 이행 금지.
- 상품 편집의 기존 출고지 선택에 판매 경로 기본 출고지(빈 값)와 등록된 활성 출고지 선택을 연결. 출고지 미지정 상품의 운임은 적용 출고지에 적격인 기존 규칙만 사용. 수동 운임은 다른 출고지로 복사하지 않음.
- 기존 접수 병합, 편집 초기화, 수동 분류, 공통 견적 및 캐시, 운영 미확정 저장에서 공통 판단 사용. 견적 전 판매 경로 첨부, 경로 변경 시 기존 견적 갱신, 수동 분류 표시 및 결과의 출고지 동기화, 등록 출고지 선택 연결. 확정 시 기존 견적 동일성 및 revision CAS 재사용. 별도 상품 매핑·카페24 연동 없음.
- PATCH 소스 반영, STATIC 변경 경로 대조. UNIT/ACTION/CI/WINDOWS 신규 실행 없음, 공식 종결 보류. 구형 상품의 FACTORY 명시/기본 여부는 자동 추정하지 않음. 구형 미확정 작업본·혼합 출고지·수동 운임의 실행 동등성 미확인.

- UI-16E 정적 보완: 상품 팝업에 전달할 출고지 선택 목록만 소유값으로 미리 추출하여 가변 화면 호출과 원본 참조 수명을 분리. 견적 캐시의 공유 키에서 수취인별 출고지 소비 정보 제거, 출고지별 조합 입력은 품목 1회 순회. 신규 계산 엔진/검증 업무 추가 없음. 컴파일·실행은 미확인.

### 278차 — 276차 인수 및 자동 CI 확인 결함 최소 수정

- 276차 UI-16E 구현 67ad62a5 및 보완 1da3aa32를 인수. MAIN 기준 baf7ca83의 다른 차수 CI 변경 보존. 67ad62a5 자동 push 13건: 성공 3, 실패 5, 취소 5. 1da3aa32 최초 회수 12건: 성공 4(48652598878, 48652598836, 48652598873, 48652598877), 실패 4(48652598641, 48652598772, 48652598626, 48652599009), 취소 3(48652598687, 48652598682, 48652598902), 진행 1(48652598724). 취소/진행은 PASS 아님.
- F01: 원본 Job 149531724965/149531783597/149531784327/149531778180에서 운영 egui native_rules의 legacy_account_id, reception_dispatch_basis, resolve_reception_dispatch 노출 누락(E0433/E0425) 확인. 공통 함수만 기존 테스트/운영 인터페이스에 연결하고 미사용 active_dispatch_location 재노출 제거. 계산/저장 계약 변경 없음. 이전 Job 149530317453/149530544961/149530319453의 E0500은 1da3aa32 소유값 옵션 추출로 정적 보완, 실제 전체 검사 성공 미확정.
- F02: Job 149531723645의 공통 UI 감사 실패 7곳(설정 팝업 너비 직접 지정 5, 활성 버튼 직접 호버 설명 2). 기존 Fixed 너비 정책으로 연결하고 규칙 위반인 선택적 활성 버튼 설명만 제거. 비활성 사유, 버튼 역할, 기존 서버 참조 보호, 팝업 크기 계약 및 검사 스크립트 유지.
- PATCH/STATIC: 위 확인 결함만 수정. 신규 검증/추가 빌드/수동 CI/Work 없음. 신규 자동 CI와 Windows 실행 및 UI-16E의 미리보기-저장 동등성, 혼합 출고지, 구형 작업본/수동 지정 보호는 미확인. 공식 종결 보류. 카페24 운영 통합/상품 매핑 보류 유지.

### 278차 — UI-16E 무결성 감사 및 A01~A04 최소 수정

- 감사 기준 e9d6a51d. 277차 문서 전용 변경 5f7f7422 보존. A01: 인라인/수동 분류의 기존 공통 rule 호출에서 신규 출고지 선택 및 운임 편집의 등록 검증에 필요한 최신 dispatchLocations만 기존 설정 조회로 전달. 고정 STORE/FACTORY와 기존 격리/운영 저장 경계 유지. 조회 실패 시 신규 출고지 검증 우회 금지.
- A02: 판매 경로가 있는 미확정 주문의 수동 출고지 변경 시 이전 출고지 운임/실제 운임을 제거하고 선택 출고지의 기존 지정 운임만 보존. 미결정 출고지에서 운임 입력 시 FACTORY 강제 대입 금지. SQLite 재현 요청에도 같은 order 문맥 전달. 무판매경로 STORE/FACTORY 기존 복사 계약과 기존 테스트 유지. 확정 주문/원장 변경 없음.
- A03: 판매 경로 자동 출고지 판단에서 상품 ID 및 이름이 모두 비어 있는 슬롯을 충돌 후보에서 제외. 실제 품목의 혼합 출고지/미지정 차단 및 기존 수량·상품 검증 유지.
- A04: 무판매경로로 변경 시에도 견적의 AUTO 출고지 필드를 동일한 scoped 수취인/품목 ID 기준으로 화면에 투영. 기존 인식 원본·후보·문서 검토 계약과 기존 판매 경로/직접 입력 표시 경로 보존. 별도 화면 계산 없음.
- A05(동일 선택/자동 복귀 UX) 및 중복 연산 개선은 미승인으로 보류. PATCH/STATIC만 반영. 신규 검사/추가 빌드/수동 CI/Work 없음. 실제 Windows 및 최신 자동 CI, 미리보기-저장 동등성 미확인. 공식 종결/배포 승인 보류. 카페24 운영 통합 및 상품 매핑 보류 유지.
