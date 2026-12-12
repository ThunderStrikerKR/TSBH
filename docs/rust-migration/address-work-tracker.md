# 공식 주소 API·데이터 연계 업무추적표

> 275차 / 2026-12-11. 주소 담당 전용. 다른 인식·학습/출고지 업무의 진행률과 합산하지 않는다. 최초 설계 9개 책임 기준 공식 CLOSED 8/9 (88.9%). 부분 구현은 별도 기록한다.

## 운영 원칙
- 기존 공통 Rust/SQLite 업무 엔진과 UI 재사용. 종결 업무 재구현 및 신규 검증 업무, 기존 검사 반복, 추가 빌드, 수동 CI, 과잉설계, Work 모드 금지.
- 268차에 이관한 주소 자동 갱신 성능 개선은 이 추적표의 직접 수정 범위에서 제외한다.
- 각 차수에서 실제 소스/기존 CI/사용자 승인 근거와 미종결 조건을 갱신한다. 추정으로 CLOSED 처리하지 않는다.
- 정확한 주소만 자동 반영하고 복수 후보, 번호 충돌, 불확실한 귀속은 사용자 확인. 상세주소, 확정 주문, 원본/하이라이트/학습 근거 보호.

## 최초 설계 책임
| ID | 책임 | 상태 | 근거 및 다음 업무 |
|---|---|---|---|
| ADDR-01 | 공통 주소 API·설정 | PARTIAL — Workflow 파일명 교체 / 자동 수집·운영 수용 미확인 | S1~S5 구현 유지. 기존 예약 0건, juso-address-sync.yml로 동일 blob 이동. 신규 등록 및 실제 예약 성공, 운영 설치 증거 미확보. 268차 제외. |
| ADDR-02 | 저장·DB 연계 | CLOSED | 02A~02E 종결, 구현 8be00a6c, 설정 수정 852a6be8, 후속 747ce8d5 CI 48502130971 Windows compile 및 필수 UI 계약 PASS. 268차 성능 개선 제외. |
| ADDR-03 | 발주서 분석·우편번호 자동입력 | CLOSED — 명시된 안전 범위 | c24855db 구현, 기존 수동 분류 PASS, 직접 자동 CI 9/10 PASS 및 92ca2dcb 승계 의존성 보안 PASS. 인접 2행 기본주소는 조회·문서 검토 전용. 3행 이상/불명확한 경계는 기존 인식 유지. 아래 최종 종결 심사 참조. |
| ADDR-04 | 수동 주소 입력·편집 시 공식 주소 검증 연계 | CLOSED — 기존 CI 승계 | 4cb5fe5b 6/11 PASS, 5 취소. cabc3036 후속 성공으로 11개 검사 책임 충족. 수동 원문/상세주소 보호 및 기존 검토 연결 유지. 별도 검색 UI·팝업 제외. |
| ADDR-05 | 매장·공장 엑셀 주소 연계 | CLOSED — 기존 구현·증거 재사용 | 확정 수취인 주소·우편번호·공식 검증 근거의 배송/출력 스냅샷 보존. 기존 승인 로젠 B/F/G/J 공란, M 송하인 우편번호, 16열 문자열 출력 유지. 코드 수정 없음. |
| ADDR-06 | 거래처·송하인 주소 연계 | CLOSED — 기존 CI 승계 | feef2fe6 6/9 PASS, 3 취소. cabc3036 interaction/Windows/security PASS로 9개 검사 책임 충족. 단건 저장·CAS 및 확정 스냅샷 보호 유지. |
| ADDR-07 | 도서·산간 판정 연계 | CLOSED — 기존 오류 수정 및 CI 승계 | 0344de18 8/13 PASS, 5 실패(E0425), 0dbb66a0 수정 보존, cabc3036 후속 성공으로 13개 검사 책임 충족(기존 운임/XLSX 포함). 기존 수동·확정·운임 정책 유지. |
| ADDR-08 | 기존 거래처 주소 일괄 정리 | CLOSED — 기존 자동 CI 증거 충족 | 검사 책임 13/13 충족. 6be78c05 및 7909eda6 manual-classification PASS, b4f9645f 레이아웃 수정 보존. 승인·백업·revision CAS·원문 보호 유지. 실제 운영 데이터 일괄 적용 없음. |
| ADDR-09 | 학습 엔진 연계 | CLOSED — 기존 자동 CI 증거 충족 | cabc3036 기존 CI 11/11 SUCCESS. recognition-core/manual-classification/Windows/SQLite 완료. 공식 검토 출처 분리 및 동결 거래처 재분석 연결, 기존 원장·승인 차단 유지. |

## ADDR-03 — 269차 착수
최초 설계 회수 요지: 발주서 분석 결과를 업무 서비스 계층에서 공식 주소로 보완. 정확 일치/약칭/동일 건물만 자동 적용. 건물번호 차이/복수 후보/우편번호 충돌/귀속 불명확은 사용자 확인. 늦은 응답 폐기, 원문 및 하이라이트 보호.

대조 기준 MAIN ffc82edacdf2fffd906d62cb1047b0748a31828b.
- reception_service.rs:235~320: 분석 후 공통 enrich_recognition 호출, 원본 recognition 별도 보존, 이후 reference 계산.
- address_service.rs:459~713: 정확/정규화 후보 조회, 기존 우편번호 충돌 차단, 상세주소 보존, 단일 주소/출처만 자동 적용, 근사 후보는 자문으로만 제공.
- main.rs:5150~5208: 늦은 응답 폐기, 최초 원문 분석 근거 보존.
- manual_workspace.rs:975~980, rules/manual_classification.rs:206~252, rules/issues.rs:488~505 및 581~586, review_panel.rs:591~615: 기존 후보 승인, 원본 유지, stale 후보 및 확정 보호.
- 잔여: 공식 복수 후보 또는 기존 우편번호와 공식 우편번호 충돌은 자동 변경 금지되나 enrich_recognition의 오류 분기에서 별도 사용자 확인 사유 없이 건너뛴다. 기존 확인할 내용 경로를 재사용할 수 있는지 대조 후 최소 수정한다.
- 건물번호 차이/귀속 불명확: 자동 변경 방지는 확인, 사용자 안내의 완전성은 아직 확정하지 않았다. 기존 인식 후보/주소 오류 경로 재사용 우선.
- 실제 DB를 사용하는 Windows 운영 경로의 효과는 기존 합성/CI 결과만으로 추가 입증되었다고 주장하지 않는다.

## 이행 기록
- 269차: ADDR-02 CLOSED. ADDR-03 착수 및 최초 9개 책임 회수. 주소 전용 업무추적표 신설. 문서 변경만으로 신규 CI를 실행하지 않는다.

## 269차 ADDR-03 설계 보완 — 공식 주소 근거의 최초 인식 연결

사용자 지시: 실존 주소 DB를 사후 검증뿐 아니라 최초 원문 후보 추출, 범위 판단 및 기존 공통 인식 특징에 사용. 주소 유형/실존과 업무 귀속 분리. 별도 주소 판단 엔진·임의 가중치 승인·전국 DB 전수 검색 금지. ADDR-09 및 268차 갱신 성능 업무 분리. 본 기록은 설계이며 운영 구현 또는 새 CI 성공을 의미하지 않는다.

### 기존 구조 대조
- address_service.rs: address_matches, normalized_candidate_keys, lookup_in_snapshot, near_address_review, recognized_base, enrich_recognition 재사용. 기존 정확·정규화·근사 후보 및 상세주소/우편번호 보호 유지.
- reception_service.rs: analyze_raw_with_sender_review에서 AnalyzeOrder 실행 뒤 enrich_recognition 호출. 현재 최초 후보 수집 전에 공식 DB 근거 공급 없음.
- gateway.rs: Native AnalyzeOrder는 analyze_order_with_stored_profiles 사용. recognition/mod.rs: execute("analyze_order")와 stored-profile 경로가 analyze_with_sender_review_bound로 합류. 단일 공통 선택적 입력을 통해 연결하고 기존 호출과 무근거 fallback 유지.
- recognition/mod.rs: collect_address_candidates(1649 부근), collect_document_view(2178 부근), row discovery(2330~2415), RecordFieldConstraints, evaluate_field_types(1023 부근), 동일 span/kind 중복 제거 및 immutable conflict graph 재사용.
- prepare_sender(5385 부근)에서 원문 후보 수집, sender_context 판단 후 recipient_projection 적용, analyze_with_sender_review_bound(5502 부근)에서 투영 문서 후보 수집, DocumentFeatures 및 기존 패턴/귀속 판단. 동일 물리 원문 근거를 두 단계에서 공유하되 투영 좌표는 기존 매핑을 사용하고 송하인으로 분리된 근거가 배송지로 재유입되지 않게 한다.
- crates/bando-data-access/src/reception_commands.rs의 별도 analyze_order 호출, 저장 근거 재현/재분석 경로도 존재. 실제 연결 작업에서 호출 계약과 근거 재현 일치를 대조한다. 누락된 선택적 DB 근거를 다른 버전 DB로 임의 재생성하거나 사용자 정정으로 간주하지 않는다.

### 최소 연결 규격
1. 기존 접수 worker 및 address_service에서 원문의 제한된 주소 가능 구간(기존 구분자, 행정구역/도로명·지번 접미사 및 건물/지번 번호 경계)을 찾는다. 기존 인식 성공 여부에 의존하지 않되, 기존 문서 후보 수집과 별도의 전체 문서 역할/귀속 파서는 만들지 않는다. 기존 정확·정규화 인덱스 조회와 근사 조회의 범위 제한 재사용. 주소가 없는 일반 상품 번호나 연락처마다 DB 조회하지 않는다. 전체 DB 로딩/전수 LIKE/모든 부분문자열 열거/네트워크 호출 금지. 분석당 읽기 snapshot과 중복 키 캐시 재사용을 목표로 하며 고정 상한은 기존 문서 제한 및 조회 비용 대조 후 결정한다. 상한 도달/DB 미설치·잠금·인덱스 미준비 시 기존 인식 유지, 미조회=불일치 금지.
2. 선택적 공식 주소 근거는 원문 정확 범위, 근거 종류(정확 일치·안전 정규화·부분 일치·근사·복수·우편번호 충돌·미조회), 공식 식별값/기준일, 기본주소/상세주소 구분 및 우편번호 일치 상태만 보유. 실제 반환 구조는 기존 타입/입력 규격에 맞춰 최소화한다. 원문 UTF-8 byte 경계와 기존 SourceGeometry/UTF-16 외부 좌표 일치, 동일 원문 범위/주소 식별자 중복 제거. 호출 요청 원문·DB snapshot과 일치하지 않는 근거 폐기. 원문을 공식 주소 문자열로 치환한 뒤 분석하지 않는다.
3. 기존 collect_address_candidates/collect_document_view에 동일 원문 span의 객관적 주소 근거로 합류. 정규화는 비교용이며 원문 보존. 기존 RecordFieldConstraints/DocumentFeatures/field-type graph에서 주소 유형/범위 대안 비교. 실존만으로 structural=true, priority=3, 자동 승리, 기존 상품/연락처/명시 경계 제거 금지. 기존 유형·구조 근거를 중복 가산하지 않는다. baseline-v1 및 기존 승인 정책 유지, 임의 점수/계수 변경·학습 자동 활성화 금지. 기존 근거 체계로 안전하게 표현할 수 없는 경우 후보·진단만 유지하고 별도 가중치 승인은 현행 책임에 남긴다.
4. 공식 기본주소 범위는 건물/지번번호까지. 이후 동·층·호·건물명 등 상세주소 후보는 원문과 기존 상세주소/연속성 규칙으로 판별하고 보존. 품목/수량/전화/다음 배송지 경계를 먹지 않는다. 공식 DB의 건물 일치가 상세주소의 유효성 전체를 증명하지 않는다. 복수 주소 또는 귀속 불명확한 후보는 경쟁 및 기존 확인 필요 상태 유지.
5. 실존 주소 여부와 주소 귀속은 독립. sender_context, 거래처 문맥, 수취인 거리/순서/명시 필드/문단 등 기존 관계 엔진에 위임. 동일 건물/거래처 주소 일치만으로 송하인 또는 수취인 결정 금지. 명시 경계·복수 배송지·확정 주문 보호.
6. 기존 enrich_recognition 및 review UI 재사용. 유일하고 안전한 공식 기본주소+명확 귀속에서만 기존 정규화/우편번호 자동 적용. 기존 번호 충돌, 건물번호 변경, 복수 후보, 근사, 상세주소 불확실 및 귀속 충돌은 자동 변경하지 않고 기존 확인할 내용으로 전달할 실제 누락만 연결. 후보/원문/기준일 불일치 시 폐기. 기존 수동 승인·원본 유지·운임 계산 경로 보호.
7. 원문과 인식 결과에 대한 최초 분석 증거 및 사후 보정 결과를 구분. 공식 DB 일치는 객관적 관측 근거이지 직원의 명시 정정/확정 사실 또는 학습 정답이 아니다. 기존 analysisEvidence, source_recognition, 학습 원장 및 승인 provenance를 보호한다. 최초 후보 입력 변경이 native 재분석·저장·replay와 불일치를 만들지 않도록 기존 경로의 데이터 계약 확인. 과거 확정 근거는 신규 DB 버전으로 덮어쓰지 않는다. 미승인 정책 approved=false/activeBlendWeight=0 유지.

### ADDR-03 세부 추적 (새 독립 검증 업무가 아닌 기존 책임 내부 작업 구분)
| ID | 기존 책임 내부 작업 | 상태 | 완료 범위 |
|---|---|---|---|
| ADDR-03A | 사후 공식 주소 검증·정규화·우편번호 | CLOSED — 기존 구현 및 증거 재사용 | ADDR-02 기존 기능/증거 재사용, 별도 재검증 금지 |
| ADDR-03B | 원문 공식 주소 후보 근거 공급 | CLOSED — 승계 자동 CI 통과 | 행정구역+도로명/지번번호 구간, 기존 인덱스·읽기 snapshot·중복 캐시, UTF-16 범위 및 선택적 native 입력/출력. 03C 소비 전까지 기존 판단 불변 |
| ADDR-03C | 공통 후보 및 특징·경쟁 연계 | CLOSED — 승계 자동 CI 통과 | 원문 좌표 검증·기존 후보 그래프·비구조 후보 등급·송하인 투영·동결 입력 재사용. 상세 경계 및 확인 UI는 03D/E 잔여 |
| ADDR-03D | 기본주소와 상세주소 범위 | CLOSED — 제한 범위 명시 | 기존 경계·붙여쓰기·단위 연속 행, 인접 2행 기본주소는 공식 조회 및 문서 검토만 지원(자동 귀속 제외) |
| ADDR-03E | 복수/번호 충돌/불확실 확인 | CLOSED — 승계 자동 CI 통과 | 기존 ADDRESS_REVIEW·주소 직접 편집·문서/후보 검토 재사용, 사용자 승인 및 원본 보호 |
| ADDR-03F | 원문·재현·귀속·학습 근거 보호 | CLOSED — 통합 대조 및 기존 CI 회수 | 기존 승인·원장·확정 보호, 인접 2행 기본주소 및 미인식 복수 일치 문서 검토 |

ADDR-03는 주소 DB의 객관적 근거를 최초 분석과 기존 검증에 소비하는 책임. ADDR-09는 기존 직원 확정·정정 근거와 주소 관련 학습의 연결 및 승인된 정책 소비 책임으로 남긴다. 인식 업무추적표의 B06/C01/G02/G03 등 공식 종결 조건이나 승인 상태를 변경하지 않는다.
권장 구현 순서: 03B→03C·03D→03E→03F 통합 대조 및 기존 자동 CI 회수. 03A는 보호만. 신규 검사/수동 CI/추가 빌드 없음. 운영 코드 수정 후 생성되는 기존 자동 CI만 사용. 기존 결과 재사용 및 실제 잔여 결함만 수정한다. 세부 설계 완료를 구현 완료로 집계하지 않음. 전체 공식 CLOSED 1/9(11.1%) 유지.
- 269차: ADDR-03 최초 인식 근거 설계 보완 완료. 주소 전용 추적표만 변경, 운영 소스 및 268차 책임 변경 없음.

## 269차 ADDR-03B 구현 기록
- 기존 address_service의 lookup_in_snapshot/정확·정규화 인덱스 및 복수 일치 판정을 재사용. 기존 사후 보정 및 268차 갱신 코드 불변.
- 행정구역 토큰과 도로명/지번명·번호의 제한된 물리 줄 구간만 조회. 기본주소 번호 이후 상세주소를 소비하거나 원문을 치환하지 않는다. 기존 조회의 160자 및 근사 후보 256개 한도를 참고하여 원문 구간 256개, 연속 행정구역 토큰 6개로 제한. 상한 초과 시 전체 부가 근거 생략. 이 한도는 구현상 성능 보호 선택이며 운영 측정 결과가 아니다.
- 동일 정규화 문자열은 분석당 한 번, read-only transaction 1개, busy_timeout=0. DB 미설치·오류·잠금·인덱스 미준비 시 기존 인식 유지. 불일치/미조회를 부정 근거로 사용하지 않는다.
- 정확/안전 정규화와 복수 여부만 공급. UTF-16 start/end를 순차 환산, sourceText, 종류, 공식 주소 식별/우편번호(참고값), snapshot 자료 기준일 보존. 근사 및 번호 충돌의 세부 처리는 기존 사후 보정/03E 책임. 전체 붙여쓰기·여러 줄 기본주소 등 보수적 탐색에서 제외된 구간은 기존 인식에 위임하며 03D에서 실제 필요한 연결만 대조한다.
- LocalGateway AnalyzeOrder에서 직접 관측한 officialAddressEvidence를 선택적 native 분석 입력/결과에 전달하고 호출자 임의 근거는 제거한다. HTTP gateway/직접 core 호출 불변. 03B에서는 core가 필드를 소비하지 않으므로 후보 경쟁/귀속/가중치/학습 정답/확정 값 불변. 03C에서 소비를 활성화하기 전 native 저장·재분석 및 동결 replay의 동일 관측 근거 재사용 계약을 연결해야 한다.
- 03B 구현 연결, 기존 자동 CI 미확인. 03C~03F 미종결. 전체 공식 CLOSED 1/9. 별도 검사·수동 CI·Work 없음.

