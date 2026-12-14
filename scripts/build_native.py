#!/usr/bin/env python3
"""Build an isolated debug Rust UI APK with GameActivity and AccessKit.

Only a platform loading bridge and Android framework dependencies run on the JVM.
This never installs an APK, opens production data, uses production signing keys,
or builds anything outside this repository. Gradle owns framework DEX/resources;
Cargo owns the sole native application library and its patched activity glue.
"""

import argparse
import hashlib
import io
import json
import os
import re
import shutil
import subprocess
import sys
import tempfile
import xml.etree.ElementTree as ET
import zipfile
from pathlib import Path

ROOT = Path(__file__).resolve().parents[1]
MIN_SDK = 23
TARGET_SDK = 37
NDK_VERSION = "29.0.14206865"
BUILD_TOOLS_VERSION = "37.0.0"
APPLICATION_ID = "moe.tarsin.ehviewer.rust.prototype"
# rustls-platform-verifier's Android component, an offline Maven artifact in this
# repository. Its version is the rustls-platform-verifier-android version in
# Cargo.lock; its hash is reviewed with every version change.
VERIFIER_AAR_SHA256 = "aa021794230fbc2f0be355999e2cf67398dd563de066a2e17001ffbd0b69101b"
VERIFIER_CLASSES = {
    "Lorg/rustls/platformverifier/CertificateVerifier;",
    "Lorg/rustls/platformverifier/StatusCode;",
    "Lorg/rustls/platformverifier/VerificationResult;",
}
# The permissions of the manifest: the network, the download service's
# foreground service, wake lock and notifications, storage up to API 28, the
# install of the downloaded update package, and the job scheduler's network
# state and boot receiver.
NETWORK_PERMISSIONS = {
    "android.permission.ACCESS_NETWORK_STATE",
    "android.permission.INTERNET",
}
INSTALL_PERMISSION = "android.permission.REQUEST_INSTALL_PACKAGES"
# The biometric prompt's permissions, merged from androidx.biometric.
BIOMETRIC_PERMISSION = "android.permission.USE_BIOMETRIC"
BIOMETRIC_PERMISSIONS = {BIOMETRIC_PERMISSION, "android.permission.USE_FINGERPRINT"}
STORAGE_PERMISSION = "android.permission.WRITE_EXTERNAL_STORAGE"
STORAGE_READ_PERMISSION = "android.permission.READ_EXTERNAL_STORAGE"
STORAGE_MAX_SDK = "28"
JOB_PERMISSIONS = {
    "android.permission.ACCESS_NETWORK_STATE",
    "android.permission.RECEIVE_BOOT_COMPLETED",
}
DOWNLOAD_PERMISSIONS = {
    "android.permission.FOREGROUND_SERVICE",
    "android.permission.FOREGROUND_SERVICE_DATA_SYNC",
    "android.permission.POST_NOTIFICATIONS",
    "android.permission.WAKE_LOCK",
}
# The version of androidx.work in the packaging project.
WORK_VERSION = "2.11.2"
DOWNLOAD_SERVICE = APPLICATION_ID + ".DownloadService"
# The job scheduler's foreground service, merged from androidx.work with the
# data-sync type.
WORK_SERVICE = "androidx.work.impl.foreground.SystemForegroundService"
# ServiceInfo.FOREGROUND_SERVICE_TYPE_DATA_SYNC as aapt2 prints the compiled attribute.
DOWNLOAD_SERVICE_TYPE = "0x00000001"
GAME_ACTIVITY_JNI = "Java_com_google_androidgamesdk_GameActivity_initializeNativeCode"
# The native method of the daily check worker, exported with its signature.
DAILY_WORKER_JNI = (
    "Java_moe_tarsin_ehviewer_rust_prototype_DailyCheckWorker_run__Landroid_content_Context_2"
)
# Exact compiler support templates observed with pinned AGP 9.2.1 / Java 17.
# SDK stubs/synthetic companions are separately bound to their input owners.
D8_SUPPORT_CLASSES = {
    "Lcom/android/tools/r8/DesugarMethodHandlesLookup;",
    "Lcom/android/tools/r8/DesugarVarHandle;",
    "Lcom/android/tools/r8/DesugarVarHandle$0;",
    "Lcom/android/tools/r8/RecordTag;",
    "Lcom/android/tools/r8/annotations/LambdaMethod;",
}
ABIS = {
    "arm64-v8a": ("aarch64-linux-android", "aarch64-linux-android"),
    "x86_64": ("x86_64-linux-android", "x86_64-linux-android"),
    "armeabi-v7a": ("armv7-linux-androideabi", "armv7a-linux-androideabi"),
}


def validate_abis(abis: list[str]) -> None:
    """Reject empty, duplicate and unsupported ABI requests before any effects."""
    if not abis or len(set(abis)) != len(abis) or any(abi not in ABIS for abi in abis):
        raise ValueError("Expected distinct, supported requested ABIs")


