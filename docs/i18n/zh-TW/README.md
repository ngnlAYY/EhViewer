<!-- Translates README.md ee96701a8378 -->
# EhViewer

[English](../../../README.md) · [简体中文](../zh-CN/README.md) · **繁體中文** · [日本語](../ja/README.md) · [한국어](../ko/README.md)

非官方的 Android 版 E-Hentai 與 ExHentai 應用程式：以 Rust 撰寫核心，上層是 Compose Multiplatform 介面。外觀、互動方式與用法都盡量貼近原版 EhViewer Android 應用程式。

| 列表 | 格狀 | 圖庫 | 側邊欄 |
| --- | --- | --- | --- |
| <img src="../../../client/android/src/test/screenshots/gallery_list/list_detail.png" alt="圖庫列表" width="190"> | <img src="../../../client/android/src/test/screenshots/gallery_list/list_grid.png" alt="圖庫格狀檢視" width="190"> | <img src="../../../client/android/src/test/screenshots/gallery_detail/compact_detail.png" alt="圖庫詳情頁" width="190"> | <img src="../../../client/android/src/test/screenshots/drawer/dark.png" alt="中文介面與深色主題下的側邊欄" width="190"> |

這些圖片是 UI 測試用來比對每次建置結果的螢幕截圖，因此封面都是測試圖樣。

## 功能

- **瀏覽**首頁、訂閱、熱門圖庫、排行、收藏與歷史。支援條件篩選搜尋、以圖搜尋與已儲存的快速搜尋，也可隱藏上傳者、標題、標籤與留言。
- **深入查看**：附投票與翻譯的標籤、評分、留言、預覽、種子、壓縮檔，以及圖庫的新版本。
- **閱讀**可逐頁翻閱或以連貫的長條方式捲動，支援輕觸區域、音量鍵、色彩濾鏡與邊緣裁剪。閱讀器可開啟網站上的圖庫、已下載的項目，以及裝置上的壓縮檔：ZIP/CBZ、RAR/CBR、7z/CB7 與 TAR/CBT，有密碼的也可以。
- **每一頁都看得清楚**：支援 JPEG、PNG、WebP、GIF、BMP 與 ICO（包括 GIF 與 WebP 動畫），在 Android 能解碼的情況下也支援 HEIC 與 AVIF。會依照 ICC 色彩設定檔呈現顏色，大尺寸頁面在解碼時就會縮小，因此只需很少的記憶體。
- **下載**到自選的資料夾，以下載標籤分類，可存成各頁的圖檔，或附中繼資料的 CBZ 壓縮檔。上傳者以新版本取代圖庫時，只會下載有變動的頁面。
- **保護隱私**：應用程式鎖、可依需求禁止螢幕擷取，且連線只信任系統的根憑證。
- **用起來自在**：支援動態顏色的 Material 3、純黑深色主題，介面提供英文、德文、西班牙文、法文、日文、韓文、挪威文、泰文、土耳其文、簡體中文與繁體中文。

## 取得應用程式

可在 Android 8.0（API 26）以上的 `arm64-v8a`、`x86_64` 與 `armeabi-v7a` 裝置上執行。[CI 工作流程](../../../.github/workflows/ci.yml)在每次推送時都會為這三種架構建置除錯版 APK，並以 `ehviewer-rust-<commit>` 為名附加在該次執行結果中。若要自行建置，請參閱[建置](building.md)。

應用程式 ID 是 `moe.tarsin.ehviewer.rust`，因此會與原版應用程式並存安裝，不會取代它。

## 建置

備妥 JDK 25、透過 `rustup` 安裝的 Rust，以及 Android SDK 與 NDK 後執行：

```sh
./gradlew :android:assembleDebug   # build/android/ehviewer-rust.apk, arm64-v8a
```

確切的版本需求、其他 ABI 與發布版建置方式請見[建置](building.md)。

## 儲存庫結構

| 路徑 | 內容 |
| --- | --- |
| `rust/` | 應用程式函式庫（`apps/ehviewer`，`libehviewer.so`）、其 crate、修補過的上游 crate 與測試資料 |
| `client/` | Compose 介面與產生的綁定（`shared/`），以及 Android 應用程式（`android/`） |
| `gradle/build-logic/` | 以 included build 引入的 Gradle 建置：Cargo、綁定、格式化、覆蓋率與 APK 驗證等外掛 |
| `tools/` | 一致性比對流程（`parity/`）與工作區檢查關卡（`xtask/`，`cargo xtask`） |
| `docs/` | 下列文件及其翻譯（`i18n/`） |

## 文件

- [建置](building.md)：環境需求、除錯版與發布版 APK、簽署與發布。
- [架構](../../architecture.md)：介面與核心、套件與相依方向。
- [測試](../../testing.md)：提交前的檢查、測試層級與覆蓋率。
- [風格](../../style.md)：格式、命名、註解與翻譯。
- [介面規範](../../ui-parity.md)：每個畫面與原版的對照。
- [開發藍圖](../../roadmap.md)：接下來的步驟與尚未完成的裝置檢查。

## 參與貢獻

回報錯誤請使用 [issue 表單](../../../.github/ISSUE_TEMPLATE/bug-report.yml)。提交的變更必須通過[檢查](../../testing.md#checks)，並遵循[風格指南](../../style.md)。切勿在回報內容或記錄檔中放入 Cookie 或其他憑證資訊。

## 授權

GPL-3.0-or-later；請參閱 [LICENSE](../../../LICENSE) 與 [NOTICE](../../../NOTICE)。
