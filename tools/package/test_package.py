"""The packaging script's own checks, run where nothing but the script and
the workspace's Cargo.toml is present (no other tool, no build):
`python3 -m unittest discover -s tools/package -p 'test_*.py'`."""
import argparse
from contextlib import redirect_stderr, redirect_stdout
import hashlib
import importlib.util
import io
import itertools
import json
from pathlib import Path
import shutil
import subprocess
import sys
import tempfile
import types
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
            game, no_helper = Path(directory, 'game'), Path(directory, 'helper')
            package.check_paths = lambda *_: None
            for answer, good in [('{"iconVariant":"dev","video":false}', True),
                                 ('{"enabled":false}', False)]:
                game.write_text(f"#!/bin/sh\n[ \"$1\" = --package-info ] || exit 9\necho '{answer}'\n")
                game.chmod(0o755)
                if good:
                    package.check_app(Path(directory), game, no_helper)
                else:
                    with self.assertRaises(ValueError):
                        package.check_app(Path(directory), game, no_helper)


class Source(unittest.TestCase):
    """The checkout a package says it was made from (`source`)."""

    def recorded(self, package, root):
        with redirect_stderr(io.StringIO()) as log:
            value = package.source(root)
        self.assertNotIn(str(root), package.encoded(value).decode() + log.getvalue())
        return value

    @unittest.skipUnless(shutil.which('git'), 'git')
    def test_the_commit_is_recorded_and_whether_the_checkout_was_clean(self):
        with tempfile.TemporaryDirectory() as directory:
            root = Path(directory)
            package = load(alone(root))
            def git(*asked):
                return subprocess.run(
                    ['git', '-c', 'user.name=a', '-c', 'user.email=a@example.invalid', '-c', 'commit.gpgsign=false',
                     '-c', 'core.hooksPath=', *asked], cwd=root, check=True, capture_output=True, text=True).stdout
            git('init', '-q')
            self.assertEqual(self.recorded(package, root),
                             {'commit': None, 'clean': None, 'unknown': 'git failed with status 128'})
            (root / '.gitignore').write_text('/target\n')
            git('add', '-A')
            git('commit', '-q', '-m', 'One')
            clean = {'commit': git('rev-parse', 'HEAD').strip(), 'clean': True}
            self.assertRegex(clean['commit'], r'^[0-9a-f]{40,64}$')
            self.assertEqual(self.recorded(package, root), clean)
            # What Git ignores is no change; a file it does not know is.
            (root / 'target').mkdir()
            (root / 'target/ddi').write_text('')
            self.assertEqual(self.recorded(package, root), clean)
            (root / 'new').write_text('')
            self.assertEqual(self.recorded(package, root), {**clean, 'clean': False})
            (root / 'new').unlink()
            (root / 'Cargo.toml').write_text('')
            self.assertEqual(self.recorded(package, root), {**clean, 'clean': False})
            # Sources unpacked inside a checkout are not that checkout's.
            (root / 'target/game').mkdir()
            self.assertEqual(self.recorded(package, root / 'target/game')['unknown'], 'not a Git checkout')

    def test_a_folder_without_git_says_so(self):
        with tempfile.TemporaryDirectory() as directory:
            root = Path(directory)
            package = load(alone(root))
            unknown = {'commit': None, 'clean': None}
            self.assertEqual(self.recorded(package, root), {**unknown, 'unknown': 'not a Git checkout'})
            (root / '.git').mkdir()
            def missing(*_, **__):
                raise FileNotFoundError
            package.subprocess = types.SimpleNamespace(run=missing, CalledProcessError=subprocess.CalledProcessError)
            self.assertEqual(self.recorded(package, root), {**unknown, 'unknown': 'git not found'})


