#!/usr/bin/env python3
"""Generate the original theme's Material 3 colors from pinned sources.

The original application selected androidx.compose.material3:material3-android
1.5.0-alpha19 and androidx.compose.ui 1.12.0-alpha02
(parity/fixtures/signin/resolved-dependencies.json). This lane reads the
published sources jars of those versions, pinned by SHA-256, and the original
Theme.kt from ORIGINAL_COMMIT, and generates
crates/ehviewer-theme/src/color/data.rs: the roles in ColorScheme's constructor
order, lightColorScheme(), darkColorScheme(), expressiveLightColorScheme(), the
system color resources dynamicLight/DarkColorScheme34 read, the tonal palette
dynamicTonalPalette builds (a resource per key, with the L* setLuminance moves it
to), the palette key each role of dynamicLight/DarkColorScheme31 takes, and the
original's amoled() and scrim() values. The PaletteTokens and role tokens are cross-checked
against the class bytes (javap) of the Material 3 AAR the original built with.

--check compares bytes and never rewrites. --fetch is the only network access:
it downloads missing pinned artifacts into build/material3-colors.
"""

import argparse
import hashlib
import importlib.util
import io
import os
import re
import shutil
import subprocess
import tempfile
import urllib.request
import zipfile
from dataclasses import dataclass
from pathlib import Path

ROOT = Path(__file__).resolve().parents[2]
_SPEC = importlib.util.spec_from_file_location(
    "original", ROOT / "parity/tools/original.py"
)
original = importlib.util.module_from_spec(_SPEC)
_SPEC.loader.exec_module(original)

OUTPUT = ROOT / "crates/ehviewer-theme/src/color/data.rs"
WORK = ROOT / "build/material3-colors"
GRADLE_CACHE = Path.home() / ".gradle/caches/modules-2/files-2.1"
MAVEN = "https://dl.google.com/dl/android/maven2/androidx/compose/"


@dataclass(frozen=True)
class Artifact:
    """One pinned Maven file: where it is published and the bytes it must have."""

    name: str
    url: str
    sha256: str
    gradle_path: str | None = None


MATERIAL3_SOURCES = Artifact(
    "material3-android-1.5.0-alpha19-sources.jar",
    MAVEN + "material3/material3-android/1.5.0-alpha19/"
    "material3-android-1.5.0-alpha19-sources.jar",
    "150c4fc4caa89b342b953ff3eb5a5c484c301961d43c2ea1020c104110f31058",
)
MATERIAL3_AAR = Artifact(
    "material3-android-1.5.0-alpha19.aar",
    MAVEN + "material3/material3-android/1.5.0-alpha19/"
    "material3-android-1.5.0-alpha19.aar",
    "d77c3f8e670dbc96517bb87245ac27459316f5976999d8106204f92eae8c34f4",
    "androidx.compose.material3/material3-android/1.5.0-alpha19/"
    "b4599558709ddd517d1a32636f13ffe862bef580/material3.aar",
)
UI_GRAPHICS_SOURCES = Artifact(
    "ui-graphics-android-1.12.0-alpha02-sources.jar",
    MAVEN + "ui/ui-graphics-android/1.12.0-alpha02/"
    "ui-graphics-android-1.12.0-alpha02-sources.jar",
    "f0934ccf73fc8a3b1f0f35c89e1127fbe270694cf4315374814b73171ce56343",
)
ARTIFACTS = (MATERIAL3_SOURCES, MATERIAL3_AAR, UI_GRAPHICS_SOURCES)
THEME_PATH = "app/src/main/kotlin/com/hippo/ehviewer/ui/theme/Theme.kt"
THEME_SHA256 = "5a51d2ecc055b1bf556e7bbed3aff9f4f6d4f3b630d967c6192314bc5d5f5e2b"
MATERIAL3 = "commonMain/androidx/compose/material3/"
DYNAMIC = "androidMain/androidx/compose/material3/DynamicTonalPalette.android.kt"
COMPOSE_COLOR = "commonMain/androidx/compose/ui/graphics/Color.kt"
TOKEN_CLASSES = ("PaletteTokens", "ColorLightTokens", "ColorDarkTokens")
# Compose's sRGB branch of Color(red, green, blue, alpha), its channel getters
# and copy(); ehviewer-theme's Color::copy_alpha reproduces exactly these.
COMPOSE_COLOR_FACTS = (
    "(((alpha.fastCoerceIn(0.0f, 1.0f) * 255.0f + 0.5f).toInt() shl 24) or\n"
    "                ((red.fastCoerceIn(0.0f, 1.0f) * 255.0f + 0.5f).toInt() shl 16) or\n"
    "                ((green.fastCoerceIn(0.0f, 1.0f) * 255.0f + 0.5f).toInt() shl 8) or\n"
    "                (blue.fastCoerceIn(0.0f, 1.0f) * 255.0f + 0.5f).toInt())",
    "((value shr 48) and 0xffUL).toFloat() / 255.0f",
    "((value shr 40) and 0xffUL).toFloat() / 255.0f",
    "((value shr 32) and 0xffUL).toFloat() / 255.0f",
    "    fun copy(\n        alpha: Float = this.alpha,\n        red: Float = this.red,\n"
    "        green: Float = this.green,\n        blue: Float = this.blue,\n"
    "    ): Color =\n        Color(red = red, green = green, blue = blue, alpha = alpha,"
    " colorSpace = this.colorSpace)",
)
DYNAMIC_BUILDERS = (
    ("DYNAMIC_LIGHT_34", "dynamicLightColorScheme34", "lightColorScheme"),
    ("DYNAMIC_DARK_34", "dynamicDarkColorScheme34", "darkColorScheme"),
)
TONAL_BUILDERS = (
    ("DYNAMIC_LIGHT_31", "dynamicLightColorScheme31", "lightColorScheme"),
    ("DYNAMIC_DARK_31", "dynamicDarkColorScheme31", "darkColorScheme"),
)
SYSTEM_READ = re.compile(
    r"ColorResourceHelper\.getColor\(context,android\.R\.color\.(system_\w+),?\)"
)
TONAL_READ = re.compile(
    r"ColorResourceHelper\.getColor\(context,android\.R\.color\.(system_\w+),?\)"
    r"(?:\.setLuminance\((\d+(?:\.\d+)?)f\))?"
)
PALETTE_READ = re.compile(r"tonalPalette\.(\w+)")


