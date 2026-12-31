#!/usr/bin/env python3
"""Room 2.8.4 migration steps for EhDatabase and SearchDatabase, bound to their sources.

Auto-migration statements come verbatim from the KSP-generated
`*_AutoMigration_*_Impl.kt` (build outputs, not committed: their SHA-256 and the
extracted steps are frozen in migrations.json). Spec `onPostMigrate` bodies and
the manual `Schema17to18` are transcribed below from DatabaseMigrations.kt, whose
SHA-256 is frozen too, so any source edit fails closed until re-transcribed.

  --check   verify frozen evidence and generated Rust (re-extracting when --build-root has KSP output)
  --write   re-extract from KSP output under --build-root and rewrite migrations.json and the Rust data

DatabaseMigrations.kt and Database.kt are read from ORIGINAL_COMMIT (parity/tools/original.py).
The KSP output exists only in a build of ORIGINAL_COMMIT's core/data: check that commit out
elsewhere, build it with Gradle and pass that directory as --build-root.
"""

import argparse
import hashlib
import importlib.util
import json
import re
import subprocess
import sys
from pathlib import Path

ROOT = Path(__file__).resolve().parents[3]
LANE = Path('tools/parity/room-migrations')
EVIDENCE = LANE / 'migrations.json'
RUST = Path('rust/crates/ehviewer-database/src/migrations/data.rs')
KSP = Path('core/data/build/generated/ksp/android/androidMain/kotlin/com/ehviewer/core/database')
SPECS = Path('core/data/src/commonMain/kotlin/com/ehviewer/core/database/DatabaseMigrations.kt')
DECLARATIONS = Path('core/data/src/commonMain/kotlin/com/ehviewer/core/database/Database.kt')
COMPILER = 'androidx.room:room-compiler:2.8.4'
def _original():
    """Load tools/parity/tools/original.py (no packages under tools/parity/)."""
    spec = importlib.util.spec_from_file_location('original', ROOT / 'tools/parity/tools/original.py')
    assert spec is not None and spec.loader is not None
    module = importlib.util.module_from_spec(spec)
    spec.loader.exec_module(module)
    return module


ORIGINAL = _original()
# A checkout of ORIGINAL_COMMIT whose core/data was built (KSP output); set by --build-root.
BUILD_ROOT: Path | None = None

NAMES = {'EhDatabase': 'Eh', 'SearchDatabase': 'Search'}
IMPL = re.compile(r'^(EhDatabase|SearchDatabase)_AutoMigration_(\d+)_(\d+)_Impl\.kt$')
CALL = re.compile(
    r'connection\.execSQL\("((?:[^"\\]|\\.)*)"\)'
    r'|foreignKeyCheck\(connection, "((?:[^"\\]|\\.)*)"\)'
    r'|(callback\.onPostMigrate\(connection\))'
)
CALLBACK = re.compile(r'private val callback: AutoMigrationSpec = (\w+)\(\)')
ESCAPES = {'\\': '\\', '"': '"', '$': '$', "'": "'", 'n': '\n', 't': '\t', 'r': '\r'}

# GalleryInfo.NOT_FAVORITED (core/common GalleryInfo.kt), interpolated by Schema12to13.
NOT_FAVORITED = -2


def fail(message: str) -> None:
    raise SystemExit(f'room-migrations: {message}')


def digest(path: Path) -> str:
    return hashlib.sha256(ORIGINAL.read_bytes(str(path))).hexdigest()


def kotlin_string(raw: str) -> str:
    out, index = [], 0
    while index < len(raw):
        char = raw[index]
        if char == '\\':
            escaped = raw[index + 1]
            if escaped not in ESCAPES:
                fail('unsupported Kotlin escape')
            out.append(ESCAPES[escaped])
            index += 2
        else:
            out.append(char)
            index += 1
    return ''.join(out)


def sql(statements):
    return [{'sql': statement} for statement in statements]


def schema4to5():
    tables = ['DOWNLOADS', 'HISTORY', 'LOCAL_FAVORITES']
    prefixes = ['https://ehgt.org/', 'https://s.exhentai.org/t/', 'https://exhentai.org/t/']
    return sql(
        f"UPDATE {table} SET thumb = SUBSTR(thumb ,LENGTH('{prefix}') + 1) WHERE thumb LIKE '{prefix}%'"
        for table in tables
        for prefix in prefixes
    )


