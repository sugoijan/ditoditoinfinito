#!/usr/bin/env python3
"""Package the desktop game (plan `packaging`).

`build` builds the game a package is made of (target/package/desktop/ddi):
the `desktop` profile's, with the builder's folders left out of what the
binaries say of their source (`remapping`).
`folder` makes the relocatable folder: the executable with its assets, the
generated credits, the video decoder helper with its LGPL payload and the
licenses.
`dist` makes it, then the system's archive in an output directory: a
signed (ad hoc) `.app` in a zip and a `.dmg` on macOS, a tarball with a
desktop entry and its icon on Linux, a zip on Windows. CI's release
workflow and local runs use the same commands. A Linux package records
the newest glibc its executables need in `PACKAGE.json` and the log;
`--max-glibc X.Y` refuses one that needs a newer one. Every package
records the commit of the checkout it was made from, and whether the
checkout was clean, in `PACKAGE.json` (`source`). On macOS,
`dist --hardened-runtime` signs the app and its helper ad hoc with the
hardened runtime and `macos/ddi.entitlements` instead (off by default: the
default package is signed as before; no Developer ID, no notarization).
`dist` refuses a package with a file that names the builder's home folder,
or the checkout or Cargo's home where those are elsewhere (`check_paths`)."""
import argparse
import functools
import hashlib
import json
import os
from pathlib import Path
import plistlib
import re
import shutil
import stat
import subprocess
import sys
sys.dont_write_bytecode = True
import tarfile
import tempfile
import tomllib
import zipfile

ROOT = Path(__file__).resolve().parents[2]
HERE = Path(__file__).resolve().parent
NAME = 'Dito Dito Infinito'
ARCHIVE = 'DitoDitoInfinito'
BUNDLE_ID = 'dev.sugoijan.ditoditoinfinito'
EXE = 'ddi'
HELPER = 'ddi-video-helper'
# What a hardened-runtime signature grants the game (`--hardened-runtime`).
ENTITLEMENTS = HERE / 'macos/ddi.entitlements'


def run(command, env, capture=False, cwd=ROOT):
    print('+ ' + ' '.join(str(x) for x in command), file=sys.stderr, flush=True)
    result = subprocess.run([str(x) for x in command], cwd=cwd, env=env, check=True,
                            stdout=subprocess.PIPE if capture else sys.stderr)
    return result.stdout if capture else b''


def host_target():
    return subprocess.check_output(['rustc', '-vV'], text=True).split('host: ')[1].splitlines()[0]


def cargo_home(env, root=ROOT):
    """Cargo's home, as a Cargo run in `root` with `env` has it."""
    return Path(root, env['CARGO_HOME']) if env.get('CARGO_HOME') else Path.home() / '.cargo'


def remapping(env, root=ROOT):
    """The compiler's flags that write where the sources were built as the
    same names on every machine: this checkout `/ddi`, Cargo's home
    `/cargo`, the standard library's sources as the library itself is
    shipped, `/rustc/<commit>` (a toolchain with its sources installed
    names those instead). A panic's place in the game's own crates is
    relative already."""
    def rustc(*asked):
        return subprocess.check_output([env.get('RUSTC', 'rustc'), *asked], text=True, cwd=root, env=env)
    commit = re.search(r'^commit-hash: (\w+)', rustc('-vV'), re.M).group(1)
    sources = Path(rustc('--print', 'sysroot').strip()) / 'lib/rustlib/src/rust'
    # The last that matches is the one the compiler takes.
    return [f'--remap-path-prefix={folder}={name}' for folder, name in
            [(root, '/ddi'), (cargo_home(env, root), '/cargo'), (sources, f'/rustc/{commit}')]]


def configurations(env, root=ROOT):
    """The configuration files a Cargo run in `root` with `env` reads, each
    with what it says: those of `root` and of the folders above it, Cargo's
    home's, and the ones these include."""
    files = [folder / name for folder in [*(up / '.cargo' for up in (root, *root.parents)), cargo_home(env, root)]
             for name in ('config', 'config.toml')]
    read = {}
    for file in files:
        if file not in read and file.is_file():
            read[file] = tomllib.loads(file.read_text(encoding='utf-8'))
            files += [file.parent / (included if isinstance(included, str) else included['path'])
                      for included in read[file].get('include', [])]
    return read


