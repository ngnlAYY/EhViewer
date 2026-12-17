#!/usr/bin/env python3
"""Room 2.8.4 open delegates of EhDatabase and SearchDatabase, bound to KSP output.

Everything comes verbatim from the KSP-generated EhDatabase_Impl.kt and
SearchDatabase_Impl.kt (build outputs, not committed: their SHA-256 and the
extracted data are frozen in delegates.json): the RoomOpenDelegate version and
hashes, createAllTables, onCreate/onOpen/onPreMigrate/onPostMigrate,
onValidateSchema's expected TableInfo/FtsTableInfo and the invalidation
tracker's tables and shadow map. Any generated line the extractor does not
recognize fails closed.

  --check   verify frozen evidence and generated Rust (re-extracting when --build-root has KSP output)
  --write   re-extract from KSP output under --build-root and rewrite delegates.json and the Rust data

The KSP output exists only in a build of ORIGINAL_COMMIT's core/data (parity/tools/original.py):
check that commit out elsewhere, build it with Gradle and pass that directory as --build-root.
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
LANE = Path('tools/parity/room-delegate')
EVIDENCE = LANE / 'delegates.json'
RUST = Path('rust/crates/ehviewer-database/src/delegate/data.rs')
KSP = Path('core/data/build/generated/ksp/android/androidMain/kotlin/com/ehviewer/core/database')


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

COMPILER = 'androidx.room:room-compiler:2.8.4'
DATABASES = (('EhDatabase', 'EH'), ('SearchDatabase', 'SEARCH'))
ESCAPES = {'\\': '\\', '"': '"', '$': '$', "'": "'", 'n': '\n', 't': '\t', 'r': '\r'}
STRING = r'"((?:[^"\\]|\\.)*)"'
LIST = r'listOf\(((?:"(?:[^"\\]|\\.)*"(?:, )?)*)\)'
EXEC = re.compile(r'^connection\.execSQL\(' + STRING + r'\)$')
DELEGATE = re.compile(r'object : RoomOpenDelegate\((\d+), ' + STRING + ', ' + STRING + r'\) \{')
TABLE_PATTERNS = {
    'columns': re.compile(r'^val _columns(\w+): MutableMap<String, TableInfo\.Column> = mutableMapOf\(\)$'),
    'column': re.compile(
        r'^_columns(\w+)\.put\(' + STRING + r', TableInfo\.Column\(' + STRING + ', ' + STRING
        + r', (true|false), (-?\d+), (null|' + STRING + r'), TableInfo\.CREATED_FROM_ENTITY\)\)$'
    ),
    'foreign_keys': re.compile(r'^val _foreignKeys(\w+): MutableSet<TableInfo\.ForeignKey> = mutableSetOf\(\)$'),
    'foreign_key': re.compile(
        r'^_foreignKeys(\w+)\.add\(TableInfo\.ForeignKey\(' + STRING + ', ' + STRING + ', ' + STRING
        + ', ' + LIST + ', ' + LIST + r'\)\)$'
    ),
    'indices': re.compile(r'^val _indices(\w+): MutableSet<TableInfo\.Index> = mutableSetOf\(\)$'),
    'index': re.compile(
        r'^_indices(\w+)\.add\(TableInfo\.Index\(' + STRING + r', (true|false), ' + LIST + ', ' + LIST + r'\)\)$'
    ),
    'info': re.compile(
        r'^val _info(\w+): TableInfo = TableInfo\(' + STRING + r', _columns(\w+), _foreignKeys(\w+), _indices(\w+)\)$'
    ),
    'existing': re.compile(r'^val _existing(\w+): TableInfo = (?:tableInfoRead|read)\(connection, ' + STRING + r'\)$'),
    'fts_columns': re.compile(r'^val _columns(\w+): MutableSet<String> = mutableSetOf\(\)$'),
    'fts_column': re.compile(r'^_columns(\w+)\.add\(' + STRING + r'\)$'),
    'fts_info': re.compile(r'^val _info(\w+): FtsTableInfo = FtsTableInfo\(' + STRING + r', _columns(\w+), ' + STRING + r'\)$'),
    'fts_existing': re.compile(
        r'^val _existing(\w+): FtsTableInfo = (?:ftsTableInfoRead|read)\(connection, ' + STRING + r'\)$'
    ),
    'compare': re.compile(r'^if \(!_info(\w+)\.equals\(_existing(\w+)\)\) \{$'),
    'message': re.compile(r'^\|(\w+)\(([\w.]+)\)\.$'),
}
MESSAGE_LINES = {
    'return RoomOpenDelegate.ValidationResult(false, """',
    '| Expected:',
    '|""".trimMargin() + _info{v} + """',
    '|',
    '| Found:',
    '|""".trimMargin() + _existing{v})',
    '}',
}