def schema10to11():
    tables = ['QUICK_SEARCH', 'DOWNLOAD_LABELS', 'DOWNLOADS']
    return sql(
        f'UPDATE {table} SET POSITION = (SELECT COUNT(*) FROM {table} T WHERE T.TIME < {table}.TIME)'
        for table in tables
    )


def schema12to13():
    tables = ['HISTORY', 'DOWNLOADS', 'LOCAL_FAVORITES']
    return sql(
        'INSERT OR IGNORE INTO GALLERIES '
        'SELECT GID, TOKEN, TITLE, TITLE_JPN, THUMB, CATEGORY, POSTED, UPLOADER, RATING, SIMPLE_LANGUAGE, '
        f'{"FAVORITE_SLOT" if index == 0 else NOT_FAVORITED} FROM {table}'
        for index, table in enumerate(tables)
    )


# AutoMigrationSpec.onPostMigrate bodies; specs without one keep the empty default.
SPEC_BODIES = {
    'Schema4to5': schema4to5,
    'Schema6to7': list,
    'Schema9to10': lambda: sql(['UPDATE HISTORY SET FAVORITE_SLOT = FAVORITE_SLOT - 2']),
    'Schema10to11': schema10to11,
    'Schema11to12': list,
    'Schema12to13': schema12to13,
    'Schema13to14': list,
    'Schema18to19': list,
    'Schema20to21': lambda: sql(["INSERT INTO GalleryFts(GalleryFts) VALUES('rebuild')"]),
    'Schema21to22': list,
    'Schema24to25': list,
}

# Schema17to18.migrate.
SCHEMA_17_TO_18 = [
    'CREATE TABLE IF NOT EXISTS `_new_GALLERIES` (`GID` INTEGER NOT NULL, `TOKEN` TEXT NOT NULL, '
    '`TITLE` TEXT, `TITLE_JPN` TEXT, `THUMB` TEXT, `CATEGORY` INTEGER NOT NULL, `POSTED` TEXT, '
    '`UPLOADER` TEXT, `RATING` REAL NOT NULL, `SIMPLE_LANGUAGE` TEXT, `FAVORITE_SLOT` INTEGER NOT NULL, '
    'PRIMARY KEY(`GID`))',
    'INSERT INTO `_new_GALLERIES` (`GID`,`TOKEN`,`TITLE`,`TITLE_JPN`,`THUMB`,`CATEGORY`,`POSTED`,'
    '`UPLOADER`,`RATING`,`SIMPLE_LANGUAGE`,`FAVORITE_SLOT`) SELECT `GID`,`TOKEN`,`TITLE`,`TITLE_JPN`,'
    '`THUMB`,`CATEGORY`,`POSTED`,`UPLOADER`,`RATING`,`SIMPLE_LANGUAGE`,`FAVORITE_SLOT` FROM `GALLERIES` '
    'WHERE `TOKEN` IS NOT NULL',
    'DROP TABLE `GALLERIES`',
    'ALTER TABLE `_new_GALLERIES` RENAME TO `GALLERIES`',
]


def transcription_matches_source() -> None:
    """Every SQL template literal of DatabaseMigrations.kt appears in a transcription."""
    source = ORIGINAL.read_bytes(str(SPECS)).decode('utf-8')
    expanded = '\n'.join(
        step['sql'] for body in SPEC_BODIES.values() for step in body()
    ) + '\n' + '\n'.join(SCHEMA_17_TO_18)
    for literal in re.findall(r'execSQL\("((?:[^"\\]|\\.)*)"\)', source):
        text = kotlin_string(literal)
        if '$' not in text and text not in expanded:
            fail('a DatabaseMigrations.kt statement is not transcribed')
    for literal in ('https://ehgt.org/', 'https://s.exhentai.org/t/', 'https://exhentai.org/t/'):
        if f'"{literal}"' not in source:
            fail('Schema4to5 prefixes changed')
    specs = set(re.findall(r'class (Schema\d+to\d+) : AutoMigrationSpec', source))
    if specs != set(SPEC_BODIES):
        fail('AutoMigrationSpec classes changed')