def with_flags(command, env, target, flags, root=ROOT):
    """`command`, a Cargo build in `root` for this computer, and its
    environment with `flags` for the compiler after those the build has
    already. Cargo reads them from one place alone
    (`CARGO_ENCODED_RUSTFLAGS`, else `RUSTFLAGS`, else its configuration's
    for the target, else `build.rustflags`), so they go where they are; the
    configuration's for the target, which this checkout's could be, Cargo
    joins itself. A builder's own `build.rustflags` would be left out, for
    `flags` are the target's: it is refused, saying where it would be kept,
    unless the target has flags of the builder's already (Cargo leaves
    `build.rustflags` out of every build then)."""
    env = dict(env)
    if 'CARGO_ENCODED_RUSTFLAGS' in env:
        given = [flag for flag in env['CARGO_ENCODED_RUSTFLAGS'].split('\x1f') if flag]
    elif 'RUSTFLAGS' in env:
        given = env['RUSTFLAGS'].split()
    else:
        read = configurations(env, root)
        variable = f'CARGO_TARGET_{target.upper().replace("-", "_")}_RUSTFLAGS'
        left_out = ['CARGO_BUILD_RUSTFLAGS'] if env.get('CARGO_BUILD_RUSTFLAGS', '').strip() else []
        left_out += [str(file) for file, says in read.items() if says.get('build', {}).get('rustflags')]
        if left_out and not env.get(variable, '').strip() and not any(
                says.get('target', {}).get(target, {}).get('rustflags') for says in read.values()):
            raise ValueError(f"Cargo would leave this computer's build.rustflags ({', '.join(left_out)}) out of the "
                             "package's build, which has flags for its target: set them for the target too, as "
                             f'target.{target}.rustflags or in {variable}')
        # A JSON list of strings is TOML too.
        return command + ['--config', f'target.{target}.rustflags={json.dumps(flags, ensure_ascii=False)}'], env
    env['CARGO_ENCODED_RUSTFLAGS'] = '\x1f'.join(given + flags)
    return command, env


def build():
    """The game to package, in a target folder of its own: `cargo run`'s
    builds, whose binaries name this computer's folders, stay as they are,
    and so does the video helper staged beside them."""
    target_dir = ROOT / 'target/package'
    env = dict(os.environ)
    target = host_target()
    command, env = with_flags(['cargo', 'build', '--locked', '-p', 'ddi', '--profile', 'desktop',
                               '--target-dir', target_dir], env, target, remapping(env))
    run(command, env)
    return target_dir / 'desktop' / (EXE + ('.exe' if 'windows' in target else ''))


def version():
    return tomllib.loads((ROOT / 'Cargo.toml').read_text())['workspace']['package']['version']


def sha(data):
    return hashlib.sha256(data).hexdigest()


def source(root=ROOT):
    """What `PACKAGE.json` records of the checkout at `root` as it is now:
    its commit, and whether it was clean (nothing changed or added that Git
    does not ignore), or why neither is known. The game packaged is taken
    to be built from it: `build` just before is what makes that so. No path
    is in it, and nothing is fetched."""
    def git(*asked):
        return subprocess.run(['git', *asked], cwd=root, check=True, capture_output=True, text=True,
                              env=dict(os.environ, GIT_NO_LAZY_FETCH='1', GIT_OPTIONAL_LOCKS='0')).stdout
    # Its own: a folder unpacked inside another checkout is not that one.
    if not (root / '.git').exists():
        why = 'not a Git checkout'
    else:
        try:
            return {'commit': git('rev-parse', '--verify', 'HEAD').strip(),
                    'clean': not git('status', '--porcelain', '--untracked-files=normal')}
        except FileNotFoundError:
            why = 'git not found'
        except subprocess.CalledProcessError as failure:
            why = f'git failed with status {failure.returncode}'
    print(f'source: not known ({why}); PACKAGE.json records no commit', file=sys.stderr)
    return {'commit': None, 'clean': None, 'unknown': why}


def encoded(value):
    """JSON as the package writes it: sorted keys, two spaces, a newline."""
    return (json.dumps(value, ensure_ascii=False, sort_keys=True, indent=2) + '\n').encode()


def native_dependencies(binary, target):
    """The dynamic libraries `binary` loads, as `otool -L` or `ldd` lists
    them, refused where one is not the system's (a package carries none)."""
    if 'apple-darwin' in target:
        out = subprocess.check_output(['otool', '-L', str(binary)], text=True)
        for line in out.splitlines()[1:]:
            library = line.strip().split(' ', 1)[0]
            if not library.startswith(('/System/Library/', '/usr/lib/')):
                raise ValueError(f'Unpackaged dynamic dependency in {binary.name}: {library}')
        return out.replace(str(binary), binary.name)
    out = subprocess.check_output(['ldd', str(binary)], text=True)
    if 'not found' in out:
        raise ValueError('Missing native dependency: ' + out)
    # OpenSSL 3 is the system's on purpose (`ureq`'s TLS for songs shared by
    # link, `crates/desktop/src/share.rs`): the distribution patches it.
    allowed = ('libc.so', 'libm.so', 'libdl.so', 'libpthread.so', 'librt.so', 'libgcc_s.so',
               'ld-linux', 'libstdc++.so', 'libasound.so', 'libudev.so',
               'libssl.so.3', 'libcrypto.so.3')
    # Only the binary's own NEEDED entries must be allowed system libraries:
    # what those load in turn (Ubuntu 24.04's libudev.so.1 loads libcap.so.2)
    # comes with them, so ldd's transitive list is checked for locations only.
    dynamic = subprocess.check_output(['readelf', '--dynamic', '--wide', str(binary)], text=True)
    for name in re.findall(r'\(NEEDED\)\s+Shared library: \[([^\]]+)\]', dynamic):
        if not name.startswith(allowed):
            raise ValueError(f'Unpackaged non-system dynamic dependency in {binary.name}: {name}')
    for line in out.splitlines():
        if '=>' in line:
            location = line.split('=>', 1)[1].strip().split(' ', 1)[0]
            if not location.startswith(('/lib/', '/lib64/', '/usr/lib/', '/usr/lib64/')):
                raise ValueError(f'Custom system-library location cannot be redistributed implicitly: {location}')
    return re.sub(r'\s+\(0x[0-9a-f]+\)', '', out.replace(str(binary), binary.name))