## 269차 ADDR-03C 구현 기록
- 03B 5c451d75 기존 자동 CI: secret/terminology/layout/performance/unused/XLSX 6개 PASS, Windows/dependency 취소, interaction/freight 진행 중(회수 시점). 신규 검사/재실행 없음. 후속 동일 범위 승계 결과만 재사용.
- recognition/mod.rs: 공식 관측 기준일·원문 UTF-16 범위·원문 값·순서·공식 ID/번호를 검증하고 내부 byte span으로 변환. 복수 일치를 positive candidate로 소비하지 않는다. 손상된 동결 입력은 다른 후보 집합으로 재현하지 않는다. 기존 collect_address_candidates 이후 동일 record의 address_candidates에 합류, DocumentCandidates/DocumentFeatures 기존 소비 경로 사용.
- 신규 독립 공식 후보만 기존 nonstructural priority=1 등급을 사용해 evaluate_field_types에 합류. 기존 명시 구조·이름·연락처·메모·주소와 겹치는 후보는 중복 추가하지 않는다. 기존 전체 상세주소를 기본주소로 축소하거나 공식 관측만으로 structural/owner/학습 정답을 강제하지 않는다. 임의 가중치·새 계수 없음. 겹치는 기존 주소의 정밀한 경계 개선은 03D에 남긴다. 공식 데이터가 모든 기존 후보의 점수를 올리거나 새 주소 인식률 개선을 증명한 것은 아니다.
- recipient_projection 기존 piece 좌표로 한 조각에 완전히 남은 원문 범위만 전달. 제거된 송하인 구간 재유입 금지. 기존 sender_context/수취인 관계 판단 재사용.
- LocalGateway의 fresh 관측과 same-raw frozen 입력 구분. main/reception_service에서 실제 소비한 officialAddressEvidence만 최초 recognitionContext에 고정(기존 context digest 포함). 03B 진단 메타데이터·기존 무근거 분석 소급 소비 금지. 변경 원문만 fresh 조회. HTTP adapter의 execute 계약 및 비활성 local working bridge commit 상태 불변.
- 동결 가중치 비교와 보정/결합/승인 replay의 기존 공통 경로에 동일 최초 입력 공급. 같은 확정 원문의 native reanalyze는 snapshot에 기록된 근거만 재사용. 외부 DB 재조회/확정 주문·원장 재작성/사용자 확인 정답 생성 없음.
- ADDR-03C 코드 반영, 자동 CI 미확인. 03D 경계·탐색 보완, 03E 복수/번호 충돌 확인, 03F 통합 대조 잔여. 전체 CLOSED 1/9.

## 269차 ADDR-03D 구현 기록
- 03C 56c86d67 기존 CI 회수: secret/layout/performance/terminology/unused/output-dispatcher/cell-navigation/reception-SQLite 8 PASS; interaction 취소; Windows compile job 취소, design-ownership/category-assignment-contract PASS. 최초 조회 시 dependency/freight/XLSX 진행 중. 실제 실패 확인 없음. 취소된 실행을 통과로 판정하지 않는다.
- address_service: 기존 정확·정규화 인덱스 조회에 원문 토큰 경계의 붙여쓰기 행정구역+도로명/지번 후보를 추가한다. 전국 DB/부분문자열 전수 검색 없음. 기존 160자/256구간/6행정 토큰 상한 및 단일 read snapshot 유지. 정규화상 지원 불가인 개별 주소 후보는 다른 정상 조회 결과를 모두 폐기하지 않게 분리한다. 번호가 붙어 실제 경계를 알 수 없는 문자열은 강제 분할하지 않는다.
- 공통 recognition: 기존 주소 후보에 겹치는 공식 기본주소 span은 별도 표결/중복 주소 후보로 생성하지 않고 물리 경계 근거로 유지. 공식 base 이후 등록 모델·별칭 및 명확한 수량이 함께 있고 상품 시작 위치가 유일한 경우, 또는 두 공식 기본주소 사이가 공백뿐인 경우에만 기존 RecordPartition 후보를 추가한다. 원래 전체 행/기존 후보 유지, 별도 점수/가중치·강제 선택 없음. 기존 record 후보/DocumentFeatures/immutable 경쟁의 독립 관계 근거로 평가하며 최종 상품 및 주소의 업무 귀속은 기존 엔진에 위임한다. 이름/연락처/명시 영역·메모·송하인 활성 구역 보호. 상품/주소 사이 상세주소 텍스트는 분할 시에도 앞쪽 후보에 보존하고 불확실한 경계는 기존 처리 유지.
- 여러 줄 상세주소: 직전 물리 줄이 공식 기본주소로 종료되고 다음 줄 전체가 숫자 동/층/호의 명확한 단위 표현인 경우에만 기존 address_detail 연속 행 경로에 합류. 기존 소유권/중단 조건 적용. 행정구역과 도로명/번호가 서로 다른 물리 줄에 분산된 기본주소의 공식 DB 근거는 현재 03B/03C single-line source contract에서 지원하지 않는다. 이를 확인된 기능으로 집계하지 않고 기존 인식에 맡긴다. 교차 줄 원문을 새 인식 레코드로 합성하거나 동결 replay 규격을 변경하지 않는다.
- 기존 03C 동결 관측 및 투영 구조, baseline-v1, 확인 학습 정책 및 확정 주문 보호 유지. 새 근거 형태/전국 검색/268차 갱신 변경 없음. 03D 코드 반영 후 자동 CI 미확인, 여러 줄 기본주소 범위 제한 및 03E/F 잔여 기록 유지. 전체 공식 CLOSED 1/9.

## 269차 ADDR-03E 구현 기록
- 03D 32eb0b4e 기존 자동 CI 최초 회수: terminology/secret/layout/performance/unused 5 PASS, 나머지 5 미종결. Windows design-ownership/category-assignment-contract PASS, compile 진행 중(회수 시점). 실제 실패 확인 없음. 통과 검사 재실행/수동 CI 없음.
- 기존 address_service::enrich_recognition에서 정확/정규화 복수 일치, 우편번호 충돌, 공식 기본주소 미확인의 오류 분기가 조용히 생략되던 부분을 기존 addressReview/ADDRESS_REVIEW 카드에 연결. DB 미설치/잠금/인덱스/I/O 오류를 주소 불일치로 간주하지 않는다. 기본주소 미확인은 건물번호·도로명 확인 요청이지 다른 건물번호 일치의 증명은 아니다. 번호 변경 후보를 자동 제안하지 않는다.
- 복수 및 기본주소 미확인은 후보 없는 검토 안내, 원본 유지 또는 기존 주소 입력란 직접 수정. 근사 후보가 있는 경우 기존 NEAR_ADDRESS 경로 우선. 우편번호 충돌은 동일 공식 기본주소의 조회 결과를 표시하고 명시 선택한 경우에만 기존 verify_review_candidate 및 resolve_address_review를 사용한다. 자료 기준일·후보 동일성·원문 번호·상세주소 보호, 원본 유지 시 관련 별도 미해결 이슈 승인 금지. 일반 근사 후보의 기존 번호 충돌 제한 유지.
- recognized_base의 기존 단일 주소/단일 소유 근거 조건에 sourceMaterialStates의 미확정·미연결·불완전 상태 제외를 연결. 귀속 불확실 원문은 기존 DOCUMENT_UNASSIGNED / CANDIDATE_address 및 ADDRESS 검토가 담당하며 특정 배송지에 임의 지정하거나 별도 중복 안내를 추가하지 않는다. 기존 lexical 후보에도 포함되지 않은 복수 일치 원문은 이번에 강제로 귀속/후보 생성하지 않는다.
- 기존 수동 분류, 확정 주문 보호, stale review 폐기 및 학습 근거 보존 경로 유지. 기존 주소 값/우편번호 충돌의 자동 변경 금지. 03D 여러 줄 기본주소 제한 유지. ADDR-03E 코드 반영, CI 미확인, 03F 통합 대조 잔여. 전체 공식 CLOSED 1/9.

## 269차 ADDR-03F 통합 대조 기록
- 03E a6256a94 기존 자동 CI 회수: 10개 워크플로 중 9 PASS(Windows compile, dependency, terminology, secret, layout, unused, performance/projection, output/dispatcher, reception/SQLite); 통합 회귀 recognition-core PASS, manual-classification 진행 중(회수 시점). 실제 실패 없음. 03B~03E의 승계 결과로 사용하며 취소된 검사를 독립 PASS로 소급 집계하지 않는다.
- 기존 공식 관측 UTF-16 검증, sender projection, 동일 raw의 frozen recognitionContext 입력, 학습 가중치/보정 replay의 동일 입력 및 최초 evidence 보존 경로를 소스 대조. 별도 학습 정답/임의 가중치/확정 주문 변경 없음. 사후 enrich_recognition은 기존 현재 DB 검토 경로이고 최초 분석/학습 근거와 분리되어 있다. 동일 원문 재분석에서 사후 검토 메타데이터까지 동일하다고 주장하지 않는다.
- 확인된 03D 제한 보완: 행정구역만 있는 직전 물리 행(최대 기존 6 토큰)과 현재 행 시작의 도로명·지번명+번호를 하나의 원문 관측 구간으로 기존 normalize 및 indexed snapshot 조회에 공급. 160자/256구간, 중복 조회, 원문 좌표/개행 보존. 개행을 포함한 관측은 기존 core에서 자동 후보 투입하지 않고 문서 검토 전용으로 제한. 3행 이상 또는 행 중간의 불명확한 연결은 기존 처리 유지. 다중행 자동 주소 생성·귀속 기능으로 집계하지 않는다.
- 확인된 03E 누락 보완: 기존 인식 후보에서 발견되지 않은 복수 일치와 인접 2행 공식 관측을 기존 document_review::install의 materials에 합류. 실제 소비된 공식 관측만 사용, 송하인 격리 범위와 중복/이미 연결된 구간 제외, 물리 행별 원문 UTF-16 범위 유지. 기존 DOCUMENT_UNASSIGNED/수동 분류/원문 승인 경로 재사용. 일반 후보·sourceMaterialStates·학습 원장에 신규 정답/귀속을 삽입하지 않는다. 기존 검토 자료를 정상 재사용하며 공식 주소가 존재한다는 이유로 미귀속 원문을 수취인에 배치하지 않는다.
- 현 단계는 소스 대조 및 연결 반영이며 최신 수정의 자동 CI 미회수. 다중행 기본주소의 자동 귀속은 구현 범위 밖으로 남기고 전체 ADDR-03 공식 CLOSED는 보류한다. 전체 공식 CLOSED 1/9. 새 검증 업무·추가 빌드·수동 CI·Work·268차 변경 없음.

## 269차 ADDR-03 최종 종결 심사 (2026-12-10 20:19 KST)
- 기준 구현 c24855db49a8be9c9b57d2c72d90c126e0188698, 회수 기준 MAIN 7d9a2b4853da4009b497b4fa14a97aea9dff51c3. MAIN 비교 behind=0, 이후 변경은 CI workflow/스크립트/CI 기록에 한정되어 주소 운영 코드 및 의존성 manifest/lock 변경 없음.
- 이전 a6256a94의 미회수 manual-classification 48511687854 / 149036699741 SUCCESS. 이전 recognition-core PASS 기록 재사용. 기존 통과 검사 원본 로그 재조회 없음.
- c24855db 직접 자동 CI: Windows 48514385225, history 48514386156, terminology 48514385135, output 48514385240, reception/SQLite 48514385758, layout 48514387420, performance/projection 48514385248, unused 48514385308, interaction 48514385506 모두 SUCCESS (9/10). dependency 48514385289 CANCELLED이며 성공으로 소급 처리하지 않는다.
- 승계 92ca2dcb5d4d2635e21d8507734859b995099d49 의 dependency 48526362561 SUCCESS: xlsx-resource 149082021899, RustSec data-access 149082022270 / packaging 149082022583 / egui 149082022763, Python 149082023046 실제 audit 및 필수 boundary 검사 SUCCESS. c24855db 대비 운영 코드/lock 불변. 후속 보안 취소 48529743764 및 48531397689는 PASS로 간주하지 않으며 동일 의존성 승계 완료 증거로 책임 충족. 10/10 필수 workflow 증거 충족이지 c24855db 직접 10/10 성공이라는 뜻은 아니다.
- 기존 270차 공식 docs/ci-test-routing.md의 92ca2dcb 전체 12/12 성공, freight 48526362322, client 48526362320 및 c5f7548f freight 48531397764/client 48531397603/XLSX 48531397878의 완료 기록을 재사용한다. 해당 업무 개입, CI 재실행, 통과 원본 로그 재회수 없음.
- ADDR-03A~F 종결 판정: 최초 설계의 정확/안전 정규화 조회와 기존 독립 귀속 판단, 원문 좌표·상세주소·확정 주문·최초 관측·동결 replay·사용자 확인 학습 보호, 복수/번호 충돌/미확인 시 기존 검토 연결을 기존 코드 대조 및 기존 자동 CI 근거로 충족. 인접 2행 기본주소는 공식 조회 후 기존 문서 검토 전용이며 자동 귀속을 보장하지 않는다. 최초 설계에서 무조건 다중행 자동 확정을 요구하지 않았고 불확실 귀속의 사용자 검토가 보호 조건이므로 해당 제한은 명시된 안전 범위로 판정. 3행 이상 및 불명확한 연결은 기존 인식 경로 유지. 모든 실주소 형태의 인식률, Windows 운영 실제 DB의 조회 성능/실사용 개선량을 입증한 것으로 해석하지 않는다. 사후 현재 DB 검토 결과와 최초 동결 근거도 구분한다.
- 확인된 실패 및 추가 수정할 실제 결함 0. 운영 소스 수정 0. 공식 ADDR-03 CLOSED, 전체 ADDR-02/03 2/9(22.2%) CLOSED. ADDR-01 및 ADDR-04~09 기존 상태 유지, 다음 ADDR-04. 268차 갱신 성능 제외. 신규 검증/기존 검사 반복/추가 빌드/수동 CI/Work 없음. 문서만 1회 갱신하며 [skip ci] 지정(기존 exact-SHA 보안 정책에 따른 자동 등록 가능성은 기존 정책에 따름).

## 269차 ADDR-04 책임 재정의 및 구현
- 사용자 승인: 별도 주소 검색 UI/팝업 제외. 수동 접수/수취인 주소 직접 입력·편집 완료의 기존 공식 주소 검증 연계만 담당. ADDR-02/03 CLOSED 유지.
- 실제 미연결: main submit_inline_edit→manual_workspace::apply_inline 및 수동 분류/직접 입력 workspace::action의 native set_manual_recipient_field는 기존 postcode/officialAddress/addressReview/remoteDelivery 무효화, preview_manual 및 quote, 도서산간 재평가에 연결되지만 공식 DB 재조회는 없음. confirmedFields의 address 존재로 기존 ADDRESS_REVIEW도 차단되었음.
- 주소·우편번호의 실제 변경에만 기존 address_base/lookup_in_snapshot/enrich_rows 재사용. 수동 분류의 원문 주소 배정/해제도 실제 변경 시 동일 경로. 기존 read snapshot, 조회/근사 제한, DB 미설치/잠금 fallback 유지. 빈 주소나 안전 기본주소 경계 식별 불가 시 기존 주소 검토 유지. 주소 입력 중, 다른 필드 변경, 화면 렌더, 이미 확정된 주문의 DB 조회 없음.
- 수동 입력한 주소 문자열은 자동 정규화 문자열로 치환하지 않는다(사용자 정정 학습 근거 보호). 공식 유일 일치 및 기존 검증 규칙 충족 시 우편번호와 공식 주소 메타데이터만 연결. 상세주소 유지. 기존 입력 우편번호 충돌/복수/기본주소 미확인·근사 후보는 기존 addressReview에 MANUAL 입력 출처를 표시하여 기존 확인 카드에서 사용자 선택/원본 유지 가능. 기존 OCR 근거에 대한 confirmedFields 보호는 그대로. 수동 확인 후보가 현재 주소/번호와 달라지면 폐기하며 merge 시 정확히 동일한 수동 검토만 보존. 직접 입력과 원문 기반 수동 분류의 기존 최초 분석/학습 증거는 변경하지 않는다.
- 기존 preview_manual→가격 계산 및 remoteDelivery 갱신 전에 연결. 도서산간 판단은 기존 주소 문자열 기준 resolver에 위임하며 ADDR-07의 공식 지역 근거 활용 개선은 포함하지 않는다. 기존 quote 재사용 조건 및 운임 정책 변경 없음. 주소 종류의 stale metadata도 실제 주소/번호 변경 시 제거.
- 구현 반영 후 기존 자동 CI 미확인. 실제 설치 DB 실사용 검증 또는 인식률/속도 수치를 주장하지 않는다. 전체 CLOSED 2/9 유지, ADDR-04 종결 보류. 신규 UI/팝업/엔진/검증/빌드/수동 CI/Work/268차 변경 없음.

