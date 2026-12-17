//! The identity of a settings row across the boundary.

use ehviewer_screens::settings::Id;

macro_rules! row_ids {
    ($($variant:ident),* $(,)?) => {
        /// Which row of a settings page: the row's identity, which the
        /// inputs name. The variants are those of
        /// `ehviewer_screens::settings::Id`, where each is documented.
        #[derive(Clone, Copy, Debug, Eq, Hash, PartialEq, uniffi::Enum)]
        #[allow(
            missing_docs,
            reason = "each variant mirrors the documented variant of the screens' `Id`"
        )]
        pub enum RowId {
            $($variant),*
        }

        impl From<Id> for RowId {
            fn from(id: Id) -> Self {
                match id {
                    $(Id::$variant => Self::$variant),*
                }
            }
        }

        impl From<RowId> for Id {
            fn from(id: RowId) -> Self {
                match id {
                    $(RowId::$variant => Self::$variant),*
                }
            }
        }
    };
}

row_ids!(
    Eh,
    Download,
    Privacy,
    Advanced,
    About,
    Account,
    GallerySite,
    UserConfig,
    MyTags,
    DefaultFavoriteSlot,
    DarkTheme,
    BlackDarkTheme,
    HarmonizeCategoryColor,
    LaunchPage,
    ListMode,
    ListThumbSize,
    DetailSize,
    ThumbColumns,
    ShowGalleryPages,
    ShowReadingProgress,
    ShowVoteStatus,
    ShowComments,
    CommentThreshold,
    ShowTagTranslations,
    TagTranslationsSource,
    Filter,
    MeteredNetworkWarning,
    ShowJpnTitle,
    RequestNews,
    RequestNewsTime,
    HideHvEvents,
    Security,
    SecurityDelay,
    EnabledSecurity,
    ClearSearchHistory,
    SaveParseErrorBody,
    SaveCrashLog,
    DumpLog,
    ReadCacheSize,
    AppLanguage,
    HardwareBitmapThreshold,
    PreloadThumbAggressively,
    AnimateItems,
    DesktopSite,
    ExportData,
    ImportData,
    BackupFavorites,
    OpenByDefault,
    DownloadLocation,
    MediaScan,
    MultiThreadDownload,
    DownloadDelay,
    TimeoutSpeed,
    PreloadImage,
    DownloadOriginImage,
    SaveAsCbz,
    ArchiveMetadata,
    Declaration,
    Author,
    LatestRelease,
    Source,
    License,
    Version,
    BackupBeforeUpdate,
    CiUpdateChannel,
    AutoUpdates,
    CheckForUpdates,
);
