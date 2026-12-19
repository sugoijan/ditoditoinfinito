#!/usr/bin/env python3
"""Build and package the native importer; never installed or called at runtime."""
import argparse
import fcntl
import hashlib
import json
import os
from pathlib import Path
import shutil
import signal
import shlex
import re
import subprocess
import sys
sys.dont_write_bytecode = True
import tempfile
import time

from notices import collect, encoded, sha

ROOT = Path(__file__).resolve().parents[2]
REVISION = '89a7049965f3090e706265670df309a5128233ac'
REPOSITORY = 'https://github.com/ruffle-rs/ruffle.git'
MAX_FILE = 256 * 1024 * 1024
MAX_TOTAL = 512 * 1024 * 1024
# The build cache keeps itself small: every build that uses it prunes it
# (`prune`). Nearly every commit makes a new bundle of about 300 MB (the
# fingerprint covers the lock and the crates the helper is built from), and
# nothing took the old ones away: 181 of them were 53 GB on 2026-11-28.
# A bundle is kept while one of the receipts used most recently names it;
# the app runs from the copy staged beside it, never from the cache, so a
# pruned bundle costs only preparing it again.
KEEP_BUNDLES = 4
# Staged copies beside one build's executables: the one just staged and the
# one before it (a branch switched back to).
KEEP_STAGED = 2
# The whole cache's cap, in GiB (`DDI_IMPORTER_CACHE_CAP_GB` to change it):
# above it Cargo's own outputs go, in this order, then the packaged workers
# of other compilers (`workers/<key>/`, least recently used first), the
# Ruffle checkout (`ruffle/`, cloned again) and last the current worker, all
# made again when next needed (the worker's build is the slow one).
CACHE_CAP_GB = 24
REBUILT = ('importer-target', 'worker-target')
CHECKOUT = 'ruffle'
# Earlier builders' outputs, which nothing reads any more.
LEGACY = ('sdk-target', 'helper-target')


def run(command, env, capture=False, cwd=ROOT):
    print('+ ' + ' '.join(str(x) for x in command), file=sys.stderr, flush=True)
    process = subprocess.Popen([str(x) for x in command], cwd=cwd, env=env,
                               stdout=subprocess.PIPE if capture else sys.stderr,
                               stderr=sys.stderr, start_new_session=True)
    start = time.monotonic()
    try:
        while process.poll() is None:
            lines = subprocess.check_output(['ps', '-axo', 'pid=,ppid=,rss=,comm='], text=True)
            rows = {}
            for line in lines.splitlines():
                fields = line.split(None, 3)
                if len(fields) == 4:
                    rows[int(fields[0])] = (int(fields[1]), int(fields[2]), fields[3])
            children = {process.pid}
            for _ in range(32):
                grown = children | {pid for pid, (parent, _, _) in rows.items() if parent in children}
                if grown == children:
                    break
                children = grown
            excessive = [rows[pid] for pid in children if pid in rows and rows[pid][1] > 2097152]
            if excessive:
                raise RuntimeError(f'Build process exceeded 2 GiB RSS: {excessive}')
            if time.monotonic() - start > 2400:
                raise RuntimeError('Build command exceeded 40 minutes')
            time.sleep(0.5)
        if process.returncode:
            raise subprocess.CalledProcessError(process.returncode, command)
        return process.stdout.read() if capture else b''
    finally:
        if process.poll() is None:
            os.killpg(process.pid, signal.SIGKILL)
            process.wait()


def inventory(root):
    result = []
    total = 0
    for path in sorted(root.rglob('*')):
        if path.is_symlink():
            raise ValueError(f'Symlink in bundle: {path.name}')
        if path.is_dir():
            continue
        size = path.stat().st_size
        total += size
        if size > MAX_FILE or total > MAX_TOTAL or len(result) >= 9999:
            raise ValueError('Bundle exceeds runtime inventory limits')
        result.append({'path': path.relative_to(root).as_posix(), 'bytes': size, 'sha256': sha(path.read_bytes())})
    return result