# A needed symbol's glibc version as `readelf --dyn-syms --wide` lists
# it: `UND memcpy@GLIBC_2.14 (3)` (undefined, so the system's glibc must
# have it; older readelfs write no `(3)`).
GLIBC_SYMBOL = re.compile(r'\sUND\s+([^\s@]+)@+GLIBC_(\d+(?:\.\d+)+)\b')

# A version needed of glibc as `readelf --version-info --wide` lists it in
# the version-needs section (`.gnu.version_r`): `0x0030:   Name: GLIBC_2.34
# Flags: none  Version: 3`. A requirement may be there and on no symbol
# (review 7), as `GLIBC_ABI_DT_RELR`, which `-z pack-relative-relocs`
# links in.
GLIBC_NEEDED = re.compile(r'^\s*0x[0-9a-fA-F]+:\s+Name:\s+(GLIBC_\S+)\s', re.M)

# The release that first has a version naming none (glibc 2.36's NEWS:
# DT_RELR, and the GLIBC_ABI_DT_RELR a binary using it needs).
GLIBC_ABI = {'GLIBC_ABI_DT_RELR': (2, 36)}


def glibc_version(text):
    """`2.39` as (2, 39), or None for what is not a version."""
    try:
        version = tuple(int(part) for part in text.split('.'))
    except ValueError:
        return None
    return version if len(version) >= 2 else None


def glibc_limit(text):
    """`--max-glibc`'s value: `2.35` as (2, 35)."""
    version = glibc_version(text)
    if version is None:
        raise argparse.ArgumentTypeError(f'{text!r} is not a glibc version such as 2.35')
    return version


def version_text(version):
    return '.'.join(str(part) for part in version)


def version_needs(listing):
    """The glibc versions named in the version-needs sections of
    `listing` (`readelf --version-info`'s): its lines up to the next
    section's heading."""
    names = []
    for block in re.split(r'^(?=\S)', listing, flags=re.M):
        if block.startswith('Version needs section'):
            names += GLIBC_NEEDED.findall(block)
    return names


def glibc_needs(listing):
    """The glibc versions the symbols in `readelf --dyn-syms
    --version-info --wide`'s `listing` need, each with its symbols
    (`name@GLIBC_x.y`, sorted), and those its version-needs section
    names that no symbol does, each with its name (`GLIBC_2.35`,
    `GLIBC_ABI_DT_RELR`: review 7); empty where none is versioned
    (GLIBC_PRIVATE is no release)."""
    needs = {}
    for symbol, number in GLIBC_SYMBOL.findall(listing):
        needs.setdefault(glibc_version(number), set()).add(f'{symbol}@GLIBC_{number}')
    named = {}
    for name in version_needs(listing):
        version = GLIBC_ABI.get(name) or glibc_version(name.removeprefix('GLIBC_'))
        if version and version not in needs:
            named.setdefault(version, set()).add(name)
    for version, names in named.items():
        needs[version] = names
    return {version: sorted(symbols) for version, symbols in needs.items()}


def read_glibc_needs(binary, tool='readelf'):
    """`binary`'s glibc needs ([`glibc_needs`]), or the reason they could
    not be read (the tool missing or failing): (needs, None) or (None, why)."""
    try:
        listing = subprocess.run([tool, '--dyn-syms', '--version-info', '--wide', str(binary)],
                                 check=True, capture_output=True, text=True).stdout
    except FileNotFoundError:
        return None, f'{tool} not found'
    except subprocess.CalledProcessError as failure:
        return None, f'{tool} failed with status {failure.returncode}'
    return glibc_needs(listing), None