# `readelf --dyn-syms --wide` as GNU binutils writes it for an x86_64
# executable: needed (UND) symbols of several glibc versions, a defined
# one, other libraries' versions and GLIBC_PRIVATE, which are no glibc
# release.
LISTING = """
Symbol table '.dynsym' contains 9 entries:
   Num:    Value          Size Type    Bind   Vis      Ndx Name
     0: 0000000000000000     0 NOTYPE  LOCAL  DEFAULT  UND 
     1: 0000000000000000     0 FUNC    GLOBAL DEFAULT  UND memcpy@GLIBC_2.14 (2)
     2: 0000000000000000     0 FUNC    GLOBAL DEFAULT  UND __libc_start_main@GLIBC_2.34 (3)
     3: 0000000000000000     0 FUNC    GLOBAL DEFAULT  UND __isoc23_strtol@GLIBC_2.38 (4)
     4: 0000000000000000     0 FUNC    GLOBAL DEFAULT  UND pthread_create@GLIBC_2.34 (3)
     5: 0000000000000000     0 FUNC    GLOBAL DEFAULT  UND free@GLIBC_2.2.5 (5)
     6: 0000000000000000     0 FUNC    GLOBAL DEFAULT  UND _Unwind_Resume@GCC_3.0 (6)
     7: 0000000000000000     0 FUNC    GLOBAL DEFAULT  UND __libc_dlopen_mode@GLIBC_PRIVATE (7)
     8: 0000000000001040    42 FUNC    GLOBAL DEFAULT   14 ddi_entry@@GLIBC_9.9
     9: 0000000000000000     0 NOTYPE  WEAK   DEFAULT  UND __gmon_start__
"""

# The same table where no needed symbol is versioned (a static or a
# musl executable).
UNVERSIONED = """
Symbol table '.dynsym' contains 2 entries:
   Num:    Value          Size Type    Bind   Vis      Ndx Name
     0: 0000000000000000     0 NOTYPE  LOCAL  DEFAULT  UND 
     1: 0000000000000000     0 FUNC    GLOBAL DEFAULT  UND memcpy
"""

# `readelf --dyn-syms --version-info --wide` (review 7): the symbols need
# nothing past 2.34, the version-needs section (`.gnu.version_r`) more: a
# release no symbol names and `GLIBC_ABI_DT_RELR` (glibc 2.36's, linked
# in by `-z pack-relative-relocs`); the symbols' versions and another
# library's needs are listed too, and read as before.
NEEDS = """
Symbol table '.dynsym' contains 4 entries:
   Num:    Value          Size Type    Bind   Vis      Ndx Name
     0: 0000000000000000     0 NOTYPE  LOCAL  DEFAULT  UND 
     1: 0000000000000000     0 FUNC    GLOBAL DEFAULT  UND memcpy@GLIBC_2.14 (2)
     2: 0000000000000000     0 FUNC    GLOBAL DEFAULT  UND __libc_start_main@GLIBC_2.34 (3)
     3: 0000000000000000     0 FUNC    GLOBAL DEFAULT  UND _Unwind_Resume@GCC_3.0 (4)

Version symbols section '.gnu.version' contains 4 entries:
 Addr: 0x0000000000000556  Offset: 0x00000556  Link: 6 (.dynsym)
  000:   0 (*local*)       2 (GLIBC_2.14)    3 (GLIBC_2.34)    4 (GCC_3.0)

Version needs section '.gnu.version_r' contains 2 entries:
 Addr: 0x0000000000000568  Offset: 0x00000568  Link: 7 (.dynstr)
  000000: Version: 1  File: libgcc_s.so.1  Cnt: 1
  0x0010:   Name: GCC_3.0  Flags: none  Version: 4
  0x0020: Version: 1  File: libc.so.6  Cnt: 5
  0x0030:   Name: GLIBC_ABI_DT_RELR  Flags: none  Version: 7
  0x0040:   Name: GLIBC_2.35  Flags: none  Version: 6
  0x0050:   Name: GLIBC_PRIVATE  Flags: none  Version: 5
  0x0060:   Name: GLIBC_2.34  Flags: none  Version: 3
  0x0070:   Name: GLIBC_2.14  Flags: none  Version: 2
"""