def verify(bundle):
    raw = (bundle / 'manifest.json').read_bytes()
    if len(raw) > 4 * 1024 * 1024:
        raise ValueError('Oversized bundle manifest')
    manifest = json.loads(raw)
    actual = [row for row in inventory(bundle) if row['path'] != 'manifest.json']
    if (manifest['schema'] != 'ddi-danoni-app-bundle/1'
            or manifest['executable'] != 'bin/ddi-danoni-importer'
            or manifest['protocolVersion'] != 1
            or manifest['artifacts'] != actual):
        raise ValueError('Incomplete or changed native importer bundle')
    identity = dict(manifest)
    identity.pop('id')
    if manifest['id'] != sha(encoded(identity)):
        raise ValueError('Bundle content identity changed')
    if len(manifest['id']) != 64:
        raise ValueError('Invalid bundle identity')
    notices = json.loads((bundle / 'runtime/notices/manifest.json').read_bytes())
    if not notices.get('redistributionApproved') or notices.get('packagesWithoutCollectedText'):
        raise ValueError('Runtime distribution notices are incomplete')
    return manifest, sha(raw)


def bundle_name(name):
    return isinstance(name, str) and len(name) == 64 and all(c in '0123456789abcdef' for c in name)


def tree_bytes(path):
    total = 0
    for folder, _, files in os.walk(path):
        for name in files:
            try:
                total += os.lstat(os.path.join(folder, name)).st_size
            except OSError:
                pass
    return total


def real_dir(path):
    return path.is_dir() and not path.is_symlink()


def prune(cache, keep=None, worker=None):
    """Keeps the build cache small. Called with the cache's lock held, so no
    other build is preparing: every `prepare-*` folder is a killed run's.
    `keep` is the bundle just used, `worker` the current worker's key."""
    for stale in cache.glob('prepare-*'):
        shutil.rmtree(stale, ignore_errors=True)
    for name in LEGACY:
        shutil.rmtree(cache / name, ignore_errors=True)
    bundles = cache / 'bundles'
    receipts = []
    for receipt in (cache / 'builds').glob('*/ready.json'):
        try:
            name = json.loads(receipt.read_bytes())['id']
            used = receipt.stat().st_mtime
        except (OSError, ValueError, KeyError, TypeError):
            name = None
        if not bundle_name(name) or not (bundles / name).is_dir():
            shutil.rmtree(receipt.parent, ignore_errors=True)
            continue
        receipts.append((used, name, receipt.parent))
    receipts.sort(key=lambda row: row[0], reverse=True)
    kept = [keep] if bundle_name(keep) else []
    for _, name, _ in receipts:
        if len(kept) >= KEEP_BUNDLES:
            break
        if name not in kept:
            kept.append(name)
    for _, name, key_dir in receipts:
        if name not in kept:
            shutil.rmtree(key_dir, ignore_errors=True)
    if bundles.is_dir():
        for bundle in bundles.iterdir():
            if bundle.name not in kept:
                if bundle.is_dir() and not bundle.is_symlink():
                    shutil.rmtree(bundle, ignore_errors=True)
                else:
                    bundle.unlink(missing_ok=True)
    cap = float(os.environ.get('DDI_IMPORTER_CACHE_CAP_GB', CACHE_CAP_GB)) * 1024 ** 3
    # What may go over the cap, in order; only names this script makes, each
    # a folder and no link (`os.walk` and `rmtree` never follow one below).
    going = [cache / name for name in REBUILT]
    workers = cache / 'workers'
    current = []
    if real_dir(workers):
        found = [p for p in workers.iterdir() if bundle_name(p.name) and real_dir(p)]
        current = [p for p in found if p.name == worker]
        others = sorted((p for p in found if p.name != worker), key=lambda p: (p.stat().st_mtime, p.name))
        going.extend(others)
    going.append(cache / CHECKOUT)
    going.extend(current)
    for path in going:
        if tree_bytes(cache) <= cap:
            break
        if real_dir(path):
            shutil.rmtree(path, ignore_errors=True)
    return kept


