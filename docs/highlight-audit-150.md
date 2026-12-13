# 150차 하이라이트 감사 (부분)

기준 d407172414b3df8986dfc4080e3a4dcb45c798e3. 147차의 CI 검사 유지. 일반 버튼 및 처리중 주문의 고정 버튼에서 기본 stroke와 별도 하이라이트 overlay가 중첩됨을 소스로 확인하여 단일 표면으로 통합. 원터치 값 여백과 원문 블록 geometry를 highlight 모듈에 위임. 기존 4pt 값 여백, 4pt 원문 곡률, 6pt 일반 컨트롤, 5pt 내비게이션/고정 버튼, 4pt 카카오톡 버튼 유지.

표 선택 행의 행 구분선과 선택 outline, 수량 입력의 native focus와 추가 outline, 필수 입력과 원문/원터치 강조의 중첩, 카드 외곽선과 상태 stripe는 후속 실제 렌더링 검수 대상. 구조 구분선이나 의미가 다른 stripe를 임의 삭제하지 않음. 전수조사 완료 또는 Windows PASS로 판정하지 않음.

## 후속 확인 및 패치

- 공통 드롭다운 트리거, 달력 이전/다음, 발송지 토글: 명시적 기본 stroke + 별도 호버 overlay 제거, native 단일 frame 사용.
- 공통 표 선택 행: 일반 하단 행 구분선은 선택 outline으로 대체, 열 구분선 유지.
- 주문 배송 미리보기 행: 선택되지 않은 linked preview의 일반 외곽선 + 파란 외곽선 중복 제거. 선택 상태 우선 순위 보존.
- 수취인 원문 연결과 원터치 강조는 `!active`로 서로 배제되는 것을 확인. 수량 stepper의 공통 외곽선/포커스 및 필수입력 경고의 상태 합성, 달력 날짜 셀의 선택/오늘/호버, 카드 stripe는 별도 검증 필요.

## 150차 후속 Q1 — 상태별 우선순위

공통 States::resolve: 필수 입력 > 선택 > 원문 연결 > 원터치 검토 > 포커스 > 호버. 달력은 기존 날짜 선택색을 유지하고 native 단일 표면을 사용. 수량 stepper 외곽선은 포커스 여부를 자식의 반환값으로 받아 한 번만 렌더링. 거래처 선택 행은 선택/호버 상태를 공유 렌더러에서 결정하며 선택은 주황색, 일반 행은 기존 호버색 사용. 카드 상태 stripe는 구조 외곽선과 둥근 모서리 안쪽에 위치하며 선택 상태를 preview보다 우선. 필수 입력의 수취인/품목/운임/헤더 전체 통합은 후속 변경 필요. Windows/CI PASS 미판정.

수취인 5개 필드 및 품목 3개 필드의 필수 여부/편집 여부를 렌더링 전에 전달. 빨간 오류는 원문/원터치 강조와 상호배제하며, 편집 중에는 실제 편집기가 오류 배경과 외곽선을 소유. 수량, 금액, 연락처 편집의 입력값과 네이티브 caret 경로 유지. 운임 및 추가 버튼의 기존 사후 오류 강조는 별도 이관 필요.

운임/선착불/발송지 및 상품 추가/VAT/복사 버튼도 강조 상태를 실제 렌더러에 전달. 필수 운임은 원터치보다 우선, 편집기만 필수/검토 표면을 렌더링. 상품 추가 오류와 원터치 버튼 사후 덧칠 호출 제거. 실제 렌더링 및 CI 결과 미확인.

정적 감사의 과거 raw rect_stroke/사후 preview 호출 필수 조건 및 수량 외곽선 소유자 경로를 새 계약으로 갱신. 접수/공통 접수의 사후 오류·원터치 덧칠 재도입 검사 3개 추가(실행 미검증). 기존 금액 편집 회귀 테스트의 호출 인자 동기화. 정적 검사 자체의 실제 실행 결과와 Windows 렌더링 증거는 미확보.

