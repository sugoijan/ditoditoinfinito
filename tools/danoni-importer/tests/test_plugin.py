"""The plugin's folder (build.py plugin) from a synthetic bundle: never
prepares, builds or imports anything."""
import importlib.util
from pathlib import Path
import sys
import tempfile
import tomllib
import unittest
from unittest import mock

sys.dont_write_bytecode = True
ROOT = Path(__file__).resolve().parents[1]
sys.path.insert(0, str(ROOT))
spec = importlib.util.spec_from_file_location("importer_build_plugin", ROOT / "build.py")
build = importlib.util.module_from_spec(spec)
spec.loader.exec_module(build)
from notices import encoded, sha

TARGET = 'aarch64-apple-darwin'


def bundle(root, target=TARGET):
    """A bundle as prepare stages it, its bytes synthetic."""
    (root / 'bin').mkdir(parents=True)
    (root / 'bin/ddi-danoni-importer').write_bytes(b'synthetic program')
    (root / 'runtime/notices').mkdir(parents=True)
    (root / 'runtime/notices/manifest.json').write_bytes(
        encoded({'redistributionApproved': True, 'packagesWithoutCollectedText': []}))
    (root / 'runtime/manifest.json').write_bytes(b'{"synthetic": true}')
    manifest = {'schema': 'ddi-danoni-app-bundle/1', 'protocolVersion': 1, 'target': target,
                'executable': 'bin/ddi-danoni-importer', 'artifacts': build.inventory(root)}
    manifest['id'] = sha(encoded(manifest))
    (root / 'manifest.json').write_bytes(encoded(manifest))
    return root