class SourceError(ValueError):
    """A pinned input is missing, drifted or differs from the reviewed shape."""


def sha256(data: bytes) -> str:
    return hashlib.sha256(data).hexdigest()


def require_sha(data: bytes, expected: str, label: str) -> bytes:
    """Fail closed on any byte change of a reviewed input."""
    if sha256(data) != expected:
        raise SourceError(f"{label} drifted; review before changing its SHA-256")
    return data


def object_body(text: str, name: str) -> list[str]:
    """Nonblank lines of a top-level 'internal object NAME { ... }'."""
    match = re.search(
        rf"^internal object {name} \{{\n(.*?)^\}}$", text, re.MULTILINE | re.DOTALL
    )
    if match is None:
        raise SourceError(f"{name} object not found")
    return [line for line in match.group(1).splitlines() if line.strip()]


def palette(text: str) -> dict[str, tuple[int, int, int]]:
    """PaletteTokens: every entry is an opaque Color(red, green, blue)."""
    entry = re.compile(r"    val (\w+) = Color\(red = (\d+), green = (\d+), blue = (\d+)\)")
    result = {}
    for line in object_body(text, "PaletteTokens"):
        match = entry.fullmatch(line)
        if match is None:
            raise SourceError("Unsupported PaletteTokens entry")
        channels = tuple(int(value) for value in match.groups()[1:])
        if max(channels) > 255 or match.group(1) in result:
            raise SourceError("Invalid PaletteTokens entry")
        result[match.group(1)] = channels
    return result


def role_tokens(text: str, name: str) -> dict[str, tuple[str, str]]:
    """ColorLight/DarkTokens: a palette token or another token of the object."""
    entry = re.compile(r"    val (\w+) = (?:PaletteTokens\.(\w+)|(\w+))")
    result = {}
    for line in object_body(text, name):
        match = entry.fullmatch(line)
        if match is None or match.group(1) in result:
            raise SourceError(f"Unsupported {name} entry")
        if match.group(2):
            result[match.group(1)] = ("palette", match.group(2))
        else:
            result[match.group(1)] = ("alias", match.group(3))
    return result