## 269차 ADDR-04 기존 자동 CI 증분 회수 (2026-12-10)
- 기준 4cb5fe5b14ee3862ec8430abd0f3d8b7a68b8a94. 기존 push 자동 CI 11개 중 완료 SUCCESS 4개: performance/projection 48535803107, terminology 48535803264, history 48535803245, conditional layout 48535803135. 확인된 실패 0. 기존 ADDR-02/03 CLOSED 및 기존 증거 유지.
- 미종결 7개: dispatcher 48535803049 (149114873169 진행 중), dependency 48535802988 (Rust egui 149114888220, packaging 149114888673, XLSX 149114888686, DA 149114888771 진행 중), reception/SQLite 48535802971 (backup 149114763648, Windows 149114763880 진행 중), Windows compile 48535802893 (149114769230 진행 중), unused 48535803227 (Windows 149114723897 진행 중), cell-navigation 48535803122 (149114723962 진행 중), interaction 48535803116 (pending, job 미등록).
- 미종결 workflow 내부 신규 완료 Job 5개 SUCCESS: dependency Python 149114888745, rust-reception 149114763193, category-assignment-contract 149114768765, design-ownership 149114769464, Linux unused 149114725081. 기존 retired integration-release-build 149114771261 skipped는 통과로 집계하지 않는다. 완료 Job과 workflow를 중복 집계하지 않는다.
- 현재 결과에 실제 실패가 없어 실패 원본 로그 회수 및 운영 코드 추가 수정 없음. 수동 주소 편집→기존 공식 조회→우편번호/검토→기존 remote/quote 및 최초 학습 근거 보호의 이전 소스 대조를 재사용한다. Windows/수동 분류 및 관련 dispatcher/SQLite 미완료를 PASS로 간주하지 않는다. 기존 합성 검사는 실제 설치된 주소 DB에 대한 운영 조회 성능이나 실사용 검증을 대신하지 않는다.
- ADDR-04 CLOSED 보류, 전체 ADDR-02/03 2/9(22.2%) 유지. 이후 위 미종결 검사/Job의 새 완료 결과만 회수하며 이미 확보된 4 workflow 및 5 Job은 반복 조회하지 않는다. 신규 검증, 추가 빌드, 수동 CI, 과잉설계, Work 및 268차 작업 없음. 기록만 [skip ci]로 갱신(기존 exact-SHA 보안 정책에 따른 자동 등록 가능).

## 269차 ADDR-05 기존 매장·공장 Excel 주소 연결 대조 및 종결 (2026-12-10)
- 사용자 지시에 따라 ADDR-04 기존 자동 CI 회수 및 종결은 보류하고 ADDR-05 독립 책임 착수. 기존 증거만 재사용, 이번 신규 CI 조회/실행 없음.
- 기준 MAIN d072f141cc36bd66b177d82b43f315ae2dc7e4df. reconciliation.rs: recipientSnapshot에 수취인 전체 보존, 이관·legacyArchived 이후 갱신 금지. workflow.rs: 이관 시 수취인 row 전체 복제 후 출고지별 품목만 분리, queue.snapshot.recipient 및 출고지별 확정 송하인 보존. 따라서 기존 address/postcode/officialAddress의 추가 복사·별도 매핑 불필요.
- output/export.rs: 매장·공장/기타 출고지 기존 공통 출력에서 queue의 확정 recipient.address 사용, sender_for_export의 기존 동일 주소·송하인 보호 유지, 16열 출력. egui-app/src/excel_service.rs: 모든 셀 문자열 기록 및 기존 revision/file/ledger 보호. output/export_history.rs: 동일 revision 및 준비 행 재대조, queue snapshot 전체와 outputRows 기록. 신규 DB 조회·정규화·우편번호 재계산 없이 확정 주소와 원문 상세주소/기존 이력 보호.
- 규격 충돌 명시: 과거 MIGRATION_EXCEL_PLAN.md는 미확인 수하인 우편번호 공란을 언급하나, 현재 승인된 output/export.rs 및 tests/rust-migration/output/src/lib.rs::approved_logen_layout_keeps_reserved_cells_blank_even_when_postcode_is_known는 매장/공장 모두 B/F/G/J 공란을 명시. 현행 승인 계약 우선. B 수하인 우편번호는 공식 일치여도 비워두고 내부 스냅샷에 보존. M 송하인 우편번호와 N 송하인 주소는 기존 규격 유지. B열 자동입력은 별도의 사용자 규격 변경 승인 없이 도입하지 않는다.
- export.rs, export_history.rs, excel_service.rs, output 기존 검사 lib.rs의 blob SHA가 기존 ADDR-03 종결 기준 c24855db와 동일. 기존 output/dispatcher 48514385240 성공, 승계 92ca2dcb의 dispatcher 48526362267 및 dependency/XLSX 48526362561 성공 기록, 270차 XLSX 48531397878 기존 성공 기록 재사용. 최신 MAIN의 workflow 이관 연결은 소스 대조. ADDR-04 신규 변경의 실제 CI 및 운영 DB 종단 실행을 통과로 간주하지 않는다.
- 실제 주소 데이터 전달 누락 없음. 기존 출력 규격/스냅샷/이력 보존 범위로 ADDR-05 CLOSED, 코드 수정 0. ADDR-04 미종결 상태 유지. 전체 ADDR-02/03/05 3/9(33.3%) CLOSED. 신규 UI·엔진·검증·빌드·수동 CI·Work·268차 개입 없음. 문서만 [skip ci] 기록, 기존 보안 자동 등록 정책 유지.

## 269차 ADDR-06 구현 기록 (2026-12-10)
- 기준 MAIN 6e9f12b5. 기존 거래처 단건 저장 client_master::mutate 및 기존/등록형 송하인 settings_store::patch에서 공식 주소 재조회 미연결 확인. 기존 기본 송하인의 명시 조회 버튼은 유지. 별도 검색 UI/팝업 없음.
- address_service::verify_master_address: 기존 주소 구성 평가, address_base, lookup_in_snapshot, 정확·정규화 인덱스 재사용. 주소/우편번호 실제 변경만 조회, 기존 주소의 그대로 상속된 우편번호·공식 메타데이터 폐기. 주소/상세주소 원문은 변경하지 않는다. 유일 일치에 우편번호/공식 근거 반영. 명시 우편번호 충돌은 기존 저장 오류로 전달하여 직원 입력 보호. 복수/미확인/DB 미설치·잠금은 자동 선택하지 않고 원문 유지 및 기존 저장 완료 안내에 미확인 사실 표시(업무 저장 자체는 허용). Windows 기존 조회 경로, busy_timeout=0, 기존 160/240자 경계·인덱스 사용. 입력 중 조회/대량 검색 없음.
- 거래처 CAS expected와 기존 저장 권한/검증 유지. 설정은 기존 CAS에서 기본 송하인 주소·번호·근거를 함께 비교하고, 등록형 송하인은 기존 senderProfiles 배열 CAS 및 ID별 실제 변경만 확인. 별도 상세주소는 저장된 그대로 유지, 공식 기본주소 근거와 구분. 이전 명시 조회로 이미 결합된 기본 송하인 근거는 재조회하지 않는다. 기존 안내/오류 경로 재사용.
- 사업자·판매처·출고지의 송하인 ID와 대리발송 결정 엔진, 이미 확정한 송하인/수취인/배송 이력은 수정하지 않는다. 사업장 주소와 출고지 자체 주소를 송하인 주소로 간주하지 않는다. 거래처 Excel 대량 이관과 기존 거래처 일괄 정리는 ADDR-08 범위; 일괄 저장·갱신 없음. 사용자 명시 승인 없이 다른 건물/주소로 보정 금지.
- 구현 반영 후 기존 자동 CI 미확인. ADDR-04 CI 회수 보류 유지, ADDR-02/03/05 CLOSED 유지(3/9 33.3%). 268차 자동 갱신, 신규 검증, 추가 빌드, 수동 CI, Work 없음.

## 269차 ADDR-07 구현 기록 (2026-12-10)
- 기준 MAIN 5be2523e. 기존 address_service의 officialAddress province/district/town/village 및 법정동 코드가 이미 저장되나 remote_delivery::detect/resolve_recipient 및 reconciliation 신규 자동 판정은 주소 문자열만 사용. 도로명 주소에 법정리가 생략된 경우 기존 교량 연결 예외도 놓칠 수 있음.
- 동일 수취인 주소/5자리 우편번호에 결합된 공식 메타데이터, 기존 자료 기준일·조회 시각·주소 식별값·10자리 행정구역 코드 및 공식 지번의 행정구역 접두 일치가 확인될 때만 공식 시도/시군구/읍면동/리 경로를 기존 detect에 전달. 관련 지번이 대표 지번과 다른 경우 및 메타데이터 누락/불일치는 원래 문자열 판정 유지. 새 지역 규칙·우편번호 범위 추측·DB 조회·가중치 없음. 기존 99개 지역 resource와 최장 일치/auto/review/normal/unknown 규칙 보존.
- 동일 주소의 저장된 선택은 기존대로 유지(수동뿐 아니라 기존 저장 자동값도 소급 재결정하지 않음). 신규/변경 주소의 자동 판정 및 reconciliation의 미확정 신규 결정 경로만 기존 함수로 연결. 구형 확정/잠금/이관/청구 배송 보호 분기, 퀵 체크 해제, 기존 선착불 및 2배 multiplier 수정 없음. 기존 확정 주문 재조회·갱신 없음.
- 공식 지역 입력이 실제 바뀌면 기존 접수 참조/수동 분류 캐시 및 운임 quote 비교에서 재사용을 차단. 기존 공식 근거가 없으면 이전 문자열 경로 유지. 조회 시각 등 운임과 무관한 메타데이터만 바뀌면 재계산하지 않는다.
- 구현 후 자동 CI 미확인. 기존 ADDR-04/06 CI 회수 보류 유지, ADDR-02/03/05 CLOSED 3/9. 268차 갱신 및 별도 UI/신규 검증/추가 빌드/수동 CI/Work 없음. 실제 운영 DB 기반 판정 성능/정확도 측정값 없음.

## 269차 ADDR-08 기존 거래처 주소 정리 조사 (2026-12-11)
- 조사 기준 MAIN d680a13531cf2566656043983f71e2d06d0ec771. 사용자 지시 범위는 최소 연결 방식 조사 및 추적표 갱신. 운영 DB 접속·주소 일괄 조회/수정·코드 구현 승인으로 해석하지 않는다. ADDR-04/06/07 CI 회수 보류 및 268차 제외.
- client_master::mutate → address_service::verify_master_address → mutate_client_checked_v2는 단건 저장 권한, 정확한 기존 행 CAS 및 기존 validate_client/upsert를 재사용한다. verify_master_address는 주소/우편번호 변경 없으면 즉시 반환하고 client_manager의 저장도 dirty 상태에 한정한다. 따라서 기존 주소와 우편번호를 그대로 둔 미검증 거래처 전체에 이 경로를 반복 호출하거나 가짜 변경을 만들어 조회할 수 없다.
- 기존 거래처 Excel 17열에 ID/주소/우편번호 열이 있음(native_workbooks.rs, client_preview.rs). preview_client_workbook은 revision, 원본 입력, 안정적인 신규 ID로 검토 결과를 생성. commit_client_workbook_v2는 저장 전/트랜잭션 안에서 동일 원본으로 검토 재생성, 결과 전체 동등 비교, 기존 유효성/한도/백업/리비전 CAS 후 저장. client_mutation::apply_client_workbook은 ADD/UPDATE만 기존 거래처 목록에 반영하고 ERROR/HOLD가 있으면 저장 거부. 기존 검토 JSON을 직접 덧칠하거나 UNCHANGED를 UPDATE로 강제하면 계약 위반. Excel에는 공식 근거 전용 열이 없으며 근거만 추가하는 행을 기존 CHANGED 필드 목록으로 표현할 수 없다.
- 추가로 확인한 연결 누락: client_preview::candidate는 기존 행을 복제하고 주소/우편번호 셀을 변경하지만 기존 officialAddress를 제거하지 않는다. 향후 Excel 주소 변경 시 이전 근거가 새 주소에 따라가지 않도록 주소/번호 결합을 확인하고 실제 변경 시 stale 근거만 폐기할 필요가 있다. 현재 ADDR-07 소비 경로의 verifiedAddress/postcode 결합 검증은 불일치 사용을 막지만 저장 자체의 정합성 정리와 동일하지 않다. 이번 조사에서는 운영 코드 수정하지 않음.
- 최소 구현안(승인 전): 기존 거래처 Excel 관리의 검토/저장 흐름을 우선 재사용하고 정리 대상에 대해 공식 주소 DB의 읽기 전용 관측을 별도 승인 가능한 검토 입력으로 공급한다. DB 조회는 기존 worker와 address_base/lookup_in_snapshot 등 동일 인덱스·안전 정규화 계약 재사용, 조회당 공통 read snapshot 및 동일 주소 중복 제거. 기존 주소와 우편번호에 결합된 유효 근거는 제외; 삭제/보관 거래처 제외; 빈 주소·복수/불일치·번호 충돌·DB 미준비는 변경 후보 제외 및 기존 안내. 원본 주소/상세주소와 명시 우편번호 보존, 유일 일치에 빈 우편번호 및 공식 근거만 보완. 근거만 추가된 행도 검토 변경으로 드러나야 함. 승인된 관측만 기존 결정적 preview 재생성 계약에 포함하고 자료 기준일/원본 주소·번호/거래처 ID/기존 revision 불일치 시 검토 폐기. 저장 시 기존 권한·백업·검토 동등성·CAS·validate_client/upsert를 재사용하고 신규 DB/저장 엔진 또는 SQL 일괄 UPDATE 금지. 기존 승인 UI에서 해당 검토를 표현할 수 있는 최소 연결 지점은 구현 단계에서 확인; 기존 Excel 규격/일반 import 흐름은 임의로 변경하지 않는다.
- 적용 범위는 현행 거래처 마스터만. 과거 주문·확정 수취인·확정 송하인·출고 이력·학습 근거·사업자/출고지 연결·거래처 이름 및 등급 변경 금지. 실행 시 사용자 명시 검토 및 저장 승인이 필요. 자동 시작/일일 갱신 시 주소 일괄 정리 없음.
- 상태: 조사 및 최소 설계 완료, 구현/실제 적용 미승인. ADDR-08 OPEN, 공식 CLOSED 3/9(33.3%) 유지. 이번 작업은 문서만 변경, 신규 검증·기존 CI 회수/반복·추가 빌드·수동 CI·Work 없음. [skip ci] 지정, 기존 보안 자동 등록 정책은 유지.

## 269차 ADDR-08 승인 구현 (2026-12-11)
- 기존 Excel 관리 메뉴의 거래처 전용 작업을 기존 worker 및 동일 검토/승인/백업 후 반영 화면에 연결. 신규 팝업/저장 엔진 없음. 실제 운영 자료 조회/변경은 이번 작업에서 실행하지 않는다.
- address_service: 단건 저장과 동일 master_address_base/lookup_in_snapshot 재사용. 명시 실행 시 한 개 read transaction, 동일 주소·기존 번호 조합 캐시. 기존 유효 검증·보관·삭제·빈 주소 제외. 유일 일치 및 기존 번호 일치/누락에 한해 관측 후보. 충돌·복수·미확인은 원본 유지 및 검토 사유. 최대 500 UPDATE(기존 화면 표시 한도), 초과는 다음 검토로 보류; 변경 후보를 먼저 배치. DB 조회 실패/기준일 변경은 무단 저장하지 않는다.
- 기존 sourceRevision 및 원본 id/address/postcode, 공식 관측 기준일/자료를 동결. 승인 시 동일 자료 기준일과 변경 후보의 실제 공식 조회 근거 재대조(조회 시각만 기존 값 유지), 변경 시 재검토. 새 후보를 승인 없이 반영하지 않는다.
- data-access: 기존 workbook review shape 및 apply_client_workbook reducer/backup/revision CAS/트랜잭션 내 검토 전체 재현을 공유. 일반 Excel preview/commit과 주소 전용 관측 입력은 분리. 현행 거래처 원본을 복제하고 postcode/officialAddress만 변경; 기존 명시 우편번호 충돌 자동 덮어쓰기 금지. 별도 SQL 일괄 UPDATE 없음. 과거 주문·확정 송하인·사업자/출고지·가격·학습 자료 불변. 기존 거래처 검증 실패는 전체 적용 거부. 일반 Excel에서 주소/번호 실제 변경 시 이전 officialAddress만 제거.
- 코드 연결 완료 후 기존 자동 CI 미확인. ADDR-04/06/07 CI 회수 보류, ADDR-02/03/05 CLOSED 3/9 유지. 268차 제외, 신규 검증/기존 검사 반복/추가 빌드/수동 CI/Work 없음.

## 275차 ADDR-08 승계 및 기존 자동 CI 최초 회수 (2026-12-11)
- 269차 구현 커밋 6be78c0539bebfcdf47406e02232cff4e91f50c4 확인. 기존 구현·설계 및 운영 미적용 상태 승계. ADDR-04/06/07 회수 보류, 268차 제외 유지.
- 기존 push CI 13개: 완료 SUCCESS 4개 — terminology 48606804906, secret 48606804783, unused 48606804850, performance/projection 48606804962. 실패 1개 — conditional layout 48606805317, job 149367900977. 미완료 8개 — dependency 48606805021, interaction 48606805026, XLSX 48606805108, client 48606805000, dispatcher 48606804875, reception/SQLite 48606804905, Windows compile 48606805248, freight 48606805030. 성공 재실행 및 보류 검사 회수 없음.
- 실패 원본: product_excel_ui.rs:297 show_review, “new modal region must reserve its body through a shared fixed layout”. 기존 scroll_region의 auto_shrink=[false,true]는 본문을 고정하지 않으며 변경된 검토 문구로 기존 grandfathered region signature가 달라짐. shared UI audit failures=0. 검사 스크립트·실패 정책 변경 없음.
- b4f9645ff0336fcda6f634d7fadf536ac08eeb8b: 해당 모달 본문 한 곳을 기존 modal_flow_workspace.body_region + ui_layout::fixed_result_viewport로 연결. 기존 스크롤 ID/높이 제한·본문 렌더·헤더/푸터 및 승인/백업/저장 정책 보존. 별도 스크롤 중첩/신규 UI 엔진 없음. 공통 고정 viewport의 기존 함수 계약을 사용하므로 내용에 따라 본문이 줄어드는 기존 동작은 고정 높이로 변경된다. 후속 자동 CI 결과 및 실제 렌더 확인은 미확인.
- 공식 CLOSED 3/9(33.3%) 유지. ADDR-08 종결 보류. 다음 회수는 b4f9645f 후속 기존 자동 CI의 레이아웃 및 8개 미종결 책임의 유효한 완료 증거만, 이미 확보한 성공은 반복하지 않는다. 실제 실패만 수정. 실제 거래처 DB 조회·변경, 신규 검증, 추가 빌드, 수동 CI, 과잉설계, Work 없음. 추적표만 [skip ci] 갱신하며 기존 exact-SHA 보안 자동 등록 정책 유지.