def glibc_report(binaries, max_glibc=None, tool='readelf'):
    """What `PACKAGE.json` records of the glibc a Linux package needs
    (`binaries`: each packaged executable's path in the package to its
    file): the highest version each needs (`None` where it needs no
    versioned symbol) and the highest of all, or why that was not
    measured; said on stderr too. Report only, unless `max_glibc` (a
    version tuple) is given: then a binary needing more is refused, with
    the symbols over it, and so is a package that could not be measured."""
    limit = version_text(max_glibc) if max_glibc else None
    measured = {}
    over = []
    for name, binary in binaries.items():
        needs, why = read_glibc_needs(binary, tool)
        if needs is None:
            print(f'glibc: not measured ({why}); PACKAGE.json records no version', file=sys.stderr)
            if limit:
                raise ValueError(f'--max-glibc {limit} cannot be checked: {why}')
            return {'highest': None, 'binaries': None, 'unmeasured': why}
        highest = max(needs, default=None)
        measured[name] = version_text(highest) if highest else None
        print(f'glibc: {name} needs '
              + (f'GLIBC_{measured[name]}' if highest else 'no versioned glibc symbol'), file=sys.stderr)
        if max_glibc:
            symbols = [symbol for version in sorted(needs) if version > max_glibc for symbol in needs[version]]
            if symbols:
                over.append(f'{name} ({", ".join(symbols)})')
    found = [glibc_version(version) for version in measured.values() if version]
    highest = version_text(max(found)) if found else None
    print(f'glibc: the package needs GLIBC_{highest} or newer' if highest
          else 'glibc: the package needs no versioned glibc symbol', file=sys.stderr)
    if over:
        raise ValueError(f'The package needs glibc {highest}, newer than --max-glibc {limit}: '
                         + '; '.join(over))
    return {'highest': highest, 'binaries': measured}


def folder(app, output, without_video_helper=False, max_glibc=None):
    """The relocatable folder at `output` (a fresh directory) for the
    executable `app`, as built by Cargo (assets and the helper staged
    beside it by crates/desktop/build.rs). On Linux, the glibc its
    executables need is recorded ([`glibc_report`]), and refused above
    `max_glibc` where that is given."""
    app = app.resolve(strict=True)
    output = output.resolve()
    env = dict(os.environ)
    # What the build is (`--package-info`): its icon, and whether it
    # plays movies through the helper.
    info = json.loads(run([app, '--package-info'], env, capture=True))
    icon_variant = info.get('iconVariant', 'release')
    if icon_variant not in ('dev', 'release'):
        raise ValueError(f'Unknown compiled icon variant: {icon_variant!r}')
    target = host_target()
    windows = target.endswith('windows-msvc')
    app_dependencies = None if windows else native_dependencies(app, target)
    if output.exists():
        raise ValueError('Package output must be a fresh directory')
    # Before the package is there, which may be in the checkout itself.
    built_from = source()
    output.mkdir(parents=True)
    try:
        shutil.copy2(app, output / app.name)
        shutil.copytree(ROOT / 'assets', output / 'assets')
        for name in ['songs', 'noteskins', 'announcers']:
            index = ROOT / 'target' / name / 'index.json'
            if not index.is_file():
                raise ValueError(f'Generate {name} index with cargo run -p xtask -- gen-{name} before packaging')
            shutil.copy2(index, output / 'assets' / name / 'index.json')
        # The Credits screen's generated list (the desktop's, with its Rust
        # libraries), read beside the assets as the shell.rs credits_screen
        # looks for it; without it the screen would show sample credits.
        credits = ROOT / 'target' / 'credits' / 'credits-desktop.json'
        if not credits.is_file():
            raise ValueError('Generate the credits with cargo run -p xtask -- gen-credits before packaging')
        (output / 'assets' / 'credits').mkdir()
        shutil.copy2(credits, output / 'assets' / 'credits' / credits.name)
        # The sandboxed decoder helper crates/desktop/build.rs staged beside the app
        # (video/ddi-video-helper), with its notice and FFmpeg's description.
        helper = app.parent / 'video' / (HELPER + ('.exe' if windows else ''))
        if info.get('video', True) and helper.is_file():
            video_config = tomllib.loads((ROOT / 'video/FFMPEG.toml').read_text())
            notice = helper.parent / 'ddi-video-helper.LICENSE.txt'
            metadata_file = helper.parent / 'ffmpeg.json'
            if not notice.is_file() or not metadata_file.is_file():
                raise ValueError('Video helper lacks its build metadata/notices; rebuild the app (crates/desktop/build.rs stages them)')
            metadata = json.loads(metadata_file.read_bytes())
            expected_configure = video_config['native_configure'] + ['--enable-decoder=' + ','.join(video_config['video_decoders'])]
            # The script adds host-dependent flags (--disable-x86asm, --toolchain=msvc) after the pinned ones.
            if metadata['version'] != video_config['version'] or metadata['configure'][:len(expected_configure)] != expected_configure or metadata['target'] != target:
                raise ValueError('Video helper metadata differs from current pinned build recipe or target')
            check = run([helper, '--sandbox-check'], env, capture=True).decode()
            if 'holds' not in check:
                raise ValueError('Video helper sandbox check failed: ' + check)
            (output / 'video').mkdir()
            for file in (helper, notice, metadata_file):
                shutil.copy2(file, output / 'video' / file.name)
            downloads = ROOT / 'target/video/downloads'
            # These are the exact unmodified upstream archives named by the
            # helper's shipped notice. Their hashes are pinned in FFMPEG.toml.
            for source_url, source_sha in [(video_config['tarball_url'], video_config['tarball_sha256']), (video_config['zlib_url'], video_config['zlib_sha256'])]:
                name = source_url.rsplit('/', 1)[-1]
                archive = downloads / name
                if not archive.is_file() or sha(archive.read_bytes()) != source_sha:
                    raise ValueError('Video source archive missing or changed: ' + name)
                shutil.copy2(archive, output / 'video' / archive.name)
            # The LGPL's relinking route: the shims, the build scripts, the
            # helper and protocol crates (no build output).
            shutil.copytree(ROOT / 'video', output / 'video' / 'helper-source', ignore=shutil.ignore_patterns('target', '__pycache__'))
        elif info.get('video', True) and not without_video_helper:
            raise ValueError('Video-enabled app needs its built decoder helper beside it (video/ddi-video-helper); rebuild the app, '
                             'build it without video, or pass --without-video-helper (movies then show their song background)')
        shutil.copytree(ROOT / 'LICENSES', output / 'LICENSES')
        for name in ['CREDITS.md', 'THIRD_PARTY_RUST.md']:
            shutil.copy2(ROOT / 'credits' / name, output / name)
        glibc = None
        if 'linux' in target:
            packaged = {app.name: output / app.name}
            if (output / 'video' / HELPER).is_file():
                packaged[f'video/{HELPER}'] = output / 'video' / HELPER
            glibc = glibc_report(packaged, max_glibc)
        elif max_glibc:
            print('glibc: --max-glibc applies to Linux packages only', file=sys.stderr)
        readme = [f'Run ./{app.name}' if not windows else f'Run {app.name}',
                  'Keep assets/, LICENSES/' + (' and video/' if (output / 'video').exists() else '')
                  + ' beside the executable.']
        package_info = {'schema': 'ddi-desktop-distribution/1', 'version': version(), 'target': target,
                        'source': built_from,
                        'iconVariant': icon_variant,
                        'appSha256': sha(app.read_bytes()), 'appNativeDependencies': app_dependencies,
                        'videoHelper': (output / 'video').exists(), 'glibc': glibc}
        (output / 'PACKAGE.json').write_bytes(encoded(package_info))
        (output / 'README.txt').write_text('\n'.join(readme) + '\n')
    except BaseException:
        shutil.rmtree(output)
        raise
    return output