def verify_verifier_component(root: Path = ROOT) -> Path:
    """Bind the packaged verifier component to Cargo.lock and the reviewed hash."""
    lines = (root / "Cargo.lock").read_text(encoding="utf-8").splitlines()
    try:
        index = lines.index('name = "rustls-platform-verifier-android"')
        version = next(
            line.split('"')[1] for line in lines[index + 1 :] if line.startswith("version = ")
        )
    except (ValueError, StopIteration):
        raise ValueError("rustls-platform-verifier-android is missing from Cargo.lock") from None
    if not re.fullmatch(r"[0-9]+\.[0-9]+\.[0-9]+", version):
        raise ValueError("Unsupported rustls-platform-verifier-android version")
    artifact = (
        root
        / "android/maven/org/rustls/rustls-platform-verifier"
        / version
        / f"rustls-platform-verifier-{version}.aar"
    )
    if not artifact.is_file():
        raise ValueError(f"Missing verifier component for Cargo.lock version {version}")
    if hashlib.sha256(artifact.read_bytes()).hexdigest() != VERIFIER_AAR_SHA256:
        raise ValueError("Verifier component differs from its reviewed hash")
    return artifact


def sdk_location(explicit: Path | None) -> Path:
    """Resolve an explicit SDK, standard SDK environment, or local.properties."""
    if explicit is not None:
        return explicit.expanduser().resolve()
    for name in ("ANDROID_HOME", "ANDROID_SDK_ROOT"):
        if value := os.environ.get(name):
            return Path(value).expanduser().resolve()
    properties = ROOT / "local.properties"
    if properties.is_file():
        for line in properties.read_text(encoding="utf-8").splitlines():
            key, separator, value = line.partition("=")
            if separator and key.strip() == "sdk.dir" and value.strip():
                return Path(value.strip()).expanduser().resolve()
    raise ValueError("Android SDK not found; pass --sdk or set ANDROID_HOME")


def native_environment(ndk: Path, abi: str) -> dict[str, str]:
    """Use target-specific Clang without changing host build-script compilers."""
    target, compiler = ABIS[abi]
    tools = ndk / "toolchains/llvm/prebuilt/linux-x86_64/bin"
    clang = tools / f"{compiler}{MIN_SDK}-clang"
    clangxx = tools / f"{compiler}{MIN_SDK}-clang++"
    ar = tools / "llvm-ar"
    for tool in (clang, clangxx, ar):
        if not tool.is_file():
            raise ValueError(f"Missing NDK tool: {tool}")
    environment = os.environ.copy()
    target_key = target.replace("-", "_")
    environment[f"CARGO_TARGET_{target_key.upper()}_LINKER"] = str(clang)
    environment[f"CC_{target_key}"] = str(clang)
    environment[f"CXX_{target_key}"] = str(clangxx)
    environment[f"AR_{target_key}"] = str(ar)
    environment["ANDROID_NDK_HOME"] = str(ndk)
    environment["ANDROID_NDK_ROOT"] = str(ndk)
    environment["CARGO_TARGET_DIR"] = str(ROOT / "target")
    return environment


def verify_android_features(metadata: dict) -> None:
    """Reject a buildable no-op accessibility backend and conflicting Activity features."""
    packages = {package["id"]: package["name"] for package in metadata["packages"]}
    nodes = metadata.get("resolve", {}).get("nodes", [])
    required = {
        "eframe": {"accesskit", "android-game-activity"},
        "winit": {"android-game-activity"},
        "accesskit_winit": {"accesskit_android"},
        "accesskit_android": {"embedded-dex"},
        "android-activity": {"game-activity"},
    }
    for name, features in required.items():
        matches = [
            set(node["features"]) for node in nodes if packages.get(node["id"]) == name
        ]
        if len(matches) != 1 or not features <= matches[0]:
            raise ValueError(
                f"Android feature contract missing for {name}: {sorted(features)}"
            )
        if matches[0] & {"android-native-activity", "native-activity"}:
            raise ValueError("NativeActivity feature is enabled")


def verify_exports(symbols: set[str]) -> None:
    """Require the GameActivity entry points and no NativeActivity entry."""
    if not {"GameActivity_onCreate", "android_main", GAME_ACTIVITY_JNI} <= symbols:
        raise ValueError("GameActivity entry symbols are missing")
    if "ANativeActivity_onCreate" in symbols:
        raise ValueError("NativeActivity entry is present")
    if DAILY_WORKER_JNI not in symbols:
        raise ValueError("Daily check worker native method is not exported")


def verify_payload(apk: Path, abis: list[str]) -> None:
    """Check exact ELF ABIs and regular framework DEX; SDK dexdump validates classes."""
    validate_abis(abis)
    expected = {f"lib/{abi}/libehviewer.so" for abi in abis}
    with zipfile.ZipFile(apk) as archive:
        names = archive.namelist()
        if len(names) != len(set(names)):
            raise ValueError("APK contains duplicate ZIP members")
        dex_files = [name for name in names if name.endswith(".dex")]
        if "classes.dex" not in dex_files or any(
            not re.fullmatch(r"classes(?:[2-9]|[1-9][0-9]+)?\.dex", name)
            for name in dex_files
        ):
            raise ValueError("GameActivity requires regular framework DEX payloads")
        if not 1 <= len(dex_files) <= 128:
            raise ValueError("APK DEX count exceeds the inspection budget")
        for name in dex_files:
            if archive.getinfo(name).file_size > 32 * 1024 * 1024:
                raise ValueError("APK DEX exceeds the inspection budget")
            with archive.open(name) as dex:
                if not re.fullmatch(rb"dex\n0(?:35|37|38|39|40|41)\x00", dex.read(8)):
                    raise ValueError("APK DEX header is invalid")
        libraries = {name for name in names if name.endswith(".so")}
        if libraries != expected:
            raise ValueError("APK native payload does not match requested ABIs")
        elf_abis = {"arm64-v8a": (2, 183), "x86_64": (2, 62), "armeabi-v7a": (1, 40)}
        for abi in abis:
            with archive.open(f"lib/{abi}/libehviewer.so") as library:
                header = library.read(64)
            if len(header) < 20 or header[:4] != b"\x7fELF":
                raise ValueError("APK contains a non-ELF native payload")
            elf_class, machine = elf_abis[abi]
            if (
                len(header) < (64 if elf_class == 2 else 52)
                or header[4:7] != bytes([elf_class, 1, 1])
                or int.from_bytes(header[16:18], "little") != 3
                or int.from_bytes(header[18:20], "little") != machine
            ):
                raise ValueError("ELF header does not match the requested ABI")