def constructor_roles(text: str) -> list[str]:
    """ColorScheme's primary constructor parameters, in order."""
    match = re.search(
        r"^class ColorScheme\(\n(.*?)^\) \{$", text, re.MULTILINE | re.DOTALL
    )
    if match is None:
        raise SourceError("ColorScheme constructor not found")
    roles = []
    for line in match.group(1).splitlines():
        parameter = re.fullmatch(r"    val (\w+): Color,", line)
        if parameter is None:
            raise SourceError("Unsupported ColorScheme constructor parameter")
        roles.append(parameter.group(1))
    if not roles or len(roles) != len(set(roles)):
        raise SourceError("Invalid ColorScheme roles")
    return roles


def builder_defaults(text: str, function: str, roles: list[str]) -> dict[str, str]:
    """Default expressions of the one overload that takes exactly every role."""
    found = []
    for match in re.finditer(
        rf"^fun {function}\(\n(.*?)^\): ColorScheme =$",
        text,
        re.MULTILINE | re.DOTALL,
    ):
        defaults = {}
        for line in match.group(1).splitlines():
            parameter = re.fullmatch(r"    (\w+): Color = ([\w.]+),", line)
            if parameter is None:
                raise SourceError(f"Unsupported {function} parameter")
            defaults[parameter.group(1)] = parameter.group(2)
        # Calls are by name; the parameter order differs from the constructor's.
        if sorted(defaults) == sorted(roles):
            found.append(defaults)
    if len(found) != 1:
        raise SourceError(f"Expected one {function} overload with every role")
    return found[0]


def call_arguments(text: str, header: str, callee: str) -> dict[str, str]:
    """Named arguments of 'HEADER =\n    CALLEE(...)', comments and spaces removed."""
    match = re.search(
        rf"^{re.escape(header)} =\n    {callee}\(\n(.*?)^    \)$",
        text,
        re.MULTILINE | re.DOTALL,
    )
    if match is None:
        raise SourceError(f"{header} not found")
    body = re.sub(r"\s+", "", re.sub(r"//[^\n]*", "", match.group(1)))
    result = {}
    for argument in filter(None, re.split(r",(?=\w+=)|,$", body)):
        name, separator, expression = argument.partition("=")
        if not separator or not re.fullmatch(r"\w+", name) or name in result:
            raise SourceError(f"Unsupported {header} argument")
        result[name] = expression
    return result


def system_reads(text: str, function: str, callee: str, roles: list[str]) -> dict[str, str]:
    """Roles an API 34 dynamic scheme reads from android.R.color resources."""
    header = f"internal fun {function}(context: Context)"
    result = {}
    for role, expression in call_arguments(text, header, callee).items():
        match = SYSTEM_READ.fullmatch(expression)
        if role not in roles or match is None:
            raise SourceError(f"Unsupported {function} argument")
        result[role] = match.group(1)
    return result


def tonal_palette(text: str) -> list[tuple[str, str, str | None]]:
    """dynamicTonalPalette: per palette key, its system color and the L* it sets."""
    header = "internal fun dynamicTonalPalette(context: Context): TonalPalette"
    entries = []
    for key, expression in call_arguments(text, header, "TonalPalette").items():
        match = TONAL_READ.fullmatch(expression)
        if match is None:
            raise SourceError("Unsupported dynamicTonalPalette argument")
        lstar = match.group(2)
        entries.append((key, match.group(1), None if lstar is None else f"{float(lstar)}"))
    if not entries:
        raise SourceError("dynamicTonalPalette is empty")
    return entries


def palette_reads(text: str, function: str, callee: str, roles: list[str], keys: list[str]) -> dict[str, str]:
    """Roles an API 31 dynamic scheme takes from the tonal palette, and the key of each."""
    header = f"internal fun {function}(tonalPalette: TonalPalette)"
    result = {}
    for role, expression in call_arguments(text, header, callee).items():
        match = PALETTE_READ.fullmatch(expression)
        if role not in roles or match is None or match.group(1) not in keys:
            raise SourceError(f"Unsupported {function} argument")
        result[role] = match.group(1)
    return result


def resolve(roles, defaults, overrides, tokens, colors):
    """Evaluate a builder call: each role's channels and the palette token used."""

    def token(owner: str, name: str):
        if owner == "PaletteTokens":
            if name not in colors:
                raise SourceError("Unknown palette token")
            return colors[name], name
        kind, target = tokens[owner].get(name, (None, None))
        if kind == "palette":
            return token("PaletteTokens", target)
        if kind == "alias":
            return token(owner, target)
        raise SourceError("Unknown role token")

    result = {}
    for role in roles:
        expression = overrides.get(role, defaults[role])
        if expression in result:
            result[role] = result[expression]
            continue
        owner, _, name = expression.partition(".")
        if owner not in tokens and owner != "PaletteTokens":
            raise SourceError("Unsupported builder expression")
        result[role] = token(owner, name)
    return result


