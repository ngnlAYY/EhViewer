#!/usr/bin/env python3
"""Build the debug APK with Gradle and check what it contains.

Gradle builds the Compose UI, the Android application and, through the repository's
Cargo tasks, the Rust library for the requested ABIs and the Kotlin bindings. This script then checks the APK against the contract:
identity and SDK levels, permissions, exported components, native libraries, the JVM
classes and their origins, the signature and the 16-KiB alignment. It never installs
an APK, opens production data, uses production signing keys, or builds anything outside
this repository.
"""

import argparse
import hashlib
import io
import os
import re
import shutil
import subprocess
import sys
import tempfile
import xml.etree.ElementTree as ET
import zipfile
from pathlib import Path

ROOT = Path(__file__).resolve().parents[2]
MIN_SDK = 23
TARGET_SDK = 37
NDK_VERSION = "29.0.14206865"
BUILD_TOOLS_VERSION = "37.0.0"
APPLICATION_ID = "moe.tarsin.ehviewer.rust"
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
# foreground service and notifications, storage up to API 28, the install of
# the downloaded update package, and the job scheduler's network state, wake
# lock and boot receiver.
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
    "android.permission.WAKE_LOCK",
}
DOWNLOAD_PERMISSIONS = {
    "android.permission.FOREGROUND_SERVICE",
    "android.permission.FOREGROUND_SERVICE_DATA_SYNC",
    "android.permission.POST_NOTIFICATIONS",
}
# The Maven groups the APK's JVM classes may come from: the AndroidX and Compose libraries, the
# Kotlin runtime and the libraries they need, the color library of the theme (materialkolor with
# its color math and annotation dependencies), the TLS verifier component and JNA, which loads the
# generated bindings' native library. Every artifact of these groups is hash-recorded by Gradle.
REVIEWED_GROUP_PREFIXES = ("androidx.", "org.jetbrains.compose.")
REVIEWED_GROUPS = {
    "org.jetbrains",
    "org.jetbrains.kotlin",
    "org.jetbrains.kotlinx",
    "org.jspecify",
    "com.materialkolor",
    "com.github.ajalt.colormath",
    "dev.drewhamilton.poko",
    "com.google.guava",
    "org.rustls",
    "net.java.dev.jna",
}
DOWNLOAD_SERVICE = APPLICATION_ID + ".DownloadService"
# The job scheduler's foreground service, merged from androidx.work with the
# data-sync type.
WORK_SERVICE = "androidx.work.impl.foreground.SystemForegroundService"
# ServiceInfo.FOREGROUND_SERVICE_TYPE_DATA_SYNC as aapt2 prints the compiled attribute.
DOWNLOAD_SERVICE_TYPE = "0x00000001"
# The native methods the application's Java classes call, exported with their signatures, and
# the entry the generated Kotlin bindings call.
NATIVE_EXPORTS = {
    "Java_moe_tarsin_ehviewer_rust_DailyCheckWorker_run__Landroid_content_Context_2",
    "Java_moe_tarsin_ehviewer_rust_NativeHost_install__Landroid_app_Activity_2",
    "Java_moe_tarsin_ehviewer_rust_NativeHost_release__Landroid_app_Activity_2",
    "ffi_ehviewer_uniffi_contract_version",
    "uniffi_ehviewer_fn_constructor_shell_start",
    "uniffi_ehviewer_fn_constructor_appearance_open",
    "uniffi_ehviewer_fn_func_category_colors",
}
# The native libraries of one ABI: the application's, the bindings' JNA dispatcher and the
# Compose graphics path library.
NATIVE_LIBRARIES = {"libehviewer.so", "libjnidispatch.so", "libandroidx.graphics.path.so"}
# Every LOAD segment of a native library aligns to the 16-KiB page size.
PAGE_ALIGNMENT = 0x4000
# Exact compiler support templates observed with pinned AGP 9.2.1 / Java 17.
# SDK stubs/synthetic companions are separately bound to their input owners.
D8_SUPPORT_CLASSES = {
    "Lcom/android/tools/r8/DesugarMethodHandlesLookup;",
    "Lcom/android/tools/r8/DesugarVarHandle;",
    "Lcom/android/tools/r8/DesugarVarHandle$0;",
    "Lcom/android/tools/r8/RecordTag;",
    "Lcom/android/tools/r8/annotations/LambdaMethod;",
}
# The ELF class and machine of each ABI's libraries.
ELF_ABIS = {"arm64-v8a": (2, 183), "x86_64": (2, 62), "armeabi-v7a": (1, 40)}