def frozen_matches_transcription(migrations: list[dict]) -> None:
    """The frozen steps of every spec end with its transcription, which Room runs last."""
    frozen = {m['spec']: m['steps'] for m in migrations if m['spec']}
    if set(frozen) != {*SPEC_BODIES, 'Schema17to18'}:
        fail('frozen specs differ from the transcriptions')
    if frozen['Schema17to18'] != sql(SCHEMA_17_TO_18):
        fail('frozen Schema17to18 steps differ from the transcription')
    for name, body in SPEC_BODIES.items():
        steps = body()
        if frozen[name][len(frozen[name]) - len(steps):] != steps:
            fail(f'frozen {name} steps differ from the transcription')


def extract(files: dict[str, str]) -> list[dict]:
    migrations = []
    for name, text in sorted(files.items()):
        match = IMPL.match(name)
        database, start, end = match.group(1), int(match.group(2)), int(match.group(3))
        callback = CALLBACK.search(text)
        steps = []
        body = text[text.index('override fun migrate'):]
        lines = body.split('\n')[1:]
        close = next(index for index, line in enumerate(lines) if line.strip() == '}')
        for line in lines[:close]:
            if line.strip() and not CALL.fullmatch(line.strip()):
                fail('unrecognized auto-migration statement')
        body = '\n'.join(lines[:close])
        for statement, table, post in CALL.findall(body):
            if statement:
                steps.append({'sql': kotlin_string(statement)})
            elif table:
                steps.append({'foreign_key_check': kotlin_string(table)})
            elif post:
                if callback is None:
                    fail('onPostMigrate without a spec')
                steps.extend(SPEC_BODIES[callback.group(1)]())
        migrations.append({
            'database': database,
            'from': start,
            'to': end,
            'kind': 'auto',
            'spec': callback.group(1) if callback else None,
            'source': f'{KSP}/{name}',
            'steps': steps,
        })
    migrations.append({
        'database': 'EhDatabase',
        'from': 17,
        'to': 18,
        'kind': 'manual',
        'spec': 'Schema17to18',
        'source': str(SPECS),
        'steps': sql(SCHEMA_17_TO_18),
    })
    migrations.sort(key=lambda m: (m['database'], m['from'], m['to']))
    return migrations


def ksp_files() -> dict[str, str] | None:
    if BUILD_ROOT is None or not (BUILD_ROOT / KSP).is_dir():
        return None
    directory = BUILD_ROOT / KSP
    files = {path.name: path.read_text(encoding='utf-8') for path in directory.iterdir() if IMPL.match(path.name)}
    return files or None


def declared() -> set[tuple[str, int, int]]:
    """AutoMigration declarations plus the manual 17->18.

    ehviewer-storage runs Schema17to18 from the Rust data. The class must be
    declared once; the frozen hash of DatabaseMigrations.kt binds its body.
    """
    text = ORIGINAL.read_bytes(str(DECLARATIONS)).decode('utf-8')
    pairs = set()
    for block, name in re.findall(r'(@Database\((?:.|\n)*?\))\s*(?:@\w+(?:\([^)]*\))?\s*)*abstract class (\w+)', text):
        for start, end in re.findall(r'AutoMigration\(from = (\d+), to = (\d+)', block):
            pairs.add((name, int(start), int(end)))
    if ORIGINAL.read_bytes(str(SPECS)).decode('utf-8').count('class Schema17to18 : Migration(17, 18)') != 1:
        fail('Schema17to18 declaration changed')
    pairs.add(('EhDatabase', 17, 18))
    return pairs


def rust_string(value: str) -> str:
    """JSON string escapes equal Rust's for every character except controls."""
    if any(ord(char) < 0x20 or char == '\x7f' for char in value):
        fail('control character in a migration statement')
    return json.dumps(value, ensure_ascii=False)