def amoled_and_scrim(theme: str) -> tuple[list[tuple[str, str]], str, str]:
    """The original's ColorScheme.amoled() copy and Color.scrim() alpha values."""
    match = re.search(
        r"^fun ColorScheme\.amoled\(amoled: Boolean\) = if \(amoled\) \{\n"
        r"    copy\(\n(.*?)\n    \)\n\} else \{\n    this\n\}$",
        theme,
        re.MULTILINE | re.DOTALL,
    )
    if match is None:
        raise SourceError("Original amoled() changed")
    copies = []
    for line in match.group(1).splitlines():
        entry = re.fullmatch(r"        (\w+) = Color\.(Black|White),", line)
        if entry is None:
            raise SourceError("Unsupported amoled() argument")
        copies.append((entry.group(1), entry.group(2)))
    scrim = re.search(
        r"^fun Color\.scrim\(\) = copy\(alpha = if \(isSystemInDarkTheme\(\)\) "
        r"(\d\.\d+)f else (\d\.\d+)f\)$",
        theme,
        re.MULTILINE,
    )
    if scrim is None:
        raise SourceError("Original scrim() changed")
    return copies, scrim.group(1), scrim.group(2)


def compose_colors(text: str) -> dict[str, int]:
    """Compose's Black and White, after checking the sRGB math Rust reproduces."""
    if any(fact not in text for fact in COMPOSE_COLOR_FACTS):
        raise SourceError("Compose Color sRGB conversion changed")
    result = {}
    for name in ("Black", "White"):
        match = re.search(rf"@Stable val {name} = Color\(0x([0-9A-F]{{8}})\)", text)
        if match is None:
            raise SourceError(f"Compose Color.{name} not found")
        result[name] = int(match.group(1), 16)
    return result


def javap_tokens(output: str) -> dict[str, tuple]:
    """A token object's static initializer: Color constants or token reads."""
    start = output.find("static {};\n    Code:\n")
    if start < 0:
        raise SourceError("Token class initializer not found")
    instruction = re.compile(r"\s*\d+: (\w+)\s*(.*)")
    color_call = "androidx/compose/ui/graphics/ColorKt.Color$default:(IIIIILjava/lang/Object;)J"
    result = {}
    integers = []
    pending = None
    for line in output[start:].splitlines()[2:]:
        match = instruction.fullmatch(line)
        if match is None:
            raise SourceError("Unexpected javap line")
        opcode, rest = match.groups()
        field = re.search(r"// Field (?:[\w/]+\.)?(\w+):(J|L[\w/]+;)$", rest)
        if opcode == "return":
            return result
        if opcode.startswith("iconst_"):
            integers.append(int(opcode.removeprefix("iconst_")))
        elif opcode in ("bipush", "sipush"):
            integers.append(int(rest.split()[0]))
        elif opcode in ("new", "dup", "pop", "invokespecial", "aconst_null"):
            continue
        elif opcode == "invokestatic" and rest.endswith(color_call):
            if len(integers) != 5 or integers[3:] != [0, 8]:
                raise SourceError("Unexpected Color constant call")
            pending, integers = ("color", tuple(integers[:3])), []
        elif opcode == "invokevirtual":
            getter = re.search(r'PaletteTokens\."get(\w+)-\w+":\(\)J$', rest)
            if getter is None:
                raise SourceError("Unexpected token read")
            pending = ("palette", getter.group(1))
        elif opcode in ("getstatic", "putstatic") and field is not None:
            if field.group(2) != "J":
                continue
            if opcode == "getstatic":
                pending = ("alias", field.group(1))
            elif pending is None or field.group(1) in result:
                raise SourceError("Unexpected token store")
            else:
                result[field.group(1)], pending = pending, None
        else:
            raise SourceError("Unexpected javap instruction")
    raise SourceError("Token class initializer did not return")