def validate_abis(abis: list[str]) -> None:
    """Reject empty, duplicate and unsupported ABI requests before any effects."""
    if not abis or len(set(abis)) != len(abis) or any(abi not in ELF_ABIS for abi in abis):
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
        / "client/android/maven/org/rustls/rustls-platform-verifier"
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


def verify_exports(symbols: set[str]) -> None:
    """Require the exports the platform and the bindings resolve."""
    missing = NATIVE_EXPORTS - symbols
    if missing:
        raise ValueError(f"Native library exports are missing: {sorted(missing)}")


def verify_page_alignment(library: bytes) -> None:
    """Require every LOAD segment of an ELF library to align to the 16-KiB page size."""
    elf_class = library[4]
    if elf_class == 2:
        offset, size, count_at = int.from_bytes(library[32:40], "little"), 56, 56
        count = int.from_bytes(library[count_at : count_at + 2], "little")
        align_at = 48
    else:
        offset, size, count_at = int.from_bytes(library[28:32], "little"), 32, 44
        count = int.from_bytes(library[count_at : count_at + 2], "little")
        align_at = 28
    loads = 0
    for index in range(count):
        header = library[offset + index * size : offset + (index + 1) * size]
        if len(header) < size:
            raise ValueError("Native library program headers are truncated")
        if int.from_bytes(header[0:4], "little") != 1:
            continue
        loads += 1
        alignment = int.from_bytes(header[align_at : align_at + (8 if elf_class == 2 else 4)], "little")
        if alignment % PAGE_ALIGNMENT:
            raise ValueError("Native library segment is not aligned to 16 KiB")
    if not loads:
        raise ValueError("Native library has no loadable segment")

def verify_payload(apk: Path, abis: list[str]) -> None:
    """Check exact ELF ABIs and regular framework DEX; SDK dexdump validates classes."""
    validate_abis(abis)
    expected = {f"lib/{abi}/{name}" for abi in abis for name in NATIVE_LIBRARIES}
    with zipfile.ZipFile(apk) as archive:
        names = archive.namelist()
        if len(names) != len(set(names)):
            raise ValueError("APK contains duplicate ZIP members")
        dex_files = [name for name in names if name.endswith(".dex")]
        if "classes.dex" not in dex_files or any(
            not re.fullmatch(r"classes(?:[2-9]|[1-9][0-9]+)?\.dex", name)
            for name in dex_files
        ):
            raise ValueError("APK requires regular DEX payloads")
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
        for abi in abis:
            for name in sorted(NATIVE_LIBRARIES):
                payload = archive.read(f"lib/{abi}/{name}")
                header = payload[:64]
                if len(header) < 20 or header[:4] != b"\x7fELF":
                    raise ValueError("APK contains a non-ELF native payload")
                elf_class, machine = ELF_ABIS[abi]
                if (
                    len(header) < (64 if elf_class == 2 else 52)
                    or header[4:7] != bytes([elf_class, 1, 1])
                    or int.from_bytes(header[16:18], "little") != 3
                    or int.from_bytes(header[18:20], "little") != machine
                ):
                    raise ValueError("ELF header does not match the requested ABI")
                verify_page_alignment(payload)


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
        if not (group.startswith(REVIEWED_GROUP_PREFIXES) or group in REVIEWED_GROUPS):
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