def framework_class_descriptors(
    origins: Path, platform: Path | None = None
) -> set[str]:
    """Bind allowed classes to checksummed external Gradle artifacts, including generated R."""
    result = set()
    for row in origins.read_text(encoding="utf-8").splitlines():
        fields = row.split("\t")
        if len(fields) != 3:
            raise ValueError("Invalid framework artifact origin record")
        coordinate, filename, expected_hash = fields
        group = coordinate.split(":")[0]
        if not (
            group.startswith("androidx.")
            or group
            in {
                "org.jetbrains",
                "org.jetbrains.kotlin",
                "org.jetbrains.kotlinx",
                "org.jspecify",
                "com.google.guava",
                "org.rustls",
            }
        ):
            raise ValueError("Unreviewed framework artifact coordinate")
        path = Path(filename)
        if (
            path.suffix not in {".aar", ".jar"}
            or path.stat().st_size > 32 * 1024 * 1024
        ):
            raise ValueError("Unsupported or oversized framework artifact")
        payload = path.read_bytes()
        if hashlib.sha256(payload).hexdigest() != expected_hash:
            raise ValueError("Framework artifact changed after Gradle resolution")
        with zipfile.ZipFile(io.BytesIO(payload)) as archive:
            jars = (
                [payload]
                if path.suffix == ".jar"
                else [
                    archive.read(name)
                    for name in archive.namelist()
                    if name == "classes.jar"
                    or (name.startswith("libs/") and name.endswith(".jar"))
                ]
            )
            if path.suffix == ".aar" and "AndroidManifest.xml" in archive.namelist():
                manifest = archive.read("AndroidManifest.xml")
                if (
                    len(manifest) > 2 * 1024 * 1024
                    or b"<!DOCTYPE" in manifest
                    or b"<!ENTITY" in manifest
                ):
                    raise ValueError("Unsupported framework resource manifest")
                # Checksummed Gradle framework XML only; DTD/entities and size rejected above.
                namespace = ET.fromstring(manifest).get("package")  # noqa: S314
                if namespace:
                    stem = "L" + namespace.replace(".", "/") + "/R"
                    result.add(stem + ";")
                    if "R.txt" in archive.namelist():
                        for declaration in (
                            archive.read("R.txt").decode("utf-8").splitlines()
                        ):
                            parts = declaration.split()
                            if len(parts) >= 2 and re.fullmatch(r"[a-z_]+", parts[1]):
                                result.add(stem + "$" + parts[1] + ";")
        for jar in jars:
            with zipfile.ZipFile(io.BytesIO(jar)) as archive:
                result.update(
                    "L" + name.removesuffix(".class") + ";"
                    for name in archive.namelist()
                    if name.endswith(".class") and not name.startswith("META-INF/")
                )
    if platform is not None:
        # D8 may synthesize stubs for newer Android API classes to run on minSdk 23.
        # Bind these names to the actual compile-SDK boot classpath, not an android/* prefix.
        with zipfile.ZipFile(platform) as archive:
            result.update(
                "L" + name.removesuffix(".class") + ";"
                for name in archive.namelist()
                if name.endswith(".class") and not name.startswith("META-INF/")
            )
    if not result:
        raise ValueError("Framework class origin inventory is empty")
    return result