def prune_staged(parent, keep):
    """The staged copies beside a build's executables: the one just staged
    and the newest before it, and any an open app runs from (it holds a
    shared lock on the copy's `manifest.json` while it runs,
    `danoni::hold_staged`); a killed staging's folder goes too."""
    for stale in parent.glob('.stage-*'):
        shutil.rmtree(stale, ignore_errors=True)
    others = [p for p in parent.iterdir() if p.name != keep and bundle_name(p.name) and real_dir(p)]
    others.sort(key=lambda p: p.stat().st_mtime, reverse=True)
    for stale in others[max(KEEP_STAGED - 1, 0):]:
        remove_unless_running(stale)


def remove_unless_running(staged):
    """`staged` removed unless an app holds its manifest's lock: the lock is
    tried without waiting and held while the copy goes, so an app starting
    meanwhile finds it either kept or gone."""
    try:
        fd = os.open(staged / 'manifest.json', os.O_RDONLY | os.O_NOFOLLOW)
    except OSError:
        fd = None
    try:
        if fd is not None:
            try:
                fcntl.flock(fd, fcntl.LOCK_EX | fcntl.LOCK_NB)
            except OSError:
                return
        shutil.rmtree(staged, ignore_errors=True)
    finally:
        if fd is not None:
            os.close(fd)


def cache_dir():
    cache = external(Path(os.environ.get('DDI_IMPORTER_BUILD_CACHE', Path.home() / '.cache/ditoditoinfinito/danoni-importer')))
    cache.mkdir(parents=True, exist_ok=True)
    return cache


def external(path):
    path = path.resolve()
    if any((parent / '.git').exists() for parent in (path, *path.parents)):
        raise ValueError('Build cache/upstream must be outside Git checkouts')
    return path


def cargo_env(cache):
    env = dict(os.environ)
    for key in ('CARGO_TARGET_DIR', 'CARGO_MAKEFLAGS', 'MAKEFLAGS', 'MFLAGS', 'CARGO_ENCODED_RUSTFLAGS'):
        env.pop(key, None)
    for key in list(env):
        if key.startswith('CARGO_PROFILE_'):
            env.pop(key)
    env.update(CARGO_BUILD_JOBS='2', CARGO_PROFILE_DEV_DEBUG='0', CARGO_PROFILE_TEST_DEBUG='0',
               CARGO_PROFILE_RELEASE_DEBUG='0', CARGO_PROFILE_RELEASE_LTO='false',
               CARGO_PROFILE_RELEASE_OPT_LEVEL='1', CARGO_PROFILE_RELEASE_CODEGEN_UNITS='256',
               CARGO_PROFILE_RELEASE_STRIP='debuginfo')
    caller_flags = os.environ.get('CARGO_ENCODED_RUSTFLAGS')
    flags = caller_flags.split('\x1f') if caller_flags else shlex.split(os.environ.get('RUSTFLAGS', ''))
    flags.extend([f'--remap-path-prefix={ROOT}=/ddi/source', f'--remap-path-prefix={cache}=/ddi/build'])
    env.pop('RUSTFLAGS', None)
    env['CARGO_ENCODED_RUSTFLAGS'] = '\x1f'.join(flags)
    return env


def cargo(manifest, target_dir, target, env, profile='release', packages=()):
    build_env = dict(env, CARGO_TARGET_DIR=str(target_dir))
    command = ['cargo', 'build', '--locked', '--profile', profile, '--target', target,
               '--manifest-path', manifest]
    for package in packages:
        command.extend(['--package', package])
    run(command, build_env)


def compiler_identity(target):
    digest = hashlib.sha256(target.encode())
    digest.update(subprocess.check_output(['rustc', '-vV']))
    keys = {'RUSTFLAGS', 'CARGO_ENCODED_RUSTFLAGS', 'RUSTC', 'RUSTC_WRAPPER',
            'RUSTC_WORKSPACE_WRAPPER', 'CC', 'CXX', 'AR', 'CFLAGS', 'CXXFLAGS',
            'MACOSX_DEPLOYMENT_TARGET', 'SDKROOT'}
    keys.update(f'CARGO_TARGET_{target.upper().replace("-", "_")}_{suffix}' for suffix in ('LINKER', 'RUSTFLAGS'))
    keys.update(f'{prefix}_{suffix}' for prefix in ('CC', 'CXX', 'AR', 'CFLAGS', 'CXXFLAGS')
                for suffix in (target, target.replace('-', '_')))
    keys.update(f'{prefix}_{suffix}' for prefix in ('HOST', 'TARGET')
                for suffix in ('CC', 'CXX', 'AR', 'CFLAGS', 'CXXFLAGS'))
    digest.update(encoded({key: os.environ[key] for key in keys if key in os.environ}))
    return digest.digest()