def fail(message: str) -> None:
    raise SystemExit(f'room-delegate: {message}')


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
            if char == '$':
                fail('Kotlin string template in generated code')
            out.append(char)
            index += 1
    return ''.join(out)


def strings(raw: str) -> list[str]:
    return [kotlin_string(item) for item in re.findall(STRING, raw)]


def body(text: str, signature: str) -> list[str]:
    """Trimmed lines of one generated method body (its braces balance per line)."""
    start = text.index(signature)
    lines = text[start:].split('\n')
    if not lines[0].rstrip().endswith('{'):
        fail(f'unexpected signature line for {signature}')
    depth, out = 1, []
    for line in lines[1:]:
        stripped = line.strip()
        depth += stripped.count('{') - stripped.count('}')
        if depth == 0:
            return [entry for entry in out if entry]
        out.append(stripped)
    fail(f'unterminated {signature}')
    return []


def statements(lines: list[str], allowed: set[str] = frozenset()) -> list[str]:
    out = []
    for line in lines:
        if line in allowed:
            continue
        match = EXEC.match(line)
        if not match:
            fail('unrecognized generated statement')
        out.append(kotlin_string(match.group(1)))
    return out


def validation(lines: list[str]) -> list[dict]:
    entities, tables = [], {}
    for line in lines:
        if line == 'return RoomOpenDelegate.ValidationResult(true, null)':
            continue
        if any(line == template.replace('{v}', variable) for template in MESSAGE_LINES for variable in tables):
            continue
        for kind, pattern in TABLE_PATTERNS.items():
            match = pattern.match(line)
            if match:
                break
        else:
            fail('unrecognized onValidateSchema line')
        groups = match.groups()
        if kind in ('columns', 'fts_columns'):
            tables[groups[0]] = {'columns': [], 'foreign_keys': [], 'indices': [], 'fts_columns': []}
        elif kind == 'column':
            variable, key, column, column_type, not_null, position, default, default_text = groups
            if key != column:
                fail('column map key differs from its name')
            tables[variable]['columns'].append({
                'name': kotlin_string(column),
                'type': kotlin_string(column_type),
                'not_null': not_null == 'true',
                'primary_key_position': int(position),
                'default_value': None if default == 'null' else kotlin_string(default_text),
            })
        elif kind == 'foreign_key':
            tables[groups[0]]['foreign_keys'].append({
                'reference_table': kotlin_string(groups[1]),
                'on_delete': kotlin_string(groups[2]),
                'on_update': kotlin_string(groups[3]),
                'columns': strings(groups[4]),
                'reference_columns': strings(groups[5]),
            })
        elif kind == 'index':
            tables[groups[0]]['indices'].append({
                'name': kotlin_string(groups[1]),
                'unique': groups[2] == 'true',
                'columns': strings(groups[3]),
                'orders': strings(groups[4]),
            })
        elif kind == 'fts_column':
            tables[groups[0]]['fts_columns'].append(kotlin_string(groups[1]))
        elif kind == 'info':
            variable, name, *refs = groups
            if any(ref != variable for ref in refs):
                fail('TableInfo built from another table\'s parts')
            entry = tables[variable]
            entities.append({
                'kind': 'table', 'variable': variable, 'name': kotlin_string(name), 'entity': None,
                'columns': entry['columns'], 'foreign_keys': entry['foreign_keys'], 'indices': entry['indices'],
            })
        elif kind == 'fts_info':
            variable, name, ref, create = groups
            if ref != variable:
                fail('FtsTableInfo built from another table\'s columns')
            entities.append({
                'kind': 'fts', 'variable': variable, 'name': kotlin_string(name), 'entity': None,
                'columns': tables[variable]['fts_columns'], 'create_sql': kotlin_string(create),
            })
        elif kind in ('existing', 'fts_existing'):
            if groups[0] != entities[-1]['variable'] or kotlin_string(groups[1]) != entities[-1]['name']:
                fail('existing info read for another table')
        elif kind == 'compare':
            if groups[0] != groups[1] or groups[0] != entities[-1]['variable']:
                fail('comparison of different tables')
        elif kind == 'message':
            if groups[0] != entities[-1]['name'] or entities[-1]['entity'] is not None:
                fail('validation message names another table')
            entities[-1]['entity'] = groups[1]
    for entity in entities:
        if entity['entity'] is None:
            fail('table without a validation message')
        del entity['variable']
    return entities


