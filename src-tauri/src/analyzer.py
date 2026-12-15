"""SSH entry point, executed by Debian's Python. After setup stdout belongs to LSP."""
import gzip
import json
import os
from pathlib import Path
import shutil
import sys
import tarfile
import tempfile

base = Path('/home/oxide/.cache/oxide')
runtime = base / 'ra-2026-12-14'
binary = runtime / 'rust-analyzer'
library = runtime / 'rust-src-1.100.1/rust-src/lib/rustlib/src/rust/library'
workspace = Path('/home/oxide/workspace')
request = json.loads(sys.stdin.buffer.readline())
base.mkdir(parents=True, exist_ok=True)
if not binary.is_file() or not (library / 'core/src/lib.rs').is_file():
    print('install', flush=True)
    with tempfile.TemporaryDirectory(dir=base) as tmp:
        tmp = Path(tmp)
        exe = tmp / 'rust-analyzer'
        exe.write_bytes(gzip.decompress(sys.stdin.buffer.read(request['binary'])))
        exe.chmod(0o700)
        with tempfile.TemporaryFile() as archive:
            archive.write(sys.stdin.buffer.read(request['sources']))
            archive.seek(0)
            with tarfile.open(fileobj=archive, mode='r:xz') as tar:
                tar.extractall(tmp, filter='data')
        runtime.mkdir(exist_ok=True)
        for part in tmp.iterdir():
            if part.is_dir():
                shutil.copytree(part, runtime / part.name, dirs_exist_ok=True)
        exe.replace(binary)

name = request['path']
if name:
    file = (workspace / name).resolve()
    if not file.is_relative_to(workspace) or file.suffix != '.rs':
        sys.exit('Expected a Rust file in the Linux workspace')
else:
    file = base / 'draft' / 'main.rs'
    file.parent.mkdir(exist_ok=True)
    file.touch(exist_ok=True)

manifest = next((p / 'Cargo.toml' for p in file.parents
                 if p.is_relative_to(workspace) and (p / 'Cargo.toml').is_file()), None)
cargo = bool(manifest and shutil.which('cargo') and shutil.which('rustc'))
root = manifest.parent if cargo else file.parent
options = {
    'cargo': {'buildScripts': {'enable': False}, 'sysrootSrc': str(library)},
    'procMacro': {'enable': False},
    'checkOnSave': False,
    'diagnostics': {'enable': True, 'experimental': {'enable': True}},
    'numThreads': 2,
    'cachePriming': {'enable': False},
}
if not cargo:
    options['linkedProjects'] = [{
        'sysroot_src': str(library),
        'crates': [{'root_module': str(file), 'edition': '2024', 'deps': [],
                    'display_name': 'practice', 'is_workspace_member': True}]
    }]
os.chdir(root)
print(json.dumps(dict(uri=file.as_uri(), rootUri=root.as_uri(), options=options, cargo=cargo)), flush=True)
os.execv(binary, [str(binary)])