def archive_name(target, extension):
    system = 'macos' if 'apple-darwin' in target else 'windows' if 'windows' in target else 'linux'
    arch = {'aarch64': 'arm64'}.get(target.split('-')[0], target.split('-')[0])
    return f'{ARCHIVE}-{version()}-{system}-{arch}.{extension}'


def minimum_macos(executables):
    """The newest macOS any of the executables was built for (their
    LC_BUILD_VERSION's minos), so Info.plist does not claim older."""
    newest = (11, 0)
    for executable in executables:
        out = subprocess.check_output(['otool', '-l', str(executable)], text=True)
        for command in out.split('Load command')[1:]:
            kind = re.search(r'^\s*cmd (\S+)', command, re.M)
            key = {'LC_BUILD_VERSION': 'minos', 'LC_VERSION_MIN_MACOSX': 'version'}.get(kind and kind.group(1))
            found = key and re.search(rf'^\s*{key} (\d+)\.(\d+)', command, re.M)
            if found:
                newest = max(newest, (int(found.group(1)), int(found.group(2))))
    return '.'.join(str(x) for x in newest)


def macos_icon(destination, variant='release'):
    """Generate the ICNS from the canonical artwork, only when packaging macOS."""
    shutil.copy2(generated_icons('macos', variant) / 'AppIcon.icns', destination)


def generated_icons(target, variant='release'):
    run(['cargo', 'run', '-p', 'xtask', '--', 'icons', '--target', target,
         '--variant', variant], dict(os.environ))
    return ROOT / 'target/icons' / target / variant


def languages():
    """What the packages write for the shipped languages (`xtask l10n
    package`, plan `localization`): their tags, which Info.plist
    declares, so that macOS's panels and its per-app language setting
    offer the languages the game picks from the system's, and the
    desktop entry's text in each (`locales/<tag>/shell.ftl`)."""
    return json.loads(run(['cargo', 'run', '-q', '-p', 'xtask', '--', 'l10n', 'package'],
                          dict(os.environ), capture=True))