def tracker(text: str) -> dict:
    lines = body(text, 'protected override fun createInvalidationTracker(): InvalidationTracker {')
    shadows, tables = [], None
    for line in lines:
        if line in ('val _shadowTablesMap: MutableMap<String, String> = mutableMapOf()',
                    'val _viewTables: MutableMap<String, Set<String>> = mutableMapOf()'):
            continue
        shadow = re.match(r'^_shadowTablesMap\.put\(' + STRING + ', ' + STRING + r'\)$', line)
        created = re.match(r'^return InvalidationTracker\(this, _shadowTablesMap, _viewTables, (.*)\)$', line)
        if shadow:
            shadows.append([kotlin_string(shadow.group(1)), kotlin_string(shadow.group(2))])
        elif created and tables is None:
            tables = strings(created.group(1))
        else:
            fail('unrecognized invalidation tracker line')
    return {'tables': tables, 'shadows': shadows}


def extract(text: str) -> dict:
    delegate = DELEGATE.search(text)
    if not delegate:
        fail('RoomOpenDelegate constructor not found')
    on_open = body(text, 'public override fun onOpen(connection: SQLiteConnection) {')
    if on_open[-1:] != ['internalInitInvalidationTracker(connection)']:
        fail('onOpen does not end with the tracker initialization')
    open_statements = statements(on_open[:-1])
    if open_statements not in ([], ['PRAGMA foreign_keys = ON']):
        fail('unrecognized onOpen statements')
    pre = body(text, 'public override fun onPreMigrate(connection: SQLiteConnection) {')
    if pre not in ([], ['dropFtsSyncTriggers(connection)']):
        fail('unrecognized onPreMigrate')
    if body(text, 'public override fun onCreate(connection: SQLiteConnection) {'):
        fail('onCreate is not empty')
    return {
        'version': int(delegate.group(1)),
        'identity_hash': kotlin_string(delegate.group(2)),
        'legacy_identity_hash': kotlin_string(delegate.group(3)),
        'create_all_tables': statements(body(text, 'public override fun createAllTables(connection: SQLiteConnection) {')),
        'foreign_keys_on_open': bool(open_statements),
        'drops_fts_sync_triggers': bool(pre),
        'post_migrate': statements(body(text, 'public override fun onPostMigrate(connection: SQLiteConnection) {')),
        'expected': validation(body(
            text,
            'public override fun onValidateSchema(connection: SQLiteConnection): RoomOpenDelegate.ValidationResult {',
        )),
        'tracker': tracker(text),
    }


def ksp_files() -> dict[str, str] | None:
    if BUILD_ROOT is None:
        return None
    paths = {database: BUILD_ROOT / KSP / f'{database}_Impl.kt' for database, _ in DATABASES}
    if not all(path.is_file() for path in paths.values()):
        return None
    return {database: path.read_text(encoding='utf-8') for database, path in paths.items()}


def evidence(ksp: dict[str, str]) -> dict:
    return {
        'compiler': COMPILER,
        'sources': {
            f'{KSP}/{database}_Impl.kt': hashlib.sha256(text.encode()).hexdigest()
            for database, text in sorted(ksp.items())
        },
        'delegates': {database: extract(text) for database, text in sorted(ksp.items())},
    }


def rust_string(value: str) -> str:
    """JSON string escapes equal Rust's for every character except controls."""
    if any(ord(char) < 0x20 or char == '\x7f' for char in value):
        fail('control character in generated data')
    return json.dumps(value, ensure_ascii=False)


def rust_strings(values: list[str]) -> str:
    return '&[' + ', '.join(rust_string(value) for value in values) + ']'