def rust_data(migrations: list[dict]) -> bytes:
    lines = [
        '//! Generated by tools/parity/room-migrations/export.py; do not edit.',
        '',
        'use super::{Migration, Step};',
        '',
    ]
    for database, constant in (('EhDatabase', 'EH'), ('SearchDatabase', 'SEARCH')):
        lines.append(f'/// Every `{database}` migration, ordered by start version.')
        lines.append(f'pub(super) static {constant}: &[Migration] = &[')
        for migration in (m for m in migrations if m['database'] == database):
            lines.append('    Migration {')
            lines.append(f"        from: {migration['from']},")
            lines.append(f"        to: {migration['to']},")
            lines.append('        steps: &[')
            for step in migration['steps']:
                if 'sql' in step:
                    lines.append(f"            Step::Sql({rust_string(step['sql'])}),")
                else:
                    lines.append(f"            Step::ForeignKeyCheck({rust_string(step['foreign_key_check'])}),")
            lines.append('        ],')
            lines.append('    },')
        lines.append('];')
        lines.append('')
    source = '\n'.join(lines)
    formatted = subprocess.run(
        ['rustfmt', '--edition=2024', '--emit=stdout', '--quiet'],
        input=source.encode(), capture_output=True, check=True,
    ).stdout
    return formatted


def evidence(migrations: list[dict], ksp: dict[str, str]) -> dict:
    return {
        'compiler': COMPILER,
        'sources': {
            str(SPECS): digest(SPECS),
            str(DECLARATIONS): digest(DECLARATIONS),
            **{f'{KSP}/{name}': hashlib.sha256(text.encode()).hexdigest() for name, text in sorted(ksp.items())},
        },
        'migrations': migrations,
    }


def check() -> list[str]:
    notes = []
    transcription_matches_source()
    frozen = json.loads((ROOT / EVIDENCE).read_text(encoding='utf-8'))
    if frozen['compiler'] != COMPILER:
        fail('compiler changed')
    for path in (SPECS, DECLARATIONS):
        if frozen['sources'][str(path)] != digest(path):
            fail(f'{path.name} changed since the frozen transcription')
    pairs = {(m['database'], m['from'], m['to']) for m in frozen['migrations']}
    if pairs != declared():
        fail('declared migrations differ from the frozen steps')
    frozen_matches_transcription(frozen['migrations'])
    ksp = ksp_files()
    if ksp is None:
        notes.append('KSP output absent: frozen auto-migration steps used')
    else:
        if evidence(extract(ksp), ksp) != frozen:
            fail('KSP output differs from the frozen evidence')
        notes.append(f'{len(ksp)} KSP auto-migrations re-extracted and equal')
    if (ROOT / RUST).read_bytes() != rust_data(frozen['migrations']):
        fail('generated Rust differs from the frozen evidence')
    notes.append(f"{len(frozen['migrations'])} migrations; Rust data matches")
    return notes


def write() -> None:
    transcription_matches_source()
    ksp = ksp_files()
    if ksp is None:
        fail('KSP output is required to write evidence')
    migrations = extract(ksp)
    if {(m['database'], m['from'], m['to']) for m in migrations} != declared():
        fail('declared migrations differ from the KSP output')
    data = evidence(migrations, ksp)
    (ROOT / EVIDENCE).write_text(json.dumps(data, indent=1, ensure_ascii=False) + '\n', encoding='utf-8')
    (ROOT / RUST).parent.mkdir(parents=True, exist_ok=True)
    (ROOT / RUST).write_bytes(rust_data(migrations))


def main(argv=None) -> int:
    parser = argparse.ArgumentParser(description=__doc__.splitlines()[0])
    mode = parser.add_mutually_exclusive_group(required=True)
    mode.add_argument('--check', action='store_true')
    mode.add_argument('--write', action='store_true')
    parser.add_argument('--build-root', type=Path,
                        help='checkout of ORIGINAL_COMMIT with core/data built (KSP output); '
                             'required by --write, optional re-extraction check for --check')
    args = parser.parse_args(argv)
    global BUILD_ROOT
    BUILD_ROOT = args.build_root
    if args.write:
        write()
        print('room-migrations: evidence and Rust data written')
    else:
        for note in check():
            print(f'room-migrations: {note}')
    return 0


if __name__ == '__main__':
    sys.exit(main())