def desktop_entry(destination):
    """The Linux desktop entry: the template's keys, then the text in
    each shipped language, English's as the plain key and the others' as
    `Key[ll_CC]`."""
    lines = (HERE / f'linux/{BUNDLE_ID}.desktop').read_text().splitlines()
    for tag, keys in languages()['entry'].items():
        suffix = '' if tag == 'en' else f"[{tag.replace('-', '_')}]"
        for key, value in keys.items():
            if '\n' in value or '\\' in value:
                raise ValueError(f'{key}[{tag}] needs escaping: {value!r}')
            lines.append(f'{key}{suffix}={value}')
    destination.write_text('\n'.join(lines) + '\n')


def signing(hardened):
    """What codesign is told beside the ad hoc identity: nothing by
    default; with `hardened`, the hardened runtime and, for the game,
    [`ENTITLEMENTS`] (the helper takes none)."""
    if not hardened:
        return [], []
    runtime = ['--options', 'runtime']
    return runtime, runtime + ['--entitlements', str(ENTITLEMENTS)]


def macos_app(source, app, hardened=False):
    """The `.app` from the folder at `source`: the game in Contents/MacOS,
    the video helper in Contents/Helpers/video, everything else (assets,
    the helper's notices and sources, licenses) in
    Contents/Resources, where crates/desktop/src/paths.rs looks; then
    signed ad hoc, inside out (with the hardened runtime where `hardened`,
    [`signing`])."""
    contents = app / 'Contents'
    (contents / 'MacOS').mkdir(parents=True)
    resources = contents / 'Resources'
    resources.mkdir()
    shutil.copy2(source / EXE, contents / 'MacOS' / EXE)
    for item in sorted(source.iterdir()):
        if item.name in (EXE, 'README.txt'):
            continue
        if item.is_dir():
            shutil.copytree(item, resources / item.name)
        else:
            shutil.copy2(item, resources / item.name)
    helper = resources / 'video' / HELPER
    if helper.exists():
        (contents / 'Helpers' / 'video').mkdir(parents=True)
        helper.rename(contents / 'Helpers' / 'video' / HELPER)
        helper = contents / 'Helpers' / 'video' / HELPER
    metadata = json.loads((source / 'PACKAGE.json').read_bytes())
    macos_icon(resources / 'AppIcon.icns', metadata.get('iconVariant', 'release'))
    executables = [contents / 'MacOS' / EXE] + ([helper] if helper.exists() else [])
    with (HERE / 'macos/Info.plist').open('rb') as file:
        plist = plistlib.load(file)
    short = re.match(r'\d+(\.\d+){0,2}', version()).group(0)
    plist.update(CFBundleShortVersionString=short, CFBundleVersion=short,
                 LSMinimumSystemVersion=minimum_macos(executables),
                 CFBundleLocalizations=languages()['languages'])
    with (contents / 'Info.plist').open('wb') as file:
        plistlib.dump(plist, file)
    (contents / 'PkgInfo').write_text('APPL????')
    # Finder's and the quarantine's attributes would break the seal. A
    # read-only file's can only be cleared with the owner's write, given
    # for that only.
    modes = {path: path.lstat().st_mode for path in [app, *app.rglob('*')] if not path.is_symlink()}
    for path, mode in modes.items():
        path.chmod(stat.S_IMODE(mode) | stat.S_IWUSR)
    subprocess.run(['/usr/bin/xattr', '-cr', str(app)], check=True)
    for path, mode in modes.items():
        path.chmod(stat.S_IMODE(mode))
    helper_flags, app_flags = signing(hardened)
    if helper.exists():
        subprocess.run(['codesign', '--force', '--sign', '-', '--identifier', BUNDLE_ID + '.video-helper',
                        *helper_flags, str(helper)], check=True)
    subprocess.run(['codesign', '--force', '--sign', '-', *app_flags, str(app)], check=True)
    subprocess.run(['codesign', '--verify', '--deep', '--strict', '--verbose=2', str(app)], check=True)
    return app


def builders_folders(env, home=None, root=ROOT):
    """The folders of this computer that a package may not name, each with
    what a refusal calls it: the builder's home, and `root` (this checkout)
    and Cargo's home where they are not in it. A checkout or a Cargo's home
    of one name (`/src`, `/cargo`) says nothing of the builder, and paths
    that are nobody's have such names too: it is not looked for."""
    home = home or Path.home()
    # Everything is in a home that is the file system's root.
    folders = [(home, '~')] if len(home.parts) > 1 else []
    for folder, name in [(root, '<checkout>'), (cargo_home(env, root), '<cargo>')]:
        if len(folder.parts) > 2 and not any(folder.is_relative_to(other) for other, _ in folders):
            folders.append((folder, name))
    return folders