@unittest.skipIf(sys.platform == 'win32', 'a shell script stands for readelf')
class Glibc(unittest.TestCase):
    """The glibc a Linux package needs, read from canned readelf output (no
    Linux run): a shell script stands for readelf and prints the file it is
    given, which stands for the executable."""

    def setUp(self):
        self.directory = tempfile.TemporaryDirectory()
        self.root = Path(self.directory.name)
        self.package = load(alone(self.root))
        self.readelf = self.script(
            'readelf', '[ "$1 $2 $3" = "--dyn-syms --version-info --wide" ] || exit 9\ncat "$4"')

    def tearDown(self):
        self.directory.cleanup()

    def script(self, name, body):
        path = self.root / name
        path.write_text(f'#!/bin/sh\n{body}\n')
        path.chmod(0o755)
        return str(path)

    def binary(self, name, listing):
        path = self.root / name
        path.write_text(listing)
        return path

    def report(self, binaries, limit=None, tool=None):
        with redirect_stderr(io.StringIO()) as log:
            value = self.package.glibc_report(binaries, limit, tool or self.readelf)
        return value, log.getvalue()

    def test_the_needed_versions_are_read_with_their_symbols(self):
        needs = self.package.glibc_needs(LISTING)
        self.assertEqual(sorted(needs), [(2, 2, 5), (2, 14), (2, 34), (2, 38)])
        self.assertEqual(needs[(2, 34)], ['__libc_start_main@GLIBC_2.34', 'pthread_create@GLIBC_2.34'])
        self.assertEqual(needs[(2, 38)], ['__isoc23_strtol@GLIBC_2.38'])
        self.assertEqual(self.package.glibc_needs(UNVERSIONED), {})
        # An older readelf writes no version index after the name.
        self.assertEqual(self.package.glibc_needs('  1: 0 0 FUNC GLOBAL DEFAULT UND memcpy@GLIBC_2.14\n'),
                         {(2, 14): ['memcpy@GLIBC_2.14']})

    def test_a_version_needed_and_on_no_symbol_is_read(self):
        needs = self.package.glibc_needs(NEEDS)
        self.assertEqual(sorted(needs), [(2, 14), (2, 34), (2, 35), (2, 36)])
        self.assertEqual(needs[(2, 34)], ['__libc_start_main@GLIBC_2.34'])
        self.assertEqual(needs[(2, 35)], ['GLIBC_2.35'])
        self.assertEqual(needs[(2, 36)], ['GLIBC_ABI_DT_RELR'])
        value, log = self.report({'ddi': self.binary('ddi', NEEDS)})
        self.assertEqual(value, {'highest': '2.36', 'binaries': {'ddi': '2.36'}})
        self.assertIn('glibc: ddi needs GLIBC_2.36', log)
        with self.assertRaises(ValueError) as refused:
            self.report({'ddi': self.binary('ddi', NEEDS)}, (2, 34))
        self.assertIn('ddi (GLIBC_2.35, GLIBC_ABI_DT_RELR)', str(refused.exception))

    def test_the_highest_version_is_recorded_and_logged(self):
        value, log = self.report({'ddi': self.binary('ddi', LISTING),
                                  'video/ddi-video-helper': self.binary('helper', LISTING.replace('2.38', '2.17'))})
        self.assertEqual(value, {'highest': '2.38', 'binaries': {'ddi': '2.38', 'video/ddi-video-helper': '2.34'}})
        self.assertIn('glibc: ddi needs GLIBC_2.38', log)
        self.assertIn('glibc: video/ddi-video-helper needs GLIBC_2.34', log)
        self.assertIn('glibc: the package needs GLIBC_2.38 or newer', log)
        # As PACKAGE.json writes it.
        self.assertIn('"highest": "2.38"', self.package.encoded({'glibc': value}).decode())

    def test_an_executable_needing_no_versioned_symbol(self):
        value, log = self.report({'ddi': self.binary('ddi', UNVERSIONED)})
        self.assertEqual(value, {'highest': None, 'binaries': {'ddi': None}})
        self.assertIn('glibc: ddi needs no versioned glibc symbol', log)
        # A limit is held by what needs nothing.
        self.assertEqual(self.report({'ddi': self.binary('ddi', UNVERSIONED)}, (2, 17))[0]['highest'], None)

    def test_a_missing_or_failing_readelf_leaves_it_unmeasured(self):
        ddi = {'ddi': self.binary('ddi', LISTING)}
        missing = str(self.root / 'no-readelf-here')
        value, log = self.report(ddi, tool=missing)
        self.assertEqual(value, {'highest': None, 'binaries': None, 'unmeasured': f'{missing} not found'})
        self.assertIn('glibc: not measured', log)
        failing = self.script('broken-readelf', 'exit 1')
        value, _ = self.report(ddi, tool=failing)
        self.assertEqual(value['unmeasured'], f'{failing} failed with status 1')
        # A limit that cannot be checked refuses the package.
        with self.assertRaisesRegex(ValueError, 'cannot be checked'):
            self.report(ddi, (2, 39), missing)

    def test_the_limit_met_passes(self):
        ddi = {'ddi': self.binary('ddi', LISTING)}
        for limit in [(2, 38), (2, 39), (3, 0)]:
            self.assertEqual(self.report(ddi, limit)[0]['highest'], '2.38')

    def test_the_limit_exceeded_names_the_symbols_over_it(self):
        binaries = {'ddi': self.binary('ddi', LISTING),
                    'video/ddi-video-helper': self.binary('helper', LISTING.replace('2.38', '2.17'))}
        with self.assertRaises(ValueError) as refused:
            self.report(binaries, (2, 33))
        message = str(refused.exception)
        self.assertIn('needs glibc 2.38, newer than --max-glibc 2.33', message)
        self.assertIn('ddi (__libc_start_main@GLIBC_2.34, pthread_create@GLIBC_2.34, __isoc23_strtol@GLIBC_2.38)',
                      message)
        self.assertIn('video/ddi-video-helper (__libc_start_main@GLIBC_2.34, pthread_create@GLIBC_2.34)', message)
        self.assertNotIn('memcpy', message)
        with self.assertRaises(ValueError) as refused:
            self.report(binaries, (2, 34))
        self.assertNotIn('video/ddi-video-helper', str(refused.exception))
        self.assertIn('ddi (__isoc23_strtol@GLIBC_2.38)', str(refused.exception))

    def test_the_limit_option_reads_versions(self):
        self.assertEqual(self.package.glibc_limit('2.35'), (2, 35))
        self.assertEqual(self.package.glibc_limit('2.2.5'), (2, 2, 5))
        for bad in ['2', '2.', 'x.y', '', 'GLIBC_2.35']:
            with self.assertRaises(argparse.ArgumentTypeError):
                self.package.glibc_limit(bad)