def fingerprint(target):
    digest = hashlib.sha256(compiler_identity(target))
    paths = ['Cargo.toml', 'Cargo.lock', 'crates/chart', 'crates/engine', 'crates/library', 'crates/platform', 'crates/importer-protocol',
             'crates/source-protocol', 'crates/source-sdk', 'tools/danoni-importer', 'tools/danoni-dump/rust', 'tools/danoni-dump/ruffle', 'LICENSES', 'REUSE.toml', 'credits/THIRD_PARTY.toml', 'credits/CREDITS.md']
    for relative in paths:
        path = ROOT / relative
        files = [path] if path.is_file() else sorted(path.rglob('*'))
        for file in files:
            if (not file.is_file() or any(part in ('target', '.git', '__pycache__') for part in file.relative_to(ROOT).parts)):
                continue
            digest.update(file.relative_to(ROOT).as_posix().encode() + b'\0')
            digest.update(file.read_bytes())
    for key in ('DDI_IMPORTER_WORKER_BUNDLE', 'DDI_IMPORTER_WORKER_SOURCES'):
        if os.environ.get(key):
            digest.update((Path(os.environ[key]) / 'manifest.json').read_bytes())
    return digest.hexdigest()


def native_dependencies(binary, target):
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


def upstream(cache, env):
    configured = os.environ.get('DDI_IMPORTER_UPSTREAM')
    if configured:
        return Path(configured).resolve(strict=True)
    path = cache / 'ruffle'
    if not (path / '.git').exists():
        if env.get('CARGO_NET_OFFLINE') == 'true':
            raise ValueError('Offline build needs the pinned upstream already cached; DDI_IMPORTER_UPSTREAM is a build-only override')
        run(['git', 'clone', '--filter=blob:none', '--no-checkout', '--depth', '1', '--branch', 'v0.7.1', REPOSITORY, path], env)
        run(['git', '-C', path, 'sparse-checkout', 'init', '--cone'], env)
        run(['git', '-C', path, 'sparse-checkout', 'set', 'core', 'render', 'swf', 'flv', 'wstr', 'video', 'tools/asc'], env)
        run(['git', '-C', path, 'checkout', '--detach', REVISION], env)
    actual = subprocess.check_output(['git', '-C', path, 'rev-parse', 'HEAD'], text=True).strip()
    if actual != REVISION:
        raise ValueError('Pinned Ruffle checkout has a different commit')
    return path


def host_target():
    """This machine's target (rustc's host)."""
    return subprocess.check_output(['rustc', '-vV'], text=True).split('host: ')[1].splitlines()[0]