## 150차 Q1/Q2 후속 — 의미형 geometry와 실제 draw-list 검사

하이라이트 공개 페인트 API의 임의 f32/CornerRadius 인자를 닫힌 Geometry 열거형(14종)으로 교체. 일반 컨트롤·내비게이션·콤팩트·원문·배송·표·정렬 및 날짜/수량 분할형 규격, 원문 인접/포커스 여백, 값 여백, 품목 셀, 분할형 외곽선 inset을 공통 모듈에 위임. 기존 규격 보존. Rust 컴파일과 정적 검사에서 숫자/로컬 곡률 전달 차단.

실제 egui FullOutput.shapes를 순회하여 도형 stroke 수, 색/굵기/곡률, 외곽선 좌표와 clip_rect를 검사하는 7개 테스트를 추가하고 Windows 자동 컴파일 게이트에 연결. 고의 중복·클리핑 음성 사례, 부분 스크롤 잘림 허용, native 버튼, 고정 주문 버튼, COD, 달력/표, 필수 수취인/수량, 원문·값 geometry fixture 포함. 1/1.25/1.5/2 배율 및 420/800pt 너비는 native 버튼 fixture에 적용. 전체 화면 모든 요소나 GPU 픽셀을 검사하는 것은 아님. CI 결과 확인 및 실제 Windows 스크린샷 검증은 미실시.

## 150차 후속 — 하이라이트 레이아웃 불변성

실제 egui 프레임의 기존 TRACE, ComponentGeometry, 별도 사용자 지정 hit-target 및 FullOutput 텍스트 Rect/clip을 수집한다. 같은 데이터/탭/화면에서 관측된 visible hit target을 실제 pointer moved/gone 이벤트로 순회, 초기 12프레임 안정화 후 진입 3프레임/이탈 3프레임마다 0.5pt 허용오차로 비교한다. 기존 라벨은 반복 문자열까지 일대일 대응하며 새 툴팁/오버레이 텍스트만 허용한다. 7개 관리 페이지군 21개 탭 × 기존 3개 화면 크기와 접수 fixture, 의미 상태 공통 컴포넌트 4배율 테스트, 검출기 음성 테스트 2개 추가. 자동 컴파일 게이트 연결. 스크롤/실제 업무 선택 변경/팝업 개폐와 GPU 픽셀은 별도 범위. 추적되지 않은 네이티브 아이콘/도형과 운영 데이터의 모든 동적 경로까지 전수 검증한 것은 아님. CI 실행 결과 미확인.

보완: 강조가 켜질 때만 호출되는 후처리 함수에서 테스트 hit rect를 기록하지 않도록 변경하고, 실제 컨트롤 할당 지점에서 동일 상태로 추적한다. 실제 source layout/block_shapes에서 활성 링크가 변경되는 경우 기존 텍스트 및 다음 복사 버튼 Rect를 비교하는 테스트 추가. 결과 미확인.

## 150차 CI 오류 및 추가 미추적 경로

기준 d7ec7135에서 static 자체검사 실패(새 dropdown trigger 계약 누락), Windows 및 native 컴파일 실패(Geometry 이전 누락, test API 이동, String/float 유형)를 로그로 확인하여 27dabc08에서 수정. 추가 hit trace: 편집 셀/정렬 헤더/주문 이력 행/드롭다운 옵션/다중행 입력/수취인 hit/OCR slider/경로 crumb/수동 원문/알림 닫기/태그 라벨/패널 splitter, 고정행과 분할형 프레임 component rect. 실제 draw list 짧은 대각선 glyph 선분도 pointer sweep에 비교하고 음성 테스트 추가. 메뉴 옵션 및 태그의 실제 공통 renderer fixture 추가. 전체 운영 팝업, 비선분 도형 및 실제 GPU 검증은 미완료.

