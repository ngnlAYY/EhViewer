<!-- Translates README.md ee96701a8378 -->
# EhViewer

[English](../../../README.md) · [简体中文](../zh-CN/README.md) · [繁體中文](../zh-TW/README.md) · [日本語](../ja/README.md) · **한국어**

Android용 비공식 E-Hentai·ExHentai 애플리케이션입니다. Rust 코어 위에 Compose
Multiplatform UI를 올렸습니다. 모양과 조작 방식, 사용법은 원본 EhViewer Android
애플리케이션을 충실히 따릅니다.

| 목록 | 격자 | 갤러리 | 서랍 메뉴 |
| --- | --- | --- | --- |
| <img src="../../../client/android/src/test/screenshots/gallery_list/list_detail.png" alt="갤러리 목록" width="190"> | <img src="../../../client/android/src/test/screenshots/gallery_list/list_grid.png" alt="갤러리 격자" width="190"> | <img src="../../../client/android/src/test/screenshots/gallery_detail/compact_detail.png" alt="갤러리 페이지" width="190"> | <img src="../../../client/android/src/test/screenshots/drawer/dark.png" alt="중국어와 어두운 테마로 표시한 서랍 메뉴" width="190"> |

위 그림은 UI 테스트가 빌드할 때마다 비교 기준으로 삼는 스크린샷이므로, 표지는
테스트 패턴입니다.

## 기능

- **둘러보기**: 홈, 구독, 인기 갤러리, 톱리스트, 즐겨찾기, 방문 기록을 볼 수
  있습니다. 필터를 적용하거나 이미지로, 또는 저장해 둔 빠른 검색으로 검색하고,
  업로더, 제목, 태그, 코멘트를 차단할 수 있습니다.
- **자세히 보기**: 투표와 번역이 붙은 태그, 평가, 코멘트, 미리보기, 토렌트,
  아카이브, 갤러리의 새 버전을 확인할 수 있습니다.
- **읽기**: 한 페이지씩 또는 연속 세로 스크롤로 읽으며, 탭 영역, 볼륨 키, 색상
  필터, 테두리 자르기를 지원합니다. 리더는 사이트의 갤러리, 다운로드한 항목,
  기기에 있는 아카이브를 엽니다. 아카이브는 ZIP/CBZ, RAR/CBR, 7z/CB7, TAR/CBT를
  지원하며, 암호가 걸린 파일도 열 수 있습니다.
- **모든 페이지를 제대로 보기**: JPEG, PNG, WebP, GIF, BMP, ICO를 지원하며
  GIF와 WebP는 애니메이션도 재생합니다. HEIC와 AVIF는 Android가 디코딩할 수 있는 환경에서 지원합니다. ICC
  색상을 반영하며, 큰 페이지는 디코딩하면서 축소하므로 메모리를 적게 씁니다.
- **다운로드**: 원하는 폴더에 레이블별로 정리해, 페이지 파일 또는 메타데이터가
  포함된 CBZ 아카이브로 내려받습니다. 업로더가 갤러리를 교체하면 바뀐 페이지만
  다운로드합니다.
- **사생활 보호**: 애플리케이션 잠금, 원할 때 화면 캡처 차단, 시스템의 루트
  인증서만 신뢰하는 연결을 제공합니다.
- **익숙한 사용감**: 동적 색상을 지원하는 Material 3, 검은색 어두운 테마를
  갖췄고, 인터페이스는 영어, 독일어, 스페인어, 프랑스어, 일본어, 한국어,
  노르웨이어, 태국어, 튀르키예어, 중국어 간체와 번체를 지원합니다.

## 애플리케이션 받기

`arm64-v8a`, `x86_64`, `armeabi-v7a`에서 Android 8.0(API 26) 이상이면 실행됩니다.
[CI 워크플로](../../../.github/workflows/ci.yml)는 push할 때마다 세 ABI용 디버그
APK를 빌드해 해당 실행에 `ehviewer-rust-<commit>`이라는 이름으로 첨부합니다. 직접
빌드하려면 [빌드](building.md)를 참고하세요.

애플리케이션 ID가 `moe.tarsin.ehviewer.rust`이므로 원본 애플리케이션을 대체하지
않고 나란히 설치됩니다.

## 빌드하기

JDK 25, `rustup`으로 설치한 Rust, Android SDK와 NDK를 갖춘 상태에서 다음을
실행합니다.

```sh
./gradlew :android:assembleDebug   # build/android/ehviewer-rust.apk, arm64-v8a
```

정확한 버전, 다른 ABI, 릴리스 빌드는 [빌드](building.md)에 설명되어 있습니다.

## 저장소 구성

| 경로 | 내용 |
| --- | --- |
| `rust/` | 애플리케이션 라이브러리(`apps/ehviewer`, `libehviewer.so`)와 그 크레이트, 패치한 업스트림 크레이트, 테스트 데이터 |
| `client/` | Compose UI와 생성된 바인딩(`shared/`), Android 애플리케이션(`android/`) |
| `gradle/build-logic/` | 포함된 Gradle 빌드: Cargo, 바인딩, 포맷, 커버리지, APK 검증 플러그인 |
| `tools/` | 동등성 검사 레인(`parity/`)과 워크스페이스 게이트(`xtask/`, `cargo xtask`) |
| `docs/` | 아래 문서와 그 번역(`i18n/`) |

## 문서

- [빌드](building.md): 요구 사항, 디버그 및 릴리스 APK, 서명과 게시.
- [아키텍처](../../architecture.md): UI와 코어, 패키지와 의존 방향.
- [테스트](../../testing.md): 커밋이 통과해야 하는 검사, 테스트 계층, 커버리지.
- [스타일](../../style.md): 포맷, 이름 짓기, 주석, 번역.
- [UI 계약](../../ui-parity.md): 모든 화면을 원본과 대조.
- [로드맵](../../roadmap.md): 다음 단계와 남아 있는 기기 검사.

## 기여하기

버그는 [이슈 양식](../../../.github/ISSUE_TEMPLATE/bug-report.yml)으로 제보합니다.
변경 사항은 [검사](../../testing.md#checks)를 통과하고
[스타일](../../style.md)을 따라야 합니다. 제보나 로그에 쿠키를 비롯한 인증 정보를
절대 넣지 마세요.

## 라이선스

GPL-3.0-or-later입니다. [LICENSE](../../../LICENSE)와 [NOTICE](../../../NOTICE)를
참고하세요.
