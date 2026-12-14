"""Offline contracts for the isolated Rust GameActivity packager."""

import hashlib
import io
import os
import tempfile
import unittest
import warnings
import xml.etree.ElementTree as ET
import zipfile
from pathlib import Path
from unittest.mock import patch

import tomllib

from scripts import build_native

ANDROID = "{http://schemas.android.com/apk/res/android}"
FIXTURES = Path(__file__).resolve().parent.parent / "fixtures"
LOADER = "Lmoe/tarsin/ehviewer/rust/prototype/BootstrapActivity;"
SERVICE = "Lmoe/tarsin/ehviewer/rust/prototype/DownloadService;"
WORKER = "Lmoe/tarsin/ehviewer/rust/prototype/DailyCheckWorker;"
GAME_ACTIVITY = "Lcom/google/androidgamesdk/GameActivity;"
SURFACE = "Lcom/google/androidgamesdk/GameActivity$InputEnabledSurfaceView;"
VERIFIER = set(build_native.VERIFIER_CLASSES)
FRAMEWORK = {
    GAME_ACTIVITY,
    SURFACE,
    "Landroidx/appcompat/app/AppCompatActivity;",
} | VERIFIER


class NativePackagingTest(unittest.TestCase):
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
                    header = bytearray(64)
                    header[:4] = b"\x7fELF"
                    elf_class, machine = (
                        (1, 40)
                        if "/armeabi-v7a/" in name
                        else (2, 62)
                        if "/x86_64/" in name
                        else (2, 183)
                    )
                    header[4:7] = bytes([elf_class, 1, 1])
                    header[16:18] = (3).to_bytes(2, "little")
                    header[18:20] = machine.to_bytes(2, "little")
                    archive.writestr(name, header)
        return path

    def test_exact_requested_abis_are_required(self):
        path = self.archive(
            [
                "AndroidManifest.xml",
                "lib/arm64-v8a/libehviewer.so",
                "lib/x86_64/libehviewer.so",
            ]
        )
        build_native.verify_payload(path, ["arm64-v8a", "x86_64"])
        for abis in (["arm64-v8a"], ["armeabi-v7a"]):
            with (
                self.subTest(abis=abis),
                self.assertRaisesRegex(ValueError, "requested ABIs"),
            ):
                build_native.verify_payload(path, abis)

    def test_framework_dex_required_but_hidden_dex_and_duplicate_members_rejected(self):
        library = "lib/arm64-v8a/libehviewer.so"
        for members, include_dex, error in [
            ([library], False, "regular framework DEX"),
            ([library, "assets/hidden.dex"], True, "regular framework DEX"),
            ([library, "../escape.dex"], True, "regular framework DEX"),
            ([library, library], True, "duplicate ZIP"),
        ]:
            with (
                self.subTest(members=members),
                self.assertRaisesRegex(ValueError, error),
            ):
                build_native.verify_payload(
                    self.archive(members, include_dex), ["arm64-v8a"]
                )

    def test_invalid_dex_header_and_non_elf_library_are_rejected(self):
        for dex, elf, error in [
            (b"not-dex", b"\x7fELF" + bytes(60), "DEX header"),
            (b"dex\n035\x00" + bytes(104), b"not-native", "non-ELF"),
        ]:
            path = self.root / "bad.apk"
            with zipfile.ZipFile(path, "w") as archive:
                archive.writestr("classes.dex", dex)
                archive.writestr("lib/arm64-v8a/libehviewer.so", elf)
            with self.subTest(error=error), self.assertRaisesRegex(ValueError, error):
                build_native.verify_payload(path, ["arm64-v8a"])

    def test_invalid_abi_lists_and_mislabeled_elf_are_rejected(self):
        path = self.archive(["lib/arm64-v8a/libehviewer.so"])
        for abis in ([], ["unknown"], ["arm64-v8a", "arm64-v8a"]):
            with (
                self.subTest(abis=abis),
                self.assertRaisesRegex(ValueError, "requested ABIs"),
            ):
                build_native.verify_payload(path, abis)
        with zipfile.ZipFile(path) as archive:
            header = archive.read("lib/arm64-v8a/libehviewer.so")
            dex = archive.read("classes.dex")
        with zipfile.ZipFile(path, "w") as archive:
            archive.writestr("lib/x86_64/libehviewer.so", header)
            archive.writestr("classes.dex", dex)
        with self.assertRaisesRegex(ValueError, "ELF header"):
            build_native.verify_payload(path, ["x86_64"])

    def test_multidex_double_digit_names_are_valid_but_number_one_and_zero_are_not(
        self,
    ):
        library = "lib/arm64-v8a/libehviewer.so"
        valid = self.archive([library, "classes2.dex", "classes10.dex"])
        build_native.verify_payload(valid, ["arm64-v8a"])
        for name in (
            "classes0.dex",
            "classes1.dex",
            "classes01.dex",
            "classes2.dex/hidden.dex",
        ):
            with (
                self.subTest(name=name),
                self.assertRaisesRegex(ValueError, "regular framework DEX"),
            ):
                build_native.verify_payload(
                    self.archive([library, name]), ["arm64-v8a"]
                )

    def test_debug_metadata_accepts_sdk_tool_spelling_and_rejects_identity_permission_drift(
        self,
    ):
        granted = "".join(
            f"uses-permission: name='{permission}'\n"
            for permission in sorted(
                build_native.NETWORK_PERMISSIONS
                | build_native.DOWNLOAD_PERMISSIONS
                | build_native.BIOMETRIC_PERMISSIONS
                | {build_native.INSTALL_PERMISSION}
            )
        )
        metadata = (
            f"package: name='{build_native.APPLICATION_ID}' versionCode='2'\n"
            "minSdkVersion:'23'\n"
            "targetSdkVersion:'37'\n"
            f"launchable-activity: name='{build_native.APPLICATION_ID}.BootstrapActivity' label=''\n"
            f"uses-permission: name='{build_native.APPLICATION_ID}.DYNAMIC_RECEIVER_NOT_EXPORTED_PERMISSION'\n"
            + granted
        )
        build_native.verify_apk_metadata(metadata)
        build_native.verify_apk_metadata(
            metadata.replace("minSdkVersion:", "sdkVersion:")
        )
        for changed in (
            metadata.replace(build_native.APPLICATION_ID, "wrong.application"),
            metadata.replace("minSdkVersion:'23'", "minSdkVersion:'26'"),
            metadata.replace("targetSdkVersion:'37'", "targetSdkVersion:'34'"),
            metadata.replace("BootstrapActivity", "NativeActivity"),
            metadata + "sdkVersion:'23'\n",
        ):
            with (
                self.subTest(metadata=changed),
                self.assertRaisesRegex(ValueError, "contract drifted"),
            ):
                build_native.verify_apk_metadata(changed)
        build_native.verify_apk_metadata(
            metadata
            + "".join(
                f"uses-permission: name='{permission}'\n"
                for permission in sorted(build_native.JOB_PERMISSIONS)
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
                build_native.verify_apk_metadata(
                    metadata + f"uses-permission: name='{permission}'\n"
                )
        for permission in sorted(build_native.DOWNLOAD_PERMISSIONS):
            with (
                self.subTest(missing=permission),
                self.assertRaisesRegex(ValueError, "lacks a permission"),
            ):
                build_native.verify_apk_metadata(
                    metadata.replace(f"uses-permission: name='{permission}'\n", "")
                )
        with self.assertRaisesRegex(ValueError, "permission to install"):
            build_native.verify_apk_metadata(
                metadata.replace(
                    f"uses-permission: name='{build_native.INSTALL_PERMISSION}'\n", ""
                )
            )
        with self.assertRaisesRegex(ValueError, "biometric prompt"):
            build_native.verify_apk_metadata(
                metadata.replace(
                    f"uses-permission: name='{build_native.BIOMETRIC_PERMISSION}'\n", ""
                )
            )

    def test_manifest_dump_requires_both_data_sync_services_and_an_unexported_download_service(
        self,
    ):
        service = (
            "          E: service (line=52)\n"
            "            A: http://schemas.android.com/apk/res/android:label(0x01010001)=@0x7f0d0024\n"
            f'            A: http://schemas.android.com/apk/res/android:name(0x01010003)="{build_native.DOWNLOAD_SERVICE}" (Raw: "{build_native.DOWNLOAD_SERVICE}")\n'
            "            A: http://schemas.android.com/apk/res/android:exported(0x01010010)=false\n"
            "            A: http://schemas.android.com/apk/res/android:foregroundServiceType(0x01010599)=0x00000001\n"
        )
        work = (
            "          E: service (line=56)\n"
            f'            A: http://schemas.android.com/apk/res/android:name(0x01010003)="{build_native.WORK_SERVICE}" (Raw: "{build_native.WORK_SERVICE}")\n'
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
        build_native.verify_apk_manifest(tree)
        for changed, error in (
            (tree.replace(build_native.DOWNLOAD_SERVICE, "x.Other"), "once"),
            (tree + service, "once"),
            (tree.replace(build_native.WORK_SERVICE, "x.Other"), "once"),
            (tree + work, "once"),
            (tree.replace(work, work.replace("0x00000001", "0x00000008")), "data-sync"),
            (tree.replace(service, service.replace("0x00000001", "0x00000008")), "data-sync"),
            (tree.replace("exported(0x01010010)=false", "exported(0x01010010)=true"), "exported"),
            (tree.replace("            A: http://schemas.android.com/apk/res/android:foregroundServiceType(0x01010599)=0x00000001\n", ""), "data-sync"),
        ):
            with self.subTest(error=error), self.assertRaisesRegex(ValueError, error):
                build_native.verify_apk_manifest(changed)

    def test_entry_points_match_the_compiled_manifest_and_reject_drift(self):
        manifest = (FIXTURES / "apk_manifest.xmltree").read_text(encoding="utf-8")
        build_native.verify_entry_points(manifest)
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
            (manifest.replace("largeHeap(0x0101035a)=@0x7f040005", "largeHeap(0x0101035a)=true"), "largeHeap"),
            (manifest.replace("localeConfig(0x0101065b)=@0x7f110000", "localeConfig(0x0101065b)=\"x\""), "localeConfig"),
            (manifest.replace("launchMode(0x0101001d)=2", "launchMode(0x0101001d)=0", 1), "launch attributes"),
            (manifest.replace("windowSoftInputMode(0x0101022b)=0x00000013", "windowSoftInputMode(0x0101022b)=0x00000010"), "launch attributes"),
            (manifest.replace("configChanges(0x0101001f)=0x00001fa0", "configChanges(0x0101001f)=0x00000080"), "launch attributes"),
            (manifest.replace("banner(0x010103f2)=@0x7f0c0002", "banner(0x010103f2)=\"x\""), "banner"),
            (manifest.replace("android.app.shortcuts", "x.shortcuts"), "shortcuts resource"),
            (manifest.replace("android.intent.category.LEANBACK_LAUNCHER", "x.Other"), "intent filters"),
            (manifest.replace('"application/x-cb7"', '"application/x-cb8"'), "intent filters"),
            (manifest.replace('"image/*"', '"image/png"'), "intent filters"),
            (manifest.replace("autoVerify(0x010104ee)=true", "autoVerify(0x010104ee)=false"), "intent filters"),
            (manifest.replace('"exhentai.org"', '"example.org"'), "intent filters"),
            (manifest.replace("label(0x01010001)=@0x7f0e002d", "label(0x01010001)=\"x\""), "intent filters"),
            (manifest.replace("excludeFromRecents(0x01010017)=true", "excludeFromRecents(0x01010017)=false"), "shortcuts activity"),
            (manifest.replace('taskAffinity(0x01010012)=""', 'taskAffinity(0x01010012)="x"'), "shortcuts activity"),
            (manifest.replace(build_native.SHORTCUTS_ACTIVITY, "x.Other"), "shortcuts activity"),
            (manifest.replace('value(0x01010024)=true', 'value(0x01010024)=false'), "language store"),
            (manifest.replace("autoStoreLocales", "x"), "autoStoreLocales"),
            (manifest.replace("enabled(0x0101000e)=false", "enabled(0x0101000e)=true", 1), "language store"),
        ):
            with self.subTest(error=error, change=changed != manifest):
                self.assertNotEqual(changed, manifest)
                with self.assertRaisesRegex(ValueError, error):
                    build_native.verify_entry_points(changed)
        self.assertEqual(
            build_native.manifest_nodes(manifest)["children"][0]["attributes"]["package"],
            build_native.APPLICATION_ID,
        )
        self.assertTrue(prefix.endswith(":"))
        with self.assertRaisesRegex(ValueError, "the manifest"):
            build_native.verify_entry_points("")
        no_application = manifest.replace("E: application (line=39)", "E: other (line=39)")
        with self.assertRaisesRegex(ValueError, "the application"):
            build_native.verify_entry_points(no_application)

    def test_shortcuts_start_the_shortcuts_activity(self):
        shortcuts = (FIXTURES / "apk_shortcuts.xmltree").read_text(encoding="utf-8")
        build_native.verify_shortcuts(shortcuts)
        for changed, error in (
            (shortcuts.replace(build_native.SHORTCUTS_ACTIVITY, "x.Other"), "start the shortcuts"),
            (shortcuts.replace(f'"{build_native.APPLICATION_ID}" (Raw', '"x" (Raw'), "start the shortcuts"),
            (shortcuts.replace('shortcutId(0x01010528)="stop_all"', 'shortcutId(0x01010528)="x"'), "start the shortcuts"),
            (shortcuts.replace("icon(0x01010002)=@0x7f070062", "icon(0x01010002)=\"x\""), "start the shortcuts"),
            (shortcuts.replace('"stop_all"', '"pause_all"'), "start_all and stop_all"),
            (shortcuts.split("      E: shortcut (line=40)")[0], "start_all and stop_all"),
            ("", "the shortcuts"),
        ):
            with self.subTest(error=error), self.assertRaisesRegex(ValueError, error):
                build_native.verify_shortcuts(changed)

    def test_locale_config_lists_english_and_the_translated_languages(self):
        locales = (FIXTURES / "apk_locale_config.xmltree").read_text(encoding="utf-8")
        build_native.verify_locale_config(locales)
        for changed in (locales.replace('"de"', '"it"'), locales.replace('"tr"', '"en-US"')):
            with self.assertRaisesRegex(ValueError, "locale list"):
                build_native.verify_locale_config(changed)

    def test_metadata_accepts_the_implied_read_permission_up_to_api_28_only(self):
        granted = "".join(
            f"uses-permission: name='{permission}'\n"
            for permission in sorted(
                build_native.NETWORK_PERMISSIONS
                | build_native.DOWNLOAD_PERMISSIONS
                | build_native.BIOMETRIC_PERMISSIONS
                | {build_native.INSTALL_PERMISSION}
            )
        )
        metadata = (
            f"package: name='{build_native.APPLICATION_ID}' versionCode='2'\n"
            "minSdkVersion:'23'\n"
            "targetSdkVersion:'37'\n"
            f"launchable-activity: name='{build_native.APPLICATION_ID}.BootstrapActivity' label=''\n"
            + granted
        )
        storage = (
            "uses-permission: name='android.permission.WRITE_EXTERNAL_STORAGE' maxSdkVersion='28'\n"
            "uses-permission: name='android.permission.READ_EXTERNAL_STORAGE' maxSdkVersion='28'\n"
        )
        build_native.verify_apk_metadata(metadata + storage)
        with self.assertRaisesRegex(ValueError, "API 28"):
            build_native.verify_apk_metadata(
                metadata
                + "uses-permission: name='android.permission.WRITE_EXTERNAL_STORAGE'\n"
            )
        with self.assertRaisesRegex(ValueError, "network, download, install, biometric and job boundary"):
            build_native.verify_apk_metadata(
                metadata
                + storage.replace(
                    "READ_EXTERNAL_STORAGE' maxSdkVersion='28'",
                    "READ_EXTERNAL_STORAGE' maxSdkVersion='30'",
                )
            )

    def test_game_activity_exports_required_and_old_entries_rejected(self):
        symbols = {
            "android_main",
            "GameActivity_onCreate",
            build_native.GAME_ACTIVITY_JNI,
            build_native.DAILY_WORKER_JNI,
        }
        build_native.verify_exports(symbols)
        for change, error in [
            (symbols - {"GameActivity_onCreate"}, "GameActivity entry"),
            (symbols | {"ANativeActivity_onCreate"}, "NativeActivity entry"),
            (symbols - {build_native.DAILY_WORKER_JNI}, "worker native method"),
        ]:
            with self.subTest(error=error), self.assertRaisesRegex(ValueError, error):
                build_native.verify_exports(change)

    def test_only_platform_loader_and_generated_resources_allowed_in_app_dex(self):
        descriptors = {LOADER, SERVICE, WORKER, GAME_ACTIVITY, SURFACE} | VERIFIER
        build_native.verify_class_descriptors(
            descriptors | {"Landroidx/appcompat/app/AppCompatActivity;"}, FRAMEWORK
        )
        build_native.verify_class_descriptors(
            descriptors | {"Lmoe/tarsin/ehviewer/rust/prototype/CookieCompletion;"},
            FRAMEWORK,
        )
        build_native.verify_class_descriptors(
            descriptors | {"Lmoe/tarsin/ehviewer/rust/prototype/R$string;"},
            FRAMEWORK,
        )
        build_native.verify_class_descriptors(
            descriptors | {"Lmoe/tarsin/ehviewer/rust/prototype/ImageTarget;"}, FRAMEWORK
        )
        for callback in ("EffectResult", "AuthenticationResult"):
            build_native.verify_class_descriptors(
                descriptors | {f"Lmoe/tarsin/ehviewer/rust/prototype/{callback};"},
                FRAMEWORK,
            )
        build_native.verify_class_descriptors(
            descriptors
            | {
                "Lmoe/tarsin/ehviewer/rust/prototype/WebPageClient;",
                "Lmoe/tarsin/ehviewer/rust/prototype/WebPageProgress;",
            },
            FRAMEWORK,
        )
        build_native.verify_class_descriptors(
            descriptors | {"Lmoe/tarsin/ehviewer/rust/prototype/R$style;"}, FRAMEWORK
        )
        for changed, error in [
            (descriptors - {SURFACE}, "missing GameActivity"),
            (descriptors - {next(iter(VERIFIER))}, "missing the TLS verifier"),
            (descriptors - VERIFIER, "missing the TLS verifier"),
            (
                descriptors | {"Lmoe/tarsin/ehviewer/rust/prototype/LoginLogic;"},
                "application logic",
            ),
        ]:
            with self.subTest(error=error), self.assertRaisesRegex(ValueError, error):
                build_native.verify_class_descriptors(changed, FRAMEWORK)

    def test_unknown_namespaces_and_unowned_synthetics_are_rejected(self):
        required = {LOADER, SERVICE, WORKER, GAME_ACTIVITY, SURFACE} | VERIFIER
        synthetic = GAME_ACTIVITY.removesuffix(";") + "$$ExternalSyntheticLambda0;"
        build_native.verify_class_descriptors(required | {synthetic}, FRAMEWORK)
        companion = GAME_ACTIVITY.removesuffix(";") + "$-CC;"
        build_native.verify_class_descriptors(required | {companion}, FRAMEWORK)
        build_native.verify_class_descriptors(
            required | build_native.D8_SUPPORT_CLASSES, FRAMEWORK
        )
        for unknown in (
            "Lcom/acme/LoginLogic;",
            "Lcom/acme/LoginLogic$$ExternalSyntheticLambda0;",
            "Landroidx/appcompat/app/UnexpectedLoginLogic;",
            "Lcom/android/tools/r8/UnexpectedLoginLogic;",
        ):
            with (
                self.subTest(unknown=unknown),
                self.assertRaisesRegex(ValueError, "no framework artifact origin"),
            ):
                build_native.verify_class_descriptors(required | {unknown}, FRAMEWORK)

    def test_verifier_component_is_bound_to_cargo_lock_and_its_reviewed_hash(self):
        artifact = build_native.verify_verifier_component()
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
        directory = self.root / "android/maven/org/rustls/rustls-platform-verifier"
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
                    build_native.verify_verifier_component(self.root)
        (self.root / "Cargo.lock").write_text("", encoding="utf-8")
        with self.assertRaisesRegex(ValueError, "missing from Cargo.lock"):
            build_native.verify_verifier_component(self.root)
        (self.root / "Cargo.lock").write_text(lock.format("1.x"), encoding="utf-8")
        with self.assertRaisesRegex(ValueError, "Unsupported"):
            build_native.verify_verifier_component(self.root)

    def test_gradle_resolves_the_verifier_only_from_the_pinned_repository(self):
        settings = (build_native.ROOT / "android/settings.gradle.kts").read_text(
            encoding="utf-8"
        )
        self.assertIn('includeGroup("org.rustls")', settings)
        self.assertIn("exclusiveContent", settings)
        gradle = (build_native.ROOT / "android/build.gradle.kts").read_text(
            encoding="utf-8"
        )
        self.assertIn("org.rustls:rustls-platform-verifier:$verifierVersion", gradle)
        self.assertIn("rustls-platform-verifier-android", gradle)

    def test_framework_inventory_binds_checksums_classes_and_generated_resources(self):
        jar = io.BytesIO()
        with zipfile.ZipFile(jar, "w") as archive:
            archive.writestr(
                "com/google/androidgamesdk/GameActivity.class", b"fixture-only"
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
            build_native.framework_class_descriptors(origins),
            {
                GAME_ACTIVITY,
                "Landroidx/fixture/R;",
                "Landroidx/fixture/R$style;",
            },
        )
        origins.write_text(f"androidx.fixture:framework:1.0\t{artifact}\t{'0' * 64}\n")
        with self.assertRaisesRegex(ValueError, "changed after Gradle"):
            build_native.framework_class_descriptors(origins)
        origins.write_text(f"com.acme:application:1.0\t{artifact}\t{digest}\n")
        with self.assertRaisesRegex(ValueError, "Unreviewed framework"):
            build_native.framework_class_descriptors(origins)

    def test_android_features_reject_noop_adapter_and_native_activity(self):
        required = {
            "eframe": ["accesskit", "android-game-activity"],
            "winit": ["android-game-activity"],
            "accesskit_winit": ["accesskit_android"],
            "accesskit_android": ["embedded-dex"],
            "android-activity": ["game-activity"],
        }
        metadata = {
            "packages": [{"id": name, "name": name} for name in required],
            "resolve": {
                "nodes": [
                    {"id": name, "features": features}
                    for name, features in required.items()
                ]
            },
        }
        build_native.verify_android_features(metadata)
        metadata["resolve"]["nodes"][2]["features"] = []
        with self.assertRaisesRegex(ValueError, "accesskit_winit"):
            build_native.verify_android_features(metadata)
        metadata["resolve"]["nodes"][2]["features"] = ["accesskit_android"]
        metadata["resolve"]["nodes"][0]["features"].append("android-native-activity")
        with self.assertRaisesRegex(ValueError, "NativeActivity feature"):
            build_native.verify_android_features(metadata)

    def test_android_adapter_and_nonincremental_cargo_hook_remain_explicit(self):
        cargo = tomllib.loads(
            (build_native.ROOT / "apps/ehviewer/Cargo.toml").read_text(
                encoding="utf-8"
            )
        )
        android = cargo["target"]['cfg(target_os = "android")']["dependencies"]
        self.assertIn("accesskit_android", android["accesskit_winit"]["features"])
        self.assertIn("android-game-activity", android["eframe"]["features"])
        self.assertIn("accesskit", cargo["dependencies"]["eframe"]["features"])
        gradle = (build_native.ROOT / "android/build.gradle.kts").read_text(
            encoding="utf-8"
        )
        self.assertIn('repositoryRoot.resolve("Cargo.toml")', gradle)
        self.assertIn("outputs.upToDateWhen { false }", gradle)

    def test_sdk_dexdump_reads_actual_definitions_and_blocks_member_traversal(self):
        path = self.archive(["lib/arm64-v8a/libehviewer.so"])
        output = "\n".join(
            f"  Class descriptor  : '{descriptor}'"
            for descriptor in (
                LOADER,
                SERVICE,
                WORKER,
                GAME_ACTIVITY,
                SURFACE,
                *sorted(VERIFIER),
            )
        )
        # Real dexdump includes modified UTF-8 literals unrelated to class names.
        raw_output = (
            output.encode("utf-8") + b"\nString literal: " + bytes.fromhex("ed a0 bd")
        )
        with patch("subprocess.check_output", return_value=raw_output) as dump:
            build_native.verify_android_classes(path, self.root, FRAMEWORK)
            self.assertEqual(dump.call_args.args[0][0], str(self.root / "dexdump"))
        malicious = self.archive(["../escape.dex"])
        with (
            self.assertRaisesRegex(ValueError, "Unexpected DEX"),
            patch("subprocess.check_output") as dump,
        ):
            build_native.verify_android_classes(malicious, self.root, FRAMEWORK)
        dump.assert_not_called()

    def test_ndk_environment_preserves_host_compiler_and_supports_armv7(self):
        tools = self.root / "toolchains/llvm/prebuilt/linux-x86_64/bin"
        tools.mkdir(parents=True)
        for name in [
            "armv7a-linux-androideabi23-clang",
            "armv7a-linux-androideabi23-clang++",
            "llvm-ar",
        ]:
            (tools / name).touch()
        with patch.dict(os.environ, {"CC": "host-compiler"}, clear=True):
            environment = build_native.native_environment(self.root, "armeabi-v7a")
        self.assertEqual(environment["CC"], "host-compiler")
        self.assertEqual(
            environment["CARGO_TARGET_ARMV7_LINUX_ANDROIDEABI_LINKER"],
            str(tools / "armv7a-linux-androideabi23-clang"),
        )
        self.assertNotIn("CARGO_TARGET_X86_64_UNKNOWN_LINUX_GNU_LINKER", environment)
        with self.assertRaisesRegex(ValueError, "Missing NDK tool"):
            build_native.native_environment(self.root, "arm64-v8a")

    def test_sdk_precedence_and_missing_sdk_are_explicit(self):
        with patch.dict(
            os.environ, {"ANDROID_HOME": str(self.root / "env")}, clear=True
        ):
            self.assertEqual(build_native.sdk_location(self.root), self.root)
            self.assertEqual(build_native.sdk_location(None), self.root / "env")
        with (
            patch.dict(os.environ, {}, clear=True),
            patch.object(build_native, "ROOT", self.root),
        ):
            with self.assertRaisesRegex(ValueError, "Android SDK not found"):
                build_native.sdk_location(None)
            (self.root / "local.properties").write_text(
                f"sdk.dir={self.root / 'local sdk'}\n", encoding="utf-8"
            )
            self.assertEqual(build_native.sdk_location(None), self.root / "local sdk")

    def test_manifest_is_isolated_declares_the_network_and_download_service_and_retains_api_23(self):
        # Trusted tracked fixture, never user-supplied XML.
        manifest = ET.parse(build_native.ROOT / "android/src/main/AndroidManifest.xml").getroot()  # noqa: S314
        self.assertEqual(manifest.findall("uses-sdk"), [])
        # AGP 9+ SDK contracts live in Gradle, then are checked in compiled APK metadata.
        gradle = (build_native.ROOT / "android/build.gradle.kts").read_text(
            encoding="utf-8"
        )
        self.assertIn(f"minSdk = {build_native.MIN_SDK}", gradle)
        self.assertIn(f"targetSdk = {build_native.TARGET_SDK}", gradle)
        self.assertIn(f'applicationId = "{build_native.APPLICATION_ID}"', gradle)
        self.assertEqual(
            sorted(
                permission.get(ANDROID + "name")
                for permission in manifest.findall("uses-permission")
            ),
            sorted(
                build_native.NETWORK_PERMISSIONS
                | build_native.DOWNLOAD_PERMISSIONS
                | {build_native.STORAGE_PERMISSION, build_native.INSTALL_PERMISSION}
            ),
        )
        [application] = manifest.findall("application")
        services = {
            service.get(ANDROID + "name"): service
            for service in application.findall("service")
        }
        service = services[".DownloadService"]
        work = services[build_native.WORK_SERVICE]
        self.assertEqual(service.get(ANDROID + "name"), ".DownloadService")
        self.assertEqual(service.get(ANDROID + "exported"), "false")
        self.assertEqual(service.get(ANDROID + "foregroundServiceType"), "dataSync")
        self.assertEqual(work.get(ANDROID + "name"), build_native.WORK_SERVICE)
        self.assertEqual(work.get(ANDROID + "foregroundServiceType"), "dataSync")
        self.assertEqual(
            work.get("{http://schemas.android.com/tools}node"),
            "merge",
        )
        self.assertIn(f'work-runtime:{build_native.WORK_VERSION}"', gradle)
        [provider] = application.findall("provider")
        self.assertEqual(provider.get(ANDROID + "name"), build_native.FILE_PROVIDER)
        self.assertEqual(
            provider.get(ANDROID + "authorities"), "${applicationId}.fileprovider"
        )
        self.assertEqual(provider.get(ANDROID + "exported"), "false")
        self.assertEqual(provider.get(ANDROID + "grantUriPermissions"), "true")
        [paths] = provider.findall("meta-data")
        self.assertEqual(paths.get(ANDROID + "name"), build_native.FILE_PROVIDER_PATHS)
        self.assertEqual(paths.get(ANDROID + "resource"), "@xml/filepaths")
        self.assertNotEqual(application.get(ANDROID + "hasCode"), "false")
        self.assertEqual(application.get(ANDROID + "allowBackup"), "true")
        activities = {
            activity.get(ANDROID + "name"): activity
            for activity in application.findall("activity")
        }
        self.assertEqual(set(activities), {".BootstrapActivity", ".ShortcutsActivity"})
        for activity in activities.values():
            self.assertEqual(activity.get(ANDROID + "launchMode"), "singleTask")
        [library] = [
            metadata
            for metadata in activities[".BootstrapActivity"].findall("meta-data")
            if metadata.get(ANDROID + "name") == "android.app.lib_name"
        ]
        self.assertEqual(library.get(ANDROID + "value"), "ehviewer")


if __name__ == "__main__":
    unittest.main()
