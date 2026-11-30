# BANDO HUB v0.8.0 Windows 배포

## 빌드 컴퓨터
Windows x64, Rust MSVC x64 toolchain, Visual Studio C++ build tools가 필요하다. 저장소 최신 main을 받은 뒤 루트의 PACKAGE_WINDOWS_EGUI.cmd를 실행한다. 최초 OCR 패키지 준비나 Cargo 의존성 다운로드에는 인터넷이 필요할 수 있다. 기존 OCR 번들을 재사용할 수 있으며 압축 해제본의 OCR 실추론 검증이 실패하면 새 ZIP을 공개하지 않는다.

## 결과
release/BANDO-HUB-v0.8.0-windows-x64.zip

- BANDO-HUB.exe: native egui Release
- RUN_BANDO_HUB.cmd: 선택적 운영 실행 진입점
- ocr/: CPython, PaddleOCR, 한국어 모델
- product-images/: 이미지 이전을 명시적으로 활성화한 유지보수 패키지에만 포함
- build-info.json: 빌드 커밋, EXE SHA256, 버전, 아키텍처
- README.txt: 실행 안내

버전의 원본은 egui-app/Cargo.toml이다. 배포 ZIP에는 운영/개발 DB, 사용자 설정, 발주 원문, 고객 자료를 넣지 않는다. 패키징은 앱을 실행하거나 업무 DB를 직접 열지 않는다.

## 배포 컴퓨터
1. 기존 프로그램 종료 후 운영 DB와 기존 실행 파일을 백업한다.
2. ZIP 전체를 별도 폴더에 압축 해제한다.
3. BANDO-HUB.exe를 직접 실행하거나 선택적으로 RUN_BANDO_HUB.cmd를 실행한다. CMD는 실행 환경이나 DB 경로를 변경하지 않고 EXE만 시작한다. 두 진입점 모두 동일한 실행 환경에서는 EXE의 Gateway 선택, DB 검증 및 권한 초기화 규칙을 사용한다. 표준 운영 DB 및 격리 개발자 TEST DB에서만 업무 저장을 허용한다. 명시적으로 연결한 비표준 DB는 읽기 전용이며, 기존 업무별 쓰기 활성화 환경변수는 더 이상 사용하지 않는다. 명시적인 외부 DB 또는 HTTP 설정이 있는 경우에도 CMD가 이를 표준 운영 DB로 덮어쓰지 않는다. ocr 폴더를 EXE 옆에 유지한다. 상품 이미지 이전은 별도 유지보수 패키지에서만 수행한다.
4. 기존 %APPDATA%\com.bandostand.bandohub.tauri\bando-hub-v001.sqlite의 호환 스키마가 필요하다. 신규 운영 DB 초기화는 이 패키지 범위가 아니다.
5. 설정 버전, 접수, 상품/거래처 수정, 엑셀 송장 출력 및 회신, OCR, 주문 내역 및 일일 결산을 점검한다. 기존 DB에 자동 색상 정리 경로가 있으므로 업그레이드 전 백업은 필수다.

빌드와 OCR 검증 성공 여부는 Windows에서 실제 패키징 실행 후 판정한다. 운영 배포 승인 및 UI 실화면 검증은 별도이며 이 문서는 합격 증거가 아니다.

## CI 배포 후보 검증
Windows egui production package acceptance는 실제 package-windows-egui.ps1로 생성한 ZIP을 한글 경로에 다시 풀어 빌드 정보, x64 PE, 이미지 및 실행 스크립트 무결성, 번들 OCR 실추론을 검사한다. OCR Python의 외부 통신을 차단한 상태에서 네이티브 OCR 시험을 수행한다. 합격한 ZIP만 CI artifact에 보관하며 자동 설치·운영 배포·실제 업무 DB 사용은 하지 않는다. 실제 Windows 실화면과 운영 DB 호환성 확인은 별도로 필요하다.