def prepare(target, stage):
    host = host_target()
    if target != host or not ('apple-darwin' in target or target == 'x86_64-unknown-linux-gnu'):
        raise ValueError('Prepare on a supported native macOS or x86_64 Linux host')
    cache = cache_dir()
    with (cache / 'build.lock').open('w') as lock:
        fcntl.flock(lock, fcntl.LOCK_EX)
        key = fingerprint(target)
        worker_key = sha(compiler_identity(target) + b''.join(p.read_bytes() for p in sorted((ROOT / 'tools/danoni-dump/ruffle').rglob('*')) if p.is_file() and '__pycache__' not in p.parts))
        key_dir = cache / 'builds' / key
        receipt = key_dir / 'ready.json'
        bundle = None
        if receipt.exists():
            # A receipt whose bundle was pruned, or does not verify any
            # more, is no receipt: the bundle is prepared again.
            try:
                name = json.loads(receipt.read_bytes())['id']
                if not bundle_name(name):
                    raise ValueError('Invalid bundle identity')
                manifest, digest = verify(cache / 'bundles' / name)
                bundle = cache / 'bundles' / name
                os.utime(receipt)
            except (OSError, ValueError, KeyError, TypeError):
                bundle = None
        if bundle is None:
            env = cargo_env(cache)
            cli_manifest = ROOT / 'tools/danoni-dump/rust/Cargo.toml'
            helper_manifest = ROOT / 'tools/danoni-importer/Cargo.toml'
            # Select only these two packages: never recurse into crates/desktop/build.rs.
            # Both executables share one lock, feature graph and compilation cache.
            cargo(ROOT / 'Cargo.toml', cache / 'importer-target', target, env,
                  profile='importer', packages=('ddi-danoni-export', 'ddi-danoni-importer'))
            binaries = cache / 'importer-target' / target / 'importer'
            cli = binaries / 'ddi-danoni-export'
            helper = binaries / 'ddi-danoni-importer'
            worker_root = cache / 'workers' / worker_key
            worker_root.mkdir(parents=True, exist_ok=True)
            os.utime(worker_root)
            source_override = os.environ.get('DDI_IMPORTER_WORKER_SOURCES')
            sources = Path(source_override).resolve(strict=True) if source_override else worker_root / 'sources'
            if not sources.exists():
                run([cli, 'prepare-worker', upstream(cache, env), sources], env)
            bundle_override = os.environ.get('DDI_IMPORTER_WORKER_BUNDLE')
            worker = Path(bundle_override).resolve(strict=True) if bundle_override else worker_root / 'bundle'
            if not worker.exists():
                # Cargo's jobserver also bounds rustc's parallel LLVM work.
                # Ruffle exceeds the per-process memory limit with two slots;
                # serialize this build while retaining its optimization level.
                worker_env = dict(env, CARGO_BUILD_JOBS='1')
                cargo(sources / 'worker/Cargo.toml', cache / 'worker-target', target, worker_env)
                executable = cache / 'worker-target' / target / 'release/ddi-ruffle-probe'
                job = worker_root / 'package.json'
                job.write_bytes(encoded({'schema': 'ddi-danoni-worker-package-job/1', 'sources': str(sources),
                                         'executable': str(executable), 'executableSha256': sha(executable.read_bytes())}))
                run([cli, 'package-worker', job, worker], env)
            run([cli, 'verify-worker', worker], env)
            worker_manifest = json.loads((worker / 'manifest.json').read_bytes())
            if worker_manifest['sourceManifestSha256'] != sha((sources / 'manifest.json').read_bytes()):
                raise ValueError('Worker and notice source preparation differ')
            key_dir.parent.mkdir(parents=True, exist_ok=True)
            work = Path(tempfile.mkdtemp(prefix='prepare-', dir=cache))
            try:
                notices = work / 'notices'
                collect(ROOT, sources, [('sdk', cli_manifest), ('worker', sources / 'worker/Cargo.toml'), ('helper', helper_manifest)], notices, target, env)
                package = work / 'bundle'
                package.mkdir()
                run([cli, 'install-runtime', worker, notices, package / 'runtime'], env)
                (package / 'bin').mkdir()
                shutil.copy2(helper, package / 'bin/ddi-danoni-importer')
                native = {name: native_dependencies(binary, target) for name, binary in [('helper', helper), ('sdk', cli), ('worker', worker / 'ddi-ruffle-probe')]}
                manifest = {'schema': 'ddi-danoni-app-bundle/1', 'protocolVersion': 1, 'target': target,
                            'executable': 'bin/ddi-danoni-importer', 'artifacts': inventory(package),
                            'systemPrerequisites': 'macOS system frameworks; on Linux system glibc/libgcc plus the Vulkan loader and a Mesa software ICD. No Java, Python, Cargo, FFmpeg command, source checkout, host.json or home-path binding is used at runtime.',
                            'nativeDependencies': native}
                manifest['id'] = sha(encoded(manifest))
                (package / 'manifest.json').write_bytes(encoded(manifest))
                verify(package)
                # Its answer is the whole runtime's inventory: kept off the
                # terminal, shown where the check fails.
                check = [str(package / 'bin/ddi-danoni-importer'), '--check-bundle']
                print('+ ' + ' '.join(check), file=sys.stderr, flush=True)
                answer = subprocess.run(check, cwd=ROOT, env=env, stdout=subprocess.PIPE, text=True, timeout=2400)
                if answer.returncode:
                    print(answer.stdout[-2000:], file=sys.stderr)
                    answer.check_returncode()
                bundle = cache / 'bundles' / manifest['id']
                bundle.parent.mkdir(exist_ok=True)
                if bundle.exists():
                    verify(bundle)
                else:
                    package.rename(bundle)
                key_dir.mkdir(exist_ok=True)
                receipt.write_bytes(encoded({'id': manifest['id']}))
                digest = sha((bundle / 'manifest.json').read_bytes())
            finally:
                shutil.rmtree(work)
        destination = stage.resolve() / 'danoni-importer' / manifest['id']
        destination.parent.mkdir(parents=True, exist_ok=True)
        if not destination.exists():
            temporary = Path(tempfile.mkdtemp(prefix='.stage-', dir=destination.parent))
            try:
                shutil.copytree(bundle, temporary / 'bundle')
                (temporary / 'bundle').rename(destination)
            finally:
                shutil.rmtree(temporary)
        staged, staged_hash = verify(destination)
        if staged != manifest or staged_hash != digest:
            raise ValueError('Staged importer differs from the compiled binding')
        os.utime(destination)
        prune_staged(destination.parent, manifest['id'])
        prune(cache, manifest['id'], worker_key)
        return destination, manifest['id'], digest