def rust_entity(entity: dict) -> list[str]:
    if entity['kind'] == 'fts':
        return [
            '    Expected::Fts(FtsTableInfo {',
            f"        name: {rust_string(entity['name'])},",
            f"        entity: {rust_string(entity['entity'])},",
            f"        columns: {rust_strings(entity['columns'])},",
            f"        create_sql: {rust_string(entity['create_sql'])},",
            '    }),',
        ]
    lines = [
        '    Expected::Table(TableInfo {',
        f"        name: {rust_string(entity['name'])},",
        f"        entity: {rust_string(entity['entity'])},",
        '        columns: &[',
    ]
    for column in entity['columns']:
        default = 'None' if column['default_value'] is None else f"Some({rust_string(column['default_value'])})"
        lines += [
            '            Column {',
            f"                name: {rust_string(column['name'])},",
            f"                column_type: {rust_string(column['type'])},",
            f"                not_null: {str(column['not_null']).lower()},",
            f"                primary_key_position: {column['primary_key_position']},",
            f'                default_value: {default},',
            '            },',
        ]
    lines.append('        ],')
    lines.append('        foreign_keys: &[')
    for key in entity['foreign_keys']:
        lines += [
            '            ForeignKey {',
            f"                reference_table: {rust_string(key['reference_table'])},",
            f"                on_delete: {rust_string(key['on_delete'])},",
            f"                on_update: {rust_string(key['on_update'])},",
            f"                columns: {rust_strings(key['columns'])},",
            f"                reference_columns: {rust_strings(key['reference_columns'])},",
            '            },',
        ]
    lines.append('        ],')
    lines.append('        indices: &[')
    for index in entity['indices']:
        lines += [
            '            Index {',
            f"                name: {rust_string(index['name'])},",
            f"                unique: {str(index['unique']).lower()},",
            f"                columns: {rust_strings(index['columns'])},",
            f"                orders: {rust_strings(index['orders'])},",
            '            },',
        ]
    lines += ['        ],', '    }),']
    return lines


def rust_data(delegates: dict) -> bytes:
    lines = [
        '//! Generated by tools/parity/room-delegate/export.py; do not edit.',
        '',
        'use super::{Column, Delegate, Expected, ForeignKey, FtsTableInfo, Index, TableInfo};',
        '',
    ]
    for database, constant in DATABASES:
        delegate = delegates[database]
        shadows = ', '.join(f'({rust_string(a)}, {rust_string(b)})' for a, b in delegate['tracker']['shadows'])
        lines += [
            f'/// `{database}_Impl`\'s open delegate and tracker arguments.',
            f'pub(super) static {constant}: Delegate = Delegate {{',
            f"    version: {delegate['version']},",
            f"    identity_hash: {rust_string(delegate['identity_hash'])},",
            f"    legacy_identity_hash: {rust_string(delegate['legacy_identity_hash'])},",
            f"    create_all_tables: {rust_strings(delegate['create_all_tables'])},",
            f"    foreign_keys_on_open: {str(delegate['foreign_keys_on_open']).lower()},",
            f"    drops_fts_sync_triggers: {str(delegate['drops_fts_sync_triggers']).lower()},",
            f"    post_migrate: {rust_strings(delegate['post_migrate'])},",
            f'    expected: {constant}_EXPECTED,',
            f"    tracked_tables: {rust_strings(delegate['tracker']['tables'])},",
            f'    shadow_tables: &[{shadows}],',
            '};',
            '',
            f'static {constant}_EXPECTED: &[Expected] = &[',
        ]
        for entity in delegate['expected']:
            lines += rust_entity(entity)
        lines += ['];', '']
    source = '\n'.join(lines)
    return subprocess.run(
        ['rustfmt', '--edition=2024', '--emit=stdout', '--quiet'],
        input=source.encode(), capture_output=True, check=True,
    ).stdout


def check() -> list[str]:
    notes = []
    frozen = json.loads((ROOT / EVIDENCE).read_text(encoding='utf-8'))
    if frozen['compiler'] != COMPILER:
        fail('compiler changed')
    ksp = ksp_files()
    if ksp is None:
        notes.append('KSP output absent: frozen delegates used')
    else:
        if evidence(ksp) != frozen:
            fail('KSP output differs from the frozen evidence')
        notes.append(f'{len(ksp)} KSP open delegates re-extracted and equal')
    if (ROOT / RUST).read_bytes() != rust_data(frozen['delegates']):
        fail('generated Rust differs from the frozen evidence')
    counts = ', '.join(f"{name} {len(data['expected'])}" for name, data in frozen['delegates'].items())
    notes.append(f'expected tables ({counts}); Rust data matches')
    return notes


def write() -> None:
    ksp = ksp_files()
    if ksp is None:
        fail('KSP output is required to write evidence')
    data = evidence(ksp)
    (ROOT / EVIDENCE).write_text(json.dumps(data, indent=1, ensure_ascii=False) + '\n', encoding='utf-8')
    (ROOT / RUST).parent.mkdir(parents=True, exist_ok=True)
    (ROOT / RUST).write_bytes(rust_data(data['delegates']))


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
        print('room-delegate: evidence and Rust data written')
    else:
        for note in check():
            print(f'room-delegate: {note}')
    return 0


if __name__ == '__main__':
    sys.exit(main())