@functools.lru_cache
def spelled(folder, encoding):
    """What finds `folder` in a file's bytes as text in `encoding` writes
    it: letters of either case, one separator or more of either kind
    between its names (`C:\\\\Users` in JSON and in debug texts), a drive as
    `C:` or as MSYS2 has it, `/c`."""
    def one_of(forms):
        encoded = sorted({form.encode(encoding) for form in forms})
        # A set where the first byte alone tells them apart: far quicker.
        if len({form[1:] for form in encoded}) == 1:
            return b'[' + b''.join(re.escape(form[:1]) for form in encoded) + b']' + re.escape(encoded[0][1:])
        return b'(?:' + b'|'.join(re.escape(form) for form in encoded) + b')'
    def text(characters):
        return b''.join(one_of([c, c.lower(), c.upper()]) for c in characters)
    separator = one_of('/\\') + b'(?:' + one_of('/\\') + b')*'
    drive, path = re.fullmatch(r'([A-Za-z](?=:))?:?(.*)', str(folder), re.S).groups()
    start = b'(?:' + text(drive + ':') + b'|' + separator + text(drive) + b')' if drive else b''
    return re.compile(start + b''.join(separator + text(name) for name in re.split(r'[/\\]+', path) if name))


def paths_in(data, folders):
    """The paths in one of `folders` (each with its name,
    [`builders_folders`]) that `data`, a file's bytes, holds, the folder
    itself among them, written from the folder's name on: sorted, one of
    each."""
    found = set()
    for encoding, width in [('utf-8', 1), ('utf-16-le', 2)]:
        places = {}
        for folder, name in folders:
            for match in spelled(folder, encoding).finditer(data):
                places.setdefault(match.start(), []).append((match.end(), name))
        # Each up to where the next begins: what is said of one says no
        # other whole.
        for start, following in zip(sorted(places), [*sorted(places)[1:], len(data)]):
            # One folder's name may begin another's: the longest that is
            # there whole says it.
            for end, name in sorted(places[start], reverse=True):
                rest = data[end:max(end, min(following, end + 160 * width))].decode(encoding, 'replace')
                # Another folder's name that begins like this one's.
                if not re.match(r'[\w-]|\.\w', rest):
                    found.add(name + re.match(r'([/\\][\x20-\x7e]*)?', rest).group())
                    break
    return sorted(found)


def check_paths(package, folders):
    """Refuses `package`, a folder, where one of its files names one of
    `folders` ([`builders_folders`]): whoever has the package would read
    the builder's name in it. What a file holds compressed is not looked
    into."""
    places = []
    for file in sorted(package.rglob('*')):
        if file.is_symlink() or file.is_file():
            data = os.fsencode(os.readlink(file)) if file.is_symlink() else file.read_bytes()
            places += [(file.relative_to(package).as_posix(), path) for path in paths_in(data, folders)]
    if places:
        files = len({file for file, _ in places})
        raise ValueError(f"The package names the builder's folders: {len(places)} paths in {files} files, as "
                         + ', '.join(f'{path} in {file}' for file, path in places[:3])
                         + '; build the game with `package.py build`')


def check_app(package, executable, helper):
    """The headless checks of `package`, a folder with the game and, where
    it is there, the video helper: no file names the builder's folders, the
    helper's sandbox holds and the game itself says what it is (no window,
    no sound device, no network), from a scratch home."""
    check_paths(package, builders_folders(os.environ))
    with tempfile.TemporaryDirectory() as home:
        env = dict(os.environ, DDI_HOME=home)
        if helper.exists():
            check = run([helper, '--sandbox-check'], env, capture=True).decode()
            if 'holds' not in check:
                raise ValueError('Packaged video helper sandbox check failed: ' + check)
        info = json.loads(run([executable, '--package-info'], env, capture=True))
        if info.get('iconVariant') not in ('dev', 'release'):
            raise ValueError(f'Packaged game check failed: {info}')


def write_zip(source, archive, root_name):
    """A zip of `source` under `root_name/`, keeping Unix modes."""
    with zipfile.ZipFile(archive, 'w', zipfile.ZIP_DEFLATED, compresslevel=9) as out:
        for path in sorted(source.rglob('*')):
            name = (Path(root_name) / path.relative_to(source)).as_posix()
            if not path.is_dir():
                out.write(path, name)