# The application's own classes: the Java and Kotlin platform glue, by name (with the lambdas and
# synthetic classes the Kotlin compiler derives from the activity), the shared Compose UI and the
# generated bindings, by package, and the generated resources.
NAMESPACE = "Lmoe/tarsin/ehviewer/rust/"
APPLICATION_CLASSES = {
    "AuthenticationResult",
    "CookieCompletion",
    "DailyCheckWorker",
    "DownloadService",
    "EffectResult",
    "ImageTarget",
    "MainActivity",
    "MainThreadJob",
    "NativeHost",
    "ShellHolder",
    "ShortcutsActivity",
    "WebPageClient",
    "WebPageProgress",
}
APPLICATION_CLASS = re.compile(
    re.escape(NAMESPACE)
    + r"(?:(?:"
    + "|".join(sorted(APPLICATION_CLASSES))
    + r")(?:\$[A-Za-z0-9_$-]+)?"
    + r"|ui/(?:(?:component/(?:(?:gallery|search)/)?|image/|login/|reader/|resources/|screen/(?:comments|detail|downloads|favorites|history|list|progress|search)/|settings/))?[A-Za-z0-9_$-]+"
    + r"|shared/R(?:\$[a-z_]+)?"
    + r"|R(?:\$(?:bool|drawable|mipmap|plurals|string|style|xml))?);"
)
GENERATED_BINDINGS = re.compile(r"Luniffi/ehviewer/[A-Za-z0-9_$-]+;")


def verify_class_descriptors(descriptors: set[str], framework: set[str]) -> None:
    """Permit only the application's reviewed classes and classes of the recorded artifacts."""
    required = {
        NAMESPACE + name + ";"
        for name in ("MainActivity", "NativeHost", "DownloadService", "DailyCheckWorker")
    } | {"Luniffi/ehviewer/Shell;"}
    if not required <= descriptors:
        raise ValueError("APK is missing the activity, its loading bridge or the generated bindings")
    if not any(descriptor.startswith(NAMESPACE + "ui/") for descriptor in descriptors):
        raise ValueError("APK is missing the shared Compose UI")
    if not VERIFIER_CLASSES <= descriptors:
        raise ValueError("APK is missing the TLS verifier component")
    for descriptor in descriptors:
        if descriptor.startswith(NAMESPACE) and not APPLICATION_CLASS.fullmatch(descriptor):
            raise ValueError("APK has application classes outside the reviewed inventory")
        if descriptor.startswith(NAMESPACE) or GENERATED_BINDINGS.fullmatch(descriptor):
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
    """Accept only the application identity, SDK/entry contract, network and framework receiver permissions."""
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
        or launcher != [APPLICATION_ID + ".MainActivity"]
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
MAIN_ACTIVITY = APPLICATION_ID + ".MainActivity"
SHORTCUTS_ACTIVITY = APPLICATION_ID + ".ShortcutsActivity"
# The components the manifest exports: the launcher activity, the job scheduler's service and
# diagnostics receiver (protected by system permissions) and the profile installer's receiver
# (protected by the DUMP permission), merged from androidx.
EXPORTED_COMPONENTS = {
    MAIN_ACTIVITY,
    "androidx.profileinstaller.ProfileInstallReceiver",
    "androidx.work.impl.background.systemjob.SystemJobService",
    "androidx.work.impl.diagnostics.DiagnosticsReceiver",
}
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


def exported_components(xmltree: str) -> set[str]:
    """The names of the activities, services, receivers and providers the manifest exports."""
    application = only_element(
        only_element(manifest_nodes(xmltree), "manifest", "the manifest"),
        "application",
        "the application",
    )
    return {
        component["attributes"]["name"]
        for tag in ("activity", "activity-alias", "service", "receiver", "provider")
        for component in elements(application, tag)
        if component["attributes"].get("exported") == "true"
    }


def verify_exported_components(xmltree: str) -> None:
    """Require exactly the exported components of the application and its reviewed libraries."""
    found = exported_components(xmltree)
    if found != EXPORTED_COMPONENTS:
        raise ValueError(
            f"APK exported components drifted: {sorted(found ^ EXPORTED_COMPONENTS)}"
        )