# The importer as a song source plugin (round DN3): the folder the player
# puts in the game's plugins folder. Its id is the one the game gives the
# store the importer kept before (`data/danoni`, its cache `cache/danoni`).
PLUGIN_ID = 'danoni'
PLUGIN_EXECUTABLE = 'ddi-danoni-importer'


def plugin_platform(target):
    """The game's name for a target's folder under the plugin's `bin/`
    (`ddi_source_host::installed::platform`: Rust's ARCH-OS)."""
    arch = target.split('-')[0]
    if target.endswith('-apple-darwin'):
        return f'{arch}-macos'
    if target.endswith('-unknown-linux-gnu'):
        return f'{arch}-linux'
    raise ValueError(f'No plugin for target {target}')


def plugin_version():
    import tomllib
    return tomllib.loads((ROOT / 'tools/danoni-importer/Cargo.toml').read_text())['package']['version']


def plugin_manifest(version):
    """plugin.toml: what the program says of itself in its Hello, and the
    store it keeps (`reach = "keep"`)."""
    if not re.fullmatch(r'[0-9A-Za-z.+-]{1,64}', version):
        raise ValueError('Invalid plugin version')
    return (f'id = "{PLUGIN_ID}"\n'
            'name = { en = "Dancing☆Onigiri works", ja = "Dancing☆Onigiri の作品" }\n'
            'publisher = "Dito Dito Infinito"\n'
            f'version = "{version}"\n'
            'protocol = [1]\n'
            f'executable = "{PLUGIN_EXECUTABLE}"\n'
            'capabilities = ["input", "fetch", "managed"]\n'
            'inputs = ["url"]\n'
            'reach = "keep"\n')


def made_here(folder):
    """Whether `folder` is a plugin folder this command made: a folder
    (not a link) with its bundle.json and a plugin.toml naming the plugin
    `danoni`."""
    import tomllib
    if folder.is_symlink() or not folder.is_dir():
        return False
    marks = [folder / 'bundle.json', folder / 'plugin.toml']
    if any(m.is_symlink() or not m.is_file() for m in marks):
        return False
    try:
        return tomllib.loads(marks[1].read_text(encoding='utf-8')).get('id') == PLUGIN_ID
    except (OSError, UnicodeDecodeError, tomllib.TOMLDecodeError):
        return False