class Plugin(unittest.TestCase):
    def setUp(self):
        self.folder = tempfile.TemporaryDirectory()
        self.root = Path(self.folder.name)

    def tearDown(self):
        self.folder.cleanup()

    def test_the_folder_holds_its_manifest_program_runtime_and_notices(self):
        source = bundle(self.root / 'bundle')
        made = build.plugin_folder(source, self.root / 'out', TARGET, '0.1.0')
        self.assertEqual(made, self.root / 'out/danoni')
        files = sorted(p.relative_to(made).as_posix() for p in made.rglob('*') if p.is_file())
        self.assertEqual(files, ['bin/aarch64-macos/ddi-danoni-importer', 'bundle.json', 'plugin.toml',
                                 'runtime/manifest.json', 'runtime/notices/manifest.json'])
        self.assertEqual((made / 'bin/aarch64-macos/ddi-danoni-importer').read_bytes(), b'synthetic program')
        self.assertEqual((made / 'bundle.json').read_bytes(), (source / 'manifest.json').read_bytes())
        manifest = tomllib.loads((made / 'plugin.toml').read_text(encoding='utf-8'))
        self.assertEqual(manifest['id'], 'danoni')
        self.assertEqual(manifest['executable'], 'ddi-danoni-importer')
        self.assertEqual(manifest['capabilities'], ['input', 'fetch', 'managed'])
        self.assertEqual(manifest['inputs'], ['url'])
        self.assertEqual(manifest['reach'], 'keep')
        self.assertEqual(manifest['protocol'], [1])
        self.assertEqual(manifest['version'], '0.1.0')
        self.assertEqual([p.name for p in (self.root / 'out').iterdir()], ['danoni'], 'no work folder left')

    def test_the_manifest_is_the_one_the_real_process_test_runs(self):
        # tests/plugin.rs runs the program under the game's plugin host with
        # this manifest, the helper's own version in it.
        version = build.plugin_version()
        test = (ROOT / 'tests/plugin.rs').read_text(encoding='utf-8')
        self.assertIn('const MANIFEST: &str = r#"' + build.plugin_manifest(version) + '"#;', test)
        cargo = tomllib.loads((ROOT / 'Cargo.toml').read_text())
        self.assertEqual(version, cargo['package']['version'])

    def test_the_game_names_each_target_as_rust_does(self):
        self.assertEqual(build.plugin_platform('aarch64-apple-darwin'), 'aarch64-macos')
        self.assertEqual(build.plugin_platform('x86_64-apple-darwin'), 'x86_64-macos')
        self.assertEqual(build.plugin_platform('x86_64-unknown-linux-gnu'), 'x86_64-linux')
        with self.assertRaises(ValueError):
            build.plugin_platform('x86_64-pc-windows-msvc')

    def test_the_folder_it_made_before_is_replaced(self):
        source = bundle(self.root / 'bundle')
        made = build.plugin_folder(source, self.root / 'out', TARGET, '0.1.0')
        (made / 'stale').write_bytes(b'from before')
        again = build.plugin_folder(source, self.root / 'out', TARGET, '0.2.0')
        self.assertEqual(again, made)
        self.assertFalse((made / 'stale').exists())
        self.assertEqual(tomllib.loads((made / 'plugin.toml').read_text(encoding='utf-8'))['version'], '0.2.0')
        self.assertEqual([p.name for p in (self.root / 'out').iterdir()], ['danoni'], 'no work folder left')

    def test_by_default_for_this_machine_into_the_checkouts_target(self):
        self.assertEqual(build.PLUGIN_OUTPUT, ROOT.parents[1] / 'target/plugins')
        with mock.patch.object(build, 'host_target', return_value=TARGET), \
                mock.patch.object(build, 'prepare', return_value=(self.root / 'b', 'id', 'digest')) as prepare, \
                mock.patch.object(build, 'plugin_folder', return_value='made') as folder, \
                mock.patch.object(build, 'PLUGIN_OUTPUT', self.root / 'plugins'):
            self.assertEqual(build.plugin(), 'made')
        plugins = (self.root / 'plugins').resolve()
        prepare.assert_called_once_with(TARGET, plugins / '.stage')
        self.assertEqual(folder.call_args.args[1:3], (plugins, TARGET))

    def test_never_over_a_folder_nor_from_a_changed_or_foreign_bundle(self):
        source = bundle(self.root / 'bundle')
        (self.root / 'out/danoni').mkdir(parents=True)
        (self.root / 'out/danoni/keep').write_bytes(b'the player\'s')
        with self.assertRaises(ValueError):
            build.plugin_folder(source, self.root / 'out', TARGET, '0.1.0')
        self.assertEqual((self.root / 'out/danoni/keep').read_bytes(), b'the player\'s')
        # Its marks alone are not enough: another plugin's manifest, or a
        # link to a folder of the command's, is refused too.
        (self.root / 'out/danoni/bundle.json').write_bytes(b'{}')
        (self.root / 'out/danoni/plugin.toml').write_text('id = "other"\n', encoding='utf-8')
        with self.assertRaises(ValueError):
            build.plugin_folder(source, self.root / 'out', TARGET, '0.1.0')
        self.assertEqual((self.root / 'out/danoni/keep').read_bytes(), b'the player\'s')
        made = build.plugin_folder(source, self.root / 'mine', TARGET, '0.1.0')
        (self.root / 'linked').mkdir()
        (self.root / 'linked/danoni').symlink_to(made, target_is_directory=True)
        with self.assertRaises(ValueError):
            build.plugin_folder(source, self.root / 'linked', TARGET, '0.1.0')
        self.assertTrue((made / 'plugin.toml').is_file())
        with self.assertRaises(ValueError):
            build.plugin_folder(source, self.root / 'other', 'x86_64-unknown-linux-gnu', '0.1.0')
        (source / 'runtime/extra').write_bytes(b'untracked')
        with self.assertRaises(ValueError):
            build.plugin_folder(source, self.root / 'third', TARGET, '0.1.0')
        self.assertFalse((self.root / 'third/danoni').exists())
        with self.assertRaises(ValueError):
            build.plugin_manifest('1"\nreach = "rooms')


if __name__ == '__main__':
    unittest.main()