def verify_class_descriptors(descriptors: set[str], framework: set[str]) -> None:
    """Permit only generated resources and the thin loader in our app namespace."""
    namespace = "Lmoe/tarsin/ehviewer/rust/prototype/"
    required = {
        namespace + "BootstrapActivity;",
        namespace + "DownloadService;",
        namespace + "DailyCheckWorker;",
        "Lcom/google/androidgamesdk/GameActivity;",
        "Lcom/google/androidgamesdk/GameActivity$InputEnabledSurfaceView;",
    }
    if not required <= descriptors:
        raise ValueError("APK is missing GameActivity or its loading bridge")
    if not VERIFIER_CLASSES <= descriptors:
        raise ValueError("APK is missing the TLS verifier component")
    for descriptor in descriptors:
        if descriptor.startswith(namespace) and not (
            descriptor == namespace + "BootstrapActivity;"
            or descriptor == namespace + "AuthenticationResult;"
            or descriptor == namespace + "CookieCompletion;"
            or descriptor == namespace + "EffectResult;"
            or descriptor == namespace + "DownloadService;"
            or descriptor == namespace + "DailyCheckWorker;"
            or descriptor == namespace + "ImageTarget;"
            or descriptor == namespace + "ShortcutsActivity;"
            or descriptor == namespace + "WebPageClient;"
            or descriptor == namespace + "WebPageProgress;"
            or descriptor == namespace + "R;"
            or descriptor == namespace + "R$bool;"
            or descriptor == namespace + "R$drawable;"
            or descriptor == namespace + "R$mipmap;"
            or descriptor == namespace + "R$plurals;"
            or descriptor == namespace + "R$string;"
            or descriptor == namespace + "R$style;"
            or descriptor == namespace + "R$xml;"
        ):
            raise ValueError(
                "APK has application logic outside the Rust/loading boundary"
            )
        if descriptor.startswith(namespace):
            continue
        # Exact pinned-compiler templates, not an entire package-prefix grant.
        if descriptor in D8_SUPPORT_CLASSES:
            continue
        # D8 synthetic classes require an owning checksummed input class.
        synthetic_owner = descriptor.split("$$ExternalSynthetic", 1)[0] + ";"
        companion_owner = descriptor.removesuffix("$-CC;") + ";"
        if (
            descriptor not in framework
            and not (
                "$$ExternalSynthetic" in descriptor and synthetic_owner in framework
            )
            and not (descriptor.endswith("$-CC;") and companion_owner in framework)
        ):
            raise ValueError(
                f"APK has a JVM class with no framework artifact origin: {descriptor[:240]!r}"
            )


def verify_android_classes(apk: Path, tools: Path, framework: set[str]) -> None:
    """Inspect real class definitions with SDK dexdump, not raw string matching."""
    descriptors = set()
    with (
        tempfile.TemporaryDirectory(prefix="eh-rust-dex-") as temporary,
        zipfile.ZipFile(apk) as archive,
    ):
        for name in archive.namelist():
            if not name.endswith(".dex"):
                continue
            if not re.fullmatch(r"classes(?:[2-9]|[1-9][0-9]+)?\.dex", name):
                raise ValueError("Unexpected DEX member path")
            if archive.getinfo(name).file_size > 32 * 1024 * 1024:
                raise ValueError("APK DEX exceeds the inspection budget")
            destination = Path(temporary) / Path(name).name
            destination.write_bytes(archive.read(name))
            # DEX strings use modified UTF-8 (including surrogate encodings). Keep
            # dump bytes intact; decode only class descriptors, never unrelated literals.
            output = subprocess.check_output([str(tools / "dexdump"), str(destination)])
            descriptors.update(
                descriptor.decode("utf-8", errors="surrogateescape")
                for descriptor in re.findall(
                    rb"Class descriptor\s*:\s*'([^']+)'", output
                )
            )
    verify_class_descriptors(descriptors, framework)


def verify_apk_metadata(metadata: str) -> None:
    """Accept only prototype identity, SDK/entry contract, network and framework receiver permissions."""
    package = re.findall(r"^package: name='([^']+)'", metadata, re.MULTILINE)
    minimum = re.findall(
        r"^(?:minSdkVersion|sdkVersion):'(\d+)'$", metadata, re.MULTILINE
    )
    target = re.findall(r"^targetSdkVersion:'(\d+)'$", metadata, re.MULTILINE)
    launcher = re.findall(
        r"^launchable-activity: name='([^']+)'", metadata, re.MULTILINE
    )
    if (
        package != [APPLICATION_ID]
        or minimum != [str(MIN_SDK)]
        or target != [str(TARGET_SDK)]
        or launcher != [APPLICATION_ID + ".BootstrapActivity"]
    ):
        raise ValueError("APK identity, SDK level or Activity contract drifted")
    # Requesting WRITE_EXTERNAL_STORAGE implies the read permission to the same level.
    implied_read = (
        f"uses-permission: name='{STORAGE_READ_PERMISSION}' maxSdkVersion='{STORAGE_MAX_SDK}'\n"
    )
    permissions = set(
        re.findall(
            r"^uses-permission(?:-sdk-\d+)?: name='([^']+)'",
            metadata.replace(implied_read, ""),
            re.MULTILINE,
        )
    )
    if re.search(
        rf"^uses-permission: name='{STORAGE_PERMISSION}'(?! maxSdkVersion='{STORAGE_MAX_SDK}')",
        metadata,
        re.MULTILINE,
    ):
        raise ValueError("APK storage permission must end at API 28")
    required = (
        NETWORK_PERMISSIONS | DOWNLOAD_PERMISSIONS | {STORAGE_PERMISSION, INSTALL_PERMISSION}
    )
    if permissions - required - JOB_PERMISSIONS - BIOMETRIC_PERMISSIONS - {
        APPLICATION_ID + ".DYNAMIC_RECEIVER_NOT_EXPORTED_PERMISSION",
    }:
        raise ValueError(
            "APK has permissions outside the network, download, install, biometric and job boundary"
        )
    if not DOWNLOAD_PERMISSIONS <= permissions:
        raise ValueError("APK lacks a permission of the download service")
    if INSTALL_PERMISSION not in permissions:
        raise ValueError("APK lacks the permission to install the update package")
    if BIOMETRIC_PERMISSION not in permissions:
        raise ValueError("APK lacks the permission of the biometric prompt")