## 275차 ADDR-08 후속 종결 심사 (2026-12-11)
- 이전 성공 4개 workflow(terminology 48606804906, secret 48606804783, unused 48606804850, performance/projection 48606804962) 기록 재사용. 기존 성공 원본 로그/검사 반복 없음.
- 수정 b4f9645ff0336fcda6f634d7fadf536ac08eeb8b의 기존 push 완료 SUCCESS: conditional layout 48607555671(이전 48606805317 실패의 수정 성공), Windows compile 48607553760, dependency 48607553581, XLSX 48607553762. compile job 149370648474의 실제 Windows egui compile, packager, CMD, security, image, popup geometry, shared design, business 및 필수 계약 steps SUCCESS; design-ownership 149370648749 및 category-assignment-contract 149370649123 SUCCESS. retired integration-release-build 149370651248 skipped는 통과로 집계하지 않는다.
- 6be78c0539bebfcdf47406e02232cff4e91f50c4의 기존 미종결 중 신규 완료 SUCCESS: client 48606805000, dispatcher 48606804875, reception/SQLite 48606804905, freight 48606805030, XLSX 48606805108(동일 책임의 b4f9645f 성공과 중복 집계하지 않음). 원래 dependency 48606805021 및 Windows 48606805248은 취소되었으며 b4f9645f 승계 성공만 인정. b4f9645f는 해당 운영 업무/의존성 수정 없이 공통 검토 UI 고정 viewport만 연결한 후속 수정.
- 유일 잔여 interaction: 6be78c05 run 48606805026 recognition-core job 149368293472 SUCCESS, manual-classification 149368294649 in_progress. b4f9645f run 48607553622 cancelled, job 없음. 후속 7909eda69 run 48609594645 pending. 취소/미완료는 PASS 아님. 이후 기존 manual-classification/interaction의 신규 완료 근거만 회수하고 수정된 UI 및 기존 업무 검사 의무 승계 여부를 대조한다. 기존 성공은 반복하지 않는다.
- 검사 책임 12/13(92.3%) 증거 충족, 이전 레이아웃 실패 해소, 신규 완료 실패 0. 실제 잔여 결함 확인 없음으로 운영 코드 수정 0. 실운영 주소 DB 및 실제 렌더 검증은 수행하지 않았으며 CI 결과를 실사용 입증으로 해석하지 않는다. 공식 ADDR-08 CLOSED 보류, 전체 CLOSED 3/9(33.3%) 유지. ADDR-04/06/07 별도 회수 및 268차 제외, 신규 검증/추가 빌드/수동 CI/Work 없음. 문서만 [skip ci] 갱신, 기존 exact-SHA 보안 자동 등록 정책 유지.

## 275차 ADDR-08 최종 종결 심사 (2026-12-11)
- 기존 확보 검사 책임 12개 및 recognition-core 149368293472 SUCCESS 기록 재사용. 기존 성공 로그 재회수/재실행 없음. 신규 완료 manual-classification: 6be78c05 run 48606805026 job 149368294649 SUCCESS, 7909eda69 run 48609594645 job 149381001770 SUCCESS. 두 Job에서 주소·운임, 원문/학습 원장, 거래처, 송하인/Excel 격리, 공통 UI 및 native compile/admission/scope 등 기존 업무 Step SUCCESS 확인. 후속 run의 recognition-core 149381002252도 완료 SUCCESS 메타데이터 반환; 기존 인식 성공을 중복 집계하지 않음.
- b4f9645f→7909eda69 비교 ahead 3/behind 0, 공통 조상 b4f9645f. 변경 5개 파일은 compile/manual workflow 2개와 문서 3개뿐. 운영 소스 및 고정 viewport 수정 보존. 7909eda69 diff에서 두 기존 Step의 반복 cargo --list를 동일 Step 내 1회로 통합하고 발견 조건 -clike, 기존 개별 filter 실행 및 exit guard 보존 확인. 기존 ADDR-08 검사 의무 감소 없음. 다른 차수 CI 최적화 자체의 종결 판정은 하지 않음.
- 최초 설계/구현 및 이전 코드 대조를 재사용: 거래처 전용 명시 검토, 원본 주소/명시 우편번호 보호, 유일 일치의 누락 우편번호 및 공식 근거만 보완, 기존 동결 입력·자료 기준일·승인 시 재대조·백업·revision CAS·트랜잭션 재현/공통 reducer 재사용, 일반 Excel stale 공식 근거 제거, 확정 주문/송하인/학습 근거 보호. 운영 일괄 적용 미실행. 기존 레이아웃 실패는 b4f9645f의 기존 성공으로 해소. 전체 검사 책임 13/13(100%) 충족, 실제 잔여 결함 확인 0, 운영 소스 수정 0. 특정 실운영 주소 DB 조회 성능 또는 실제 화면·운영 일괄 적용 성공을 입증한 것으로 해석하지 않음.
- ADDR-08 공식 CLOSED, 전체 ADDR-02/03/05/08 4/9(44.4%) CLOSED. ADDR-01 및 ADDR-04/06/07 상태 불변, ADDR-09 다음 착수 대기. 268차 제외, 별도 CI 회수·신규 검증·기존 검사 반복·추가 빌드·수동 CI·Work 없음. 문서만 [skip ci] 갱신, 기존 exact-SHA 보안 자동 등록 정책 유지.

## 275차 ADDR-09 주소 학습 연계 설계 감사 (2026-12-11)
- 기준 MAIN 2be3e9d11abf3ee4b2c454b9457e95b1b1a77c82. 최초 승인 설계의 회수 요지 및 ADDR-03 설계/구현 기록 기준: 공식 주소 일치는 객관 관측, 주소 귀속은 기존 인식/직원 판단, 사용자 원문 정정은 기존 감사·학습 원장, 승인 정책은 기존 학습 책임. API 자동 보정을 사용자 정정으로 자동 등록하지 않는다. 최초 설계 전문을 별도 파일로 확정한 것은 아니며 이전 기록 및 회수된 승인 요지를 사용.
- 기존 연결: reception_service.rs:280~324는 실제 소비 officialAddressEvidence만 최초 recognitionContext에 고정하고 enrich 이전 source_recognition 보존. main.rs:4909~4926/5175~5215는 동일 raw의 동결 관측(없으면 명시 null) 재사용 및 오래된 응답 폐기. native_order_change.rs:35~61은 확정 시 최초 분석과 동일 raw·감사 ID manifest 보존. recognition/mod.rs:8733~8786은 동일 확정 raw의 동결 관측 및 확정 필드/결합된 공식 근거 보호. learning_profile.rs:98~145/582~610의 동결 catalog·시각·공통 replay와 기존 가중치 평가가 동일 최초 공식 관측 소비. 현재 DB로 과거 관측 재생성 금지.
- 사용자 정정: manual_workspace.rs:881~978의 기존 주소 직접 입력·원문 분류 및 검토 경로, main.rs:3851~3855 → preview_store.rs:4907~4947의 before/after·원문·assignment 감사, corrections.rs:145~207의 유일 원문/명시 binding 후보, observations.rs:627~703/750~780/1364~1409/1412~1557의 source proof·manifest·독립 관계·후속 수정 검증 재사용. 주소/귀속의 정정은 기존 증명에 따라 적격성을 판단하고, 단순 확정/외부 주소 보완/우편번호·공식 메타데이터 변화는 새 강한 정답으로 만들지 않는다. 기존 약한 unchanged 관측과 명시 정정을 구별. ADDR-05~08의 확정 배송/마스터·지역·일괄 보완은 학습 이벤트 생성 대상이 아니다.
- 승인 정책: gateway.rs:548~563 → recognition/mod.rs:318~329의 native stored profile loader와 baseline-v1 유지. preview_store.rs:1328~1372/2203~2206에서 operational_approval_authority()=None이면 저장 JSON과 무관하게 운영 프로필 없음. 기존 recognition_learning_store의 승인·독립 자료/소비 원장·진단 계약(approved=false, activeBlendWeight=0)을 변경하지 않는다. F03 등 다른 책임의 종결/활성화 승인으로 해석 금지. 주소 전용 가중치·별도 학습 엔진 불필요.
- 실제 누락 A — 공식 후보 승인 출처: main.rs:3510~3523 → manual_workspace.rs:897/978~983 → rules/manual_classification.rs:206~252의 resolve_address_review는 후보 승인 시 set_manual_recipient_field를 재사용하여 confirmedFields에 address를 넣는다(업무 보호로 정상). 그러나 Event::Applied(1130 부근) 및 reception_edit_event는 행동 출처/대상 없이 일반 before/after만 기록. corrections.rs:195~207의 direct_cells/unique_literal은 변경 주소가 원문에 유일하게 존재하는 경우 공식 후보 승인도 source_matched_edit로 추출할 수 있어 일반 직접 정정과 구분되지 않는다. 원문 외 값은 이미 후보 제외되고 observations의 강한 type/owner 증명은 explicit binding 등 별도 요구하므로 실제 활성 학습 오염이 확인된 것은 아니다. 원본 유지 역시 업무 검토 해제일 뿐 독립 정답이 아니다.
- 최소 개선 A(승인 전): 기존 native 적용 이벤트→정정 감사 context의 선택적 action provenance에 성공한 주소 검토의 유형(후보 적용/원본 유지)과 정확 대상 수취인 ID만 전달. 기존 사용자 직접 입력/원문 binding은 그대로; 값/공식 주소 전문 중복 저장 없음. 기존 감사/manifest/소비 원장 유지, 새 테이블/감사 엔진 없음. 공통 corrections/observations에서 해당 공식 검토로 생긴 주소 값/메타데이터만 직접 원문 정정 또는 새 명시 학습 증명으로 승격하지 않게 연결. 주소와 관련 없는 사실·실제 독립 binding 보호, 기존 전후 전이·후속 수정 판단은 보존. 원본 유지/번호만 보완은 신규 정답 0. 과거 provenance 부재를 새 사용자 정정으로 소급 판정하거나 과거 이벤트 재작성 금지; 기존 legacy 후보/독립 증명 계약 유지. 기존 확인된 범위를 넘는 주소 특화 학습 정답이나 name/product 전용 requested_type 정책 확대 금지.
- 실제 누락 B — 동일 원문 거래처 재분석: native_order_change.rs:327~338은 gateway.execute(AnalyzeOrder)를 직접 호출하여 LocalGateway gateway.rs:1239~1245에서 최신 DB 관측을 새로 수집한다. 일반 main.rs:4910~4926은 최초 동결 관측을 analyze_reception_order에 공급하지만 거래처 변경 worker는 우회. 최초 분석 증거 자체는 보호되나 동일 raw의 후보 입력이 자료 갱신으로 달라질 수 있다. 확정 주문 자동 재작성/실제 운영 학습 오염은 확인하지 않았다.
- 최소 개선 B(승인 전): native_order_change의 기존 거래처 재분석만 analyze_reception_order로 연결. 일반 main의 동일 raw+최초 분석 존재 조건과 명시 null(기존 무근거) 규격 재사용; 최초 분석 없거나 raw 변경이면 기존 fresh 경로 유지. 거래처별 카탈로그/별칭 및 기존 수동 모델·가격 재계산은 그대로. 현시점 사후 공식 보정은 기존대로 분리, HTTP 기본 계약 유지. 신규 DB 조회나 캐시, 공통 인식 엔진 수정 불필요.
- 상태: 설계 감사 완료, 실제 연결 누락 2곳, 운영 코드 수정 0. 기존 소스 대조 기반 설계이며 새 CI/운영 데이터 검증 또는 실제 학습 효과를 주장하지 않는다. 전체 공식 CLOSED 4/9(44.4%), ADDR-09 OPEN/구현 승인 대기. ADDR-04/06/07 회수 및 268차 제외, 신규 검증·기존 검사 반복·추가 빌드·수동 CI·Work 없음. 문서만 [skip ci] 갱신, 기존 exact-SHA 보안 자동 등록 정책 유지.

## 275차 ADDR-09 승인 구현 (2026-12-11)
- 기준 MAIN 3e686527d24e9a9a5dea26ce513ba5b34ccfd251. 승인된 두 연결만 변경. A: manual_workspace::apply_inline의 성공한 resolve_address_review에서 기존 audit_before 전달 객체에 addressReviewAction(kind=APPLY_CANDIDATE/KEEP_SOURCE, recipientId)만 추가. 기존 stale/확정 보호 및 실제 적용 결과를 통과한 후 생성. preview_store::reception_edit_event가 기존 context_json에 선택적으로 보존; 기존 schemaVersion=1, before/after, 최초 분석, manifest, 감사 저장 및 수명주기 유지. 검토 행위가 기존 no-op 감사 조건에 걸리면 신규 이벤트를 강제하지 않는다.
- 공통 recognition/corrections::extract에서 해당 schemaVersion과 유효한 행동 종류, 동일 수취인 ID의 address 셀만 명시 binding/직접 정정 후보 추출에서 제외. 공식 검토 자체는 별도 원문 binding을 수행하지 않으며 독립 binding은 별도 사용자 이벤트에서 기존 방식으로 추출. observations의 강한 전이 증명은 기존 공통 추출 결과 소비(정정 후보 없이는 해당 새 type/owner 증명 불가). 기존 원문과 일치한 약한 unchanged 사실 및 다른 필드/사용자 직접 정정·독립 원문 분류, 전이/후속 변경 보호 유지. 과거 marker 없는 감사는 기존 동작, 소급 재작성/새 정답 생성 없음. 별도 테이블·학습 엔진·가중치 없음.
- B: native_order_change::prepare_cancellable 내 거래처 재분석을 기존 analyze_reception_order로 연결. 동일 raw+최초 분석 존재 시 recognitionContext.officialAddressEvidence(없으면 명시 null) 전달, 최초 분석 없음/원문 변경 시 기존 fresh 관측. 기존 거래처별 alias/catalog, 사후 주소 보정, 수동 모델, 가격/운임, HTTP 기본 계약 및 최초 분석/확정 보호 유지. 기존 main과 동일 선택 계약, 새 DB 조회/캐시 없음.
- 기존 baseline-v1·독립 자료/소비 원장·운영 승인 권한 및 확정 주문 정책 수정 없음. 구현 연결, 기존 자동 CI 미확인. 실제 학습 활성화/운영 DB 변경 없음. 전체 CLOSED 4/9(44.4%) 유지. ADDR-04/06/07 별도 CI 회수 및 268차 제외, 신규 검증/기존 검사 반복/추가 빌드/수동 CI/Work 없음. 기존 자동 CI의 관련 완료 증거만 후속 회수.

## 275차 ADDR-09 기존 자동 CI 최초 회수 (2026-12-11)
- 구현 cabc3036bbfedd0f29e25af4c0dc1269ab66f76a의 기존 push workflow 11개 중 완료 SUCCESS 2개: terminology 48615656441, conditional layout 48615656307. 확인된 실패 0. 기존 ADDR-02/03/05/08 CLOSED 유지.
- 미완료 9개: secret 48615656323, performance/projection 48615656651, dispatcher 48615656351, unused 48615656398, dependency 48615656408, Windows compile 48615656366, cell-navigation 48615656263, interaction 48615656368, reception/SQLite 48615656311.
- 미완료 workflow 내부 신규 완료 SUCCESS Job 4개: design-ownership 149399693315, category-assignment-contract 149399693456, dependency Python 149399693240, Linux unused 149399693173. retired integration-release-build 149399695381 skipped는 성공으로 집계하지 않음. Job/workflow 중복 집계 금지.
- 핵심 미완료 Job: recognition-core 149399692479, manual-classification 149399693346, Windows compile 149399693083, SQLite backup 149399692333, rust-reception 149399693014, Windows SQLite 149399693100, Windows unused 149399693673, dependency XLSX 149399692654/egui 149399693334/packaging 149399693363/DA 149399693411. recognition-core의 retired residual-review reference audit Step 성공은 전체 인식 검사 통과 아님.
- 공식 검토 행동의 원문 정정 후보 제외, 직접 수정/binding 보호, 동일 raw의 동결 주소 관측 재사용, 기존 원장/승인 정책 보존은 직전 구현 소스 근거를 재사용하되 핵심 회귀/컴파일 미완료로 실행 기반 종결 보류. 실제 학습 오염 해소 또는 실운영 학습 효과 입증으로 해석하지 않음. 확인된 실패 없음으로 운영 코드 수정 0, 신규 검사/빌드/수동 CI 없음. 공식 CLOSED 4/9(44.4%) 유지. 이후 위 미완료 책임의 신규 완료 결과만 회수하고 성공 2 workflow 및 4 Job은 반복하지 않는다. ADDR-04/06/07 별도 회수 및 268차 제외, Work 없음. 기록만 [skip ci] 갱신, 기존 exact-SHA 보안 자동 등록 정책 유지.

