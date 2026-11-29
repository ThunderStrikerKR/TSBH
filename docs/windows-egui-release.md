# BANDO HUB v0.8.0 Windows 배포

> [필수 보안 게이트](security-v0.8.0-release-gate.md)를 적용한다. 승인된 OCR 런타임과 승인 목록·SHA256은 구성 파일이 변경되지 않는 동안 재사용한다. 매 배포마다 새 OCR 런타임이나 새 승인 목록을 생성하지 않는다. 자동 OCR 다운로드 및 미승인 캐시 사용은 금지한다.

## 빌드 컴퓨터
Windows x64, Rust MSVC x64 toolchain, Visual Studio C++ build tools가 필요하다. 저장소 최신 main을 받은 뒤 루트의 PACKAGE_WINDOWS_EGUI.cmd를 실행한다. Cargo 의존성 및 보안 검사에는 인터넷이 필요하다. 패키징은 깨끗한 체크아웃의 정확한 커밋에 대한 GitHub Actions 비밀정보 검사 및 의존성/회귀검사 성공 기록을 조회하여 재사용한다. 미실행·실패·조회 불가이면 차단한다. 실제 OCR 구성요소의 승인 목록과 의존성 검사는 패키징 시 유지한다. OCR 최초 준비 또는 변경 시에만 승인된 오프라인 입력으로 후보를 생성한다. 동일한 승인 런타임을 재사용하며 압축 해제본의 OCR 실추론 검증이 실패하면 새 ZIP을 공개하지 않는다.

## 기존 OCR 패키지 재사용 (최초 설정 1회)

기존에 사용하던 `ocr/`의 출처 및 실제 구성 파일을 확인한다. 검증 가능한 원본 배포 자료와 해시를 대조해 독립적으로 승인한 파일 목록(schemaVersion 1, files의 각 항목은 path와 sha256)과 해당 목록 자체의 SHA256을 확보한다. 현재 폴더에서 해시를 계산했다는 사실만으로 출처 검증이나 승인이 완료되는 것은 아니다. 출처를 확인할 수 없는 구성요소만 신뢰 가능한 원본으로 교체한다. 승인 목록은 OCR 폴더 밖에 둔다.

- 기존 승인 런타임을 `release/ocr`에 그대로 두면 기본 경로로 사용된다. 다른 경로에 이미 있다면 이동하거나 복제할 필요 없이 `BANDO_OCR_RUNTIME_DIR`로 지정한다.
- 승인 파일의 절대 경로와 별도로 검증한 SHA256은 Windows 사용자 환경변수에 한 번 등록한다. 아래 값은 예시 자리표시자이며 그대로 실행하지 않는다.

```powershell
[Environment]::SetEnvironmentVariable('BANDO_OCR_APPROVAL_MANIFEST', '<승인 목록 절대 경로>', 'User')
[Environment]::SetEnvironmentVariable('BANDO_OCR_APPROVAL_SHA256', '<독립 검증한 64자리 SHA256>', 'User')
# release/ocr 이외의 기존 경로를 사용하는 경우에만:
[Environment]::SetEnvironmentVariable('BANDO_OCR_RUNTIME_DIR', '<기존 승인 OCR 폴더 절대 경로>', 'User')
```

새로 시작한 Windows 세션/프로세스에 해당 환경변수가 전달된 상태에서 기존 `PACKAGE_WINDOWS_EGUI.cmd`를 실행한다. 같은 패키지와 승인 자료라면 다시 설정하거나 설치하지 않는다. 기존 환경변수가 다른 폴더를 가리키면 먼저 올바른 승인 경로인지 확인한다. 이후 패키징은 승인 목록·파일 해시, 실제 설치된 의존성 감사, 압축 해제 후 OCR 실추론을 기존 방식대로 검증한다. 구성 파일 변경 또는 취약점 발견 시에만 재검토한다. 승인되지 않은 런타임은 실행하지 않는다.

## 별도 수동 CI

로컬 배포 과정에 OCR 패키지를 GitHub에 업로드할 필요는 없다. 기존 수동 GitHub Actions portable acceptance는 별도 승인 자료가 준비된 경우에만 실행한다. 로컬 패키징의 실추론 검사와 별개로, 네이티브 egui 어댑터의 한글 경로 및 외부 네트워크 차단 검증을 수행한다. 같은 저장소의 기존 `approved-ocr-runtime` 아티팩트에는 `ocr/`와 `approval.json`을 포함하며, 승인 목록 SHA256은 별도로 확보하여 실행 입력에 제공한다. 공개 저장소에 올려도 되는 구성 요소만 허용한다. 아티팩트가 없으면 실제 OCR 검증은 미완료로 남으며 임의 캐시나 다운로드로 대체하지 않는다. 이 문서 변경은 승인 아티팩트가 이미 존재한다는 뜻이 아니다.

## 결과
release/BANDO-HUB-v0.8.0-windows-x64.zip

- BANDO-HUB.exe: native egui Release
- RUN_BANDO_HUB.cmd: 선택 실행 진입점
- ocr/: CPython, PaddleOCR, 한국어 모델
- product-images/: 등록 상품 이미지
- README.txt: 실행 안내

버전의 원본은 egui-app/Cargo.toml이다. 배포 ZIP에는 운영/개발 DB, 사용자 설정, 발주 원문, 고객 자료를 넣지 않는다. 패키징은 앱을 실행하거나 업무 DB를 직접 열지 않는다.

## 배포 컴퓨터
1. 기존 프로그램 종료 후 운영 DB와 기존 실행 파일을 백업한다.
2. ZIP 전체를 별도 폴더에 압축 해제한다.
3. BANDO-HUB.exe를 직접 실행한다. RUN_BANDO_HUB.cmd는 선택 사항이다. 표준 운영 DB에 연결된 Release의 다섯 업무 수정 권한 기본값을 사용하며, 명시적인 권한 제한 설정은 유지한다.
4. 기존 %APPDATA%\com.bandostand.bandohub.tauri\bando-hub-v001.sqlite의 호환 스키마가 필요하다. 신규 운영 DB 초기화는 이 패키지 범위가 아니다.
5. 설정 버전, 접수, 상품/거래처 수정, 엑셀 송장 출력 및 회신, OCR, 주문 내역 및 일일 결산을 점검한다. 기존 DB에 자동 색상 정리 경로가 있으므로 업그레이드 전 백업은 필수다.

빌드와 OCR 검증 성공 여부는 Windows에서 실제 패키징 실행 후 판정한다. 운영 배포 승인 및 UI 실화면 검증은 별도이며 이 문서는 합격 증거가 아니다.