def verify_apk_manifest(xmltree: str) -> None:
    """Require the download service, not exported, and both foreground services with the data-sync type.

    `xmltree` is the `aapt2 dump xmltree` text of the compiled manifest.
    """
    services = re.findall(
        r"^(\s*)E: service \(line=\d+\)\n((?:\1\s+A: .*\n?)*)", xmltree, re.MULTILINE
    )
    attributes = [
        dict(re.findall(r'A: \S*:(\w+)\(0x[0-9a-f]+\)=("[^"]*"|\S+)', body))
        for _, body in services
    ]
    for name in (DOWNLOAD_SERVICE, WORK_SERVICE):
        matching = [
            attribute for attribute in attributes if attribute.get("name") == f'"{name}"'
        ]
        if len(matching) != 1:
            raise ValueError(f"APK manifest must declare {name} once")
        if matching[0].get("foregroundServiceType") != DOWNLOAD_SERVICE_TYPE:
            raise ValueError(f"APK service {name} lacks the data-sync foreground service type")
        if name == DOWNLOAD_SERVICE and matching[0].get("exported") != "false":
            raise ValueError("APK download service must not be exported")


# The provider that serves the downloaded update package to the installer: its
# authority is the application id and `.fileprovider`, and its paths are the
# cache directories.
FILE_PROVIDER = "androidx.core.content.FileProvider"
FILE_PROVIDER_AUTHORITY = APPLICATION_ID + ".fileprovider"
FILE_PROVIDER_PATHS = "android.support.FILE_PROVIDER_PATHS"
FILE_PATHS_MEMBER = "res/xml/filepaths.xml"
FILE_PATHS = {
    ("external-cache-path", "temp", "."),
    ("cache-path", "temp", "."),
    ("external-cache-path", "copy", "."),
}
ANDROID_NAMESPACE = "http://schemas.android.com/apk/res/android:"
MAIN_ACTIVITY = APPLICATION_ID + ".BootstrapActivity"
SHORTCUTS_ACTIVITY = APPLICATION_ID + ".ShortcutsActivity"
LOCALES_SERVICE = "androidx.appcompat.app.AppLocalesMetadataHolderService"
# Activity.launchMode singleTask; ApplicationInfo.CATEGORY_IMAGE; the
# configChanges mask orientation, keyboardHidden, screenSize, screenLayout,
# smallestScreenSize, density and uiMode; windowSoftInputMode adjustResize
# with stateAlwaysHidden.
SINGLE_TASK = "2"
CATEGORY_IMAGE = "3"
CONFIG_CHANGES = "0x00001fa0"
SOFT_INPUT_MODE = "0x00000013"
ARCHIVE_MIME_TYPES = frozenset(
    {
        "application/octet-stream",
        "application/zip",
        "application/x-7z-compressed",
        "application/x-tar",
        "application/x-xz",
        "application/gzip",
        "application/vnd.rar",
        "application/vnd.comicbook+zip",
        "application/vnd.comicbook-rar",
        "application/7z",
        "application/rar",
        "application/x-cbz",
        "application/x-cbr",
        "application/x-cbt",
        "application/x-cb7",
        "application/x-zip-compressed",
        "application/x-rar-compressed",
        "application/x-compressed-tar",
        "application/x-bzip-compressed-tar",
        "application/x-lzma-compressed-tar",
        "application/x-xz-compressed-tar",
    }
)
SHORTCUT_ACTIONS = {"start_all", "stop_all"}
APPLICATION_VALUES = {
    "allowBackup": "true",
    "appCategory": CATEGORY_IMAGE,
    "enableOnBackInvokedCallback": "true",
    "hasFragileUserData": "true",
    "supportsRtl": "true",
}
APPLICATION_RESOURCES = (
    "dataExtractionRules",
    "fullBackupContent",
    "icon",
    "largeHeap",
    "localeConfig",
    "networkSecurityConfig",
    "roundIcon",
)
LOCALES = {
    "en-US", "de", "es", "fr", "ja", "ko", "nb-NO", "th", "tr", "zh-CN", "zh-HK", "zh-TW",
}


def manifest_nodes(xmltree: str) -> dict:
    """The element tree of an `aapt2 dump xmltree` text.

    Each node holds `tag`, its Android-namespace and plain attributes as
    `attributes` (strings without quotes, other values as printed) and its
    `children`.
    """
    root: dict = {"tag": "", "attributes": {}, "children": []}
    stack = [(-1, root)]
    for line in xmltree.splitlines():
        if element := re.match(r"^(\s*)E: (\S+) \(line=\d+\)$", line):
            node = {"tag": element[2], "attributes": {}, "children": []}
            depth = len(element[1])
            while stack[-1][0] >= depth:
                stack.pop()
            stack[-1][1]["children"].append(node)
            stack.append((depth, node))
        elif attribute := re.match(
            r'^\s*A: (?:http://schemas\.android\.com/apk/res/android:)?([\w.]+)'
            r'(?:\(0x[0-9a-f]+\))?=("[^"]*"|\S+)',
            line,
        ):
            stack[-1][1]["attributes"][attribute[1]] = attribute[2].strip('"')
    return root


def elements(node: dict, tag: str) -> list[dict]:
    """The children of `node` with the element name `tag`."""
    return [child for child in node["children"] if child["tag"] == tag]