def verify_native_exports(tools: Path, apk: Path) -> None:
    """Read the dynamic symbols of the application's library in the APK."""
    with tempfile.TemporaryDirectory(prefix="eh-rust-so-") as temporary:
        with zipfile.ZipFile(apk) as archive:
            for name in archive.namelist():
                if name.endswith("/libehviewer.so"):
                    library = Path(temporary) / (name.split("/")[1] + ".so")
                    library.write_bytes(archive.read(name))
                    exports = subprocess.check_output(
                        [str(tools / "llvm-nm"), "-D", "--defined-only", str(library)],
                        text=True,
                    )
                    verify_exports(
                        {line.split()[-1] for line in exports.splitlines() if line.split()}
                    )


def build(sdk: Path, abis: list[str], jobs: int) -> Path:
    """Gradle builds the APK; verify it before publishing."""
    validate_abis(abis)
    if sys.platform != "linux" or jobs < 1:
        raise ValueError("Linux host and positive --jobs are required")
    verify_verifier_component()
    tools = sdk / "build-tools" / BUILD_TOOLS_VERSION
    for tool in ("aapt2", "zipalign", "apksigner", "dexdump"):
        if not (tools / tool).is_file():
            raise ValueError(f"Missing Android build tool: {tools / tool}")
    ndk_tools = sdk / "ndk" / NDK_VERSION / "toolchains/llvm/prebuilt/linux-x86_64/bin"
    if not (ndk_tools / "llvm-nm").is_file():
        raise ValueError(f"Missing NDK tool: {ndk_tools / 'llvm-nm'}")
    environment = os.environ.copy()
    environment["ANDROID_HOME"] = str(sdk)
    environment["ANDROID_SDK_ROOT"] = str(sdk)
    run(
        ROOT / "gradlew",
        "--no-daemon",
        f"--max-workers={jobs}",
        ":android:assembleDebug",
        f"-PnativeAbis={','.join(abis)}",
        environment=environment,
    )
    candidate = ROOT / "client/android/build/outputs/apk/debug/android-debug.apk"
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
        ROOT / "client/android/build/framework-artifacts.tsv", platform
    )
    verify_android_classes(candidate, tools, framework)
    verify_native_exports(ndk_tools, candidate)
    run(tools / "zipalign", "-c", "-P", "16", "4", candidate)
    run(tools / "apksigner", "verify", "--verbose", candidate)
    metadata = subprocess.check_output(
        [str(tools / "aapt2"), "dump", "badging", str(candidate)], text=True
    )
    verify_apk_metadata(metadata)
    manifest = dump_xmltree(tools, candidate, "AndroidManifest.xml")
    verify_apk_manifest(manifest)
    verify_exported_components(manifest)
    verify_entry_points(manifest)
    verify_file_provider(manifest)
    verify_file_paths(dump_xmltree(tools, candidate, FILE_PATHS_MEMBER))
    verify_shortcuts(dump_xmltree(tools, candidate, "res/xml-v25/shortcuts.xml"))
    verify_locale_config(dump_xmltree(tools, candidate, "res/xml/_generated_res_locale_config.xml"))
    destination = ROOT / "build/android/ehviewer-rust.apk"
    destination.parent.mkdir(parents=True, exist_ok=True)
    unpublished = destination.with_suffix(".candidate.apk")
    shutil.copyfile(candidate, unpublished)
    unpublished.replace(destination)
    return destination


def main() -> None:
    """Building never installs or launches an application."""
    parser = argparse.ArgumentParser(description=__doc__)
    parser.add_argument("--sdk", type=Path)
    parser.add_argument("--abi", action="append", choices=tuple(ELF_ABIS))
    parser.add_argument("--jobs", type=int, default=2)
    args = parser.parse_args()
    abis = list(dict.fromkeys(args.abi or ["arm64-v8a"]))
    try:
        artifact = build(sdk_location(args.sdk), abis, args.jobs)
    except (ValueError, OSError, subprocess.CalledProcessError) as error:
        parser.exit(1, f"APK build failed: {error}\n")
    print(f"Built debug APK (not installed): {artifact}")


if __name__ == "__main__":
    main()