## 275차 ADDR-09 후속 최종 종결 심사 (2026-12-11)
- 구현 cabc3036bbfedd0f29e25af4c0dc1269ab66f76a 기존 자동 push CI의 이전 성공 terminology 48615656441 및 layout 48615656307, 완료 Job design-ownership 149399693315/category-assignment 149399693456/Python audit 149399693240/Linux unused 149399693173 기록 재사용. 기존 성공 로그·검사 반복 없음.
- 신규 완료 SUCCESS workflow 9개: secret 48615656323, performance/projection 48615656651, dispatcher 48615656351, unused 48615656398, dependency 48615656408, Windows compile 48615656366, cell-navigation 48615656263, interaction 48615656368, reception/SQLite 48615656311. 전체 11/11 SUCCESS, 실패·미완료 0. Job 중복 집계하지 않음.
- 핵심 신규 완료 Job SUCCESS: recognition-core 149399692479(기존 고정 baseline 및 독립 주석 field truth 비교, native recognition suite); manual-classification 149399693346(정정 감사 내구성/legacy migration, 원문 근거 후보 추출, 패턴별 학습 원장 및 lifecycle, 문서/수동 귀속·authoritative replay, 주소·가격, 주문 범위 ID/assignment, admission/scope); Windows compile 149399693083(현 Windows egui source 실제 compile, packager/CMD/native security); SQLite backup 149399692333, rust-reception 149399693014, Windows SQLite 149399693100(실제 app Rust/SQLite 지속성 및 격리 fixture 백업·복구·트랜잭션). dependency XLSX 149399692654, RustSec exact lockfile egui 149399693334/packaging 149399693363/DA 149399693411, Windows unused 149399693673 모두 SUCCESS. 이전 skipped release build 성공 집계 없음.
- 종결 판단: 직전 승인 구현의 소스 근거(공식 주소 검토 action provenance 및 대상 address 셀만 정정 후보 제외, 기존 독립 직접 정정·명시 binding 경로 보호, 동일 raw 최초 주소 관측/명시 null 재사용, 기존 공통 replay·원장·자료 독립성·소비 원장·baseline-v1·미승인 운영 반영 차단·확정 주문 보호 불변)와 정확한 구현 SHA의 기존 CI 완료 증거를 결합해 ADDR-09A/B 기술 구현 및 기존 회귀 책임 충족. 새 주소 검토 분기별 전용 실행 증거, 실제 운영 DB 학습 성과 또는 독립 승인 권한 확보를 입증한 것으로 해석하지 않음. 별도 학습 엔진 종결 책임 및 활성화 승인 상태 불변. 실제 잔여 결함 확인 0, 운영 소스 수정 0.
- ADDR-09 공식 CLOSED, 전체 ADDR-02/03/05/08/09 5/9(55.6%) CLOSED. ADDR-01 및 ADDR-04/06/07 기존 상태 유지, 268차 제외. 신규 검증·기존 검사 반복·추가 빌드·수동 CI·Work 없음. 문서만 [skip ci] 갱신, 기존 exact-SHA 보안 자동 등록 정책 유지.

## 275차 잔여 ADDR-01/04/06/07 종결 심사 (2026-12-11)
- 사용자 잔여 업무 진행 승인에 따라 이전 별도 CI 회수 보류 해제. 268차 주소 갱신 성능 업무 및 다른 인식/CI 최적화 책임은 제외. 기존 ADDR-02/03/05/08/09 종결 증거 재사용. 신규 CI/검사/빌드 없음.
- ADDR-04: 4cb5fe5b 기존 성공 4 workflow와 5 Job 재사용. 신규 완료 cell-navigation 48535803122, unused 48535803227 SUCCESS. dispatcher 48535803049, dependency 48535802988, reception/SQLite 48535802971, Windows 48535802893, interaction 48535803116 cancelled. cabc3036은 원 구현의 후손(ahead39/behind0), 기존 성공 dispatcher 48615656351, dependency 48615656408, reception 48615656311, Windows 48615656366, interaction 48615656368 증거 승계. address_service.rs:929~1017의 실제 변경된 미확정 주소만 조회, 명시 MANUAL 검토, 원문 주소 보호 및 번호 충돌 분기와 manual_workspace.rs:1077/1922 연결 보존 대조. 기존 issues/manual_classification/reception_merge 파일은 후속 비교 변경 없음. 11/11 검사 책임 충족, CLOSED.
- ADDR-06: feef2fe6 기존 push SUCCESS layout 48537639086, secret 48537639033, terminology 48537639025, performance 48537639045, unused 48537639206, XLSX 48537639270. interaction 48537639060, dependency 48537639117, Windows 48537639071 cancelled; cabc3036 기존 성공 동일 책임 승계. 후손 비교 ahead30/behind0, client_master.rs:72~103의 verify_master_address→CAS, address_service.rs:885~918의 원문 주소 유지/이전 번호·근거 폐기/명시 충돌 차단, settings_store.rs:255~310의 ID별 등록형 및 기본 송하인 검증/CAS 유지(설정 두 파일 이후 변경 없음). ADDR-08 일괄 정리와 별도 책임. 9/9 검사 책임 충족, CLOSED.
- ADDR-07: 0344de18 기존 push SUCCESS freight 48538468153, secret 48538468327, performance 48538468354, terminology 48538468088, layout 48538468149, reception/SQLite 48538468164, dispatcher 48538468044, interaction 48538468109. 기존 실패 unused 48538468145(job 149123998356), XLSX 48538468257(149123998102), Windows 48538468340(149124030342), cell 48538468246(149123998290), dependency 48538468139(149124026581)의 원본 로그는 모두 E0425 official_remote_locality 미노출. 기존 0dbb66a0의 DA lib native_rules 재노출 수정 확인; 현재 cabc3036의 lib.rs:59 보존. 후손 비교 ahead24/behind0, remote_delivery.rs:85~145, reconciliation 및 reception_service는 변경 없음. manual_workspace.rs:554/659 공식 지역 캐시/quote 조건 유지. 기존 운임/원문·수동 및 확정 보호 유지. 이전 실패는 실패 그대로, 후속 cabc3036의 unused/Windows/cell/dependency 성공 및 dependency XLSX Job 149399692654, 기존 ADDR-08 b4f9645f XLSX 48607553762 PASS를 사용(기존 ADDR-08/09 기록만 재사용). 13/13 검사 책임 충족, CLOSED.
- 위 세 책임의 판정은 기존 구현 소스 보존 및 기존 회귀 성공 증거를 결합한 기술 종결이며 신규 분기별 전용 실운영 실행/주소 DB 정확도·성능 측정으로 해석하지 않는다. 기존 실패 원인 이미 해소되어 추가 운영 코드 수정 0.
- ADDR-01: 최초 승인 회수 요지(실시간 API 대신 공식 로컬 DB, 전체분 설치 및 일변동분 자동 갱신)와 기존 docs/rust-migration/verification-ledger.json의 addressDataCollection20261210(ADDR-01F) 대조. 기존 실제 공식 전체분 20261130 + 20261201~09 일변동 9개 공개 배포 address-data-v1, manifest/ZIP 10개 해시 확인, 861d92e4 원본 8,205,516행 파서 대조 불일치/거부 0, b330c04b 실제 Windows 개발 앱 설치 20261209/16시도/활성 주소 6,428,191 및 관련지번 1,773,175, 수상·관련지번 조회 및 재시작/탭 이동 PASS 기록 확보. 기존 화면 파일/개발 DB를 이번에 직접 열지는 않음. 운영 DB 및 운영 실행본 설치는 이전 사용자 지시에 따라 미수행. 정기 workflow juso-address-data.yml은 매일 13:17 KST schedule 설정, 실제 예약 실행 성공 미확인; 연결된 GitHub fetch의 workflow 목록 및 workflow별 run URL 거부로 새 예약 증거 미회수. 기존 최초 배포 성공과 실제 정기 수집 성공 구분. 268차 성능 개선에 개입하거나 재실행/수동 dispatch/운영 DB 조작하지 않는다. ADDR-01 PARTIAL 유지; 다음 기존 예약 실행 증거 및 기존 사용자 운영 수용 조건 확인만 필요, 신규 개발/검증 업무 생성 없음.
- 전체 공식 CLOSED 8/9(88.9%), 남은 ADDR-01만 PARTIAL. 문서만 [skip ci] 갱신, 기존 exact-SHA 보안 자동 등록 정책 유지. 기존 성공 검사 반복 실행, 추가 빌드, 수동 CI, Work 모드 없음.

## 275차 ADDR-01 최종 종결 심사 (2026-12-11)
- 기존 verification-ledger.json addressDataCollection20261210(ADDR-01F), rawParserComparison20261210 및 developerAppAcceptance20261210의 기존 최초 공개 배포·전체/일변동 원본 8,205,516행·Windows 개발 앱 설치/조회/재시작/탭 이동 PASS 기록 재사용. 기존 테스트/다운로드/파서 실행/개발 앱 조작 반복 없음.
- 기존 공식 주소 정기 수집 workflow juso-address-data.yml ID 447970560, state active, 생성 2026-12-10 14:42:32 KST. 기존 cron 04:17 UTC(13:17 KST) 유지. workflow별 runs URL은 연결 도구 접근 거부, 대체 허용된 repository actions/runs?event=schedule&per_page=30 조회 결과 total_count=0, 반환 예약 실행 없음. 기존 address-data-v1 release ID 476222198 published_at 2026-12-10T05:39:55Z, manifest.json asset updated_at 2026-12-10T05:39:53Z, 신규 20261210/11 자산 없음. 최초 공개 배포와 정기 예약 실행 성공을 구분하며 신규 예약 성공 증거 미확보. 실패/코드 결함으로 간주하지 않음. 수동 dispatch 금지 유지.
- 기존 운영 수용 조건(verification-ledger.json rawParserComparison20261210.remaining 및 developerAppAcceptance20261210.limitations/remaining): 정상 운영 실행본의 운영 주소 DB에서 설정→시스템→주소 데이터 설치·업데이트 완료(이미 설치/진행 중이면 중복 설치 금지), 현재 공개 manifest 기준일/시도/건수 확인, 기존 송하인 공식 우편번호 조회의 수상 53087 및 관련지번 48944 예시 확인(설정 저장 없이 원래 입력 복원), 정상 종료·재시작 후 기준일 유지 확인. 기존 개발 앱에서 수행한 설치 중 탭 이동 및 파서 전수 비교는 반복 요구하지 않는다. 동일 배포 자료일 때만 20261209/16시도/6,428,191건 기준 사용. 운영 설치는 사용자가 승인한 정상 운영 절차에 한하며 개발 환경의 운영 DB 접근/조작 및 추가 빌드 없음. 사용자 완료 보고/시스템 화면 및 조회 결과로 기존 조건 수용 확인 가능; 실제 운영 설치 완료 기록 아직 없음.
- 종결 차단 2건: 실제 정기 예약 실행 성공 증거, 기존 운영 실행본 설치 수용 증거. ADDR-01 PARTIAL 및 전체 CLOSED 8/9(88.9%) 유지. 실제 잔여 결함 확인 0, 운영 소스 수정 0. 268차 성능 개선 개입, 종결 8개 업무 재검사, 신규 검증 업무, 추가 빌드, 수동 CI, Work 없음. 주소 추적표만 [skip ci] 갱신(기존 exact-SHA 보안 자동 등록 정책 유지). 기존 별도 verification-ledger의 PARTIAL 상태 보존.

## 275차 ADDR-01 정기 수집 시간 변경 (2026-12-11)
- 사용자 요청에 따라 juso-address-data.yml 예약 cron만 04:17 UTC(13:17 KST)에서 20:00 UTC(다음 날 05:00 KST)로 변경. 기존 수집/배포, 공개 manifest 마지막 게시, 권한, concurrency, 기존 실패 시 배포 보존 계약 유지. scripts/collect-juso-public.py:156~178의 KST 전일 자료 가용성 조건은 변경하지 않음. 05시까지 전일 자료가 공개되지 않으면 기존 계약대로 실패하고 이전 배포를 유지; 정기 실행 결과 확인 전 추가 재시도 정책 도입 없음.
- 실제 신규 예약 성공 증거 및 사용자 운영 설치 수용 미확보로 ADDR-01 PARTIAL, 전체 CLOSED 8/9(88.9%) 유지. 수동 dispatch, 기존 검사 반복, 추가 빌드, 신규 검증, 268차 개입, Work 없음. 기존 exact-SHA 보안 자동 등록 정책 유지.

## 275차 ADDR-01 정각 회피 예약 변경 (2026-12-11)
- 사용자 승인에 따라 기존 cron 20:00 UTC(05:00 KST)를 20:07 UTC(05:07 KST)로 변경. 05:00 예약의 실제 실행 기록은 이전 조회에서 미확보였으며, GitHub 정각 부하를 회피하는 목적이지 지연 원인 확정이나 실행 성공 증거는 아니다. 기존 수집/배포, 전일 자료 가용성, 실패 시 이전 배포 보존, 권한 및 concurrency 계약 유지.
- 기존 예약 실행 성공과 운영 설치 수용 조건은 미확보 상태 유지. 종결된 8개 업무 및 268차 성능 책임에 개입하지 않음. 수동 dispatch/추가 빌드/신규 검증/Work 없음. 기존 exact-SHA 보안 자동 등록 정책 유지.

## 275차 ADDR-01 정기 수집 안정성 최소 개선 설계 (2026-12-11)
- 사용자 승인 범위: 설계 및 공식 추적표 갱신만. 기준 MAIN 06559eef7cc25d3b8c412974faeb4068dfd212ea, collector blob d409924a5967462f4f1fa6890553be55cfdaa83e, prepare blob 4d7d1e72c96be63e068906f74e502868efac6e08, workflow blob 9a62ae44cab229fda369f2d0ce297b8e042ebed2. 기존 수동 실행 #1 run 48635722682/job 149471439168, 2026-12-11 05:05 KST, 실제 로그 Yesterday's official data not available; keep previous release. 당시 공식 목록의 전일 가용성 미충족을 입증하며 예약 지연 원인 또는 공식 서버 전체 장애를 입증하지 않음. 기존 예약 실행 성공 및 운영 수용 미확보 상태 유지.
- S1 연속 수집: collector main의 전일 max 강제 조건만 제거, latest valid national full cutoff+1부터 KST 어제까지 날짜순 최초 missing에서 중단해 maximal contiguous prefix를 선정. 공식 목록의 isExist=Y 및 실제 기존 download/normalize_daily/package 검증을 모두 통과한 자료만 인정. 이전 정상 배포와 full cutoff 및 latest를 대조하여 둘 중 하나라도 후퇴하면 정상 자료 대기 상태로 기존 배포 유지(최종 publish의 기존 hard regression guard도 유지); 처음 설치라면 유효 full만 있어도 배포 가능. 새 공식 full은 기존 authoritative cutoff 검증 및 전국 ZIP 조건을 충족하며 새 prefix가 과거 배포 latest 이상일 때만 교체. 월/연도 경계는 기존 월별 목록 조회·최신 full 선정·400일 제한 재사용; 정상 목록에 full 미공개이면 기존 배포 유지, 기존 full의 공식 행을 필요한 달 목록에서 확인할 수 있을 때만 그 full을 기준으로 이어서 수집. 공식 제품 규격/잘못된 날짜/상충 행/유효 full 범위 위반은 실제 오류. 하루도 건너뛰거나 가상의 빈 ZIP 생성 금지. 이전 누락이 해결되면 다음 기존 예약에서 자동으로 연속분 회수.
- S2 공개 대기·실제 오류: exit 0의 UPDATED(검증된 체인 배포), UP_TO_DATE(기존 체인과 동일), WAITING_SOURCE(정상 목록에서 아직 다음 자료 미공개), WAITING_GAP(최초 누락 이후 Y 존재). prefix가 실제 진전하면 UPDATED와 firstMissing 및 대기 사유를 함께 로그로 남김. 정상 대기는 공개 성공 또는 운영 수용 증거가 아님. 공식 통신/timeout/HTTP/JSON/상품계약 오류, 목록 상충, Y인데 ZIP 다운로드 실패, 날짜/ZIP/CRC/CP949/필드 수/행 수/해시/공식 정정 순서 불명/배포 실패는 FAILED nonzero, 기존 정상 배포 유지 노력 및 다음 예약 재시도; RETRY_PENDING은 오류의 후속 재시도 설명일 뿐 성공 exit가 아님. 의도적 no-op과 정상 공식 No Data(dtaVl=0 및 기존 공식 pair 검사) 구분. 날짜/상태/firstMissing/기준일 및 실제 재사용·다운로드 건수를 기존 로그/step summary에만 남김.
- S3 중복 다운로드: --publish에서 기존 공개 manifest/source-receipt 및 release asset 이름/크기 목록을 먼저 재사용. 공식 listing의 날짜, 실제 download request identity(fileNm/tmprFileNm/fileSn/atflNo 등), dtaVl 및 제공되는 수정 식별값의 안정적인 비교 정보를 기존 source-receipt에 선택적으로 보존하고 해당 manifest의 digest와 결합(기존 schemaVersion=1 및 앱 계약 불변). 기존 receipt에는 dtaVl/manifest 결합 및 공식 콘텐츠 변경 불변성 보장이 없어, legacy/누락/불일치/변경/신규 연속분 또는 정기 전체 재대조 시 기존 download→normalize_daily→prepare.package 경로로 선정 체인을 재구성. 단순 파일명/날짜/행 수 동일을 원본 바이트 동일로 취급하지 않음. 비교 가능한 기존 영수증+manifest+asset 메타데이터와 prefix 모두 동일한 일반 예약은 목록 확인만 하고 종료; 23:07 예약은 기존 동일 원본 검증 경로를 사용하는 하루 1회 전체 재대조(새 테스트 업무 아님), 공식 메타데이터가 그대로인 정정 탐지의 최소 보완. 공식 서버가 신뢰 가능한 강한 콘텐츠 식별자/조건부 응답을 제공한다는 증거는 없으므로 ETag 등 추정 재사용 금지. 새로운 자료/정정 발견 시 기존 전체분과 필요 일변동분 재다운로드가 발생할 수 있다는 비용을 명시적으로 수용; 모든 중복 제거 또는 무지연 정정 탐지 보장 아님. 기존 manifest와 동일한 체인은 ZIP/manifest 재업로드 없음. 필요 시 기존 영수증의 비교 정보만 갱신할 수 있도록 하되 manifest digest 불일치 시 빠른 종료 금지. --out 비게시 경로의 실제 패키지 생성 계약 유지. 신규 캐시 DB/별도 아티팩트/새 저장소 없음.
- S4 예약: 기존 단일 workflow, 05:07/09:07/13:17/18:07/23:07 KST(UTC cron 7 20,7 0,17 4,7 9,7 14 각각 * * *). 23:07만 기존 전체 원본 재대조 모드 선택(예약 이벤트/cron 분기; 수동 기존 실행은 보수적 전체 경로, 실제 수동 실행 금지). 기존 permissions contents:write, checkout pin, timeout 30분, concurrency juso-address-publish cancel-in-progress:false 유지. 추가 workflow/CI 검사/상시 Runner/반복 sleep/즉시 retry loop 없음. 예약 지연/누락은 후속 예약으로 완화하며 보장하지 않음.
- S5 배포 보호: 기존 prepare-juso-release.py 및 schemaVersion=1, SHA-256 이름 불변 ZIP, 실제 원본/normalized ZIP 영수증, 전국 full/일변동 pair/CP949/CRC/크기/행 수/날짜/400일 제한, 순서 및 후퇴 거부, 기존 asset size guard, manifest 마지막 게시 유지. 모든 새 prefix 검증 완료 전 공개 변경 금지. 공식 정정은 명확한 공식 단일 권위 자료 및 날짜순 재구성으로만 수용; 충돌/정정 순서 불명은 중단. 기존 publish의 source-receipt.json/manifest.json --clobber는 원자적 교체가 아니므로 게시 도중 중단 시 일시적 불가/영수증 불일치 가능성을 숨기지 않는다. 이번 최소 설계에서 새 배포 프로토콜을 만들지 않고 기존 보호를 유지, 영수증 불일치 시 full 검증 fallback, 실제 공개 manifest 교체 실패는 FAILED 및 기존 배포 복구 필요 상태로 보고(기존 정상 ZIP/클라이언트 로컬 DB 삭제 없음). 현재 구현이 원격 manifest 항상 보존을 보장한다는 주장 금지.
- 승인 후 수정 대상 운영 파일은 collector와 기존 workflow 두 개, 추적표 갱신. prepare 모듈/앱/SQLite/학습/268차 변경 없음. 설계만 승인 대기, 추가 구현 0, 신규 검증/기존 검사 반복/추가 빌드/수동 CI/Work 없음. 실제 신규 예약 결과는 이후 기존 자동 실행만 회수. ADDR-01 PARTIAL 및 기존 종결 8개/9(88.9%) 유지. 추적표만 [skip ci] 갱신, 기존 exact-SHA 보안 자동 등록 정책 유지.

