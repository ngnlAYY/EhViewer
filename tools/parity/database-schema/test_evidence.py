#!/usr/bin/env python3
"""Synthetic negative gates; all write fixtures under private lane build only."""
import copy
import hashlib
import importlib.util
import io
import shutil
import tempfile
import unittest
from contextlib import redirect_stderr, redirect_stdout
from pathlib import Path
from unittest.mock import patch

LANE = Path(__file__).resolve().parent
ROOT = LANE.parents[2]
BUILD = ROOT / 'build/database-schema'


def module(name):
    """Import explicit source script without dependency installation."""
    spec = importlib.util.spec_from_file_location(name, LANE / (name + '.py'))
    assert spec is not None and spec.loader is not None
    result = importlib.util.module_from_spec(spec)
    spec.loader.exec_module(result)
    return result


export = module('export')


def invoke(function, args, root):
    """Capture diagnostics; tests never print malicious payloads or paths."""
    stdout, stderr = io.StringIO(), io.StringIO()
    with redirect_stdout(stdout), redirect_stderr(stderr):
        code = function(args, root)
    return code, stdout.getvalue(), stderr.getvalue()


class SchemaEvidence(unittest.TestCase):
    """Actual 24-schema positive check plus corruption/drift/semantic negatives."""

    def setUp(self):
        self.directory = tempfile.TemporaryDirectory(dir=BUILD, prefix='negative-')
        self.addCleanup(self.directory.cleanup)
        self.root = Path(self.directory.name)
        files = [
            'rust/crates/ehviewer-database/src/schema/data.rs',
            str(export.LANE / 'source-hashes.json'), str(export.LANE / 'export.py'),
            str(export.LANE / 'fixtures.json'),
            str(export.LANE / export.ROOM_GENERATED),
            str(export.BUILD / 'rust-ddl.json'),
        ]
        for file in files:
            target = self.root / file
            target.parent.mkdir(parents=True, exist_ok=True)
            shutil.copyfile(ROOT / file, target)
        for file in export.source_paths():
            target = self.root / file
            target.parent.mkdir(parents=True, exist_ok=True)
            target.write_bytes(export.ORIGINAL.read_bytes(file))
        self.current_path = self.root / 'core/data/schemas/com.ehviewer.core.database.EhDatabase/25.json'

    def failure(self):
        self.assertEqual(invoke(export.main, ['--check'], self.root), (1, '', export.FAILURE))

    def mutate_replay(self, transform):
        path = self.root / export.BUILD / 'rust-ddl.json'
        emitted = export.load(path.read_bytes())
        value = next(v for v in emitted if v['name'] == 'EhDatabase' and v['version'] == 25)
        transform(value)
        path.write_bytes(export.encoded(emitted))
        self.failure()

    def test_loader_failures_are_payload_free(self):
        for raw in [b'{"private-marker":', b'\xff', b'[' * 2000]:
            with self.assertRaises(ValueError) as caught:
                export.load(raw)
            self.assertEqual(str(caught.exception), 'invalid evidence')
            self.assertTrue(caught.exception.__suppress_context__)
        self.assertEqual(set(export.VERSION_PRAGMAS), {v for versions in export.VERSIONS.values() for v in versions})
        for version, statement in export.VERSION_PRAGMAS.items():
            self.assertEqual(statement, f'PRAGMA user_version={version}')

    def test_actual_all24_positive(self):
        code, output, error = invoke(export.main, ['--check'], self.root)
        self.assertEqual((code, error), (0, ''))
        self.assertIn('24-version SQLite differential passed', output)

    def test_legacy_identity_follows_room_algorithm(self):
        database = {'entities': [
            {'tableName': 'B', 'createSql': 'CREATE TABLE `${TABLE_NAME}` (x)', 'indices': [
                {'unique': False, 'createSql': 'CREATE INDEX `i` ON `${TABLE_NAME}` (x)'}]},
            {'tableName': 'A', 'createSql': 'CREATE TABLE IF NOT EXISTS `${TABLE_NAME}` (y)', 'indices': [
                {'unique': True, 'createSql': 'CREATE UNIQUE INDEX IF NOT EXISTS `j` ON `${TABLE_NAME}` (y)'}]}]}
        # Tables sorted by name; indices in declaration order; missing IF NOT EXISTS keeps the query.
        text = export.LEGACY_SEPARATOR.join([
            'CREATE TABLE IF NOT EXISTS `A` (y)', 'CREATE TABLE `B` (x)',
            'CREATE  INDEXCREATE INDEX `i` ON `B` (x)', 'CREATE UNIQUE INDEX `j` ON `A` (y)'])
        self.assertEqual(export.LEGACY_SEPARATOR, '\u00af\\_(\u30c4)_/\u00af')
        self.assertEqual(export.legacy_identity(database), hashlib.md5(text.encode(), usedforsecurity=False).hexdigest())
        with self.assertRaises(ValueError):
            export.legacy_identity(dict(database, views=[{}]))

    def test_room_generated_identities_cross_check(self):
        path = self.root / export.LANE / export.ROOM_GENERATED
        original = export.load(path.read_bytes())
        for transform in [
            lambda v: v['records'][0].update(legacy_identity='0' * 32),
            lambda v: v['records'][0].update(identity='0' * 32),
            lambda v: v['records'].pop(0),
            lambda v: v['records'].append(copy.deepcopy(v['records'][1])),
            lambda v: v['records'][1].update(version=3),
            lambda v: v['records'][1].update(extra=True),
            lambda v: v.update(compiler='androidx.room:room-compiler:2.8.3'),
            lambda v: v.update(records={}),
        ]:
            value = copy.deepcopy(original)
            transform(value)
            path.write_bytes(export.encoded(value))
            self.failure()
        path.write_bytes(export.encoded(original))
        self.assertEqual(invoke(export.main, ['--check'], self.root)[0], 0)

    def test_empty_recovery_hashes_invalid(self):
        (self.root / export.LANE / 'source-hashes.json').write_bytes(b'')
        self.failure()

    def test_source_byte_corruption(self):
        self.current_path.write_bytes(self.current_path.read_bytes() + b' ')
        self.failure()

    def test_malformed_source_with_rebound_hash_still_rejected(self):
        self.current_path.write_bytes(b'{"private-payload":')
        inventory = self.root / export.LANE / 'source-hashes.json'
        hashes = export.load(inventory.read_bytes())
        hashes[str(self.current_path.relative_to(self.root))] = export.digest(self.current_path.read_bytes())
        inventory.write_bytes(export.encoded(hashes))
        self.failure()

    def test_schema_shape_with_rebound_hash_still_rejected(self):
        raw = export.load(self.current_path.read_bytes())
        raw['database']['entities'][0]['fields'][0]['notNull'] = 'private-payload'
        self.current_path.write_bytes(export.encoded(raw))
        inventory = self.root / export.LANE / 'source-hashes.json'
        hashes = export.load(inventory.read_bytes())
        hashes[str(self.current_path.relative_to(self.root))] = export.digest(self.current_path.read_bytes())
        inventory.write_bytes(export.encoded(hashes))
        self.failure()

    def test_missing_source_version(self):
        self.current_path.unlink()
        self.failure()

    def test_extra_source_version_no_synthetic_history(self):
        (self.current_path.parent / '1.json').write_bytes(b'{}')
        self.failure()

    def test_version_number_cannot_substitute_shared_identity(self):
        raw = export.load(self.current_path.read_bytes())
        # Original 23 and 25 share one Room identity; the version still decides.
        raw['database']['version'] = 23
        with self.assertRaises(ValueError):
            export.validate_database(raw['database'], 'EhDatabase', 25)

    def test_original_long_preserved(self):
        first = next(v for v in export.sources(self.root) if v['name'] == 'SearchDatabase' and v['version'] == 1)
        date = next(f for f in first['database']['entities'][0]['fields'] if f['columnName'] == 'date')
        self.assertEqual(date['affinity'], 'LONG')
        self.assertEqual(export.replay(first)['tables']['suggestions']['table_info'][1][2], 'LONG')

    def test_wrong_sql_nullability_fails_real_pragma_not_hash(self):
        def mutate(value):
            value['ddl'][0] = value['ddl'][0].replace('`TOKEN` TEXT NOT NULL', '`TOKEN` TEXT')
        self.mutate_replay(mutate)

    def test_identity_setup_mutation_fails_sqlite_not_hash(self):
        def mutate(value):
            value['ddl'][-1] = value['ddl'][-1].replace(value['identity'], 'f' * 32)
        self.mutate_replay(mutate)

    def test_trigger_insert_removed_fails_real_fts_match(self):
        def mutate(value):
            value['ddl'] = [q for q in value['ddl'] if 'room_fts_content_sync_GALLERIES_FTS_AFTER_INSERT' not in q]
        self.mutate_replay(mutate)

    def test_trigger_update_removed_fails_real_fts_match(self):
        def mutate(value):
            value['ddl'] = [q for q in value['ddl'] if 'room_fts_content_sync_GALLERIES_FTS_AFTER_UPDATE' not in q]
        self.mutate_replay(mutate)

    def test_trigger_delete_removed_fails_real_fts_match(self):
        def mutate(value):
            value['ddl'] = [q for q in value['ddl'] if 'room_fts_content_sync_GALLERIES_FTS_BEFORE_DELETE' not in q]
        self.mutate_replay(mutate)

    def test_fk_action_changed_fails_real_pragma(self):
        def mutate(value):
            value['ddl'] = [q.replace('ON UPDATE CASCADE ON DELETE SET NULL', 'ON UPDATE NO ACTION ON DELETE NO ACTION') for q in value['ddl']]
        self.mutate_replay(mutate)

    def test_wrong_index_column_fails_real_index_xinfo(self):
        def mutate(value):
            value['ddl'] = [q.replace('ON `DOWNLOADS` (`LABEL`)', 'ON `DOWNLOADS` (`TIME`)') for q in value['ddl']]
        self.mutate_replay(mutate)

    def test_malformed_sql_fails_real_execution(self):
        self.mutate_replay(lambda value: value['ddl'].append('private-payload is not SQL'))

    def test_descriptor_drift(self):
        self.mutate_replay(lambda value: value['database']['entities'][0]['fields'][0].update(notNull=False))

    def test_compiled_replay_missing_version(self):
        path = self.root / export.BUILD / 'rust-ddl.json'
        emitted = export.load(path.read_bytes())
        path.write_bytes(export.encoded(emitted[:-1]))
        self.failure()

    def test_compiled_replay_extra_version(self):
        path = self.root / export.BUILD / 'rust-ddl.json'
        emitted = export.load(path.read_bytes())
        emitted.append(copy.deepcopy(emitted[-1]))
        path.write_bytes(export.encoded(emitted))
        self.failure()

    def test_generated_data_drift_no_refresh(self):
        path = self.root / 'rust/crates/ehviewer-database/src/schema/data.rs'
        path.write_bytes(path.read_bytes() + b'// drift\n')
        before = path.read_bytes()
        self.failure()
        self.assertEqual(path.read_bytes(), before)

    def test_frozen_fixture_drift_no_refresh(self):
        path = self.root / export.LANE / 'fixtures.json'
        path.write_bytes(path.read_bytes() + b' ')
        before = path.read_bytes()
        self.failure()
        self.assertEqual(path.read_bytes(), before)

    def test_host_sqlite_version_string_differs_still_passes(self):
        path = self.root / export.LANE / 'fixtures.json'
        data = export.load(path.read_bytes())
        data['sqlite_version'] = '3.0.0-other'
        path.write_bytes(export.encoded(data))
        self.assertEqual(invoke(export.main, ['--check'], self.root)[0], 0)
        data['provenance'] = 'drifted'
        path.write_bytes(export.encoded(data))
        self.failure()

    def test_truncated_compiled_replay(self):
        (self.root / export.BUILD / 'rust-ddl.json').write_bytes(b'[{"private-payload":')
        self.failure()

    def test_source_read_failure_generic(self):
        with patch.object(Path, 'read_bytes', side_effect=PermissionError('private-payload/private-path')):
            self.failure()

    def test_recursion_failure_generic(self):
        with patch.object(export, 'check', side_effect=RecursionError('private-payload')):
            self.failure()

    def test_json_duplicates_nan_utf8_rejected(self):
        for raw in (b'{"k":1,"k":2}', b'{"k":NaN}', b'\xff'):
            with self.subTest(raw_length=len(raw)), self.assertRaises(ValueError):
                export.load(raw)

    def test_args_never_echo_input(self):
        self.assertEqual(invoke(export.main, ['--private-path'], self.root), (1, '', export.FAILURE))

    def test_explicit_generation_candidates_only_never_overwrite(self):
        frozen = {p: (self.root / p).read_bytes() for p in (
            'rust/crates/ehviewer-database/src/schema/data.rs', str(export.LANE / 'fixtures.json'))}
        code, _, error = invoke(export.main, ['--generate'], self.root)
        self.assertEqual((code, error), (0, ''))
        self.assertEqual(invoke(export.main, ['--generate'], self.root), (1, '', export.FAILURE))
        for path, before in frozen.items():
            self.assertEqual((self.root / path).read_bytes(), before)



if __name__ == '__main__':
    unittest.main()