def cross_check(classes: dict[str, str], colors: dict, tokens: dict) -> None:
    """The AAR's compiled token objects must hold exactly the source values."""
    compiled = {name: javap_tokens(output) for name, output in classes.items()}
    expected = {name: ("color", value) for name, value in colors.items()}
    if compiled.get("PaletteTokens") != expected:
        raise SourceError("PaletteTokens class bytes differ from sources")
    for name in TOKEN_CLASSES[1:]:
        if compiled.get(name) != tokens[name]:
            raise SourceError(f"{name} class bytes differ from sources")


def camel(name: str) -> str:
    return name[0].upper() + name[1:]


def variant(resource: str) -> str:
    """The Rust name of a resource; a tonal shade keeps its tone apart from the palette number."""
    parts = resource.removeprefix("system_").split("_")
    if len(parts) > 1 and parts[-1].isdigit() and parts[-2][-1].isdigit():
        parts.insert(len(parts) - 1, "shade")
    return "".join(part.title() for part in parts)


def hexadecimal(value: int) -> str:
    text = f"{value:08X}"
    return f"0x{text[:4]}_{text[4:]}"


def argb(channels: tuple[int, int, int]) -> int:
    red, green, blue = channels
    return 0xFF000000 | red << 16 | green << 8 | blue


def rust_enum(name, doc, members, variant_name, all_doc, accessor=None, accessor_doc=None, visibility="pub"):
    """A documented fieldless enum with ALL and, when named, a string accessor."""
    lines = [f"/// {doc}", "#[derive(Clone, Copy, Debug, PartialEq, Eq, Hash, PartialOrd, Ord)]", f"{visibility} enum {name} {{"]
    for member, member_doc in members:
        lines += [f"    /// {member_doc}", f"    {variant_name(member)},"]
    lines += ["}", "", f"impl {name} {{", f"    /// {all_doc}", f"    {visibility} const ALL: [Self; {len(members)}] = ["]
    lines += [f"        Self::{variant_name(member)}," for member, _ in members]
    lines += ["    ];"]
    if accessor is not None:
        lines += ["", f"    /// {accessor_doc}", "    #[must_use]"]
        if len(members) > 90:
            lines.append('    #[allow(clippy::too_many_lines, reason = "one generated arm per member")]')
        lines += [f"    pub const fn {accessor}(self) -> &'static str {{", "        match self {"]
        lines += [f'            Self::{variant_name(member)} => "{member}",' for member, _ in members]
        lines += ["        }", "    }"]
    lines += ["}"]
    return lines