def only_element(node: dict, tag: str, what: str) -> dict:
    """The one child of `node` named `tag`, or a drift error naming `what`."""
    found = elements(node, tag)
    if len(found) != 1:
        raise ValueError(f"APK manifest must declare {what} once")
    return found[0]


def named(node: dict, tag: str, name: str, what: str) -> dict:
    """The one child of `node` named `tag` whose `name` attribute is `name`."""
    found = [
        child for child in elements(node, tag) if child["attributes"].get("name") == name
    ]
    if len(found) != 1:
        raise ValueError(f"APK manifest must declare {what} once")
    return found[0]


def is_resource(value: str | None) -> bool:
    """Whether an attribute value is a reference to an application resource."""
    return bool(value and re.fullmatch(r"@0x7f[0-9a-f]{6}", value))


def intent_filter_shape(node: dict) -> tuple:
    """The actions, categories, data and flags of one intent filter."""
    data = set()
    for item in elements(node, "data"):
        data.update(item["attributes"].items())
    return (
        frozenset(a["attributes"]["name"] for a in elements(node, "action")),
        frozenset(c["attributes"]["name"] for c in elements(node, "category")),
        frozenset(data),
        node["attributes"].get("autoVerify") == "true",
        is_resource(node["attributes"].get("label")),
    )


def shape_order(shape: tuple) -> tuple:
    """A total order of filter shapes: the sorted members of each set, then the flags."""
    actions, categories, data, verified, labeled = shape
    return (sorted(actions), sorted(categories), sorted(data), verified, labeled)


def expected_filter(actions, categories, data, verified=False, labeled=False) -> tuple:
    """The shape of an intent filter the main activity declares."""
    return (
        frozenset(actions),
        frozenset(categories),
        frozenset(data),
        verified,
        labeled,
    )


def expected_filters() -> list[tuple]:
    """The intent filters of the main activity: launcher, links, archives, shares."""
    view = "android.intent.action.VIEW"
    send = "android.intent.action.SEND"
    default = "android.intent.category.DEFAULT"
    browsable = "android.intent.category.BROWSABLE"
    main = "android.intent.action.MAIN"
    return [
        expected_filter({main}, {"android.intent.category.LAUNCHER"}, set()),
        expected_filter({main}, {"android.intent.category.LEANBACK_LAUNCHER"}, set()),
        expected_filter(
            {view},
            {default, browsable},
            {
                ("scheme", "http"),
                ("scheme", "https"),
                ("host", "exhentai.org"),
                ("host", "e-hentai.org"),
            },
            verified=True,
        ),
        expected_filter(
            {view},
            {default, browsable},
            {("scheme", "file"), ("scheme", "content"), ("host", "*")}
            | {("mimeType", mime) for mime in ARCHIVE_MIME_TYPES},
        ),
        expected_filter({send}, {default}, {("mimeType", "text/plain")}, labeled=True),
        expected_filter({send}, {default}, {("mimeType", "image/*")}, labeled=True),
    ]


def verify_entry_points(xmltree: str) -> None:
    """Require the entry points and attributes of the application.

    `xmltree` is the `aapt2 dump xmltree` text of the compiled manifest: the
    optional features, the network and storage permissions, the backup, icon,
    language and heap attributes, the intent filters and shortcut resource of
    the main activity, the shortcuts activity and the language store.
    """
    manifest = only_element(manifest_nodes(xmltree), "manifest", "the manifest")
    for feature in ("android.software.leanback", "android.hardware.touchscreen"):
        if named(manifest, "uses-feature", feature, feature)["attributes"].get("required") != "false":
            raise ValueError(f"APK feature {feature} must not be required")
    storage = named(manifest, "uses-permission", STORAGE_PERMISSION, "the storage permission")
    if storage["attributes"].get("maxSdkVersion") != STORAGE_MAX_SDK:
        raise ValueError("APK storage permission must end at API 28")
    named(manifest, "uses-permission", "android.permission.ACCESS_NETWORK_STATE", "the network state permission")
    application = only_element(manifest, "application", "the application")
    attributes = application["attributes"]
    for name, value in APPLICATION_VALUES.items():
        if attributes.get(name) != value:
            raise ValueError(f"APK application attribute {name} drifted")
    for name in APPLICATION_RESOURCES:
        if not is_resource(attributes.get(name)):
            raise ValueError(f"APK application attribute {name} must reference a resource")
    main = named(application, "activity", MAIN_ACTIVITY, "the main activity")
    expected = {
        "exported": "true",
        "launchMode": SINGLE_TASK,
        "configChanges": CONFIG_CHANGES,
        "windowSoftInputMode": SOFT_INPUT_MODE,
    }
    if any(main["attributes"].get(name) != value for name, value in expected.items()):
        raise ValueError("APK main activity launch attributes drifted")
    if not is_resource(main["attributes"].get("banner")):
        raise ValueError("APK main activity lacks its leanback banner")
    shortcuts = named(main, "meta-data", "android.app.shortcuts", "the shortcuts resource")
    if not is_resource(shortcuts["attributes"].get("resource")):
        raise ValueError("APK shortcuts meta-data must reference a resource")
    filters = sorted(
        map(intent_filter_shape, elements(main, "intent-filter")), key=shape_order
    )
    if filters != sorted(expected_filters(), key=shape_order):
        raise ValueError("APK main activity intent filters drifted")
    entry = named(application, "activity", SHORTCUTS_ACTIVITY, "the shortcuts activity")
    expected = {
        "exported": "false",
        "launchMode": SINGLE_TASK,
        "excludeFromRecents": "true",
        "taskAffinity": "",
    }
    if any(entry["attributes"].get(name) != value for name, value in expected.items()):
        raise ValueError("APK shortcuts activity attributes drifted")
    locales = named(application, "service", LOCALES_SERVICE, "the language store")
    store = named(locales, "meta-data", "autoStoreLocales", "autoStoreLocales")
    if (
        locales["attributes"].get("enabled") != "false"
        or locales["attributes"].get("exported") != "false"
        or store["attributes"].get("value") != "true"
    ):
        raise ValueError("APK language store attributes drifted")