def dist(app, out_dir, without_video_helper=False, check=True, max_glibc=None, hardened=False):
    out_dir = out_dir.resolve()
    out_dir.mkdir(parents=True, exist_ok=True)
    with tempfile.TemporaryDirectory(prefix='ddi-dist-') as work:
        work = Path(work)
        plain = folder(app, work / 'folder', without_video_helper, max_glibc)
        metadata = json.loads((plain / 'PACKAGE.json').read_bytes())
        target = metadata['target']
        if hardened and 'apple-darwin' not in target:
            raise ValueError('--hardened-runtime applies to macOS packages only')
        made = []
        if 'apple-darwin' in target:
            staging = work / 'dmg'
            staging.mkdir()
            bundle = macos_app(plain, staging / f'{NAME}.app', hardened)
            if check:
                check_app(bundle, bundle / 'Contents/MacOS' / EXE, bundle / 'Contents/Helpers/video' / HELPER)
            zipped = out_dir / archive_name(target, 'zip')
            # ditto keeps the modes and the bundle's structure (Apple's way to zip an app).
            subprocess.run(['ditto', '-c', '-k', '--keepParent', str(bundle), str(zipped)], check=True)
            made.append(zipped)
            (staging / 'Applications').symlink_to('/Applications')
            image = out_dir / archive_name(target, 'dmg')
            image.unlink(missing_ok=True)
            # hdiutil now and then finds its device busy on CI; try again.
            for attempt in range(3):
                result = subprocess.run(['hdiutil', 'create', '-volname', NAME, '-srcfolder', str(staging),
                                         '-fs', 'HFS+', '-format', 'UDZO', '-imagekey', 'zlib-level=9', '-ov', str(image)])
                if result.returncode == 0:
                    break
            else:
                raise RuntimeError('hdiutil could not create the disk image')
            made.append(image)
        elif 'linux' in target:
            share = plain / 'share'
            (share / 'applications').mkdir(parents=True)
            (share / 'icons/hicolor/scalable/apps').mkdir(parents=True)
            desktop_entry(share / f'applications/{BUNDLE_ID}.desktop')
            shutil.copy2(generated_icons('linux', metadata.get('iconVariant', 'release')) / 'icon.svg',
                         share / f'icons/hicolor/scalable/apps/{BUNDLE_ID}.svg')
            script = plain / 'install-desktop-entry.sh'
            shutil.copy2(HERE / 'linux/install-desktop-entry.sh', script)
            script.chmod(script.stat().st_mode | stat.S_IXUSR | stat.S_IXGRP | stat.S_IXOTH)
            with (plain / 'README.txt').open('a') as readme:
                readme.write('./install-desktop-entry.sh adds the game to your applications menu (--remove takes it out).\n')
            if check:
                check_app(plain, plain / EXE, plain / 'video' / HELPER)
            name = archive_name(target, 'tar.gz')
            tarball = out_dir / name
            def anonymous(entry):
                # Not the builder's user: whoever unpacks it owns the files.
                entry.uid = entry.gid = 0
                entry.uname = entry.gname = ''
                return entry
            with tarfile.open(tarball, 'w:gz', compresslevel=9) as out:
                out.add(plain, arcname=name.removesuffix('.tar.gz'), filter=anonymous)
            made.append(tarball)
        else:
            if check:
                check_app(plain, plain / f'{EXE}.exe', plain / 'video' / f'{HELPER}.exe')
            name = archive_name(target, 'zip')
            write_zip(plain, out_dir / name, name.removesuffix('.zip'))
            made.append(out_dir / name)
    for path in made:
        print(path)
    return made


def main():
    parser = argparse.ArgumentParser(description=__doc__, formatter_class=argparse.RawDescriptionHelpFormatter)
    sub = parser.add_subparsers(dest='command', required=True)
    sub.add_parser('build', help='build the game to package and print where it is')
    for command in ['folder', 'dist']:
        p = sub.add_parser(command)
        p.add_argument('--app', required=True, type=Path, help='the built executable (target/package/desktop/ddi, `build`\'s)')
        if command == 'folder':
            p.add_argument('--output', required=True, type=Path, help='a fresh directory')
        else:
            p.add_argument('--output-dir', required=True, type=Path, help='where the archives go')
            p.add_argument('--no-check', action='store_true', help="skip the packaged game's headless checks")
            p.add_argument('--hardened-runtime', action='store_true',
                           help='macOS: sign the app and its helper ad hoc with the hardened runtime and '
                                'tools/package/macos/ddi.entitlements (off by default; not notarized)')
        p.add_argument('--without-video-helper', action='store_true',
                       help='package a video-enabled game without its helper (movies show their song background)')
        p.add_argument('--max-glibc', type=glibc_limit, metavar='X.Y',
                       help='refuse a Linux package whose executables need a newer glibc (by default the version is only recorded)')
    p = sub.add_parser('version', help="print the game's version (Cargo's)")
    args = parser.parse_args()
    if args.command == 'build':
        print(build())
    elif args.command == 'folder':
        print(folder(args.app, args.output, args.without_video_helper, args.max_glibc))
    elif args.command == 'dist':
        dist(args.app, args.output_dir, args.without_video_helper, not args.no_check, args.max_glibc,
             args.hardened_runtime)
    else:
        print(version())


if __name__ == '__main__':
    try:
        main()
    except (ValueError, RuntimeError, subprocess.CalledProcessError) as failure:
        print(f'Packaging failed: {failure}', file=sys.stderr)
        sys.exit(1)