정적 CI 22건: 이전 리스트 편집 버튼 계약을 직접 행/셀 연결 계약으로 갱신, 공통 입력/태그/툴팁 소유권 정리, 카드->상위 ui_layout 순환 제거. 151차 병행 커밋 보존한 57e4e017에서 egui conditional layout allocation gate 실제 성공(45941469777). 27dabc08 Rust 테스트 빌드에 남은 삭제된 manual_product_search.rs 3개 include_str!를 현재 통합 ProductManager chooser 계약으로 수정. 최종 Rust/GUI 테스트 실행 결과 미확인.

311ab2db: 정적 CI 및 Rust 성능 통과, Windows cargo check 성공. 실제 brand 팝업 입력 23pt(최소 36pt) 실패 및 manual workspace 이전 여백 검증 실패 확인. 공통 TextEdit min_size 높이 보장, 현행 shared spacing 계약 검증, 팝업/디자인 CI fail-fast 제거(누락/실패는 최종 실패 유지) 적용. 수정 후 실제 테스트 미확인.

150차 CI 4affbb67 완료 결과: 7 실패 (모델군 팝업 이동, 플로팅 알림 색상, 구분선 계약, 태그 계약, 툴팁 실측, 버튼 중심, 수동분류 수량 테두리 계약). b9db5cc8 기준 수정: 선택 모델군 고정 body footprint, native symmetric grow atoms, 알림/툴팁 실시간 egui 입력 프레임 검증, 실제 소유 모듈/공통 테두리 계약 갱신. 새 CI 및 실화면 미검증.


## 299차 HL-01~08 — 계좌 관리 입력셀 하이라이트 계약 (2026-12-13)

- 사용자 문제 제기 및 Q1 승인. 기준 03473e1a3f8274968b7fd6db0728374991aea323, 최신 부모 46fd6cc8d3340a5fe38ae9259a9acd39b77fb721. 별도 차수 settings 및 static checker의 89줄 추가 보존. 기존 table registry_edit_cell의 42pt 행/36pt 입력, 좌우 2pt/상하 3pt 불균형과 native response.rect에 따라 paint 영역이 다시 결정되던 구조 수정.
- 공통 table에서 3pt 대칭 inset(36pt 높이), 정렬된 rect와 full-cell clip, 공통 input에서 native allocation 이전 max_rect를 고정 capture하여 두 경로 registry_text_field/suggestion_text_field_with_hint에 동일 registry_field_outline 적용. hover/focus는 Response 상태만 사용하고 paint geometry를 Response로 재계산하지 않음. 기존 2pt Inside stroke/색/모서리/비활성 규칙 유지, typography의 8pt column text anchor 보존(내부 6→5pt). 계좌 업무/자동완성/하이픈/저장/10행 예약 높이 변경 없음.
- HL-01~08: 기존 shared UI checker에 실제 settings→account_fields→table/input/dropdown→공통 highlight의 고정 scope 호출 계약(7 production files)과 공통 토큰/텍스트 inset 계약 강제, 실제 렌더링의 독립 검증을 병행. 새 Node job/스크립트 없음. 실제 settings fixture 2계좌 6개 입력셀, 100/125/150/200% 및 좁은 화면/읽기 전용 조건, pointer hover / native focus / holder 장문 편집 / focus 해제, 실제 FullOutput Shape::Rect의 독립 셀 기준 3pt inset, 2pt inside stroke, 누락/이중/비활성/추가 clipping, 상태 간 셀/clip/ID 불변 검사. 공통 테이블 trace와 native response trace가 모두 있어야 하며 화면 fixture의 6개 셀 검출을 강제. 좁은 화면에서는 적어도 한 실제 노출 셀을 검사하며 모든 숨은 셀의 수평 스크롤 접근성은 기존 별도 검사 범위. 장문 편집은 예금주 실제 native edit의 paint 확인. GPU 픽셀/Windows EXE 증거와 완전한 모든 alias/macro 우회 증명은 아님.
- 필수 test exact name ui_regressions::general_screen_geometry_tests::actual_account_registry_input_highlights_match_cells. 기존 compile 필수 이름 목록과 targeted 기존 --list 단계에 등록; 기존 group 실행에 포함, 누락 시 FAIL. 추가 cargo 명령/runner/job 없음. 기존 CT-04 이관 상태/다른 업무 결함 수정 없음. Node 신규 scope source 대조 7파일 위반 0(이전 기준 및 최신 settings 연결 유지 확인); 실제 전체 Node 실행, Rust 컴파일/실행, CI/Windows 실화면은 아직 미확보. PATCH/STATIC 부분 완료, ACTION/CI/visual NOT_VERIFIED. 검사 변경의 단일 [ci checkpoint]; 수동 CI/재실행/추가 빌드/브랜치/Work 없음.