def verify_file_provider(xmltree: str) -> None:
    """Require the file provider of the update package: private, with URI grants.

    `xmltree` is the `aapt2 dump xmltree` text of the compiled manifest.
    """
    manifest = only_element(manifest_nodes(xmltree), "manifest", "the manifest")
    named(manifest, "uses-permission", INSTALL_PERMISSION, "the install permission")
    application = only_element(manifest, "application", "the application")
    provider = named(application, "provider", FILE_PROVIDER, "the file provider")
    expected = {
        "authorities": FILE_PROVIDER_AUTHORITY,
        "exported": "false",
        "grantUriPermissions": "true",
    }
    if any(provider["attributes"].get(name) != value for name, value in expected.items()):
        raise ValueError("APK file provider attributes drifted")
    paths = named(provider, "meta-data", FILE_PROVIDER_PATHS, "the file provider paths")
    if not is_resource(paths["attributes"].get("resource")):
        raise ValueError("APK file provider paths must reference a resource")


def verify_file_paths(xmltree: str) -> None:
    """Require the cache paths the file provider serves.

    `xmltree` is the `aapt2 dump xmltree` text of the compiled paths resource.
    """
    root = only_element(manifest_nodes(xmltree), "paths", "the file provider paths")
    found = {
        (child["tag"], child["attributes"].get("name"), child["attributes"].get("path"))
        for child in root["children"]
    }
    if found != FILE_PATHS or len(root["children"]) != len(FILE_PATHS):
        raise ValueError("APK file provider paths drifted")


def verify_shortcuts(xmltree: str) -> None:
    """Require the two shortcuts, each starting the shortcuts activity.

    `xmltree` is the `aapt2 dump xmltree` text of the compiled shortcuts
    resource.
    """
    root = only_element(manifest_nodes(xmltree), "shortcuts", "the shortcuts")
    actions = set()
    for shortcut in elements(root, "shortcut"):
        intent = only_element(shortcut, "intent", "a shortcut intent")
        action = intent["attributes"].get("action")
        if (
            shortcut["attributes"].get("shortcutId") != action
            or intent["attributes"].get("targetPackage") != APPLICATION_ID
            or intent["attributes"].get("targetClass") != SHORTCUTS_ACTIVITY
            or not all(
                is_resource(shortcut["attributes"].get(name))
                for name in ("icon", "shortcutShortLabel", "shortcutLongLabel")
            )
        ):
            raise ValueError("APK shortcut must start the shortcuts activity")
        actions.add(action)
    if actions != SHORTCUT_ACTIONS:
        raise ValueError("APK shortcuts must be start_all and stop_all")


def verify_locale_config(xmltree: str) -> None:
    """Require the per-app language list: English and the translated languages.

    `xmltree` is the `aapt2 dump xmltree` text of the compiled locale list.
    """
    root = only_element(manifest_nodes(xmltree), "locale-config", "the locale list")
    found = {locale["attributes"].get("name") for locale in elements(root, "locale")}
    if found != LOCALES:
        raise ValueError("APK locale list drifted")


def dump_xmltree(tools: Path, apk: Path, member: str) -> str:
    """The `aapt2 dump xmltree` text of one compiled XML member of `apk`."""
    return subprocess.check_output(
        [str(tools / "aapt2"), "dump", "xmltree", "--file", member, str(apk)],
        text=True,
    )


def run(*args: str | Path, environment: dict[str, str] | None = None) -> None:
    """Execute without a shell; paths containing spaces stay single arguments."""
    subprocess.run([str(arg) for arg in args], cwd=ROOT, env=environment, check=True)


