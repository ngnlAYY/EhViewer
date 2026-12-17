"""Offline contracts for the Gradle APK checks."""

import hashlib
import io
import os
import re
import tempfile
import unittest
import warnings
import xml.etree.ElementTree as ET
import zipfile
from pathlib import Path
from unittest.mock import patch

import tomllib

from tools.scripts import build_apk

ANDROID = "{http://schemas.android.com/apk/res/android}"
FIXTURES = Path(__file__).resolve().parent.parent / "fixtures"
LOADER = "Lmoe/tarsin/ehviewer/rust/MainActivity;"
BRIDGE = "Lmoe/tarsin/ehviewer/rust/NativeHost;"
BINDINGS = "Luniffi/ehviewer/Shell;"
SHARED = "Lmoe/tarsin/ehviewer/rust/ui/EhAppKt;"
SERVICE = "Lmoe/tarsin/ehviewer/rust/DownloadService;"
WORKER = "Lmoe/tarsin/ehviewer/rust/DailyCheckWorker;"
ACTIVITY = "Landroidx/appcompat/app/AppCompatActivity;"
VERIFIER = set(build_apk.VERIFIER_CLASSES)
FRAMEWORK = {ACTIVITY} | VERIFIER
REQUIRED = {LOADER, BRIDGE, SERVICE, WORKER, BINDINGS, SHARED} | VERIFIER


def elf(abi, alignment=0x4000):
    """A minimal ELF library of `abi` with one LOAD segment aligned to `alignment`."""
    elf_class, machine = build_apk.ELF_ABIS[abi]
    wide = elf_class == 2
    header = bytearray(64 + 56 if wide else 52 + 32)
    header[:4] = b"\x7fELF"
    header[4:7] = bytes([elf_class, 1, 1])
    header[16:18] = (3).to_bytes(2, "little")
    header[18:20] = machine.to_bytes(2, "little")
    if wide:
        header[32:40] = (64).to_bytes(8, "little")
        header[54:56] = (56).to_bytes(2, "little")
        header[56:58] = (1).to_bytes(2, "little")
        header[64:68] = (1).to_bytes(4, "little")
        header[64 + 48 : 64 + 56] = alignment.to_bytes(8, "little")
    else:
        header[28:32] = (52).to_bytes(4, "little")
        header[42:44] = (32).to_bytes(2, "little")
        header[44:46] = (1).to_bytes(2, "little")
        header[52:56] = (1).to_bytes(4, "little")
        header[52 + 28 : 52 + 32] = alignment.to_bytes(4, "little")
    return bytes(header)


def libraries(*abis):
    """The native libraries of the APK for `abis`."""
    return [f"lib/{abi}/{name}" for abi in abis for name in sorted(build_apk.NATIVE_LIBRARIES)]


def literal(text, attribute, value, after=""):
    """`text` with the first resource reference of `attribute` after `after` replaced by `value`."""
    start = text.index(after)
    changed = re.sub(
        re.escape(attribute) + r"=@0x7f[0-9a-f]{6}",
        lambda _: f"{attribute}={value}",
        text[start:],
        count=1,
    )
    return text[:start] + changed


