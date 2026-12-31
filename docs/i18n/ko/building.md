<!-- Translates docs/building.md 12e53c0107ea -->
# 빌드

## 요구 사항

- `rustup`으로 설치한 Rust `1.100.1` 안정 버전. `rust-toolchain.toml`이 이 버전을
  컴포넌트 및 Android 타깃과 함께 고정합니다.
- JDK 25 LTS(`.java-version`). `JAVA_HOME`을 통해 찾습니다.
- Android SDK 37, Build Tools 37.0.0, NDK r30 LTS(`30.0.16248370`). SDK 위치는
  Android 환경 또는 `local.properties`에서, NDK 위치는 `ANDROID_NDK_HOME` 또는
  SDK 아래의 `ndkVersion`에서 확인합니다.
- Gradle은 루트에 있는 wrapper로 제공됩니다. Gradle 태스크는 Cargo를 실행하고,
  `gobley-uniffi-bindgen` 0.3.7을 `.gradle/uniffi-bindgen/0.3.7/`에 한 번만
  빌드합니다.

[검사](../../testing.md#checks)에는 다음도 필요합니다.

- 동등성 검사 레인에 쓰는 Python 3.12 이상과 C 컴파일러.
- `cargo xtask parity fetch`에 쓰는 `curl`. 이 명령은 레인용으로 버전을 고정해 둔 jar 파일과
  ICU([`tools/parity/inputs.json`](../../../tools/parity/inputs.json)) 중 없는 것을
  다운로드합니다. 검사 과정에서 그 파일들 때문에 네트워크가 필요한 단계는 이것
  하나뿐입니다.
- Rust 커버리지에 쓰는 cargo-llvm-cov 0.8.6
  (`cargo install --locked cargo-llvm-cov --version 0.8.6`).

## 디버그 APK

```sh
./gradlew :android:assembleDebug   # local checks (arm64-v8a)
./gradlew --no-daemon --max-workers=2 :android:assembleDebug -PnativeAbis=arm64-v8a,x86_64,armeabi-v7a   # CI
```

APK는 `build/android/ehviewer-rust.apk`이며 로컬 Gradle 디버그 키로 서명됩니다.
설치하거나 실행하지는 않습니다.

`:android:assembleDebug`는 `cargoBuild<Variant><Abi>` 태스크를 실행합니다. 이
태스크는 ABI마다 Cargo 프로필 `android-debug`로 `libehviewer.so`를 빌드합니다. 이
프로필은 dev 프로필의 검사를 유지하면서 외부 크레이트, 이미지 디코딩, 아카이브를
최적화합니다. `generateUniffiBindings`는 Kotlin 바인딩을 작성하고,
`client/android/`는 매니페스트, 리소스, 플랫폼 클래스를 추가합니다.

그다음 `:android:verifyDebugApk`가 APK를 위 경로에 내놓기 전에 검사합니다.
검사 대상은 요청한 ABI와 정확히 일치하는 네이티브 라이브러리(ELF 헤더, 16 KiB
정렬, JNI 및 UniFFI export), 출처가 알려진 실제 DEX 클래스, 해시로 확인하는 Maven
아티팩트, 그리고 APK의 식별 정보, SDK 레벨, 병합된 권한, export된 컴포넌트, ZIP
정렬, 서명입니다. 기댓값은 `gradle/build-logic`의 `ApkContract`에 있습니다.

## 릴리스 APK

```sh
EHVIEWER_RELEASE=1 ./gradlew :android:assembleRelease   # arm64-v8a
EHVIEWER_RELEASE=1 ./gradlew :android:assembleRelease -PnativeAbis=arm64-v8a,x86_64,armeabi-v7a
```

APK는 `client/android/build/outputs/apk/release/android-release.apk`입니다. Cargo
프로필 `release`(fat LTO, 코드 생성 단위 1개, 디버그 정보 없음)와 리소스 축소를
적용한 R8(`client/android/proguard-rules.pro`, `res/raw/keep.xml`)로 빌드합니다.
`:android:verifyReleaseApk`는 네이티브 라이브러리를 검사하고, Rust 소스가 이름으로
참조하는 모든 클래스가 릴리스 DEX에 남아 있는지 확인합니다. `EHVIEWER_RELEASE` 없이
빌드하면 기본적으로 CI 업데이트 채널을 따릅니다.

### 서명

인증 정보는 먼저 환경 변수에서, 다음으로 Gradle 속성에서, 그다음
`local.properties`에서 가져옵니다.

| 환경 변수 | 속성 |
| --- | --- |
| `EHVIEWER_RELEASE_STORE_FILE` | `ehviewer.release.storeFile` |
| `EHVIEWER_RELEASE_STORE_PASSWORD` | `ehviewer.release.storePassword` |
| `EHVIEWER_RELEASE_KEY_ALIAS` | `ehviewer.release.keyAlias` |
| `EHVIEWER_RELEASE_KEY_PASSWORD` | `ehviewer.release.keyPassword` |
| `EHVIEWER_RELEASE_STORE_TYPE` (선택) | `ehviewer.release.storeType` |

키 저장소의 상대 경로는 저장소 루트를 기준으로 합니다. 인증 정보가 없으면 빌드가
`.gradle/signing/release.keystore`에 로컬 키 저장소(PKCS12, RSA 4096, 별칭
`ehviewer`)를 만들고 이후에도 계속 사용합니다.

### 게시

게시 여부는 프로젝트 소유자가 결정합니다.

1. `client/android/build.gradle.kts`의 `versionCode`와 `versionName`을 올립니다.
   Android는 더 높은 `versionCode` 위에 낮은 버전을 설치하지 못하게 합니다.
2. `EHVIEWER_RELEASE=1`로 릴리스 APK를 빌드하고, 이미 설치된 릴리스와 같은 키로
   서명합니다. Android는 업데이트에 이를 요구합니다. 빌드가 스스로 만드는 키 저장소는
   한 대의 컴퓨터에만 있습니다.
3. `Cargo.toml`에 적힌 저장소의 release로 APK를 게시합니다. 태그는 `versionName`과
   한 글자도 다르지 않아야 하며 `v`를 붙이지 않습니다. 최신 release의 태그가 설치된
   버전 이름과 다르면 업데이터는 언제나 그 release를 제안합니다.
4. 각 APK 파일의 이름에 ABI(`arm64-v8a`, `x86_64`, `armeabi-v7a`)를 넣습니다.
   업데이터는 이름에 설치된 빌드의 ABI가 들어 있는 첫 번째 파일을 고르고, 없으면 첫 번째
   파일을 고릅니다([ehviewer-updater](../../../rust/crates/ehviewer-updater/README.md)).

애플리케이션 ID `moe.tarsin.ehviewer.rust`로는 원본 애플리케이션을 업그레이드할 수
없습니다.