## 299차 HL 후속 — 다른 관리 화면 입력셀 소스 감사 (2026-12-13, 사용자 Q1)

- 기준 7f92691df9c8ea7ab4d93396f8169408d0f0f248; 문서 반영 부모 26e749d207e129784bc73dca1e6084619e7246cc의 타 차수 원장 변경 보존. 직접 소스 조회: 상품/운임/Excel/거래처/일일결산/주문내역/자동메시지/설정/별칭/브랜드/모델군/카테고리 및 관련 chooser/composite/주소검색/공통 input/table/native highlight/date/popup. 42pt 행, 36pt 입력, 34pt 선택 버튼, 날짜 그룹 예외의 기존 관리 레퍼런스 대조. 검사 실행, 전체 GPU/Windows 실화면, 모든 동적 상태와 100개 이상 전체 Rust 파일 전수 검증을 수행한 것은 아님.
- HL-X01 상품관리 가격 편집: product_manager.rs:1831~1865 → table::worksheet_money_cell/money_editor_rects → worksheet_money_field → input::money_field_with_unit. 116pt 열/112pt 입력, 좌우 2pt/상하 3pt(42/36pt) 비대칭 확인. wrapper rect 자체 높이 42pt, native 입력 36pt; 고정 highlight rect 별도 계약 없음. 기존 price_editor_focus_outline_is_inside_column_paint_clip(3817~3840)은 좌우 2pt와 clip 수치만 검증, 실제 stroke 아님. rendered_price_grid_keeps_won_and_header_anchors 및 키보드/편집 테스트는 보존. 112pt 폭 및 원 suffix/read-only 8pt 우측 앵커를 유지할지, 110pt 폭/3pt inset을 선택할지 승인 필요; 116pt 열/112pt 폭/3pt 양쪽은 동시에 성립하지 않음. 계좌 규격 단순 복제 금지. 실제 stroke 잘림/상태별 크기 차이는 미실증.
- HL-X02 운임 관리 운임 설정 worksheet: freight_manager.rs:2233~2263의 140pt 운임 열에서 table::registry_actions(액션 전용 좌우 6pt, RTL/center, full-cell clip) + input::money_field(112×36pt). 명목 좌22/우6/상하3pt로 배치 역할 불일치 확인(실제 렌더 좌표 미측정). 입력 전용 cell owner 미사용. 최소 후보는 기존 worksheet 금액 셀의 배치/clip 재사용 또는 금액 전용 고정 슬롯 정리; 기존 숫자 폭, 우측 정렬, 묶음 수량/10행 예약, WorksheetFocus/자동 저장/키보드 및 금액 입력 계약 유지. 상품과 운임을 같은 3pt 여백으로 강제할 경우 금액 폭/텍스트 앵커 의사결정 필요.
- HL-X03 공통 native 입력: highlight/native.rs hovered expansion=0, active expansion은 이 함수에서 지정하지 않음. 실제 TextEdit paint shape의 상태 차이를 이것만으로 단정 불가. 일반 form/search/팝업은 고정 table cell이 아니므로 3pt 규격 적용 금지. 공통 field_with_width/allocate_singleline_field의 실제 native stroke와 hit/clip 검사 후보. 사업자/주소 등의 required overlay와 native focus 동시 paint 가능성, automatic_message_manager.rs:319~337의 고정 inner viewport + frame response 기반 focus outline은 별도 역할 검증 후보(결함 확정 아님).
- 제외/정상 구조: 상품 옵션과 배송 그룹 dropdown은 34pt 승인 역할, 42pt 행의 상하4pt; 서로 다른 가로 여백은 승인된 열/선택 역할 확인 필요, 텍스트 입력과 강제 통일하지 않음. 날짜 그룹은 36pt 외곽/34pt 분절 내부, 단일 외곽 유지. 거래처/주문이력/Excel/결산/별칭/브랜드/모델군/카테고리 및 설정의 사업자/입출고지/판매경로/송하인 목록에는 조사한 주 경로에서 직접 텍스트 입력 셀 없음(별도 폼/팝업/검색 및 행 선택은 존재). 가격 단계 이름 역시 일반 labeled form. 계좌는 기존 HL-01~08 신규 테스트 반영 상태, 실행/실화면 미확보.
- 기존 highlight sweep은 slot/response/clip/text/icon 불변을 검사하지만 개별 stroke rect 검증과 가격 편집 mode/운임 modal 상태를 자동 전수 보장하지 않음. 신규 계좌용 HL 테스트를 일반 전체 관리 화면 PASS로 전이 금지. 후속 후보 X01/X02의 최소 공통 금액 셀 설계 및 기존 테스트 확장(실제 FullOutput shape, 독립 셀/슬롯 rect, hover/focus/값 변화, scroll clip, 4 DPI 및 키보드), X03은 별도 공통 form 역할 확인 후 부족한 것만. 이번에는 감사만 승인되어 운영/검사/CI 계약 변경 없음. 문서 [skip ci], 추가 build/test/manual CI/새 브랜치/Work 없음.