class ApkChecksTest(unittest.TestCase):
    def setUp(self):
        self.temporary = tempfile.TemporaryDirectory()
        self.addCleanup(self.temporary.cleanup)
        self.root = Path(self.temporary.name)

    def archive(self, names, include_dex=True):
        path = self.root / "test.apk"
        names = list(names)
        if include_dex and "classes.dex" not in names:
            names.append("classes.dex")
        with warnings.catch_warnings():
            warnings.simplefilter("ignore", UserWarning)
            with zipfile.ZipFile(path, "w") as archive:
                for name in names:
                    if name.endswith(".dex"):
                        # Shape fixture only; real DEX definitions use SDK dexdump below.
                        archive.writestr(name, b"dex\n035\x00" + bytes(104))
                        continue
                    if not name.startswith("lib/"):
                        archive.writestr(name, b"fixture")
                        continue
                    archive.writestr(name, elf(name.split("/")[1]))
        return path

    def test_exact_requested_abis_are_required(self):
        path = self.archive(
            ["AndroidManifest.xml", *libraries("arm64-v8a", "x86_64")]
        )
        build_apk.verify_payload(path, ["arm64-v8a", "x86_64"])
        for abis in (["arm64-v8a"], ["armeabi-v7a"]):
            with (
                self.subTest(abis=abis),
                self.assertRaisesRegex(ValueError, "requested ABIs"),
            ):
                build_apk.verify_payload(path, abis)

    def test_every_native_library_of_an_abi_is_required(self):
        names = libraries("arm64-v8a")
        for missing in names:
            with (
                self.subTest(missing=missing),
                self.assertRaisesRegex(ValueError, "requested ABIs"),
            ):
                build_apk.verify_payload(
                    self.archive([name for name in names if name != missing]),
                    ["arm64-v8a"],
                )

    def test_dex_required_but_hidden_dex_and_duplicate_members_rejected(self):
        names = libraries("arm64-v8a")
        for members, include_dex, error in [
            (names, False, "regular DEX"),
            ([*names, "assets/hidden.dex"], True, "regular DEX"),
            ([*names, "../escape.dex"], True, "regular DEX"),
            ([*names, names[0]], True, "duplicate ZIP"),
        ]:
            with (
                self.subTest(members=members),
                self.assertRaisesRegex(ValueError, error),
            ):
                build_apk.verify_payload(
                    self.archive(members, include_dex), ["arm64-v8a"]
                )

    def test_invalid_dex_header_and_non_elf_library_are_rejected(self):
        for dex, elf_payload, error in [
            (b"not-dex", elf("arm64-v8a"), "DEX header"),
            (b"dex\n035\x00" + bytes(104), b"not-native", "non-ELF"),
        ]:
            path = self.root / "bad.apk"
            with zipfile.ZipFile(path, "w") as archive:
                archive.writestr("classes.dex", dex)
                for name in libraries("arm64-v8a"):
                    archive.writestr(name, elf_payload)
            with self.subTest(error=error), self.assertRaisesRegex(ValueError, error):
                build_apk.verify_payload(path, ["arm64-v8a"])

    def test_invalid_abi_lists_and_mislabeled_elf_are_rejected(self):
        path = self.archive(libraries("arm64-v8a"))
        for abis in ([], ["unknown"], ["arm64-v8a", "arm64-v8a"]):
            with (
                self.subTest(abis=abis),
                self.assertRaisesRegex(ValueError, "requested ABIs"),
            ):
                build_apk.verify_payload(path, abis)
        with zipfile.ZipFile(path, "w") as archive:
            for name in libraries("x86_64"):
                archive.writestr(name, elf("arm64-v8a"))
            archive.writestr("classes.dex", b"dex\n035\x00" + bytes(104))
        with self.assertRaisesRegex(ValueError, "ELF header"):
            build_apk.verify_payload(path, ["x86_64"])

    def test_native_libraries_align_every_segment_to_16_kib(self):
        for abi in build_apk.ELF_ABIS:
            build_apk.verify_page_alignment(elf(abi))
            build_apk.verify_page_alignment(elf(abi, 0x10000))
            with (
                self.subTest(abi=abi),
                self.assertRaisesRegex(ValueError, "aligned to 16 KiB"),
            ):
                build_apk.verify_page_alignment(elf(abi, 0x1000))
        path = self.root / "unaligned.apk"
        with zipfile.ZipFile(path, "w") as archive:
            archive.writestr("classes.dex", b"dex\n035\x00" + bytes(104))
            for name in libraries("arm64-v8a"):
                archive.writestr(name, elf("arm64-v8a", 0x1000))
        with self.assertRaisesRegex(ValueError, "aligned to 16 KiB"):
            build_apk.verify_payload(path, ["arm64-v8a"])
        truncated = bytearray(elf("arm64-v8a"))[:70]
        with self.assertRaisesRegex(ValueError, "truncated"):
            build_apk.verify_page_alignment(bytes(truncated))
        no_load = bytearray(elf("arm64-v8a"))
        no_load[64:68] = (4).to_bytes(4, "little")
        with self.assertRaisesRegex(ValueError, "no loadable segment"):
            build_apk.verify_page_alignment(bytes(no_load))

    def test_multidex_double_digit_names_are_valid_but_number_one_and_zero_are_not(
        self,
    ):
        names = libraries("arm64-v8a")
        valid = self.archive([*names, "classes2.dex", "classes10.dex"])
        build_apk.verify_payload(valid, ["arm64-v8a"])
        for name in (
            "classes0.dex",
            "classes1.dex",
            "classes01.dex",
            "classes2.dex/hidden.dex",
        ):
            with (
                self.subTest(name=name),
                self.assertRaisesRegex(ValueError, "regular DEX"),
            ):
                build_apk.verify_payload(
                    self.archive([*names, name]), ["arm64-v8a"]
                )

    def test_debug_metadata_accepts_sdk_tool_spelling_and_rejects_identity_permission_drift(
        self,
    ):
        granted = "".join(
            f"uses-permission: name='{permission}'\n"
            for permission in sorted(
                build_apk.NETWORK_PERMISSIONS
                | build_apk.DOWNLOAD_PERMISSIONS
                | build_apk.BIOMETRIC_PERMISSIONS
                | {build_apk.INSTALL_PERMISSION}
            )
        )
        metadata = (
            f"package: name='{build_apk.APPLICATION_ID}' versionCode='2'\n"
            "minSdkVersion:'23'\n"
            "targetSdkVersion:'37'\n"
            f"launchable-activity: name='{build_apk.APPLICATION_ID}.MainActivity' label=''\n"
            f"uses-permission: name='{build_apk.APPLICATION_ID}.DYNAMIC_RECEIVER_NOT_EXPORTED_PERMISSION'\n"
            + granted
        )
        build_apk.verify_apk_metadata(metadata)
        build_apk.verify_apk_metadata(
            metadata.replace("minSdkVersion:", "sdkVersion:")
        )
        for changed in (
            metadata.replace(build_apk.APPLICATION_ID, "wrong.application"),
            metadata.replace("minSdkVersion:'23'", "minSdkVersion:'26'"),
            metadata.replace("targetSdkVersion:'37'", "targetSdkVersion:'34'"),
            metadata.replace("MainActivity", "NativeActivity"),
            metadata + "sdkVersion:'23'\n",
        ):
            with (
                self.subTest(metadata=changed),
                self.assertRaisesRegex(ValueError, "contract drifted"),
            ):
                build_apk.verify_apk_metadata(changed)
        build_apk.verify_apk_metadata(
            metadata
            + "".join(
                f"uses-permission: name='{permission}'\n"
                for permission in sorted(build_apk.JOB_PERMISSIONS)
            )
        )
        for permission in (
            "android.permission.READ_EXTERNAL_STORAGE",
            "android.permission.CAMERA",
        ):
            with (
                self.subTest(permission=permission),
                self.assertRaisesRegex(ValueError, "install, biometric and job boundary"),
            ):
                build_apk.verify_apk_metadata(
                    metadata + f"uses-permission: name='{permission}'\n"
                )
        for permission in sorted(build_apk.DOWNLOAD_PERMISSIONS):
            with (
                self.subTest(missing=permission),
                self.assertRaisesRegex(ValueError, "lacks a permission"),
            ):
                build_apk.verify_apk_metadata(
                    metadata.replace(f"uses-permission: name='{permission}'\n", "")
                )
        with self.assertRaisesRegex(ValueError, "permission to install"):
            build_apk.verify_apk_metadata(
                metadata.replace(
                    f"uses-permission: name='{build_apk.INSTALL_PERMISSION}'\n", ""
                )
            )
        with self.assertRaisesRegex(ValueError, "biometric prompt"):
            build_apk.verify_apk_metadata(
                metadata.replace(
                    f"uses-permission: name='{build_apk.BIOMETRIC_PERMISSION}'\n", ""
                )
            )

    def test_manifest_dump_requires_both_data_sync_services_and_an_unexported_download_service(
        self,
    ):
        service = (
            "          E: service (line=52)\n"
            "            A: http://schemas.android.com/apk/res/android:label(0x01010001)=@0x7f0d0024\n"
            f'            A: http://schemas.android.com/apk/res/android:name(0x01010003)="{build_apk.DOWNLOAD_SERVICE}" (Raw: "{build_apk.DOWNLOAD_SERVICE}")\n'
            "            A: http://schemas.android.com/apk/res/android:exported(0x01010010)=false\n"
            "            A: http://schemas.android.com/apk/res/android:foregroundServiceType(0x01010599)=0x00000001\n"
        )
        work = (
            "          E: service (line=56)\n"
            f'            A: http://schemas.android.com/apk/res/android:name(0x01010003)="{build_apk.WORK_SERVICE}" (Raw: "{build_apk.WORK_SERVICE}")\n'
            "            A: http://schemas.android.com/apk/res/android:foregroundServiceType(0x01010599)=0x00000001\n"
        )
        other = (
            "          E: service (line=60)\n"
            '            A: http://schemas.android.com/apk/res/android:name(0x01010003)="androidx.Other" (Raw: "androidx.Other")\n'
        )
        tree = (
            "        E: application (line=11)\n"
            + other
            + service
            + work
            + "          E: provider (line=70)\n"
        )
        build_apk.verify_apk_manifest(tree)
        for changed, error in (
            (tree.replace(build_apk.DOWNLOAD_SERVICE, "x.Other"), "once"),
            (tree + service, "once"),
            (tree.replace(build_apk.WORK_SERVICE, "x.Other"), "once"),
            (tree + work, "once"),
            (tree.replace(work, work.replace("0x00000001", "0x00000008")), "data-sync"),
            (tree.replace(service, service.replace("0x00000001", "0x00000008")), "data-sync"),
            (tree.replace("exported(0x01010010)=false", "exported(0x01010010)=true"), "exported"),
            (tree.replace("            A: http://schemas.android.com/apk/res/android:foregroundServiceType(0x01010599)=0x00000001\n", ""), "data-sync"),
        ):
            with self.subTest(error=error), self.assertRaisesRegex(ValueError, error):
                build_apk.verify_apk_manifest(changed)

    def test_entry_points_match_the_compiled_manifest_and_reject_drift(self):
        manifest = (FIXTURES / "apk_manifest.xmltree").read_text(encoding="utf-8")
        build_apk.verify_entry_points(manifest)
        prefix = "http://schemas.android.com/apk/res/android:"
        for changed, error in (
            (manifest.replace("android.software.leanback", "android.software.x"), "leanback"),
            (manifest.replace("required(0x0101028e)=false", "required(0x0101028e)=true", 1), "required"),
            (manifest.replace("maxSdkVersion(0x01010271)=28", "maxSdkVersion(0x01010271)=30"), "API 28"),
            (manifest.replace("android.permission.ACCESS_NETWORK_STATE", "x.Other"), "network state"),
            (manifest.replace("hasFragileUserData(0x0101059a)=true", "hasFragileUserData(0x0101059a)=false"), "hasFragileUserData"),
            (manifest.replace("appCategory(0x01010545)=3", "appCategory(0x01010545)=1"), "appCategory"),
            (manifest.replace("supportsRtl(0x010103af)=true", "supportsRtl(0x010103af)=false"), "supportsRtl"),
            (manifest.replace("allowBackup(0x01010280)=true", "allowBackup(0x01010280)=false"), "allowBackup"),
            (manifest.replace("enableOnBackInvokedCallback(0x0101066c)=true", "enableOnBackInvokedCallback(0x0101066c)=false"), "enableOnBackInvokedCallback"),
            (literal(manifest, "largeHeap(0x0101035a)", "true"), "largeHeap"),
            (literal(manifest, "localeConfig(0x0101065b)", '"x"'), "localeConfig"),
            (manifest.replace("launchMode(0x0101001d)=2", "launchMode(0x0101001d)=0", 1), "launch attributes"),
            (manifest.replace("windowSoftInputMode(0x0101022b)=0x00000013", "windowSoftInputMode(0x0101022b)=0x00000010"), "launch attributes"),
            (manifest.replace("configChanges(0x0101001f)=0x00001fa0", "configChanges(0x0101001f)=0x00000080"), "launch attributes"),
            (literal(manifest, "banner(0x010103f2)", '"x"'), "banner"),
            (manifest.replace("android.app.shortcuts", "x.shortcuts"), "shortcuts resource"),
            (manifest.replace("android.intent.category.LEANBACK_LAUNCHER", "x.Other"), "intent filters"),
            (manifest.replace('"application/x-cb7"', '"application/x-cb8"'), "intent filters"),
            (manifest.replace('"image/*"', '"image/png"'), "intent filters"),
            (manifest.replace("autoVerify(0x010104ee)=true", "autoVerify(0x010104ee)=false"), "intent filters"),
            (manifest.replace('"exhentai.org"', '"example.org"'), "intent filters"),
            (literal(manifest, "label(0x01010001)", '"x"', after="E: intent-filter (line=119)"), "intent filters"),
            (manifest.replace("excludeFromRecents(0x01010017)=true", "excludeFromRecents(0x01010017)=false"), "shortcuts activity"),
            (manifest.replace('taskAffinity(0x01010012)=""', 'taskAffinity(0x01010012)="x"'), "shortcuts activity"),
            (manifest.replace(build_apk.SHORTCUTS_ACTIVITY, "x.Other"), "shortcuts activity"),
            (manifest.replace('value(0x01010024)=true', 'value(0x01010024)=false'), "language store"),
            (manifest.replace("autoStoreLocales", "x"), "autoStoreLocales"),
            (manifest.replace("enabled(0x0101000e)=false", "enabled(0x0101000e)=true", 1), "language store"),
        ):
            with self.subTest(error=error, change=changed != manifest):
                self.assertNotEqual(changed, manifest)
                with self.assertRaisesRegex(ValueError, error):
                    build_apk.verify_entry_points(changed)
        self.assertEqual(
            build_apk.manifest_nodes(manifest)["children"][0]["attributes"]["package"],
            build_apk.APPLICATION_ID,
        )
        self.assertTrue(prefix.endswith(":"))
        with self.assertRaisesRegex(ValueError, "the manifest"):
            build_apk.verify_entry_points("")
        no_application = manifest.replace("E: application (line=38)", "E: other (line=38)")
        with self.assertRaisesRegex(ValueError, "the application"):
            build_apk.verify_entry_points(no_application)

    def test_shortcuts_start_the_shortcuts_activity(self):
        shortcuts = (FIXTURES / "apk_shortcuts.xmltree").read_text(encoding="utf-8")
        build_apk.verify_shortcuts(shortcuts)
        for changed, error in (
            (shortcuts.replace(build_apk.SHORTCUTS_ACTIVITY, "x.Other"), "start the shortcuts"),
            (shortcuts.replace(f'"{build_apk.APPLICATION_ID}" (Raw', '"x" (Raw'), "start the shortcuts"),
            (shortcuts.replace('shortcutId(0x01010528)="stop_all"', 'shortcutId(0x01010528)="x"'), "start the shortcuts"),
            (literal(shortcuts, "icon(0x01010002)", '"x"'), "start the shortcuts"),
            (shortcuts.replace('"stop_all"', '"pause_all"'), "start_all and stop_all"),
            (shortcuts.split("      E: shortcut (line=40)")[0], "start_all and stop_all"),
            ("", "the shortcuts"),
        ):
            with self.subTest(error=error), self.assertRaisesRegex(ValueError, error):
                build_apk.verify_shortcuts(changed)

    def test_locale_config_lists_english_and_the_translated_languages(self):
        locales = (FIXTURES / "apk_locale_config.xmltree").read_text(encoding="utf-8")
        build_apk.verify_locale_config(locales)
        for changed in (locales.replace('"de"', '"it"'), locales.replace('"tr"', '"en-US"')):
            with self.assertRaisesRegex(ValueError, "locale list"):
                build_apk.verify_locale_config(changed)

    def test_metadata_accepts_the_implied_read_permission_up_to_api_28_only(self):
        granted = "".join(
            f"uses-permission: name='{permission}'\n"
            for permission in sorted(
                build_apk.NETWORK_PERMISSIONS
                | build_apk.DOWNLOAD_PERMISSIONS
                | build_apk.BIOMETRIC_PERMISSIONS
                | {build_apk.INSTALL_PERMISSION}
            )
        )
        metadata = (
            f"package: name='{build_apk.APPLICATION_ID}' versionCode='2'\n"
            "minSdkVersion:'23'\n"
            "targetSdkVersion:'37'\n"
            f"launchable-activity: name='{build_apk.APPLICATION_ID}.MainActivity' label=''\n"
            + granted
        )
        storage = (
            "uses-permission: name='android.permission.WRITE_EXTERNAL_STORAGE' maxSdkVersion='28'\n"
            "uses-permission: name='android.permission.READ_EXTERNAL_STORAGE' maxSdkVersion='28'\n"
        )
        build_apk.verify_apk_metadata(metadata + storage)
        with self.assertRaisesRegex(ValueError, "API 28"):
            build_apk.verify_apk_metadata(
                metadata
                + "uses-permission: name='android.permission.WRITE_EXTERNAL_STORAGE'\n"
            )
        with self.assertRaisesRegex(ValueError, "network, download, install, biometric and job boundary"):
            build_apk.verify_apk_metadata(
                metadata
                + storage.replace(
                    "READ_EXTERNAL_STORAGE' maxSdkVersion='28'",
                    "READ_EXTERNAL_STORAGE' maxSdkVersion='30'",
                )
            )

    def test_native_exports_are_required(self):
        symbols = set(build_apk.NATIVE_EXPORTS)
        build_apk.verify_exports(symbols)
        for change, error in [
            (symbols - {"ffi_ehviewer_uniffi_contract_version"}, "exports are missing"),
            (
                symbols - {sorted(build_apk.NATIVE_EXPORTS)[0]},
                "exports are missing",
            ),
        ]:
            with self.subTest(error=error), self.assertRaisesRegex(ValueError, error):
                build_apk.verify_exports(change)

    def test_only_reviewed_application_classes_are_allowed_in_the_dex(self):
        build_apk.verify_class_descriptors(REQUIRED | {ACTIVITY}, FRAMEWORK)
        for allowed in (
            "Lmoe/tarsin/ehviewer/rust/CookieCompletion;",
            "Lmoe/tarsin/ehviewer/rust/MainActivity$onCreate$1;",
            "Lmoe/tarsin/ehviewer/rust/MainThreadJob;",
            "Lmoe/tarsin/ehviewer/rust/R$string;",
            "Lmoe/tarsin/ehviewer/rust/R$style;",
            "Lmoe/tarsin/ehviewer/rust/ImageTarget;",
            "Lmoe/tarsin/ehviewer/rust/EffectResult;",
            "Lmoe/tarsin/ehviewer/rust/AuthenticationResult;",
            "Lmoe/tarsin/ehviewer/rust/WebPageClient;",
            "Lmoe/tarsin/ehviewer/rust/WebPageProgress;",
            "Lmoe/tarsin/ehviewer/rust/shared/R$string;",
            "Lmoe/tarsin/ehviewer/rust/ui/ComposableSingletons$EhNavHostKt;",
            "Lmoe/tarsin/ehviewer/rust/ui/component/gallery/GalleryCardsKt;",
            "Lmoe/tarsin/ehviewer/rust/ui/screen/list/GalleryListScreenKt;",
            "Luniffi/ehviewer/ShellSnapshot;",
        ):
            with self.subTest(allowed=allowed):
                build_apk.verify_class_descriptors(REQUIRED | {allowed}, FRAMEWORK)
        for changed, error in [
            (REQUIRED - {LOADER}, "missing the activity"),
            (REQUIRED - {BINDINGS}, "missing the activity"),
            (REQUIRED - {SHARED}, "missing the shared Compose UI"),
            (REQUIRED - {next(iter(VERIFIER))}, "missing the TLS verifier"),
            (REQUIRED - VERIFIER, "missing the TLS verifier"),
            (REQUIRED | {"Lmoe/tarsin/ehviewer/rust/LoginLogic;"}, "reviewed inventory"),
            (REQUIRED | {"Lmoe/tarsin/ehviewer/rust/rust/MainActivity;"}, "reviewed inventory"),
            (REQUIRED | {"Lmoe/tarsin/ehviewer/rust/ui/screen/unknown/FooKt;"}, "reviewed inventory"),
        ]:
            with self.subTest(error=error), self.assertRaisesRegex(ValueError, error):
                build_apk.verify_class_descriptors(changed, FRAMEWORK)

    def test_unknown_namespaces_and_unowned_synthetics_are_rejected(self):
        synthetic = ACTIVITY.removesuffix(";") + "$$ExternalSyntheticLambda0;"
        build_apk.verify_class_descriptors(REQUIRED | {synthetic}, FRAMEWORK)
        companion = ACTIVITY.removesuffix(";") + "$-CC;"
        build_apk.verify_class_descriptors(REQUIRED | {companion}, FRAMEWORK)
        build_apk.verify_class_descriptors(
            REQUIRED | build_apk.D8_SUPPORT_CLASSES, FRAMEWORK
        )
        for unknown in (
            "Lcom/acme/LoginLogic;",
            "Lcom/acme/LoginLogic$$ExternalSyntheticLambda0;",
            "Landroidx/appcompat/app/UnexpectedLoginLogic;",
            "Lcom/android/tools/r8/UnexpectedLoginLogic;",
            "Luniffi/other/Shell;",
        ):
            with (
                self.subTest(unknown=unknown),
                self.assertRaisesRegex(ValueError, "no framework artifact origin"),
            ):
                build_apk.verify_class_descriptors(REQUIRED | {unknown}, FRAMEWORK)

    def test_exported_components_are_exactly_the_reviewed_set(self):
        manifest = (FIXTURES / "apk_manifest.xmltree").read_text(encoding="utf-8")
        build_apk.verify_exported_components(manifest)
        self.assertEqual(
            build_apk.exported_components(manifest), build_apk.EXPORTED_COMPONENTS
        )
        index = manifest.index("ShortcutsActivity")
        with self.assertRaisesRegex(ValueError, "exported components drifted"):
            build_apk.verify_exported_components(
                manifest[:index] + manifest[index:].replace("=false", "=true", 1)
            )

    def test_native_exports_are_read_from_every_library_in_the_apk(self):
        path = self.archive(libraries("arm64-v8a", "x86_64"))
        symbols = "\n".join(f"0000 T {name}" for name in sorted(build_apk.NATIVE_EXPORTS))
        with patch("subprocess.check_output", return_value=symbols) as nm:
            build_apk.verify_native_exports(self.root, path)
        self.assertEqual(nm.call_count, 2)
        self.assertEqual(nm.call_args.args[0][:3], [str(self.root / "llvm-nm"), "-D", "--defined-only"])
        with patch("subprocess.check_output", return_value="0000 T other"):
            with self.assertRaisesRegex(ValueError, "exports are missing"):
                build_apk.verify_native_exports(self.root, path)

    def test_verifier_component_is_bound_to_cargo_lock_and_its_reviewed_hash(self):
        artifact = build_apk.verify_verifier_component()
        with zipfile.ZipFile(artifact) as archive:
            jar = zipfile.ZipFile(io.BytesIO(archive.read("classes.jar")))
        self.assertEqual(
            {
                "L" + name.removesuffix(".class") + ";"
                for name in jar.namelist()
                if name.endswith(".class")
            },
            VERIFIER,
        )
        lock = 'name = "rustls-platform-verifier-android"\nversion = "{}"\n'
        directory = self.root / "client/android/maven/org/rustls/rustls-platform-verifier"
        (directory / "1.2.3").mkdir(parents=True)
        (self.root / "Cargo.lock").write_text(lock.format("1.2.3"), encoding="utf-8")
        for case, error in (
            ("absent", "Missing verifier component"),
            ("changed", "reviewed hash"),
        ):
            with self.subTest(case=case):
                path = directory / "1.2.3/rustls-platform-verifier-1.2.3.aar"
                if case == "changed":
                    path.write_bytes(b"changed")
                with self.assertRaisesRegex(ValueError, error):
                    build_apk.verify_verifier_component(self.root)
        (self.root / "Cargo.lock").write_text("", encoding="utf-8")
        with self.assertRaisesRegex(ValueError, "missing from Cargo.lock"):
            build_apk.verify_verifier_component(self.root)
        (self.root / "Cargo.lock").write_text(lock.format("1.x"), encoding="utf-8")
        with self.assertRaisesRegex(ValueError, "Unsupported"):
            build_apk.verify_verifier_component(self.root)

    def test_gradle_resolves_the_verifier_only_from_the_pinned_repository(self):
        settings = (build_apk.ROOT / "settings.gradle.kts").read_text(
            encoding="utf-8"
        )
        self.assertIn('includeGroup("org.rustls")', settings)
        self.assertIn("exclusiveContent", settings)
        gradle = (build_apk.ROOT / "client/android/build.gradle.kts").read_text(
            encoding="utf-8"
        )
        self.assertIn("org.rustls:rustls-platform-verifier:$verifierVersion", gradle)
        self.assertIn("rustls-platform-verifier-android", gradle)
        self.assertIn('uri(settingsDir.resolve("client/android/maven"))', settings)

    def test_framework_inventory_binds_checksums_classes_and_generated_resources(self):
        jar = io.BytesIO()
        with zipfile.ZipFile(jar, "w") as archive:
            archive.writestr(
                "androidx/fixture/Widget.class", b"fixture-only"
            )
        artifact = self.root / "framework.aar"
        with zipfile.ZipFile(artifact, "w") as archive:
            archive.writestr("classes.jar", jar.getvalue())
            archive.writestr(
                "AndroidManifest.xml", '<manifest package="androidx.fixture"/>'
            )
            archive.writestr("R.txt", "int style Test 0x7f000001\n")
        digest = hashlib.sha256(artifact.read_bytes()).hexdigest()
        origins = self.root / "origins.tsv"
        origins.write_text(f"androidx.fixture:framework:1.0\t{artifact}\t{digest}\n")
        self.assertEqual(
            build_apk.framework_class_descriptors(origins),
            {
                "Landroidx/fixture/Widget;",
                "Landroidx/fixture/R;",
                "Landroidx/fixture/R$style;",
            },
        )
        origins.write_text(f"androidx.fixture:framework:1.0\t{artifact}\t{'0' * 64}\n")
        with self.assertRaisesRegex(ValueError, "changed after Gradle"):
            build_apk.framework_class_descriptors(origins)
        origins.write_text(f"com.acme:application:1.0\t{artifact}\t{digest}\n")
        with self.assertRaisesRegex(ValueError, "Unreviewed framework"):
            build_apk.framework_class_descriptors(origins)

    def test_gradle_modules_declare_the_contract_the_apk_check_reads(self):
        android = (build_apk.ROOT / "client/android/build.gradle.kts").read_text(encoding="utf-8")
        shared = (build_apk.ROOT / "client/shared/build.gradle.kts").read_text(encoding="utf-8")
        for gradle in (android, shared):
            self.assertIn(f"minSdk = {build_apk.MIN_SDK}", gradle)
            self.assertIn(f'buildToolsVersion = "{build_apk.BUILD_TOOLS_VERSION}"', gradle)
            self.assertIn("compileSdk = 37", gradle)
        self.assertIn(f'ndkVersion = "{build_apk.NDK_VERSION}"', android)
        self.assertIn('id("ehviewer.rust-jni-libs")', android)
        self.assertIn('id("ehviewer.uniffi-bindings")', shared)
        build_logic = (
            build_apk.ROOT / "gradle/build-logic/src/main/kotlin/moe/tarsin/ehviewer/build"
        ).joinpath("RustJniLibsPlugin.kt").read_text(encoding="utf-8")
        self.assertIn(f"const val MIN_SDK = {build_apk.MIN_SDK}", build_logic)
        settings = (build_apk.ROOT / "rust/apps/ehviewer/uniffi.toml").read_text(encoding="utf-8")
        self.assertEqual(
            tomllib.loads(settings),
            {"kotlin_multiplatform": True, "kotlin_targets": ["android", "native"]},
        )
        self.assertIn(f"targetSdk = {build_apk.TARGET_SDK}", android)
        self.assertIn(f'applicationId = "{build_apk.APPLICATION_ID}"', android)
        self.assertIn("recordFrameworkOrigins", android)
        cargo = tomllib.loads(
            (build_apk.ROOT / "rust/apps/ehviewer/Cargo.toml").read_text(encoding="utf-8")
        )
        # Host and Android only build the dynamic library and rlib; iOS requests staticlib explicitly.
        self.assertEqual(cargo["lib"]["crate-type"], ["cdylib", "rlib"])
        self.assertEqual(cargo["lib"].get("name", "ehviewer"), "ehviewer")

    def test_sdk_dexdump_reads_actual_definitions_and_blocks_member_traversal(self):
        path = self.archive(["lib/arm64-v8a/libehviewer.so"])
        output = "\n".join(
            f"  Class descriptor  : '{descriptor}'"
            for descriptor in (
                LOADER,
                SERVICE,
                WORKER,
                *sorted(REQUIRED),
            )
        )
        # Real dexdump includes modified UTF-8 literals unrelated to class names.
        raw_output = (
            output.encode("utf-8") + b"\nString literal: " + bytes.fromhex("ed a0 bd")
        )
        with patch("subprocess.check_output", return_value=raw_output) as dump:
            build_apk.verify_android_classes(path, self.root, FRAMEWORK)
            self.assertEqual(dump.call_args.args[0][0], str(self.root / "dexdump"))
        malicious = self.archive(["../escape.dex"])
        with (
            self.assertRaisesRegex(ValueError, "Unexpected DEX"),
            patch("subprocess.check_output") as dump,
        ):
            build_apk.verify_android_classes(malicious, self.root, FRAMEWORK)
        dump.assert_not_called()

    def test_sdk_precedence_and_missing_sdk_are_explicit(self):
        with patch.dict(
            os.environ, {"ANDROID_HOME": str(self.root / "env")}, clear=True
        ):
            self.assertEqual(build_apk.sdk_location(self.root), self.root)
            self.assertEqual(build_apk.sdk_location(None), self.root / "env")
        with (
            patch.dict(os.environ, {}, clear=True),
            patch.object(build_apk, "ROOT", self.root),
        ):
            with self.assertRaisesRegex(ValueError, "Android SDK not found"):
                build_apk.sdk_location(None)
            (self.root / "local.properties").write_text(
                f"sdk.dir={self.root / 'local sdk'}\n", encoding="utf-8"
            )
            self.assertEqual(build_apk.sdk_location(None), self.root / "local sdk")

    def test_manifest_declares_the_network_download_service_and_activities(self):
        # Trusted tracked fixture, never user-supplied XML.
        manifest = ET.parse(build_apk.ROOT / "client/android/src/main/AndroidManifest.xml").getroot()  # noqa: S314
        self.assertEqual(manifest.findall("uses-sdk"), [])
        self.assertEqual(manifest.findall("uses-feature")[0].get(ANDROID + "name"), "android.software.leanback")
        self.assertEqual(
            sorted(
                permission.get(ANDROID + "name")
                for permission in manifest.findall("uses-permission")
            ),
            sorted(
                build_apk.NETWORK_PERMISSIONS
                | build_apk.DOWNLOAD_PERMISSIONS
                | {build_apk.STORAGE_PERMISSION, build_apk.INSTALL_PERMISSION}
            ),
        )
        [application] = manifest.findall("application")
        services = {
            service.get(ANDROID + "name"): service
            for service in application.findall("service")
        }
        service = services[".DownloadService"]
        work = services[build_apk.WORK_SERVICE]
        self.assertEqual(service.get(ANDROID + "exported"), "false")
        self.assertEqual(service.get(ANDROID + "foregroundServiceType"), "dataSync")
        self.assertEqual(work.get(ANDROID + "foregroundServiceType"), "dataSync")
        self.assertEqual(work.get("{http://schemas.android.com/tools}node"), "merge")
        [provider] = application.findall("provider")
        self.assertEqual(provider.get(ANDROID + "name"), build_apk.FILE_PROVIDER)
        self.assertEqual(
            provider.get(ANDROID + "authorities"), "${applicationId}.fileprovider"
        )
        self.assertEqual(provider.get(ANDROID + "exported"), "false")
        self.assertEqual(provider.get(ANDROID + "grantUriPermissions"), "true")
        [paths] = provider.findall("meta-data")
        self.assertEqual(paths.get(ANDROID + "name"), build_apk.FILE_PROVIDER_PATHS)
        self.assertEqual(paths.get(ANDROID + "resource"), "@xml/filepaths")
        self.assertEqual(application.get(ANDROID + "allowBackup"), "true")
        activities = {
            activity.get(ANDROID + "name"): activity
            for activity in application.findall("activity")
        }
        self.assertEqual(set(activities), {".MainActivity", ".ShortcutsActivity"})
        for activity in activities.values():
            self.assertEqual(activity.get(ANDROID + "launchMode"), "singleTask")


if __name__ == "__main__":
    unittest.main()