## 275차 ADDR-01 S1~S5 안정성 승인 구현 (2026-12-11)
- 기준 MAIN bcbe0aa39abcb6da640323a4a3f113e69c7ffca0, 승인 설계 39609b58. collector와 기존 workflow만 운영 수정, 이 추적표 동시 기록. S1: 월별 목록 단일 조회 재사용, 최신 공식 full 및 이전 배포 full의 월 목록 보완, 공식 Y 날짜의 최대 연속 prefix만 선정. 최초 누락에서 중단, 기존 full/latest 후퇴 시 정상 대기(기존 공개 asset이 빠졌다면 실제 오류). 공식 No Data는 기존 normalize_daily/package 검증을 통과해야 반영. full/일변동 상충·날짜·400일 경계 오류 유지.
- S2: 기존 stdout에 구조화 status/through/firstMissing/waiting/downloaded/reused 기록. UPDATED/UP_TO_DATE/WAITING_SOURCE/WAITING_GAP 정상 종료, 비게시 실제 생성 PREPARED, 통신/공식 규격/검증/배포 오류 FAILED 및 예외 재발생(nonzero). 진전과 다음 자료 대기 동시 기록. 대기 성공을 배포 성공으로 간주 금지.
- S3: release_state에서 기존 release/manifest/source-receipt/asset 이름·크기 확인. 기존 manifest schema1의 날짜순·SHA256 이름/크기/400일 계약 확인, canonical manifest SHA256과 기존 영수증의 공식 full/daily 목록 행 전체를 결합. 행 전체 비교는 명시 수정 정보 누락을 방지하는 보수적 선택(비본질 행 속성 변경 시 재다운로드 가능). legacy/누락/불일치/신규/변경 및 --refresh는 기존 전체 선정 prefix의 download/normalize_daily/prepare.package 수행; 일반 예약의 동일 prefix/영수증/asset 일치만 다운로드 생략. 기존 receipt JSON 손상은 재구성, 접근 오류는 실제 실패. 비게시 --out은 실제 생성 유지. 동일 체인의 ZIP 및 manifest 덮어쓰기 없음, 누락 asset은 재구성 성공 후 기존 이름으로 보충, 변경 영수증만 게시. 기존 일일 전체 재대조로 동일 목록 내부 정정을 완화하되 완전 탐지 보장 아님.
- S4: 단일 기존 workflow의 KST 05:07/09:07/13:17/18:07/23:07 cron, 마지막 예약 및 기존 수동 이벤트에만 --refresh. 기존 permissions/checkout pin/timeout 30분/concurrency 보호 그대로. 수동 실행 없음.
- S5: prepare-juso-release.py, 원본 ZIP/CRC/CP949/행 수/날짜 검증 경로, schema1, 불변 SHA256 ZIP, 원본 영수증 유지. 배포 직전 기존 release 재조회로 hard regression guard 및 asset 크기 재대조, 모든 후보 검증 이후 영수증/manifest 마지막 순서 게시. 기존 clobber 비원자성 한계 유지, manifest 접근/교체 오류 FAILED(자동으로 새 release 취급하지 않음). 새 캐시/저장소/엔진 없음. 공개된 과거 ZIP과 운영 DB 수정/삭제 없음.
- 구현만 반영, 실행 기반 검증 미확인. 기존 예약 결과 및 운영 설치 수용 증거 필요, 전체 CLOSED 8/9(88.9%) 유지. 신규 검증/기존 검사 반복/추가 빌드/수동 CI/268차 개입/Work 없음. 기존 exact-SHA 보안 자동 등록 정책 유지.

## 275차 ADDR-01 예약 Workflow 재등록 유도 (2026-12-12)
- 10:11 KST 기존 repository schedule 실행 조회 총 1건(공휴일 run 48738143499 성공), 주소 workflow ID 447970560 예약 0건. 기존 active, updated_at 2026-12-11 13:53:43 KST. 기존 address-data-v1 manifest updated_at 2026-12-10T05:39:53Z, 최신 일변동 자산 20261209. 내부 스케줄러 원인 미확정. 사용자 승인에 따라 기존 .github/workflows/juso-address-data.yml 삭제와 .github/workflows/juso-address-sync.yml 추가를 동일 Git tree/commit으로 반영하여 신규 등록 유도. 원래 YAML blob d2e49540b1e81483710c625cc2bec7434937b7f9 그대로 재사용(바이트 변경 0), 표시 이름/cron 05:07,09:07,13:17,18:07,23:07 KST/concurrency/권한/checkout/timeout/실행 인수 유지. MAIN에 구·신 파일 동시 존재하지 않도록 단일 커밋으로 교체. GitHub의 과거 Workflow 기록은 삭제 대상 아님; 신규 등록 자체 및 기존 등록의 내부 정리 여부는 미확인. 파일명 교체가 예약 문제를 해결한다는 보장 없음.
- collector/prepare/공휴일 workflow/기존 release 및 운영 DB 변경 없음. 268차 개입 없음. 기존 예약 실행 성공 및 운영 설치 수용 증거 미확보로 ADDR-01 PARTIAL, CLOSED 8/9(88.9%) 유지. 신규 검증/추가 빌드/수동 CI/기존 검사 반복/Work 없음. [skip ci] 및 기존 exact-SHA 보안 자동 등록 정책 유지.

## 287차 ASR-01~03 — 사용자 주소 검색 독립 업무 등록 (2026-12-12, 사용자 승인)

- 목적: 사용자가 입력 화면에서 원하는 공식 주소를 찾고 직접 선택하는 검색 기능. ADDR-01~09의 자동 주소 검증, 발주서 분석, 원문 좌표/귀속, OCR, 학습, 기존 데이터 수집 및 268차 갱신 성능 업무와 분리. 기존 ADDR 종결/진행률(8/9) 변경 없음. 동일 로컬 공식 주소 DB의 데이터/읽기 snapshot/기존 공통 문자열 유틸리티를 재사용하며 검색 엔진의 결과를 자동 인식 근거로 전달하지 않는다.
- ASR-01 조사 근거: MAIN bcc8727eb862da074ad3317c9a814e68959aff5d 및 e3ba1e25ff7a787f5c2564b0241b629dd4333769의 address_service.rs. addresses, related_lots, metadata 기존 테이블; 정확 일치/공백 제거/번호+지역 인덱스 각 3개(명시 인덱스 9개). address_matches의 LIMIT 2는 기존 검증 계약이며 변경하지 않는다. 설정의 주소 검색은 lookup_exact_address를 호출하여 전체 기본주소의 유일 일치를 요구한다. 공식 TXT f[10] 도로명은 현재 전체 road 문자열에 결합, f[21]/f[22] 중 하나의 건물명만 저장. 원본에 없는 상호명이나 누락된 건물 별칭은 검색 보장 대상이 아니다.
- ASR-02 승인 검색 범위: 전체 도로명/지번/관련 지번, 도로명/지역/건물명 단독 및 조합, 번호, 우편번호, 붙여쓰기, 지역 축약/생략, 토큰 순서 변경, 상세주소 포함 입력, 제한적 오타 및 부분 검색. 명시 번호/지역 조건을 보존하고 복수 후보를 사용자에게 제시한다. 전국 중간 문자열 검색(특히 1~2글자)은 추가 기술 결정 전 미완료 범위로 명시. 사용자 검색과 엄격한 기존 검증을 혼용하지 않는다.
- ASR-03 승인 기본 방향: 기존 9개 인덱스/테이블/공식 데이터 유지. 활성 주소의 B-tree 기반 신규 기본 인덱스 5종 계획: IDX-01 정규화 도로명+도로 본번/부번, IDX-02 정규화 대표 지번 지역명+지번 번호, IDX-03 관련 지번 지역명+본번/부번, IDX-04 정규화 건물명, IDX-05 우편번호. 별도 행정구역 인덱스는 선행 추가하지 않으며 기존 전체주소 접두어/지역 필드/후보 필터 활용. 도로명 코드 및 법정동 코드는 후보 범위와 동일성에 활용하되 별도 도로/행정 마스터 테이블은 만들지 않는다. 실제 DDL은 ASR-04 상세 구현 시 정확한 검색 표현식/복합키/실행 경로에 맞춰 결정. 인덱스 수 5개는 기본 계획이며 신규 성능 입증을 뜻하지 않는다.
- 정확한 스키마 보완: addresses.main/sub는 도로명 건물번호이므로 대표 지번 번호에 재사용하지 않는다. 대표 지번의 끝 번호 표현식은 기존 addresses_jibun_number_region의 표현식 재사용을 우선 검토. 관련 지번의 main/sub/mountain/legal_code는 관련 지번 자체의 값이며 원본 행정구역은 jibun 문자열에만 남는다. 도로명과 관련 지번 지역명은 기존 문자열의 공식 생성 규칙으로 복원할 수 있을 때 표현식 또는 최소 검색용 키로만 확보; 기존 DB에서 복원 불명확 시 추측하지 않고 기존 정확/번호 조회 경로를 보존한다. 새 원본 수신 시 기존 파서가 읽는 공식 필드를 사용. 새 원본 다운로드를 강제하지 않는다.
- 기존 addressSearchVersion 1/2의 의미를 유지하고 사용자 검색 인덱스 준비 여부는 별도 metadata 키(가칭 userAddressSearchVersion)로 구분. 기존 SYNC_LOCK, WAL, 전체분 교체 슬롯 및 일변동 트랜잭션 재사용. 기존 설치 DB의 1회 인덱스 구성과 새 전체분의 인덱스 구성을 분리 확인하며 동일 버전 재구성 금지. 신규 검색 준비 실패를 기존 검증 불가로 전파하지 않도록 기존 경로를 보호한다. 원본 테이블 복제/신규 DB/전국 주소 상시 메모리 적재/외부 API/검색 서버/신규 의존성 없음. FTS5/trigram 실제 지원 및 용량 미확인으로 채택 보류.
- ASR-03의 미확정 사항: 신규 인덱스의 실제 저장 용량 및 검색/갱신 지연, 부분 문자열의 전국 검색 전략, 기존 데이터 복원 SQL 또는 최소 키 컬럼 선택. 실측하지 않았으며 이를 완료/통과로 판정하지 않는다.

| ID | 업무 | 상태 |
|---|---|---|
| ASR-01 | 기존 공식 주소 데이터 및 인덱스 조사 | 조사 완료 |
| ASR-02 | 검색어 및 검색 조건 | 설계 승인 |
| ASR-03 | 최소 검색 인덱스 | 기본 설계 승인 / DDL 및 전국 중간 문자열 전략 미확정 |
| ASR-04 | 공통 주소 검색 엔진 | 상세 구현 설계 제안 / 승인 대기 |
| ASR-05 | 공통 검색 UI | 미착수 |
| ASR-06 | 각 입력 화면 연결 | 미착수 |
| ASR-07 | 무결성 및 과잉설계 재감사 | 미착수 |

### ASR-04 상세 구현 설계 제안 (아직 구현 승인 없음)

1. 경계: 신규 egui 주소 검색 모듈(가칭 address_search.rs) 하나. 기존 address_service의 읽기 전용 DB 열기/자료 기준일/공식 주소 키와 공통 문자열 처리만 최소 공유. 기존 검증 함수의 LIMIT 2, 단일 일치 및 정규화/귀속 판단은 그대로 둔다. 검색 엔진은 UI 상태나 업무 DB 저장을 소유하지 않는다.
2. 입력: 원문 검색어, 페이지 커서. 공백/행정 별칭의 검색용 정규화, 명시 번호/산/지하 등의 구분 보존. 단독 5자리 숫자는 우편번호 경로, 도로/지번과 함께 나온 숫자는 주소 번호 조건으로 해석. 숫자 포함 도로명/건물명 자체를 번호로 오분리하지 않도록 공식 이름과 대조. 동/층/호 등 명확한 상세주소만 분리하고 불명확한 문자열은 보존. 검색어의 해석이 여러 개인 경우 근거 있는 조회 경로를 함께 사용하되 원문을 덮어쓰지 않는다.
3. 조회: 정확/정규화 전체주소 → 도로명/지번/건물명/우편번호의 인덱스 조회 → 남은 지역/토큰 조건 대조 → 제한된 부분/오타 후보. 번호 또는 명확한 지역으로 후보를 좁힌 뒤에만 기존 편집거리 등의 순수 유틸리티 재사용. 명시 조건 불일치는 정상 후보와 섞지 않는다. 전국 비인덱스 LIKE '%...%' 반복 실행 금지. 특정 경로의 후보 상한 초과 시 전체 검색 완료라고 주장하지 않고 추가 검색어 안내 또는 추가 페이지를 반환한다.
4. 결과: 공식 복합키 (id,road_code,level,main,sub)로 중복 제거. 관련 지번은 기존 composite join을 사용하며 대표 지번과 일치한 관련 지번을 구분해 표시할 수 있게 반환. 서로 다른 도로/번호/층구분을 id 하나로 합치지 않는다. 후보는 공식 도로명주소, 대표 지번, 일치한 지번(있을 때), 저장된 건물명, 우편번호, 자료 기준일, 일치 유형을 제공. 폐지 주소 제외. 우편번호 없는 공식 레코드는 없는 값으로 표시하고 임의 번호 생성 금지.
5. 정렬 및 페이지: 정확 전체주소 > 공백/별칭 정규화 전체주소 > 명시 도로명/지번 및 번호 일치 > 건물명 정확 일치 > 모든 검색어 일치 > 부분 일치 > 제한적 유사 후보. 같은 순위는 공식 주소/숫자 번호/복합키 기준의 안정 정렬. 최초 30건, 다음 페이지 존재 여부 또는 검색 범위 제한 상태 반환. 정렬 전에 무관한 LIMIT를 적용하여 적합 후보를 누락하는 방식 금지. 광범위한 조건에서 완전한 관련도 정렬을 보장할 수 없으면 검색어 추가 안내. 커서는 동일 검색어/자료 snapshot 식별에 결합하고 DB 갱신 시 첫 페이지부터 다시 조회.
6. 적용: ASR-04는 후보 조회 결과만 반환. ASR-05/06에서 사용자가 선택한 복합키를 최신 공식 DB의 활성 레코드로 다시 확인하고 선택한 기본주소와 우편번호를 해당 편집 초안에 적용. 원래 상세주소는 보존하되 기본주소가 달라진 경우 사용자에게 확인하도록 설계; 해당 화면에 없는 필드를 새로 추가하지 않음. 저장은 기존 각 화면의 저장/CAS 계약 유지. 검색 결과만 도착했다고 자동 저장/변경하지 않는다.
7. 동시성: 기존 LatestJob, 최신 요청 generation, 공통 IME/키보드 탐색을 ASR-05에서 활용. UI thread의 SQLite 조회 금지. 150ms 입력 debounce와 30건 첫 결과는 제안값, 정확 50ms/일반 100ms/부분 200ms는 설계 목표이지 측정값 아님. 읽기 snapshot은 개별 조회 중 일관성 보장; 오래된 응답 및 자료 변경은 폐기/재조회. 캐시 서버/추가 worker 체계/학습/검색 이력 수집 없음.
8. 적용 화면 순서: 입출고지 → 사업자 → 송하인 → 거래처 → 수취인 직접 편집/수동 접수의 사용자 검색 버튼 또는 입력 UI. ASR-04에서는 화면 연결 및 발주서 분석 변경 없음. ASR-05/06 상세 UI 설계와 적용 승인 별도.
9. 진행 조건: ASR-04 상세 설계 사용자 승인 후 기본 인덱스와 후보 검색 엔진의 최소 코드만 반영. 실제 전국 DB/Windows/FTS5/검색 속도 미확인. 기존 ADDR-01~09 및 DSP-F 상태 변경 금지. 신규 검증/기존 검사 반복/추가 빌드/수동 CI/Work 없음. 이번 커밋은 추적표 문서만 [skip ci]로 갱신; 기존 exact-SHA 자동 보안 정책은 그대로 둔다.