## 299차 HL-X01~03 — 공통 금액 입력셀 및 native focus 크기 정규화 (2026-12-13, 사용자 Q1)

- 기준 8d3129a874fabafbaacae1830390cd45cb69670c, 최신 부모 15d18a3462c6a1fac2bcc02440c078a2e713b725. 타 차수 업무원장 변경 보존. 사용자 승인 범위에서 X01/X02 고정 입력 geometry와 X03 공통 native TextEdit 확장값의 실제 원인을 수정. 기존 계좌 HL 계약, CT-04 이관 및 다른 업무 유지.
- X01/X02 설계 결정: 이미 승인된 116pt 상품 가격 열, 112pt 금액 입력 폭, 36pt 입력 높이, 42pt 행, 원 suffix 및 읽기전용 우측 8pt anchor를 보존하는 최소안. 모든 역할을 3pt로 강제하지 않는다. 상품 116×42pt의 좌우 2pt/상하 3pt는 의도된 고정 폭 규격, 운임 140×42pt의 동일 112×36pt 입력 좌우 14pt/상하 3pt(열이 늘어나도 중앙 배치). 모든 변의 여백을 3pt로 맞추려면 상품 110pt/운임 134pt 또는 열 폭 변경이 필요하며 이번에는 해당 확정 치수 변경을 선택하지 않음. 공통 table::money_editor_rects가 aligned center rect와 full-cell viewport intersection을 산출, worksheet_money_cell이 해당 폭을 고정. 운임 rate_worksheet의 버튼 전용 registry_actions 제거하고 상품과 동일 worksheet_money_cell 사용. 기존 원 표기 유무, 숫자 포맷, WorksheetFocus/navigation before/record/finish, 데이터 및 저장 동작 보존 의도; 실제 키보드/저장 회귀 미검증.
- X03 실제 원인 검증: Cargo.lock의 egui 0.33.3 소스 builder.rs TextEdit::show는 response rect에 WidgetVisuals.expansion을 적용하고, style.rs Widgets::style은 focus/press/click에 active visual을 선택한다. 기본 active.expansion=1.0, 현행 theme은 hover만 0으로 설정. 따라서 원래 native focus의 명목 외곽은 양쪽으로 1pt씩 확장될 수 있음(실제 Windows 관측은 아님). 출처 https://docs.rs/egui/0.33.3/src/egui/widgets/text_edit/builder.rs.html 및 https://docs.rs/egui/0.33.3/src/egui/style.rs.html. 기존 highlight/native.rs의 fixed_text_edit_geometry에서 draw에 한해 local active expansion을 0으로 두고 이전 값을 복원. 별도 Ui/ID/global style 설치/공통 button 변경 없음. allocate_singleline_field 및 두 framed multiline 경로에 연결, frameless template/날짜/계좌의 별도 outline와 기존 native 색/두께/곡률/텍스트 선택 유지. 자동메시지 outer custom frame/필수 오류 overlay/reception exact editor는 다른 페인트 소유권으로 이번 결함 수정과 구분하고 실제 중복/geometry 검사 후 별도 결정. 범용 UI 전수 검증/완료 판정 아님.
- 기존 검사 확장만: input::regression_tests::shared_input_rendering_tests::shared_form_fields_keep_rendered_font_alignment_and_geometry_across_focus에서 실제 FullOutput 사각형 perimeter의 단일성, response rect와 0.5pt 이내 일치, clip, Inside stroke, 실제 hover/focus, 이전 텍스트/후속 컨트롤/권한 계약 보존을 검사. framed multiline 2종과 116/140pt 공통 실제 money widget의 4 DPI, 독립 112×36 중앙 기준 추가. 기존 product price geometry 및 shared_composite_layout의 기존 테스트를 36pt 고정/양쪽 여백 및 운임 공통 rect로 확장. compile 기존 필수 테스트 이름 목록에 이미 있는 테스트 2개 등록, 기존 그룹/명령/CI job 그대로. 별도 신규 테스트 함수/스크립트/Cargo 명령/Job/runner/의존성 없음. Node existing registry 계약에 10 production source map(기존 7+3), 상품/운임 실제 경로, 금액 rect/clip/단위 anchor, native adapter 및 3개 native allocation entry를 강제; 운임 이전 rate_dialog source 계약을 실제 rate_worksheet로 수정. 10파일 신규/기존 registry contract 정적 대조 위반 0; 추가 기존 규칙 대조에서 최초 local set_style 호출에 대한 기존 global style 금지 위반을 발견하여 setter 없이 local expansion 값만 복원하도록 수정, 수정 adapter 재대조 위반 0. 운임 기존 missing common token advisory는 별도 유지. 전체 Node 실제 실행/CI/Rust compile/test/Windows 화면/실제 스크롤 및 focus+required overlay 미확보. PATCH/STATIC PARTIAL, ACTION/CI/VISUAL NOT_VERIFIED. 기존 검증 보존, 실제 검사 계약 변경 단일 [ci checkpoint]. 수동 CI/재실행/추가 빌드/새 브랜치/Work 없음.