def generate(material3_sources, ui_graphics_sources, theme, classes) -> str:
    """Derive every generated value from the pinned, reviewed inputs."""
    require_sha(material3_sources, MATERIAL3_SOURCES.sha256, "Material 3 sources")
    require_sha(ui_graphics_sources, UI_GRAPHICS_SOURCES.sha256, "ui-graphics sources")
    require_sha(theme, THEME_SHA256, "Original Theme.kt")
    jar = zipfile.ZipFile(io.BytesIO(material3_sources))

    def source(name: str) -> str:
        return jar.read(name).decode("utf-8")

    colors = palette(source(MATERIAL3 + "tokens/PaletteTokens.kt"))
    tokens = {
        name: role_tokens(source(MATERIAL3 + f"tokens/{name}.kt"), name)
        for name in TOKEN_CLASSES[1:]
    }
    cross_check(classes, colors, tokens)
    scheme = source(MATERIAL3 + "ColorScheme.kt")
    roles = constructor_roles(scheme)
    light = builder_defaults(scheme, "lightColorScheme", roles)
    dark = builder_defaults(scheme, "darkColorScheme", roles)
    expressive = call_arguments(scheme, "fun expressiveLightColorScheme()", "lightColorScheme")
    if not set(expressive) <= set(roles):
        raise SourceError("Unknown expressiveLightColorScheme role")
    schemes = (
        ("LIGHT", "lightColorScheme()", resolve(roles, light, {}, tokens, colors)),
        ("DARK", "darkColorScheme()", resolve(roles, dark, {}, tokens, colors)),
        ("EXPRESSIVE_LIGHT", "expressiveLightColorScheme()", resolve(roles, light, expressive, tokens, colors)),
    )
    dynamic = source(DYNAMIC)
    reads = {}
    resources = []
    for table, function, callee in DYNAMIC_BUILDERS:
        defaults = light if callee == "lightColorScheme" else dark
        reads[table] = system_reads(dynamic, function, callee, roles)
        if any(role not in reads[table] and defaults[role] in roles for role in roles):
            raise SourceError("An unread dynamic role defaults to another role")
        for name in reads[table].values():
            if name not in resources:
                resources.append(name)
    palette_entries = tonal_palette(dynamic)
    palette_keys = [key for key, _, _ in palette_entries]
    if len(palette_keys) != len(set(palette_keys)):
        raise SourceError("A tonal palette key is set twice")
    for _, name, _ in palette_entries:
        if name not in resources:
            resources.append(name)
    palette_roles = {}
    for table, function, callee in TONAL_BUILDERS:
        defaults = light if callee == "lightColorScheme" else dark
        palette_roles[table] = palette_reads(dynamic, function, callee, roles, palette_keys)
        if any(role not in palette_roles[table] and defaults[role] in roles for role in roles):
            raise SourceError("An unread tonal role defaults to another role")
    if len({variant(name) for name in resources}) != len(resources):
        raise SourceError("Two system colors map to one Rust name")
    compose = compose_colors(zipfile.ZipFile(io.BytesIO(ui_graphics_sources)).read(COMPOSE_COLOR).decode("utf-8"))
    amoled, scrim_dark, scrim_light = amoled_and_scrim(theme.decode("utf-8"))
    if any(role not in roles for role, _ in amoled):
        raise SourceError("Unknown amoled() role")

    lines = [
        "// Generated by parity/material3-colors/export.py; do not edit by hand.",
        "// Material 3 values: androidx.compose.material3:material3-android:1.5.0-alpha19",
        "// and androidx.compose.ui:ui-graphics-android:1.12.0-alpha02 (Apache-2.0).",
        "// Theme values: the EhViewer theme (GPL-3.0-or-later).",
        "",
    ]
    lines += rust_enum(
        "Role", "A color role of Material 3's `ColorScheme`, in its constructor order.",
        [(role, f"`{role}`.") for role in roles], camel,
        "Every role, in `ColorScheme`'s constructor order.",
        "name", "The role's property name in `ColorScheme`.",
    )
    lines.append("")
    lines += rust_enum(
        "SystemColor", "An `android.R.color` system color the API 31 to 34 dynamic schemes read.",
        [(resource, f"`android.R.color.{resource}`.") for resource in resources], variant,
        "Every system color, in the order the API 34 schemes and then the tonal palette first read them.",
        "resource_name", "The `android.R.color` resource name.",
    )
    for table, call, values in schemes:
        lines += ["", f"/// `{call}`, ARGB per [`Role`].", f"pub(super) const {table}: [u32; {len(roles)}] = ["]
        lines += [f"    {hexadecimal(argb(values[role][0]))}, // {role}: {values[role][1]}" for role in roles]
        lines.append("];")
    for table, function, _ in DYNAMIC_BUILDERS:
        lines += [
            "",
            f"/// The resources `{function}` reads per [`Role`]; `None` keeps the",
            "/// baseline scheme's token.",
            f"pub(super) const {table}: [Option<SystemColor>; {len(roles)}] = [",
        ]
        lines += [
            f"    Some(SystemColor::{variant(reads[table][role])})," if role in reads[table] else f"    None, // {role}"
            for role in roles
        ]
        lines.append("];")
    lines.append("")
    lines += rust_enum(
        "PaletteKey", "A tone of the tonal palette `dynamicTonalPalette` builds, named as its `TonalPalette` property.",
        [(key, f"`{key}`.") for key in palette_keys], camel,
        "Every palette key, in `TonalPalette`'s property order.",
        visibility="pub(super)",
    )
    lines += [
        "",
        "/// Per [`PaletteKey`], the system color `dynamicTonalPalette` reads and the L* it moves it to",
        "/// (`None` keeps the color).",
        f"pub(super) const PALETTE: [(SystemColor, Option<f32>); {len(palette_entries)}] = [",
        *[
            f"    (SystemColor::{variant(resource)}, {'None' if lstar is None else f'Some({lstar})'}), // {key}"
            for key, resource, lstar in palette_entries
        ],
        "];",
    ]
    for table, function, _ in TONAL_BUILDERS:
        lines += [
            "",
            f"/// The palette key `{function}` reads per [`Role`]; `None` keeps the",
            "/// baseline scheme's token.",
            f"pub(super) const {table}: [Option<PaletteKey>; {len(roles)}] = [",
        ]
        lines += [
            f"    Some(PaletteKey::{camel(palette_roles[table][role])})," if role in palette_roles[table] else f"    None, // {role}"
            for role in roles
        ]
        lines.append("];")
    lines += [
        "",
        "/// The roles an AMOLED dark scheme replaces, and their colors.",
        f"pub(super) const AMOLED: [(Role, u32); {len(amoled)}] = [",
        *[f"    (Role::{camel(role)}, {hexadecimal(compose[name])}), // Color.{name}" for role, name in amoled],
        "];",
        "",
        "/// The scrim alpha in a dark system theme.",
        f"pub(super) const SCRIM_ALPHA_DARK: f32 = {scrim_dark};",
        "",
        "/// The scrim alpha in a light system theme.",
        f"pub(super) const SCRIM_ALPHA_LIGHT: f32 = {scrim_light};",
    ]
    return subprocess.check_output(
        ["rustfmt", "--edition=2024", "--emit=stdout"],
        input="\n".join(lines) + "\n",
        text=True,
    )