## 287차 ASR-04 승인 구현 — 독립 사용자 주소 검색 (2026-12-12)

- 사용자 승인: 신규 기본 인덱스와 사용자 후보 검색 엔진 구현, UI 및 기존 호출부 연결 보류. 기존 ADDR-01~09/발주서 분석/학습/DSP-F 및 268차 상태 유지.
- 신규 egui-app/src/address_search.rs: read-only snapshot, 기존 정규화/시도 별칭/숫자 분리/순수 편집거리 유틸리티 재사용. 전체 도로명/대표 지번/관련 지번 정확 및 기존 compact 인덱스 조회, 5개 신규 표현식 B-tree의 이름 접두어/번호/건물명/우편번호 조회, 시도 축약 및 지역 필터, 붙여쓴 도로/지번+번호와 범위 내 부분 일치, 명시 번호/지역 검토, 제한적인 한글 1글자 오타(기본 검색 결과 없고 번호 및 이름 접두어/지역으로 제한한 후보만). 검색 결과 반환 전 공식 복합키 중복 제거, 관련 지번 join의 활성 조건 유지, 결정적 정렬, 30건 페이지 및 query/date/archiveChain/version 결합 커서. 명확한 동/층/호 상세 문자열 분리; 입력 원문을 저장하거나 수정하지 않는다.
- 신규 인덱스 정확 DDL 5개: user_address_road(도로 문자열에서 기존 행정구역 및 실제 도로번호/level을 빼서 복원한 이름, main, sub), user_address_lot(지번 문자열의 마지막 지역명, 실제 지번 끝 번호 표현식), user_related_lot(관련 지번 문자열의 마지막 지역명, 관련 main/sub), user_address_building(공백 제거 건물명; 비어 있지 않은 활성 주소), user_address_postcode(postcode). 모두 활성 부분 인덱스. 대표 지번에 도로 main/sub를 사용하지 않는다. 관련 지번의 산 여부 및 대표 지번 산 표기 보존. 도로/지번 표현식은 기존 공식 문자열 생성 규칙을 기반으로 구성하며 기존 데이터/테이블 복제 및 추가 컬럼 없음. SQLite 내장 JSON 문자열 함수로 지번의 마지막 지역 토큰을 추출; 기존 SQLite JSON 기능 재사용. 실제 전국 자료의 표현식 및 실행 계획/용량 미검증.
- 기존 addressSearchVersion 1/2 및 9개 기존 인덱스 불변. userAddressSearchVersion=1로 별도 준비 상태. 기존 SYNC_LOCK/startup 및 공식 동기화 후 1회 생성 경로 재사용. 기존 공식 주소 커밋 이후 별도 트랜잭션으로 생성하여 신규 인덱스 준비 실패가 기존 주소 설치/검증 성공을 롤백시키지 않도록 결정. 기존 전체분 교체 직후 잠시 새 검색 인덱스 미준비 상태 가능; 기존 정상 주소 데이터는 조회 가능. 일변동분은 설치된 일반 인덱스를 SQLite가 DML과 함께 관리, 동일 버전은 재구성하지 않음. 사용자 검색 인덱스 실패는 기존 상태 표시에서 별도 안내. 기존 수집/배포/검증 판정의 변경 없음.
- 범위 제한: 개별 조회 2048건 초과 또는 전체 후보 8192건 초과 시 해당 임의 절단 집합은 정렬에 사용하지 않고 requiresRefinement=true/complete=false 반환. 다른 완전한 조회 경로의 결과는 표시 가능하지만 전국 전체 순위라고 주장하지 않음. 번호가 없고 광범위한 검색 또는 짧은 중간 문자열은 추가 검색어 안내 대상. 부분/오타 검색의 전국 보장 및 FTS5/trigram, 모든 건물 별칭, 다중/불명확 번호 및 상세주소 형태는 미완료. 검색 결과 관련도/실제 속도 및 SQL 성능 목표 미측정.
- address_service.rs는 공통 함수 visibility 및 선택적 인덱스 관리만 변경; 기존 lookup_exact_address/address_matches/LIMIT 2/official_source_evidence/near_address_review/enrich_recognition/학습 및 모든 화면 호출부 그대로. main.rs는 모듈 등록 1행. ASR-04 엔진의 public(crate) search entry는 ASR-05/06 이전 미연결이므로 해당 entry에만 dead_code 허용. 신규 의존성/DB/서버 없음.
- ASR-01 조사 완료, ASR-02 설계 승인, ASR-03 기본 인덱스 코드 반영(전국 중간 문자열 기술 및 실측 미확정), ASR-04 기본 엔진 PATCH/STATIC (전국 중간 문자열, 일부 복합 검색 및 오타의 범위 제한 남음), ASR-05/06 미착수, ASR-07 미착수. Windows 컴파일, 실제 DB 및 기존 자동 CI 결과 미확인. 신규 검사/추가 빌드/수동 CI/Work 없음. MAIN 공동 사용, 단일 [ci defer].

## 287차 ASR-04 정적 재감사 및 검색 조건 수습 (2026-12-12)

- 기준 MAIN 7434f1c8031cc95625bad308af985580930e48c4, 사용자 승인: ASR-04 전체 소스 재감사 및 확인된 결함 최소 수정. UI/발주서 분석/ADDR 기존 업무/268차/DSP-F 제외.
- 확인 결함: 도로명/지번 번호 후보에서 다른 주소 표기의 지역 토큰을 혼합해 일치 처리 가능, 지역명 접미/중간 문자열을 명시 행정구역으로 오인, 붙여쓰기 행정구역 검증이 임의 부분 문자열에 의존, SQL에서 광주 같은 시도 별칭을 강제 치환하여 다른 실제 시군구 후보 누락, SQLite lower와 Rust Unicode lower의 불일치 가능, 명확한 전체주소를 찾은 뒤에도 일반 이름/지역/문자별 suffix 반복, 복합 인덱스 선두 이름의 범위 조건으로 완전 도로명+번호 조회의 뒤 번호 키 활용 저하, 제한 후보 완료와 전국 부분/오타 검색 완전성의 혼동.
- 수정: 같은 도로명 또는 같은 지번 표기 내부에서 번호/지역/이름을 함께 검토. 공식 행정 토큰 및 별칭의 순서 보존 조합으로 붙여쓰기 검토, 명시 도로명은 실제 이름 또는 검증된 행정구역+이름에 한정. 광주 등 축약의 SQL 강제 치환 제거, ASCII case-fold 일치. 도로명 복원에서 공식 prefix/번호 불일치 시 빈 이름(추측하지 않음). 기존 숫자/level/산/관련 복합키 및 전체주소 정확/정규화 계약 유지.
- 성능: 중복 검색어 제거, 정확/정규화 전체주소의 세 출처가 모두 조회되고 일치하면 광범위한 후속 조회 생략. 실제 도로명/지번 이름+번호는 선두 equality 우선; 붙여쓰기 suffix probes는 정상 후보가 없을 때만 실행. 도로명 명시 시 무관한 지번/건물 경로 생략, 번호 없는 시도 단독 광범위 탐색 제한, 기존 2048/8192 후보 상한 유지. 응답 searchScope로 정확주소/우편번호/인덱스 후보를 구분(complete는 수행한 범위의 상한 미초과 의미이며 전국 부분/오타 완전성을 뜻하지 않음). 신규 캐시/테이블/인덱스/의존성 없음.
- 잔여: 지역 접미가 없는 짧은 중간 문자열, 광범위한 건물/지역 후보, 모든 복합 건물명·번호·상세주소 형태, 오타 첫 음절 및 전국 중간 문자열 재현율은 미완료. 동일 공식 키의 여러 관련 지번 중 대표 후보 하나를 반환하는 계약 유지. 실제 SQLite 실행 계획 및 전국 DB 크기/검색 품질/속도/컴파일/기존 CI 미확인. ASR-04 PATCH/STATIC 유지, ASR-07 미종결. 운영 파일 address_search.rs만 수정, UI/기존 검증 함수/주소 갱신 변경 없음. 신규 검사/추가 빌드/수동 CI/Work 없음. MAIN [ci defer].