## 301차 HL — 299차 인계 및 자동 CI 컴파일 차단 수정 (2026-12-13)

- 299차 마지막 구현 d2309b4831346f59ce6b59268694ac2e0fd166c0 및 HL-01~08의 7f92691d, 후속 감사 8d3129a8 확인. Native CI 49074606060 완료: 5 success / 7 failure / 1 skipped. Windows 운영 egui 컴파일 단계 성공, 공유 egui test binary의 E0425 때문에 필수 HL 실행 차단. navigation 150955595614의 rustc는 input/regression_tests.rs:367 multiline_text_field 누락 import 한 건(기존 warnings 별도)을 명시. compile 150955595806의 security discovery도 동일 원인으로 실패하고 mandatory shared design/geometry가 skipped. 계좌 및 금액/공통 native 회귀를 PASS로 판정하지 않는다.
- layout 150955595433의 highlight self-test 24 및 shared UI self-test 161 성공, 120개 소스 통합 gate는 address_search_popup.rs:390의 unreviewed compact divider 1건으로 실패(타 차수, 수정하지 않음). 해당 실행에서 HL 소스 계약의 추가 위반은 보고되지 않았으나 전체 gate 성공 아님. Native dependency security audit 49074606053의 XLSX job 실패는 별도 원인 확인 전 HL로 귀속하지 않는다.
- 301차 최소 수정 93fcc7dcb760df897f810d2ab8d7f35f5f7be899: 기존 shared_input_rendering_tests 모듈에 use crate::input::multiline_text_field; 한 줄 추가. 실제 운영 함수/시그니처 대조 후 반영, 커밋 diff에서 추가 1줄 확인. 운영 소스, assertion, 허용오차, workflow, 다른 업무 변경 없음. 기존 자동 checkpoint Native CI 49078854233 / dependency 49078854263 / secret audit 49078854226 생성 확인, 최초 조회 시 queued/queued/in_progress. 수동 CI/추가 빌드/새 브랜치/Work 없음.
- 상태: HL-01~08 및 X01~03 PATCH/STATIC PARTIAL, CI/ACTION/VISUAL 미검증, 필수 테스트 실제 실행 및 성공, Windows 배율/스크롤/저장 증거 필요. 자동메시지 custom frame, required overlay, reception exact editor는 기존 미감사 범위 유지. CT-04/05, ASR, BIZ 등 타 업무의 기존 결함/원장 변경 없음. 신규 CI 결과 없이 종결하지 않음.