class MacSigning(unittest.TestCase):
    """How the `.app` is signed (`macos_app`), with codesign, xattr and the
    icon's and languages' builds stood in for: the commands it would run,
    recorded. By default exactly the commands it always ran; with the
    hardened runtime, those with `--options runtime` and the game's
    entitlements."""

    def signed(self, hardened, helper=True):
        package = load(HERE / 'package.py')
        ran = []
        # The module's own subprocess, replaced for this module alone.
        package.subprocess = types.SimpleNamespace(run=lambda command, **_: ran.append(command))
        package.macos_icon = lambda destination, variant='release': Path(destination).write_bytes(b'')
        package.languages = lambda: {'languages': ['en', 'ja']}
        package.minimum_macos = lambda executables: '11.0'
        with tempfile.TemporaryDirectory() as directory:
            source = Path(directory, 'folder')
            (source / 'assets').mkdir(parents=True)
            (source / 'ddi').write_bytes(b'game')
            (source / 'PACKAGE.json').write_text('{"iconVariant": "release"}')
            if helper:
                (source / 'video').mkdir()
                (source / 'video/ddi-video-helper').write_bytes(b'helper')
            app = Path(directory, 'Dito Dito Infinito.app')
            package.macos_app(source, app, hardened) if hardened is not None else package.macos_app(source, app)
            return [[c.replace(str(app), '<app>') for c in command] for command in ran
                    if command[0] == 'codesign'], package

    def test_by_default_it_is_signed_as_it_always_was(self):
        helper = '<app>/Contents/Helpers/video/ddi-video-helper'
        before = [
            ['codesign', '--force', '--sign', '-', '--identifier', 'dev.sugoijan.ditoditoinfinito.video-helper', helper],
            ['codesign', '--force', '--sign', '-', '<app>'],
            ['codesign', '--verify', '--deep', '--strict', '--verbose=2', '<app>'],
        ]
        for hardened in [None, False]:
            self.assertEqual(self.signed(hardened)[0], before)
        self.assertEqual(self.signed(None, helper=False)[0], before[1:])

    def test_the_hardened_runtime_signs_with_the_game_s_entitlements(self):
        ran, package = self.signed(True)
        helper = '<app>/Contents/Helpers/video/ddi-video-helper'
        self.assertEqual(ran, [
            ['codesign', '--force', '--sign', '-', '--identifier', 'dev.sugoijan.ditoditoinfinito.video-helper',
             '--options', 'runtime', helper],
            ['codesign', '--force', '--sign', '-', '--options', 'runtime', '--entitlements',
             str(package.ENTITLEMENTS), '<app>'],
            ['codesign', '--verify', '--deep', '--strict', '--verbose=2', '<app>'],
        ])

    def test_the_entitlements_are_a_property_list_of_the_fewest(self):
        import plistlib
        with (HERE / 'macos/ddi.entitlements').open('rb') as file:
            entitlements = plistlib.load(file)
        # What the game was found to need under the hardened runtime: none
        # of the exceptions (no JIT, no unsigned memory, no other team's
        # libraries, no DYLD variables, no microphone or camera).
        self.assertEqual(entitlements, {})

    def test_a_package_for_another_system_refuses_the_flag(self):
        package = load(HERE / 'package.py')
        with tempfile.TemporaryDirectory() as directory:
            def folder(app, output, *_):
                output.mkdir(parents=True)
                (output / 'PACKAGE.json').write_text('{"target": "x86_64-unknown-linux-gnu"}')
                return output
            package.folder = folder
            with self.assertRaisesRegex(ValueError, 'macOS packages only'):
                package.dist(Path(directory, 'ddi'), Path(directory, 'out'), hardened=True)