## 287차 ASR-04 부분 문자열/오타 검색 보완 (2026-12-12, 사용자 승인)
- 기준 MAIN 7abf8f0b46bee8acadc6a7dbd81c9ab50cbe359c. SQLite 공식 FTS5 문서(https://www.sqlite.org/fts5.html) 및 expression index 문서(https://www.sqlite.org/expridx.html) 비교. FTS5 trigram은 일반 중간 문자열에 유용하지만 MATCH 3 Unicode 문자 미만을 처리하지 못하고 전국 주소별 전문 인덱스는 저장/갱신 비용이 미측정. FTS5 및 별도 검색 서버는 이번에 도입하지 않는다.
- 기존 정확/접두어/번호/지역 경로를 우선하고 정상 후보가 없을 때만 전국 중복 제거된 명칭 사전에서 중간 문자열(2자 이상), 제한적 한글 1-edit 후보(3자 이상)를 추출한다. 첫 음절 오타도 마지막 음절과 길이 조건으로 후보 추출 가능. 기존 edit_distance/jamo/숫자 보존 재사용. 도로/지번 오타는 명시 번호가 있는 경우만, 건물명은 번호/구분 조건 없는 경우만. 다른 입력 조건과 공식 번호/산/지하를 대조하며 단일 후보도 자동 적용하지 않는다. 정상 결과 존재 시 하위 근사 검색 생략, 완전한 전국 재현율을 주장하지 않는다.
- 설계 변경: 동일 주소 DB에 주소 원본을 복제하지 않는 파생 명칭 테이블 user_address_names(kind,name) WITHOUT ROWID 1개 추가. 도로명/대표 지번 지역명/관련 지번 지역명/건물명 4종의 DISTINCT 값만 저장. 최초 또는 version=2 이행 시 기존 5개 표현식 인덱스와 공식 문자열 규칙으로 구성; 기존 14개 명시 인덱스 그대로. 각 출처의 insert/update/delete 트리거로 명칭 변경/폐지/재활성화 반영, 기존 인덱스의 존재 조회로 마지막 활성 참조가 없을 때만 제거. 별도 카운터/주기적 전체 재구축/추가 다운로드/신규 의존성 없음. 최초 구성은 기존 optional upgrade 트랜잭션, 이후 공식 주소 DML과 함께 갱신. 설치 실패 시 기존 정상 DB 및 검증 유지, 설치 후에는 트리거/인덱스 갱신 실패가 기존 일변동 트랜잭션 실패로 이어질 수 있으므로 실제 쓰기 비용과 오류 보호는 후속 재감사 대상.
- 이름 조회는 주소 전체 행을 스캔하지 않고 중복 제거된 명칭에 한정하나, 명칭 사전 자체의 종류별 범위 스캔은 발생한다. 이름 후보 128개 상한(넘으면 임의 절단 없이 범위 추가 안내), 기존 2048/8192 주소 후보 상한 유지. 선택된 명칭은 기존 표현식 B-tree IN 조회로 일괄 회수. 1자 중간 검색, 복수 오타, 초성, 여러 부분 토큰, 광범위 후보 및 실제 사전 규모/속도/갱신 비용은 미완료/미측정. 전국 주소 행 전수 문자열 비교 없음. FTS5 도입 여부는 실제 필요성과 비용 근거 후 결정.
- ASR-04 PATCH/STATIC, ASR-07 미종결. 기존 ADDR-01~09/발주서 분석/검증/학습/268차 및 DSP-F 변경 없음. UI 연결 미착수. 운영 파일 address_search.rs만 변경, 공식 추적표 갱신. 컴파일/실제 DB/기존 CI 미확인. 신규 검사/추가 빌드/수동 CI/Work 없음. [ci defer].

## 287차 ASR-07 명칭 사전 / 주소 갱신 비용 정적 감사 (2026-12-12)

- 감사 기준 6efb82063bc7f6e249a8c879f8955f844efea4d5의 address_search.rs:29~86, 235~302, 396~474, 576~614 및 address_service.rs:261~315, 342~394, 409~435, 1154~1265. 사용자 승인 범위는 재감사이며 운영 코드 수정 승인은 별도. 기존 268차/ADDR-01~09/발주서 분석/학습/DSP-F 및 UI 작업 제외.
- ASR-N01: 명칭 사전(kind,name) WITHOUT ROWID는 전국 주소별 복제보다 작은 파생 자료를 목표로 하며 그 자체를 과잉설계로 단정할 근거는 없다. 실제 명칭 수/바이트/조회 지연은 미측정. 기존 5개 사용자 인덱스 재사용 및 일반 검색 성공 시 사전 미조회, 날짜별 전체 재구축 없음. 새 전체분은 기존 inactive slot에 먼저 공식 자료를 설치하고 활성 전환 후 별도 인덱스/사전 구성하므로 전체분 import 중 명칭 트리거 반복이 없지만 최초 사전 구성은 4개 DISTINCT 조회 및 추가 저장을 수반한다.
- ASR-N02: 일변동 INSERT는 addresses 3종, related_lots 1종 명칭 트리거를 평가한다. 실제 UPDATE 역시 같은 수의 WHEN 조건을 평가하며 OLD/NEW 도로명/지번 표현식의 반복 평가가 발생할 수 있다. 기존 UPSERT의 WHERE가 무변경 행을 제외하는 점과 명칭 불변 시 본문을 실행하지 않는 점은 긍정적. 그러나 우편번호 등 명칭과 무관한 속성만 변경해도 현재 WHEN에서 복잡한 이름 표현식 비교가 발생. UPDATE OF만으로는 기존 UPSERT가 여러 컬럼을 동시에 SET하므로 충분하지 않음. 실제 명칭 원본 컬럼 변화 및 active 차이의 저렴한 조건을 먼저 검토하고 필요한 경우만 이름 계산하도록 최소 개선 제안. 활성 명칭 제거의 NOT EXISTS는 기존 expression index와 일치하는 조건이지만 실제 SQLite plan 미확인.
- ASR-N03: 가장 중요한 무결성 경계. 최초 optional index/sadictionary 구성 실패는 기존 주소 commit을 되돌리지 않지만 일단 설치된 이후 12개 trigger와 5개 expression index는 기존 공식 DML에 결합되어 파생 검색의 쓰기 오류도 일변동 트랜잭션 전체 실패로 전파될 수 있다. 기존 정상 DB는 트랜잭션 rollback으로 보존되나 최신 공식 자료 갱신까지 차단될 수 있음. 신규 검색 때문에 기존 검증 자료의 갱신이 실패하는 경계는 별도 승인 필요. 기존 공식 갱신 우선, 파생 검색 준비 실패만 분리하는 최소 복구 방식 검토(기존 SYNC_LOCK/트랜잭션 및 원본 보존, 임의 오류 무시/누락된 날짜 승인 금지; 기존 268차 수집/갱신 정책 재작성 금지). 자동 재시도 또는 삭제/재구축 구현은 미승인.
- ASR-N04: vocabulary는 kind 선두키 범위 내 instr/length/substr 스캔이고 term별/출처별 부분 및 근사 탐색을 수행한다. 편집 거리 후보 확인이 vocabulary와 expanded_rank에서 중복, expanded_search의 각 출처마다 누적 전체 candidates를 반복 순회. 근사 매칭은 번호/명확한 지역의 기존 인덱스로 후보를 충분히 제한할 수 있으면 사전 스캔 대신 해당 경로 재사용이 적절. 실제 사전이 필요한 전국 단독 중간 이름 검색에서만 사용. 후보를 일괄 회수한 경로의 결과만 대조하고 이미 계산한 유사성 재계산 제거 제안. 별도 FTS/역색인/메모리 캐시 불필요.
- ASR-N05: MAX_NAMES=128이 실제 주소의 번호 및 지역 조건 적용 전에 평가되므로 전국의 부분 명칭이 많은 경우 실제로는 특정 지역/번호에 소수만 일치해도 전체 경로를 버릴 수 있음. active related_lots에 대응하는 활성 addresses가 없는 경우 사전에는 이름이 남을 수 있고 실제 join은 제외하므로 후보 오염/상한 증가 가능. 잘못된 주소 자동 적용은 없으나 검색 누락 가능. 명확한 지역/번호 우선 후보 추출, 이름 상한과 실제 적격 후보 상한 구분, 관련 지번의 활성 주소 join 계약 유지 제안. 기존 expanded_rank의 건물명 경로에서 다른 검색어별 도로/지번 OR가 허용되는 점도 이전 동일 표기 보호와 대조 필요.
- 종합: 명칭 사전 1개 자체는 기능적으로 타당한 최소 후보 구조로 잠정 유지, 트리거 12개라는 개수 자체만으로 과잉설계 판정하지 않음. 쓰기 결합/불필요 반복/상한 선적용 문제는 미해결이므로 ASR-04 PATCH/STATIC, ASR-07 PARTIAL 유지. 실제 전국 주소 DB, 일변동 처리 시간, DB 크기, query plan, Windows compile 및 기존 CI 미확인. 이번에는 문서만 [skip ci] 갱신, 신규 검사/추가 빌드/수동 CI/Work 없음. 운영 코드 변경/DB 변경/새 검사/추가 인덱스 없음. 다음 승인 후 N02~05 중 기존 기능 및 268차 경계를 훼손하지 않는 최소 수정 설계부터 진행.

## 287차 ASR-N02~05 최소 수정 설계 (2026-12-12, 구현 승인 대기)

- 기준 MAIN ba83c54e2c028dc89f59c6dfe9982abc6e41b137, 9298151의 정적 감사 및 현재 address_search.rs / address_service.rs의 트리거, 후보 조회, 동기화 경로 재대조. 기존 명칭 사전 및 5개 사용자 검색 인덱스 유지. ADDR-01~09, 268차의 수집/갱신 성능 업무, 발주서 분석, 주소 검증 판정, 학습, DSP-F, UI 제외. 본 문서는 후속 구현 기준이며 구현 또는 실행 성공이 아니다.
- N02: 기존 12개 트리거의 역할 유지. UPDATE WHEN은 CASE로 active 변화 우선, 이후 해당 명칭을 결정하는 원본 필드 변화가 없으면 false, 변화가 있을 때만 OLD/NEW 정규화 이름 비교. 도로명 의존성 road/province/district/town/level/main/sub, 대표 및 관련 지번 jibun, 건물명 building. 기존 UPSERT의 실제 무변경 행 제외 보존. 우편번호만 변경 시 이름 계산 및 사전 DML 생략. INSERT/DELETE 및 폐지/재활성화, 마지막 활성 이름 참조의 기존 expression-index 존재 확인 유지. 12개 트리거 추가 금지. 이미 설치된 version=2 DB에는 트리거 정의만 원자적으로 교체하는 별도 버전 이행; 정상 사전/5개 인덱스 전체 재생성 금지(신규 DB 또는 실제 사전 미준비는 기존 설치 경로). SQLite 자체 expression-index 유지 비용이 완전히 제거되는 것은 아니다.
- N03: 정상 동기화는 현재 단일 공식 트랜잭션 유지. 기존 주소/관련지번 DML에서 발생한 SQLite 오류를 문자열로 지우기 전에 내부에서 식별할 수 있게 최소 변경. ASR 객체가 실제 설치된 상태의 선택적 검색 객체와 관련될 가능성이 있는 SQL 실행 오류에 한해서만 원래 공식 트랜잭션 전체를 rollback한 뒤, 이미 다운로드/검증되어 staging된 동일 연속 자료를 새 트랜잭션에서 최대 1회 재적용. 재시도 트랜잭션은 ASR 전용 12개 트리거, 5개 인덱스, 파생 명칭 테이블 및 사용자 검색 준비 버전만 제거/무효화하고 기존 9개 주소 인덱스, addressSearchVersion, 원본 테이블/metadata와 공식 데이터 검증, 건수, 날짜 및 archiveChain 확정 절차를 유지한다. ASR 객체를 제거한 상태에서 동일 공식 자료 전체가 기존 검증 및 commit을 성공한 경우에만 공식 갱신 성공으로 기록하고 사용자 검색 미준비 안내. 실패 시 재시도 전체 rollback, 기존 정상 DB 및 메타데이터 유지, 원래 오류와 재시도 오류 기록. 입력 파일 규격/날짜/해시 오류, 자료 누락, DB 잠금/저장공간 부족/IO/손상/권한/중단 및 원인 식별 불가능한 시스템 오류의 성공 전환 또는 반복 재시도 금지. 공식 DML 외 오류에 일괄 적용하지 않는다. 검색 객체가 오류 원인이라는 확정 판정을 원래 오류 문자열로 추정하지 않는다. ASR 제거 및 재적용 자체도 실패할 수 있으므로 무조건 공식 갱신 성공 보장 아님. 성공한 복구에서는 같은 동기화 호출의 사용자 인덱스 즉시 재생성을 건너뛰고 기존 다음 초기화/명시 주소 설치 또는 갱신 경로에서 복구; 새 예약/worker/다운로드/실패 무한 반복 없음. 복구 중 읽기는 기존 snapshot/WAL, commit 후 미준비는 새 검색 요청에 명시. 기존 오류 계약을 외부에서 변경하지 않으며 268차의 수집, 배포, 날짜 선정, 전체분/슬롯 교체 방식 불변. 정상 경로 성능 비용은 분기 및 기존 ASR 객체 유지 비용; fallback에서만 추가 로컬 재처리. 실제 SQL 오류 분류 및 transaction 경계가 구현에서 안전하게 확보되지 않으면 복구를 무리하게 적용하지 않고 미종결로 보고.
- N04: 기존 정확/정규화/직접 이름 조회 성공 시 사전/근사 미호출 유지. 부분/오타 경로에서는 명확한 지역 및 번호가 주어진 경우 기존 compact prefix와 번호+지역 expression index의 실제 조건으로 후보를 먼저 좁힌다. 지역 토큰의 공식명/별칭 및 생략 가능한 해석을 보존하며 한 가지 지역을 임의 선택하지 않는다. 동일 주소 표기 내 조건을 모두 적용. 해당 인덱스 경로가 포괄하는 범위가 명확하고 적격 결과가 충분하면 전국 사전 탐색 생략; 범위가 불명확하거나 과대하면 명칭 사전 경로 보완 또는 범위 제한 상태 표시. 근사 판정은 동일 출처/검색어/공식 이름당 한 번만 계산하고 승인된 이름 집합을 실제 주소 조회와 공유; expanded_rank의 중복 편집거리 제거. 누적 전체 후보를 출처별로 반복 재검토하지 않고 해당 probe가 반환한 후보만 검사 후 기존 복합키 map에 병합. 신규 장기 캐시나 별도 엔진 없음. 번호/산/지하/명시 지역 충돌 허용 금지, 건물명도 나머지 조건이 동일 도로명 또는 동일 지번 표기에서 함께 충족되어야 한다.
- N05: MAX_NAMES=128은 전국 명칭 총상한이 아니라 기존 IN 조회의 1회 배치 크기로만 사용. 명칭 사전을 안정적인 이름 순서로 읽어 배치별 실제 활성 주소/관련지번 composite join 및 번호/지역/나머지 조건을 적용하고 적격 결과를 기존 map에 합친다. 128개를 넘었다는 이유만으로 해당 검색 전체를 폐기하지 않는다. 명칭 비교/주소 조회의 작업량과 실제 적격 주소 수를 구분. 기존 MAX_ROUTE=2048 및 MAX_CANDIDATES=8192는 적격 후보와 작업량 제한에 의미를 구분하여 사용하고, 불필요한 이름 순회/과도한 주소 행 조회의 별도 작업 상한은 기존 8192를 초기 기준으로 재사용하는 제안값(실측 미확정). 실제 후보가 적어도 작업 예산 초과 시 complete=false/requiresRefinement=true; 전체 순위나 결과 없음으로 단정 금지. 무관한 선행 LIMIT를 적격 후보 상한으로 취급하지 않는다. 관련지번 사전의 활성 원본 없는 명칭은 최종 활성 composite join에서 제외, 이를 이유로 부모 주소용 추가 트리거/참조 카운터를 만들지 않는다. 정상 후보 중복 제거/결정적 정렬/30건 페이지/자료 기준 및 archiveChain 결합 유지.
- 구현 순서 N03 오류 경계와 N02 트리거 migration을 함께 최소 적용 후 N05 후보 처리, N04 조회 재사용을 하나의 검색 경로에서 정리. 예정 수정 파일 address_search.rs, address_service.rs, 공식 추적표. 기존 주소 데이터 원본/기존 9개 인덱스/발주서 분석/업무 DB/UI 불변. 새 테이블, 별도 인덱스, 신규 의존성, 새로운 스케줄러, FTS5, 전국 사전 정기 재생성 금지. 정상 DB가 version=2에서 이행 시 기존 사전 재생성은 불필요하며 오류 복구 시의 선택적 검색 객체 재구성만 예외.
- ASR-04 PATCH/STATIC, ASR-07 PARTIAL 유지. 실제 전국 DB 갱신 시간/조회 속도/공간 및 SQL 계획, Windows 컴파일/기존 CI 미확인. 업무추적표만 [skip ci] 갱신, 구현 승인 별도. 신규 검사/추가 빌드/수동 CI/Work 없음.

## 287차 ASR-N02~05 승인 구현 및 정적 재감사 (2026-12-12)

- 사용자 승인 ca18367958c874c22a47750c002339467accf04b 설계. 최신 MAIN 599d6ed0a7ed300bb3b34351825d79bca02f0bc2의 두 운영 파일 기존 blob 대조 후 동시 세션 변경 보존. 운영 수정은 address_search.rs/address_service.rs에 한정. 발주서 분석/학습/기존 주소 검증의 판단·9개 기존 인덱스/268차 수집 및 배포/업무 DB/UI/DSP-F 변경 없음.
- N02: userAddressSearchVersion=3. 기존 12개 트리거의 UPDATE WHEN을 CASE 기반 active 및 원본 의존 필드 변경 선검사로 변경. 도로명 7필드, 대표/관련 지번 jibun, 건물명 building. 기존 v2 정상 사전은 재구성하지 않고 트리거 정의만 교체. 새 설치/기존 v1/복구 후에는 기존 사전 구성 경로. 기존 INSERT/DELETE/마지막 활성 참조 확인 유지. SQLite 표현식 인덱스 자체의 갱신 비용은 남음.
- N03: 공식 주소/관련지번 INSERT 및 폐지 UPDATE의 prepare/execute에서 원래 rusqlite 오류를 기존 문자열 변환 전에 구분. ASR 설치 버전 1/2/3 및 SQLite SQL/constraint 오류 중 알려진 ASR 객체 이름 또는 lot JSON 표현식의 정확한 malformed JSON에 한해 공식 트랜잭션 rollback 후 동일 staging 자료를 최대 1회 재적용. 재적용 트랜잭션에서 ASR 12개 trigger/5개 index/명칭 테이블/사용자 버전만 제거, 기존 공식 자료 처리/검증/date/addressCount/archiveChain/기존 인덱스 유지. 복구 성공 시 동일 호출의 ASR 즉시 재설치 생략 및 별도 상태 안내. 실패 시 기존 공식 트랜잭션 보호 및 원래·후속 오류 보고. 시스템 오류/잠금/IO/손상/공간 부족/입력 규격·자료 오류는 대상 아님. ASR 오류 원인의 포괄적 확정은 하지 않으며 분류되지 않는 장애는 기존 실패 경로 유지. SQLite transaction rollback/commit 및 복구의 실제 실행 미확인.
- N04/N05: 기존 직접 검색 경로 유지. 보완 검색은 지역+번호 기반 기존 compact/number-region 인덱스로 제한 후보를 먼저 조회(출처별 작업량 제한); 실제 행정 토큰/번호/동일 주소 표기 조건 대조. 번호 없는 광범위 지역 스캔은 생략하고 명칭 사전 경로 사용. 지역 후보에서 일치하면 전국 사전 생략하되 전체 범위 보장 없이 requiresRefinement 표시. 명칭 사전은 안정적인 이름 keyset 순서 128개씩 배치로 조회하며 전국 128개 초과 시 전체 폐기 제거. 이름 후보 및 회수 주소 행 수를 합산한 보완 작업량 8192 상한과 적격 주소 map 상한 구분. 지역 조회는 2048 이내 작업량으로 제한. 실제 SQL 내부 스캔 횟수까지 제한하는 것은 아님. 작업 상한 초과 시 해당 불완전 배치는 사용하지 않고 범위 제한 표시. 보완 후보는 해당 probe 반환값만 판정, 출처별/검색어별 명칭 비교 결과를 해당 요청 내부 map에 재사용하고 expanded_rank 중복 편집거리 제거. 건물명 보완도 나머지 조건을 하나의 도로명 또는 지번 표기에서 함께 확인. 관련지번 활성 composite join, 번호/산/지하, 기존 복합키 중복 제거 및 정렬/30건 커서 유지.
- 정적 재감사: 기존 4개 테이블/14개 명시 인덱스/12개 트리거 유지, 신규 의존성/캐시 시스템/worker/스케줄러/다운로드 없음. 수정 범위의 트랜잭션 및 검색 경계 대조. 일부 넓은 지역의 사전 보완, 작업 예산 소진으로 인한 검색 제한, 실제 SQLite plan/명칭 사전 갱신 비용/검색 성능/컴파일/기존 CI 미확인. N02~05 소스 반영, ASR-04 PATCH/STATIC 및 ASR-07 PARTIAL 유지. UI 미착수. 신규 검사/추가 빌드/수동 CI/Work 없음. MAIN [ci defer].

## 287차 ASR-05 공통 주소 검색 팝업 설계 (2026-12-12, 구현 승인 대기)

- 조사 기준 10cdac64634dcfd44bc3367fd34c156037b55e3a: popup/mod.rs:134~169, 289~377, 982~989; overlay.rs:145~165, 209~238; client_chooser.rs:195~316; input/mod.rs:645~687; latest_job.rs:30~104; theme.rs:380, 493~515; settings_view.rs:944~1048, 1162~1240, 1550~1657, 1831~1855; client_manager.rs:634~653; main.rs:11482~11548; address_search.rs:700~732. 운영 코드는 아직 수정하지 않음.
- 사용자 검색은 독립 팝업 하나로 통일. 기존 거래처 찾기의 검색창/고정 결과 영역/공통 상태 표현을 참고하되 주소는 긴 복합 문자열이므로 표의 여러 좁은 열이나 카드 겹침 금지. 제목 주소 검색, 검색 입력과 검색 버튼 한 줄, 고정 상태 줄, 세로 결과 목록, 공통 취소/적용 footer. 별도 검색 방식 탭, 필수 지역 선택, 항상 보이는 검색 필터/지도/검색 이력/상세주소 입력 복제 없음. 원래 주소칸이 비어 있어도 검색 가능. 원래 값은 팝업 검색어 초깃값으로만 사용하고 부모 편집 초안은 사용자 적용 전 불변. 초기 입력 focus, 비어 있으면 조회 없이 입력 안내.
- 기존 modal_window/nested_modal_window, modal_bounded_content_width, modal_flow_workspace/header/framed_region/footer, overlay topmost/modal ownership/escape, 공통 입력/버튼/typography/scroll_area/status_notice/highlight/floating_notice 재사용. 작업 영역에서 카카오톡을 제외한 중앙, 이동/resize 불가, 부모 편집창 보존 및 자식만 입력 소유. 부모 Save/Close/Escape/단축키는 자식 열린 동안 차단, Esc는 IME/열린 입력 메뉴 우선 이후 최상위 검색 팝업만 닫음. main.rs 설정/거래처 호출 경로 및 접수 연결은 ASR-06에서 구체화. 새로운 modal manager/디자인 시스템 금지.
- 크기 제안: 기존 MODAL_DEFAULT_MAX_WIDTH=880pt를 선호 content width로 재사용, 높이 약 620pt는 제안값이며 실제 work area/공통 header 56pt, footer 58pt, gap 12pt 및 inset과 안전 여백을 기준으로 제한. 검색 입력은 INPUT_HEIGHT=36pt. 검색창, 상태, footer 고정; 결과 목록만 세로 스크롤. 빈/로딩/결과/오류에서 창 크기/검색창/버튼 위치 유지. 주소 길이에 따라 행이 줄바꿈 가능하고 잘리지 않게 하며 중첩 스크롤/가로 스크롤 금지. 행은 우편번호와 도로명주소 우선, 지번 보조, 건물명 및 일치 관련 지번은 실제 값이 있을 때만 표시. 색상/선택/hover는 기존 역할 토큰. 임의의 화면 픽셀/새 테마 미확정. 지도형 장소 검색이 아님.
- 선택 UX 제안: 결과 행 클릭/방향키는 후보만 선택, 처음 자동 선택 및 결과 도착 자동 적용 금지. 기본 적용은 공식 도로명, 지번 형태가 필요한 경우 선택한 후보의 실제 대표/일치 관련 지번 중 사용자가 명시한 형태만 적용(표기 전환 세부 UI 승인 필요). 한 가지 적용 버튼과 취소, 추가 확인 팝업은 기본 불필요. 입력 focus Enter는 즉시 검색, 결과 focus Enter는 선택 후보 적용, Up/Down은 결과 선택 및 scroll into view, Tab은 기본 focus 탐색, IME 조합 중 Enter/방향키 가로채기 금지. 검색창 편집의 일반 caret/선택/undo 보존. 팝업 닫기/검색어 변경 시 LatestJob.invalidate와 선택/커서 폐기. 입력 150ms debounce는 기존 설계 제안값이며 실제 latency 미측정; 명시 검색은 즉시. 기존 LatestJob의 단일 worker/최신 generation 사용, 이미 실행 중인 SQLite 조회를 강제로 취소한다고 주장하지 않음.
- 결과 계약: address_search::search(raw,cursor)의 items, nextCursor, dataDate, archiveChain, detailAddress, requiresRefinement, complete, searchScope 사용. 최초 30건, 다음 페이지 버튼/목록 끝에서 명시 추가 조회(자동 중복 요청 없음), 기존 결과에 공식 복합키로 병합; 페이지 요청과 첫 조회의 query/snapshot 일치 보호. 실제 반환/표시 건수만 표시하고 DB 총 일치 건수로 오인 금지. 검색 중/검색어 입력/결과 없음/범위 제한/주소 데이터 미설치 또는 인덱스 준비/오류/자료 변경 분리. 범위 제한 시 0건 단정 금지, 오타 후보는 일치 유형으로 표시. 다음 페이지/적용 중에는 중복 실행 금지, 취소는 검색 작업 때문에 막지 않음.
- ASR-05에서 공통 팝업과 반환 결과 계약만 구현 예정. 적용 시 공식 복합키(id,roadCode,level,main,sub) 및 자료 snapshot으로 최신 활성 원본을 다시 조회하는 최소 기능은 현재 search API에 없으므로 ASR-06 연결 전 보완 필요. 선택한 기본주소/우편번호/분리된 상세주소와 기존 필드 계약을 부모에 반환하되 DB 저장은 기존 화면만 수행. 입출고지/사업자는 현재 주소 중심 계약, 송하인은 postcode/address/detailAddress/officialAddress 별도 계약, 기본 송하인 설정은 senderAddress/senderPostcode 등 별도 계약, 거래처 편집의 일반 address 필드 확인됨. 공통 팝업 자체에서 업무 JSON 및 저장 필드 신규 생성 금지. 원래 상세주소는 자동 삭제하지 않고 기본 주소가 달라져 충돌하는 경우 부모에서 확인; 실제 필드 매핑 및 기존 공식 메타데이터 무효화는 ASR-06 설계.
- ASR-05 상세 설계 제안 / 구현 승인 대기, ASR-06 미착수, ASR-04 PATCH/STATIC, ASR-07 PARTIAL 유지. 실제 화면 렌더링/배율/키보드/IME/DB 성능/컴파일 미확인. 공식 추적표만 [skip ci] 갱신. 신규 검사/추가 빌드/수동 CI/Work/발주서 분석/268차/DSP-F 개입 없음.