## 301차 HL-X04~06 — 남은 하이라이트 소유권 소스 감사 (사용자 Q1)

- 감사 고정 기준 bc2fea0e311da05679c0e2c2b97de1b5615ad449. 실제 automatic_message_manager.rs, input/mod.rs, highlight/{mod,native}.rs, composite_reception.rs, main.rs, manual_workspace.rs, settings_view.rs, theme.rs, ui_regressions.rs, input/regression_tests.rs, ui_test_support.rs, scripts/check-egui-shared-ui.mjs 대조. 코드 검색 인덱스 응답 없음으로 직접 파일 조회 사용. 범위는 해당 경로이며 전체 프로그램/모든 별칭·매크로 경로의 완전성 증명 아님.
- X04 자동메시지: automatic_message_manager.rs:319~337 message_editor_surface는 공통 input::template_editor_frame의 Normal frame을 먼저 그린 후 focused이면 highlight::paint_outline(editor.response.rect,Control,Focus)를 추가한다. theme.rs:926 role_surface_frame은 bordered_surface를 사용. plain 및 token editor는 frameless(342~350, 391 및 input/mod.rs:886~894)라 개별 입력 테두리 중복은 피했으나 외곽 기본 stroke+focus stroke의 두 페인트 경로는 확인. 고정 viewport(298~316)는 보존 대상; response 기반 외곽의 실제 오차/클립과 GPU 중복 현상 미실측. 두 편집 방식의 단일 outer owner에서 normal/focus stroke를 교체하는 최소 설계 후보, 기존 텍스트/토큰/drag/scroll/ID 보존. 기존 both_message_tabs_keep_card_and_footer_bounds_for_all_templates는 카드/viewport/footer geometry, rendered_editor_keeps_required_block_during_native_cut_and_drag는 토큰 보호 검증; focus 외곽 단일성 검증 아님.
- X05 필수 입력: input/mod.rs:656~662 flexible_text_field_with_required는 native framed flexible_text_field를 먼저 그린 뒤 required이면 shared field_outline를 덧그림. fixed_hyphen_field:685~689도 이 경로. settings_view.rs:195~207 사업자 identity, 372~380 address_search_field_with_required, 1249 등록번호 실제 연결. highlight::States::resolve(18~26)는 required 우선이지만 이 경로는 해당 상태 해석으로 native frame을 대체하지 않음. theme.rs:1084~1087 native focus/hover 2pt, REQUIRED_INPUT_STROKE_WIDTH=2pt; 동일 위치의 두 stroke 경로 구조적 확인, 눈에 띄는 중첩/색/disabled 상태는 미실측. 기존 색/배경/업무 유효성/하이픈/알림/권한 보존하고 native frame의 단일 상태 선택을 공통 input/highlight owner에 적용하는 후보. 접수 required 수취인/금액은 이미 frame(false)+field background/outline, 수량은 segmented state 사용하므로 전면 재작성 금지.
- X06 접수 exact editor: input/mod.rs:1009~1056 reception_text_editor_at_click의 edit.show(&mut placed)는 299차 fixed_text_edit_geometry를 통과하지 않음. main.rs:8508/9389 수취인, 8629/9560 수량/금액, 8726/9661 운임 및 manual_workspace.rs:1791~1834 공유 호출 연결. normal framed 수취인, 금액, 운임, manual 일반 편집이 active expansion 기본 1pt 경로에 노출; frameless linked/required 및 quantity 내측 자체 테두리는 제외. 기존 36pt 수취인, 품목별 별도 inset, 단위/stepper, 클릭 caret, IME, ID, 키보드, 저장/scroll 유지하며 해당 show만 기존 adapter로 감싸는 최소 후보. 추가로 composite_reception.rs:147~166/198~211/350~374과 highlight/mod.rs:43~46: editor_owns는 required&&editing만 참; 일반 편집의 read display native frame 및 편집 frame, linked/review display와 normal 편집 frame의 ownership 충돌 가능. manual_workspace.rs:2530은 bool array만 전달하여 editing/required 정보 미전달(별도 업무 검증 정책과 혼동 금지). 두 layer의 실제 shape/텍스트 잔상/색 우선순위는 실측 전 결함 확정 금지; shared composite read/edit role별 단일 owner 검증 후 필요한 변경만. 수량은 별도 segmented geometry 보존.
- 검증 우회 여지: scripts/check-egui-shared-ui.mjs:1972~2037 highlightContracts에 일부 reception field calls만 있고 message_editor_surface/required wrapper/exact editor adapter 경로 없음. 2817 운영 전체 scan의 auditHighlight(...,false)는 requireCalls branch(2127 이후)의 정확 호출 수 강제를 실행하지 않음(다른 migrated/registry contracts는 별도 활성 유지). 단순 공통 palette/paint 사용이 단일 geometry/owner를 보장하지 않음. ui_test_support.rs:1101~1210 highlight sweep은 pointer 이동과 slots/response/clip/text/icon 불변 위주, perimeter shape 목록을 저장하지 않고 클릭/편집/focus 조합을 전수 실행하지 않음. ui_regressions.rs:1684~1743의 목록에는 자동메시지 별도 sweep 없음. input/regression_tests.rs:423~449 shared_recipient_editor_preserves_actual_text_when_linked_or_focused는 font/rect/text invariant, perimeter 및 required 조합 부재. X04~06 기존 tests를 실제 FullOutput 독립 outer rect/stroke count/role/clip/hover/focus/read-edit/4 DPI로 확장하고 기존 source checker의 scoped owner contract를 연결하는 설계 후보. 역할별로 구조선과 내부 segment를 구분; 3pt 계좌 규격 강제 금지. 새 job/빌드/의존성 없이 기존 검사 재사용 권고.
- 이번 승인 범위는 소스 감사만. 운영/테스트/CI 수정 없음. 신규 CI 결과 회수 및 실제 Windows/egui 실행 증거 없음. 타 차수 업무 변경 없음. 감사 문서 [skip ci]만 기록. X04/X05는 후행 outline 구조 확인, X06은 fixed adapter 누락 확인, 실제 화면 피해 및 추가 layer 중복은 미검증. 구현 범위 승인 및 기존 CI 증거 확보 후 판정.
