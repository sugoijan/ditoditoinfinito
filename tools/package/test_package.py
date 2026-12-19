"""The packaging script's own checks, run where nothing but the script and
the workspace's Cargo.toml is present (no other tool, no build):
`python3 -m unittest discover -s tools/package -p 'test_*.py'`."""
import hashlib
import importlib.util
import json
from pathlib import Path
import shutil
import subprocess
import sys
import tempfile
import unittest

sys.dont_write_bytecode = True
HERE = Path(__file__).resolve().parent


def alone(root):
    """package.py copied into a checkout of its own at `root`, with only a
    Cargo.toml beside it: no other tool's folder."""
    (root / 'tools/package').mkdir(parents=True)
    shutil.copy2(HERE / 'package.py', root / 'tools/package/package.py')
    (root / 'Cargo.toml').write_text('[workspace.package]\nversion = "1.2.3"\n')
    return root / 'tools/package/package.py'


def load(script):
    spec = importlib.util.spec_from_file_location('package_alone', script)
    module = importlib.util.module_from_spec(spec)
    spec.loader.exec_module(module)
    return module


class Alone(unittest.TestCase):
    def test_it_runs_with_no_other_tool_beside_it(self):
        with tempfile.TemporaryDirectory() as directory:
            script = alone(Path(directory))
            out = subprocess.run([sys.executable, '-I', str(script), 'version'],
                                 capture_output=True, text=True, check=True)
            self.assertEqual(out.stdout, '1.2.3\n')
            self.assertEqual(sorted(p.name for p in Path(directory, 'tools').iterdir()), ['package'])

    def test_its_hashes_and_json_are_the_packages(self):
        with tempfile.TemporaryDirectory() as directory:
            package = load(alone(Path(directory)))
            self.assertEqual(package.sha(b'abc'), hashlib.sha256(b'abc').hexdigest())
            value = {'b': 1, 'a': ['ü', 2]}
            self.assertEqual(package.encoded(value),
                             (json.dumps(value, ensure_ascii=False, sort_keys=True, indent=2) + '\n').encode())
            self.assertEqual(package.encoded({'z': 0, 'a': 'é'}), '{\n  "a": "é",\n  "z": 0\n}\n'.encode())

    @unittest.skipUnless(sys.platform == 'darwin', 'otool on macOS')
    def test_a_system_program_loads_only_the_systems_libraries(self):
        with tempfile.TemporaryDirectory() as directory:
            package = load(alone(Path(directory)))
            listed = package.native_dependencies(Path('/bin/ls'), 'aarch64-apple-darwin')
            self.assertTrue(listed.startswith('ls:'))
            self.assertIn('/usr/lib/libSystem', listed)

    @unittest.skipIf(sys.platform == 'win32', 'a shell script stands for the game')
    def test_the_packaged_game_is_asked_what_it_is(self):
        with tempfile.TemporaryDirectory() as directory:
            package = load(alone(Path(directory)))
            game = Path(directory, 'game')
            for answer, good in [('{"iconVariant":"dev","video":false}', True),
                                 ('{"enabled":false}', False)]:
                game.write_text(f"#!/bin/sh\n[ \"$1\" = --package-info ] || exit 9\necho '{answer}'\n")
                game.chmod(0o755)
                if good:
                    package.check_app(game, None)
                else:
                    with self.assertRaises(ValueError):
                        package.check_app(game, None)


if __name__ == '__main__':
    unittest.main()
