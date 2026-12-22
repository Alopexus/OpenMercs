"""release.json drives the release tools, and every copy it cannot drive is caught."""
import json
from pathlib import Path
import re
import shutil
import tempfile
import unittest

import settings

ROOT = Path(__file__).resolve().parents[2]


class SettingsTests(unittest.TestCase):
    def setUp(self):
        scratch = tempfile.TemporaryDirectory()
        self.addCleanup(scratch.cleanup)
        self.root = Path(scratch.name)
        self.files = {file for file, _, _ in settings.written(settings.load())}
        for file in self.files | {settings.FILE} | {f for f, _ in settings.SOURCE.values()}:
            (self.root/file).parent.mkdir(parents=True, exist_ok=True)
            shutil.copyfile(ROOT/file, self.root/file)

    def read(self, file):
        return (self.root/file).read_text(encoding='utf8')

    def edit(self, file, old, new):
        self.assertIn(old, self.read(file))
        (self.root/file).write_text(self.read(file).replace(old, new, 1), encoding='utf8', newline='\n')

    def test_the_tree_agrees(self):
        self.assertEqual(settings.disagreements(), [])

    def test_every_written_copy_is_checked(self):
        now = settings.load()
        for file, pattern, value in settings.written(now):
            text = self.read(file)
            changed = re.sub(pattern, lambda m: m[1]+str(value)+'9'+m[3], text)
            self.assertNotEqual(changed, text, file)
            (self.root/file).write_text(changed, encoding='utf8', newline='\n')
            self.assertTrue([p for p in settings.disagreements(self.root) if p.startswith(file)], file)
            (self.root/file).write_text(text, encoding='utf8', newline='\n')
        self.assertEqual(settings.disagreements(self.root), [])

    def test_the_next_version_is_one_command(self):
        now = settings.load()
        version = '.'.join(now.core.split('.')[:2] + [str(int(now.core.split('.')[2])+1)])
        settings.advance(self.root, version)
        after = settings.load(self.root)
        self.assertEqual((after.version, after.sequence), (version, now.sequence+1))
        self.assertEqual(after.rehearse_from, (now.version, now.rehearse_from[1]))
        self.assertEqual(settings.disagreements(self.root), [])
        self.assertEqual(self.read(settings.FILE).count('\n'), (ROOT/settings.FILE).read_text().count('\n'))
        for file in self.files:
            self.assertNotEqual(self.read(file), (ROOT/file).read_text(encoding='utf8'), file) if (
                'java' not in file) else None

    def test_neither_number_goes_back(self):
        now = settings.load()
        for version, sequence in ((now.version, None), ('0.9.9', None), ('9.0.0', now.sequence), ('9.0', None)):
            with self.assertRaises(ValueError):
                settings.advance(self.root, version, sequence)
        self.assertEqual(self.read(settings.FILE), (ROOT/settings.FILE).read_text(encoding='utf8'))

    def test_a_new_ruleset_is_taken_from_the_game(self):
        now = settings.load()
        self.edit('crates/mercs-campaign/src/save.rs', f'RULESET_VERSION: u16 = {now.rules};',
                  f'RULESET_VERSION: u16 = {now.rules+1};')
        self.assertEqual(len(settings.disagreements(self.root)), 1)
        settings.sync(self.root)
        self.assertEqual(settings.load(self.root).rules, now.rules+1)
        self.assertEqual(settings.disagreements(self.root), [])

    def test_a_file_that_moved_stops_the_change_before_anything_is_written(self):
        self.edit('.github/workflows/promote.yml', "inputs.tag == '", "inputs.other == '")
        before = {file: self.read(file) for file in self.files | {settings.FILE}}
        with self.assertRaises(ValueError):
            settings.advance(self.root, '9.9.9')
        self.assertEqual(before, {file: self.read(file) for file in before})

    def test_invalid_settings_are_refused(self):
        good = json.loads(self.read(settings.FILE))
        for change in (dict(version='1.0'), dict(sequence='5'), dict(rules=0), dict(extra=1),
                       dict(rehearse_from=dict(version=good['version'], sequence=1)),
                       dict(rehearse_from=dict(version='1.0.0', sequence=good['sequence']))):
            (self.root/settings.FILE).write_text(json.dumps(dict(good, **change)), encoding='utf8')
            with self.assertRaises(ValueError):
                settings.load(self.root)

    def test_no_tool_carries_its_own_number(self):
        now = settings.load()
        managed = {'.github/workflows/promote.yml', '.github/workflows/release.yml'}
        number = re.compile(rf'(?<![\d.]){re.escape(now.version)}(?![\d.])|\b{now.sequence}\b')
        tools = [p for folder in ('tools/release', 'tools/android', '.github/workflows')
                 for p in (ROOT/folder).iterdir()
                 if p.suffix in ('.py', '.sh', '.ps1', '.yml', '.cs') and not p.name.startswith('test_')
                 and p.name != 'settings.py']
        self.assertGreater(len(tools), 20)
        found = {p.relative_to(ROOT).as_posix(): len(number.findall(p.read_text(encoding='utf8'))) for p in tools}
        self.assertEqual({f for f, n in found.items() if n}, managed)
        self.assertEqual({found[f] for f in managed}, {1})


if __name__ == '__main__':
    unittest.main()