def stage_libraries(sdk: Path, abis: list[str], jobs: int) -> Path:
    """Build and validate before replacing disposable staged JNI libraries."""
    validate_abis(abis)
    if sys.platform != "linux" or jobs < 1:
        raise ValueError("Linux host and positive --jobs are required")
    ndk = sdk / "ndk" / NDK_VERSION
    environments = {abi: native_environment(ndk, abi) for abi in abis}
    tools = ndk / "toolchains/llvm/prebuilt/linux-x86_64/bin"
    output = ROOT / "build/game-activity"
    output.mkdir(parents=True, exist_ok=True)
    with tempfile.TemporaryDirectory(prefix="jni-", dir=output) as temporary:
        candidate = Path(temporary)
        for abi, environment in environments.items():
            target, _ = ABIS[abi]
            metadata = subprocess.check_output(
                [
                    "cargo",
                    "metadata",
                    "--locked",
                    "--format-version",
                    "1",
                    "--manifest-path",
                    str(ROOT / "Cargo.toml"),
                    "--filter-platform",
                    target,
                ],
                env=environment,
                text=True,
            )
            try:
                verify_android_features(json.loads(metadata))
            except (ValueError, KeyError, TypeError, AttributeError) as error:
                raise ValueError(
                    f"Android dependency feature verification failed: {error}"
                ) from error
            run(
                "cargo",
                "build",
                "--locked",
                "--manifest-path",
                ROOT / "Cargo.toml",
                "--package",
                "ehviewer",
                "--lib",
                "--target",
                target,
                "--jobs",
                str(jobs),
                environment=environment,
            )
            library = ROOT / "target" / target / "debug/libehviewer.so"
            staged = candidate / abi / "libehviewer.so"
            staged.parent.mkdir(parents=True)
            run(tools / "llvm-strip", "--strip-unneeded", "-o", staged, library)
            for path in (library, staged):
                exports = subprocess.check_output(
                    [str(tools / "llvm-nm"), "-D", "--defined-only", str(path)],
                    text=True,
                )
                verify_exports(
                    {line.split()[-1] for line in exports.splitlines() if line.split()}
                )
        destination = output / "jni"
        if destination.exists():
            # Generated staging only; never touch user files, Cargo artifacts or production data.
            try:
                shutil.rmtree(destination)
            except OSError as error:
                raise ValueError(
                    "Cannot replace generated JNI staging directory"
                ) from error
        shutil.copytree(candidate, destination)
    return destination


def build(sdk: Path, abis: list[str], jobs: int) -> Path:
    """Gradle builds only the new isolated application; verify before publishing APK."""
    validate_abis(abis)
    if sys.platform != "linux" or jobs < 1:
        raise ValueError("Linux host and positive --jobs are required")
    verify_verifier_component()
    tools = sdk / "build-tools" / BUILD_TOOLS_VERSION
    for tool in ("aapt2", "zipalign", "apksigner", "dexdump"):
        if not (tools / tool).is_file():
            raise ValueError(f"Missing Android build tool: {tools / tool}")
    environment = os.environ.copy()
    environment["ANDROID_HOME"] = str(sdk)
    environment["ANDROID_SDK_ROOT"] = str(sdk)
    run(
        ROOT / "android/gradlew",
        "--no-daemon",
        "--max-workers=2",
        "-p",
        ROOT / "android",
        "assembleDebug",
        f"-PnativeAbis={','.join(abis)}",
        f"-PnativeJobs={jobs}",
        environment=environment,
    )
    candidate = (
        ROOT / "android/build/outputs/apk/debug/EhViewerRustBootstrap-debug.apk"
    )
    verify_payload(candidate, abis)
    platform = next(
        (
            sdk / "platforms" / name / "android.jar"
            for name in (f"android-{TARGET_SDK}", f"android-{TARGET_SDK}.0")
            if (sdk / "platforms" / name / "android.jar").is_file()
        ),
        None,
    )
    if platform is None:
        raise ValueError("Compile SDK boot classpath is missing")
    framework = framework_class_descriptors(
        ROOT / "android/build/framework-artifacts.tsv", platform
    )
    verify_android_classes(candidate, tools, framework)
    run(tools / "zipalign", "-c", "-P", "16", "4", candidate)
    run(tools / "apksigner", "verify", "--verbose", candidate)
    metadata = subprocess.check_output(
        [str(tools / "aapt2"), "dump", "badging", str(candidate)], text=True
    )
    verify_apk_metadata(metadata)
    manifest = dump_xmltree(tools, candidate, "AndroidManifest.xml")
    verify_apk_manifest(manifest)
    verify_entry_points(manifest)
    verify_file_provider(manifest)
    verify_file_paths(dump_xmltree(tools, candidate, FILE_PATHS_MEMBER))
    verify_shortcuts(dump_xmltree(tools, candidate, "res/xml-v25/shortcuts.xml"))
    verify_locale_config(dump_xmltree(tools, candidate, "res/xml/_generated_res_locale_config.xml"))
    destination = ROOT / "build/android/ehviewer-rust-bootstrap.apk"
    destination.parent.mkdir(parents=True, exist_ok=True)
    unpublished = destination.with_suffix(".candidate.apk")
    shutil.copyfile(candidate, unpublished)
    unpublished.replace(destination)
    return destination


def main() -> None:
    """Building never installs or launches an application."""
    parser = argparse.ArgumentParser(description=__doc__)
    parser.add_argument("--sdk", type=Path)
    parser.add_argument("--abi", action="append", choices=tuple(ABIS))
    parser.add_argument("--jobs", type=int, default=2)
    parser.add_argument(
        "--compile-only",
        action="store_true",
        help="Gradle hook: stage native libraries only",
    )
    args = parser.parse_args()
    abis = list(dict.fromkeys(args.abi or ["arm64-v8a"]))
    try:
        sdk = sdk_location(args.sdk)
        artifact = (
            stage_libraries(sdk, abis, args.jobs)
            if args.compile_only
            else build(sdk, abis, args.jobs)
        )
    except (ValueError, OSError, subprocess.CalledProcessError) as error:
        parser.exit(1, f"Native bootstrap build failed: {error}\n")
    print(f"Built debug bootstrap component (not installed): {artifact}")


if __name__ == "__main__":
    main()