class BuildersFolders(unittest.TestCase):
    """No package names the folders of the computer it was built on: what
    the build is told, and what the packaged binaries are asked. No
    compiler runs."""

    def test_the_build_s_sources_are_named_alike_everywhere(self):
        package = load(HERE / 'package.py')
        asked = {'-vV': 'rustc 1.2.3\nbinary: rustc\ncommit-hash: 0123abcd\nhost: x\n',
                 '--print': '/home/me/.rustup/toolchains/stable\n'}
        package.subprocess = types.SimpleNamespace(
            check_output=lambda command, **_: asked[command[1]])
        library = f"--remap-path-prefix={Path('/home/me/.rustup/toolchains/stable/lib/rustlib/src/rust')}=/rustc/0123abcd"
        root = Path('/home/me/game')
        for env, cargo in [({}, Path.home() / '.cargo'), ({'CARGO_HOME': '/opt/cargo'}, Path('/opt/cargo'))]:
            self.assertEqual(package.remapping(env, root), [
                f'--remap-path-prefix={root}=/ddi', f'--remap-path-prefix={cargo}=/cargo', library])

    def test_the_build_keeps_the_flags_it_had(self):
        import tomllib
        package = load(HERE / 'package.py')
        command, flags = ['cargo', 'build'], ['--remap-path-prefix=/home/a "b"\\ü=/ddi', '-Cx']
        def told(env):
            before = dict(env)
            with tempfile.TemporaryDirectory() as directory:
                # Not this computer's own configuration.
                result = package.with_flags(command, {'CARGO_HOME': directory, **env}, 'some-target', flags,
                                            Path(directory))
            self.assertEqual(env, before)
            result[1].pop('CARGO_HOME')
            return result
        # Cargo joins its configuration's with these.
        plain, env = told({'PATH': 'x'})
        self.assertEqual((plain[:3], env), (command + ['--config'], {'PATH': 'x'}))
        self.assertEqual(tomllib.loads(plain[3]), {'target': {'some-target': {'rustflags': flags}}})
        # An environment's replace the configuration's: these go after them.
        self.assertEqual(told({'RUSTFLAGS': '-D  warnings'}),
                         (command, {'RUSTFLAGS': '-D  warnings',
                                    'CARGO_ENCODED_RUSTFLAGS': '\x1f'.join(['-D', 'warnings', *flags])}))
        self.assertEqual(told({'RUSTFLAGS': '-Cno', 'CARGO_ENCODED_RUSTFLAGS': '--cfg\x1fa b'}),
                         (command, {'RUSTFLAGS': '-Cno',
                                    'CARGO_ENCODED_RUSTFLAGS': '\x1f'.join(['--cfg', 'a b', *flags])}))

    def test_flags_that_cargo_would_leave_out_are_refused(self):
        package = load(HERE / 'package.py')
        def told(root, env):
            return package.with_flags(['cargo', 'build'], {'CARGO_HOME': str(root / 'cargo'), **env},
                                      'some-new-target', ['-Cx'], root / 'above/game')
        build = '[build]\nrustflags = ["-Clink-arg=-L/opt"]\n'
        for at in ['above/game/.cargo/config.toml', 'above/.cargo/config', 'cargo/config.toml']:
            with tempfile.TemporaryDirectory() as directory:
                root = Path(directory)
                (root / 'above/game').mkdir(parents=True)
                file = root / at
                file.parent.mkdir(exist_ok=True)
                # None at all, and one no Cargo run there reads.
                file.write_text('[build]\njobs = 4\nrustflags = []\n')
                (root / 'config.toml').write_text(build)
                self.assertEqual(told(root, {'CARGO_BUILD_RUSTFLAGS': ' '})[0][2], '--config')
                with self.assertRaises(ValueError) as refused:
                    told(root, {'CARGO_BUILD_RUSTFLAGS': '-Cz'})
                self.assertIn('build.rustflags (CARGO_BUILD_RUSTFLAGS)', str(refused.exception))
                file.write_text(build)
                with self.assertRaises(ValueError) as refused:
                    told(root, {})
                said = str(refused.exception)
                self.assertIn(f'build.rustflags ({file})', said)
                self.assertIn('target.some-new-target.rustflags or in CARGO_TARGET_SOME_NEW_TARGET_RUSTFLAGS', said)
                # As it says: with the target's own, Cargo joins those.
                told(root, {'CARGO_TARGET_SOME_NEW_TARGET_RUSTFLAGS': '-Cz'})
                file.write_text(build + '[target.some-new-target]\nrustflags = ["-Cy"]\n')
                told(root, {})
                file.write_text(build)
                # Cargo reads neither where the environment has flags.
                self.assertIn('CARGO_ENCODED_RUSTFLAGS', told(root, {'RUSTFLAGS': '-Cz'})[1])
                # One that another file includes.
                file.write_text('include = ["one.toml", {path = "two.toml", optional = true}]\n')
                file.with_name('one.toml').write_text('')
                told(root, {})
                file.with_name('two.toml').write_text(build)
                with self.assertRaisesRegex(ValueError, 'two.toml'):
                    told(root, {})

    def test_every_spelling_of_the_builder_s_home_is_seen(self):
        package = load(HERE / 'package.py')
        windows, unix = r'C:\Users\me', '/Users/me'
        for home, text, said in [
                (unix, '/Users/me/b.rs', '~/b.rs'),
                (unix, '/users/ME/b.rs', '~/b.rs'),
                (unix, r'\/Users\/me\/b.rs', r'~\/b.rs'),
                (unix, '/Users/me', '~'),
                (unix, '/USERS/Me', '~'),
                (unix, '/Users/me:/usr/bin', '~'),
                (unix, 'in /Users/me.', '~'),
                ('/Users/Zoë', '/users/zoË/b.rs', '~/b.rs'),
                (windows, r'C:\Users\me\b.rs', r'~\b.rs'),
                (windows, r'c:/users/me/b.rs', '~/b.rs'),
                (windows, r'C:\\Users\\me\\b.rs', r'~\\b.rs'),
                (windows, '--prefix=/c/Users/me/b', '~/b'),
                (windows, '/C/users/ME', '~'),
                (windows, r'\\?\C:\Users\me', '~')]:
            for encoding in ['utf-8', 'utf-16-le']:
                for before, after in [('', ''), ('\0', '\0'), ('x', '\0/Users/other/x')]:
                    data = (before + text + after).encode(encoding)
                    # At an odd place too, for the two-byte one.
                    for data in [data, b'\1' + data]:
                        self.assertEqual(package.paths_in(data, [(home, '~')]), [said], (text, encoding))
        # What is not text after it is no part of its name.
        self.assertEqual(package.paths_in(b'/Users/me\xff\xfe', [(unix, '~')]), ['~'])

    def test_a_longer_name_that_begins_like_it_is_another_s(self):
        package = load(HERE / 'package.py')
        for home, text in [
                ('/Users/me', '/Users/metoo'),
                ('/Users/me', '/Users/metoo/x'),
                ('/Users/me', '/Users/me-too/x'),
                ('/Users/me', '/Users/me_2'),
                ('/Users/me', '/Users/me.old/x'),
                ('/Users/me', '/Users/meé/x'),
                ('/Users/me', '/Users/m'),
                ('/Users/me', '/cargo/registry/src/a.rs'),
                (r'C:\Users\me', r'C:\Users\metoo\x'),
                (r'C:\Users\me', r'D:\Users\me\x'),
                (r'C:\Users\me', '/c/Users/metoo')]:
            for encoding in ['utf-8', 'utf-16-le']:
                self.assertEqual(package.paths_in(f'\0{text}\0'.encode(encoding), [(home, '~')]), [], text)

    def test_a_folder_beside_one_whose_name_begins_its_own_is_seen(self):
        package = load(HERE / 'package.py')
        home, checkout, cargo = ('/home/dev', '~'), ('/home/dev2/ddi', '<checkout>'), ('/home/dev-cargo', '<cargo>')
        for folders in itertools.permutations([home, checkout, cargo]):
            for text, said in [
                    ('/home/dev2/ddi/crates/app/src/main.rs', ['<checkout>/crates/app/src/main.rs']),
                    ('/home/dev-cargo/registry/a.rs', ['<cargo>/registry/a.rs']),
                    ('/home/dev/a.rs', ['~/a.rs']),
                    # Nobody's, though the home's name begins it.
                    ('/home/dev2/other', []),
                    ('/home/dev2/ddi2/a.rs', [])]:
                for encoding in ['utf-8', 'utf-16-le']:
                    self.assertEqual(package.paths_in(f'\0{text}\0'.encode(encoding), folders), said,
                                     (text, encoding, folders))
        # One in another is said by the longer of the two.
        for folders in itertools.permutations([('/opt/cargo', '<cargo>'), ('/opt/cargo/src/ddi', '<checkout>')]):
            self.assertEqual(package.paths_in(b'/opt/cargo/src/ddi/a.rs', folders), ['<checkout>/a.rs'])
            self.assertEqual(package.paths_in(b'/opt/cargo/src/ddi2/a.rs', folders), ['<cargo>/src/ddi2/a.rs'])

    def test_the_folders_looked_for_are_the_builder_s(self):
        package = load(HERE / 'package.py')
        home, game = Path('/home/me'), Path('/data/game')
        def looked_for(env, home, root):
            return package.builders_folders(env, home, root)
        inside = {'CARGO_HOME': '/home/me/.cargo'}
        self.assertEqual(looked_for(inside, home, home / 'game'), [(home, '~')])
        self.assertEqual(looked_for(inside, home, game), [(home, '~'), (game, '<checkout>')])
        self.assertEqual(looked_for({'CARGO_HOME': '/opt/cargo'}, home, game),
                         [(home, '~'), (game, '<checkout>'), (Path('/opt/cargo'), '<cargo>')])
        # Cargo's home in the checkout is looked for with it.
        self.assertEqual(looked_for({'CARGO_HOME': 'cargo'}, home, game), [(home, '~'), (game, '<checkout>')])
        # A folder of one name is nobody's, and everything is in a home
        # that is the file system's root.
        self.assertEqual(looked_for({'CARGO_HOME': '/cargo'}, home, Path('/src')), [(home, '~')])
        self.assertEqual(looked_for({'CARGO_HOME': '/opt/cargo'}, Path('/'), game),
                         [(game, '<checkout>'), (Path('/opt/cargo'), '<cargo>')])

    def test_every_file_of_a_package_is_looked_into(self):
        package = load(HERE / 'package.py')
        folders = [('/Users/me', '~'), ('/data/game', '<checkout>')]
        clean = b'\x00/cargo/registry/src/a.rs\x00/Users/metoo/x\x00/data/games\x00\xff'
        names = ['Contents/MacOS/ddi', 'Contents/Resources/assets/songs/index.json', 'PACKAGE.json']
        with tempfile.TemporaryDirectory() as directory:
            root = Path(directory)
            for name in names:
                (root / name).parent.mkdir(parents=True, exist_ok=True)
                (root / name).write_bytes(clean)
            package.check_paths(root, folders)
            for name in names:
                (root / name).write_bytes(clean + b'/Users/me')
                with self.assertRaises(ValueError) as refused:
                    package.check_paths(root, folders)
                self.assertIn(f"names the builder's folders: 1 paths in 1 files, as ~ in {name};",
                              str(refused.exception))
                (root / name).write_bytes(clean)
            # The first few alone, and no folder whole: not by what
            # follows one of them either.
            (root / names[0]).write_bytes(clean + b'/Users/me/a:/users/ME/b=/data/game/c=/Users/me/d\x01/Users/me/d')
            (root / names[1]).write_bytes('/Users/me/e'.encode('utf-16-le'))
            with self.assertRaises(ValueError) as refused:
                package.check_paths(root, folders)
            said = str(refused.exception)
            self.assertIn(f"5 paths in 2 files, as <checkout>/c= in {names[0]}, ~/a: in {names[0]}, "
                          f'~/b= in {names[0]}; build the game', said)
            self.assertNotIn('/users/me', said.lower())
            self.assertNotIn('/data/game', said)
            for name in names[:2]:
                (root / name).write_bytes(clean)
            if sys.platform != 'win32':
                (root / 'link').symlink_to('/data/game/x')
                with self.assertRaisesRegex(ValueError, '<checkout>/x in link'):
                    package.check_paths(root, folders)

    @unittest.skipIf(sys.platform == 'win32', 'a shell script stands for the game')
    def test_the_packaged_game_is_checked_for_them(self):
        package = load(HERE / 'package.py')
        with tempfile.TemporaryDirectory() as directory:
            root = Path(directory)
            game, helper, other = root / 'game', root / 'helper', root / 'other'
            leak = f'# {Path.home()}/.cargo/a.rs\n'
            for leaks in [None, game, helper, other]:
                game.write_text("#!/bin/sh\necho '{\"iconVariant\":\"dev\"}'\n" + (leak if leaks == game else ''))
                helper.write_text('#!/bin/sh\necho holds\n' + (leak if leaks == helper else ''))
                other.write_text(leak if leaks == other else '')
                game.chmod(0o755)
                helper.chmod(0o755)
                with redirect_stderr(io.StringIO()):
                    if leaks:
                        with self.assertRaisesRegex(ValueError, f"builder's folders: .* in {leaks.name};"):
                            package.check_app(root, game, helper)
                    else:
                        package.check_app(root, game, helper)

    def test_each_system_s_package_is_checked_whole_with_its_helper(self):
        for target, game, helper in [
                ('x86_64-pc-windows-msvc', 'ddi.exe', 'video/ddi-video-helper.exe'),
                ('x86_64-unknown-linux-gnu', 'ddi', 'video/ddi-video-helper')]:
            package = load(HERE / 'package.py')
            asked = []
            package.check_app = lambda root, *files: asked.append(
                [file.relative_to(root).as_posix() for file in files] + [(root / 'PACKAGE.json').is_file()])
            package.desktop_entry = lambda destination: Path(destination).write_text('')
            def folder(app, output, *_):
                output.mkdir(parents=True)
                (output / 'PACKAGE.json').write_text(json.dumps({'target': target}))
                return output
            package.folder = folder
            with tempfile.TemporaryDirectory() as directory, redirect_stdout(io.StringIO()):
                package.generated_icons = lambda *_: Path(directory)
                Path(directory, 'icon.svg').write_text('')
                package.dist(Path('ddi'), Path(directory, 'out'))
            self.assertEqual(asked, [[game, helper, True]])


class Opening(unittest.TestCase):
    def test_the_readme_says_what_a_release_s_notes_do(self):
        words = (HERE / 'opening.md').read_text(encoding='utf-8')
        self.assertTrue(words.startswith('## Opening the game\n'))
        self.assertIn('\n' + words + '\n## ', (HERE.parents[1] / 'README.md').read_text(encoding='utf-8'))


if __name__ == '__main__':
    unittest.main()