def plugin_folder(bundle, output, target, version):
    """`<output>/danoni/` from a prepared bundle: plugin.toml, the program
    in bin/<platform>/, the runtime (its notices in runtime/notices/), and
    the bundle's manifest as bundle.json. One this command made before is
    replaced; anything else there is refused."""
    manifest, _ = verify(bundle)
    if manifest['target'] != target:
        raise ValueError('The bundle was prepared for another target')
    output.mkdir(parents=True, exist_ok=True)
    destination = output / PLUGIN_ID
    exists = destination.exists() or destination.is_symlink()
    if exists and not made_here(destination):
        raise ValueError(f'{destination} exists and was not made by this command: remove it first')
    work = Path(tempfile.mkdtemp(prefix='.plugin-', dir=output))
    try:
        folder = work / PLUGIN_ID
        binaries = folder / 'bin' / plugin_platform(target)
        binaries.mkdir(parents=True)
        shutil.copy2(bundle / manifest['executable'], binaries / PLUGIN_EXECUTABLE)
        shutil.copytree(bundle / 'runtime', folder / 'runtime', symlinks=True)
        shutil.copy2(bundle / 'manifest.json', folder / 'bundle.json')
        (folder / 'plugin.toml').write_text(plugin_manifest(version), encoding='utf-8')
        inventory(folder)
        if exists:
            # The old one set aside within the same folder, then dropped
            # with the work folder.
            destination.rename(work / 'previous')
        folder.rename(destination)
    finally:
        shutil.rmtree(work)
    return destination


# Where `plugin` puts the folder unless told: in this checkout, never in
# the game's own folders (the player copies it to the plugins folder).
PLUGIN_OUTPUT = ROOT / 'target/plugins'


def plugin(target=None, output=None):
    """Prepares the bundle as `prepare` does (staged under the output's
    `.stage/`), then lays out the plugin's folder beside it: for this
    machine's target, in target/plugins/, unless told otherwise."""
    target = target or host_target()
    output = (output or PLUGIN_OUTPUT).resolve()
    bundle, _, _ = prepare(target, output / '.stage')
    return plugin_folder(bundle, output, target, plugin_version())


def package(app, output):
    """The relocatable folder, now made by the desktop's packaging script
    (tools/package/package.py folder), kept here under its old name."""
    sys.path.insert(0, str(ROOT / 'tools/package'))
    import package as distribution
    print(distribution.folder(app, output))


def main():
    parser = argparse.ArgumentParser(description=__doc__)
    sub = parser.add_subparsers(dest='command', required=True)
    p = sub.add_parser('prepare')
    p.add_argument('--target', required=True)
    p.add_argument('--stage', required=True, type=Path)
    p = sub.add_parser('package')
    p.add_argument('--app', required=True, type=Path)
    p.add_argument('--output', required=True, type=Path)
    sub.add_parser('prune', help='keep the build cache small now, as every prepare does')
    p = sub.add_parser('plugin', help="the folder danoni/ to put in the game's plugins folder")
    p.add_argument('--target', help="default: this machine's")
    p.add_argument('--output', type=Path, help='default: target/plugins in this checkout')
    args = parser.parse_args()
    if args.command == 'prepare':
        _, name, digest = prepare(args.target, args.stage)
        print(name)
        print(digest)
    elif args.command == 'plugin':
        made = plugin(args.target, args.output)
        print(f"The plugin is ready: {made}\n"
              "Copy that folder into the game's plugins folder (Settings > Plugins > Open folder), "
              'then choose Look again and switch it on.')
    elif args.command == 'prune':
        cache = cache_dir()
        with (cache / 'build.lock').open('w') as lock:
            fcntl.flock(lock, fcntl.LOCK_EX)
            before = tree_bytes(cache)
            kept = prune(cache)
            after = tree_bytes(cache)
        print(f'{cache}: {before / 1024 ** 3:.1f} GiB before, {after / 1024 ** 3:.1f} GiB now, {len(kept)} bundles kept')
    else:
        package(args.app, args.output.resolve())


if __name__ == '__main__':
    try:
        main()
    except (ValueError, RuntimeError, subprocess.CalledProcessError) as failure:
        print(f'Importer build/package failed: {failure}', file=sys.stderr)
        sys.exit(1)