def artifact_path(artifact: Artifact, work: Path, cache: Path) -> Path:
    """The Gradle cache copy when present, else the lane's download directory."""
    if artifact.gradle_path and (cache / artifact.gradle_path).is_file():
        return cache / artifact.gradle_path
    return work / artifact.name


def fetch(artifact: Artifact, path: Path) -> None:
    """Download one missing pinned artifact; bytes are kept only if they match."""
    if path.is_file():
        return
    with urllib.request.urlopen(artifact.url, timeout=120) as response:  # noqa: S310
        data = response.read()
    require_sha(data, artifact.sha256, artifact.name)
    path.parent.mkdir(parents=True, exist_ok=True)
    path.write_bytes(data)


def javap_classes(aar: bytes, work: Path) -> dict[str, str]:
    """Disassemble the token objects of the pinned AAR."""
    javap = shutil.which("javap")
    if javap is None and "JAVA_HOME" in os.environ:
        javap = str(Path(os.environ["JAVA_HOME"]) / "bin/javap")
    if javap is None:
        raise SourceError("javap not found; set JAVA_HOME")
    work.mkdir(parents=True, exist_ok=True)
    with tempfile.TemporaryDirectory(dir=work) as temporary:
        jar = Path(temporary) / "classes.jar"
        jar.write_bytes(zipfile.ZipFile(io.BytesIO(aar)).read("classes.jar"))
        return {
            name: subprocess.check_output(
                [javap, "-c", "-p", "-classpath", str(jar), f"androidx.compose.material3.tokens.{name}"],
                text=True,
            )
            for name in TOKEN_CLASSES
        }


def main() -> int:
    parser = argparse.ArgumentParser(description=__doc__)
    parser.add_argument("--check", action="store_true", help="compare, never write")
    parser.add_argument("--fetch", action="store_true", help="download missing pinned artifacts")
    parser.add_argument("--work", type=Path, default=WORK)
    parser.add_argument("--cache-root", type=Path, default=GRADLE_CACHE)
    parser.add_argument("--output", type=Path, default=OUTPUT)
    args = parser.parse_args()
    try:
        paths = {artifact: artifact_path(artifact, args.work, args.cache_root) for artifact in ARTIFACTS}
        if args.fetch:
            for artifact, path in paths.items():
                fetch(artifact, path)
        data = {
            artifact: require_sha(path.read_bytes(), artifact.sha256, artifact.name)
            for artifact, path in paths.items()
        }
        content = generate(
            data[MATERIAL3_SOURCES],
            data[UI_GRAPHICS_SOURCES],
            original.read_bytes(THEME_PATH, ROOT),
            javap_classes(data[MATERIAL3_AAR], args.work),
        ).encode("utf-8")
        if args.check:
            if not args.output.is_file() or args.output.read_bytes() != content:
                raise SourceError("Generated Material 3 colors drifted")
        else:
            args.output.parent.mkdir(parents=True, exist_ok=True)
            args.output.write_bytes(content)
    except (OSError, KeyError, SourceError, subprocess.CalledProcessError) as error:
        print(f"FAIL: {error}")
        return 1
    print(f"Original commit read: {original.ORIGINAL_COMMIT}")
    if args.check:
        print("PASS: Material 3 colors match the pinned sources and class bytes")
    else:
        print(f"Wrote {args.output}")
    return 0


if __name__ == "__main__":
    raise SystemExit(main())
