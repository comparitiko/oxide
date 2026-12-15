"""Runs only inside Debian. JSON over SSH stdin keeps filenames and text out of shell syntax."""
import json
import os
from pathlib import Path
import stat
import shutil
import subprocess
import tomllib
import sys
import tempfile

root = Path('/home/oxide/workspace')
limit = 2 * 1024 * 1024


def path(name):
    if not name:
        return root
    result = root
    for part in name.split('/'):
        if part in ('', '.', '..') or '\0' in part:
            raise ValueError('Invalid workspace path')
        result /= part
        if result.is_symlink():
            raise ValueError('Use the terminal to work with symbolic links')
    return result


def read(file):
    if not file.is_file() or file.stat().st_size > limit:
        raise ValueError('Choose a text file up to 2 MiB')
    data = file.read_bytes()
    if b'\0' in data:
        raise ValueError('Binary files cannot be edited')
    return data.decode('utf-8')


def save(file, text, previous):
    if len(text.encode()) > limit:
        raise ValueError('File exceeds 2 MiB')
    if previous is None:
        file.parent.mkdir(parents=True, exist_ok=True)
        with file.open('x', encoding='utf-8') as stream:
            stream.write(text)
        return
    with tempfile.NamedTemporaryFile(dir=file.parent, delete=False) as stream:
        tmp = Path(stream.name)
        try:
            stream.write(text.encode())
            stream.flush()
            tmp.chmod(stat.S_IMODE(file.stat().st_mode) & 0o777)
            if read(file) != previous:
                raise ValueError('File changed in Linux. Reload it or save your edits as a new file.')
            tmp.replace(file)
        finally:
            tmp.unlink(missing_ok=True)


def rename_new(source, dest):
    # Debian renameat2 with RENAME_NOREPLACE prevents a concurrent terminal
    # operation from being overwritten between the existence check and rename.
    import ctypes
    libc = ctypes.CDLL(None, use_errno=True)
    if libc.renameat2(-100, os.fsencode(source), -100, os.fsencode(dest), 1):
        err = ctypes.get_errno()
        raise OSError(err, os.strerror(err), dest.name)


def copy_entry(source, dest):
    if dest == root or source in dest.parents:
        raise ValueError('Cannot copy a folder into itself')
    directory = source.is_dir()
    if not directory and not source.is_file():
        raise ValueError('Choose an existing file or folder')
    stem, suffix = (dest.name, '') if directory else (dest.stem, dest.suffix)
    # Publish only a complete copy. Keep links as links without traversing them.
    with tempfile.TemporaryDirectory(dir=dest.parent) as tmp:
        staged = Path(tmp) / 'item'
        if directory:
            shutil.copytree(source, staged, symlinks=True)
        else:
            shutil.copy2(source, staged, follow_symlinks=False)
        candidate = dest
        number = 1
        while True:
            try:
                rename_new(staged, candidate)
                return candidate.relative_to(root).as_posix()
            except FileExistsError:
                label = ' copy' if number == 1 else f' copy {number}'
                candidate = dest.with_name(stem + label + suffix)
                number += 1


def batch(req, action):
    # Check every source and every move destination before changing the tree.
    operation = req['operation']
    if operation not in ('copy', 'cut', 'delete'):
        raise ValueError('Unknown group operation')
    folder = path(req['folder']) if operation != 'delete' else root
    if not folder.is_dir():
        raise ValueError('Choose an existing destination folder')
    sources = {}
    for entry in req['items']:
        source = path(entry['path'])
        if source == root or not (source.is_file() or source.is_dir()):
            raise ValueError(f'Invalid or missing item: {entry["path"]}')
        if source.is_dir() != entry['directory']:
            raise ValueError(f'Item type changed: {entry["path"]}')
        sources[source] = (entry['path'], entry['directory'])
    plan = []
    destinations = set()
    for source, (name, directory) in sources.items():
        if any(ancestor in sources for ancestor in source.parents):
            continue
        if operation != 'delete' and (source == folder or source in folder.parents):
            raise ValueError('Cannot put a folder inside itself')
        dest = folder / source.name
        if operation == 'cut':
            if dest == source:
                continue
            if dest in destinations or dest.exists() or dest.is_symlink():
                raise ValueError(f'Destination already exists: {dest.name}')
            destinations.add(dest)
        plan.append((source, name, dest, directory))
    done = []
    for source, name, dest, directory in plan:
        try:
            if operation == 'copy':
                target = copy_entry(source, dest)
            elif operation == 'cut':
                rename_new(source, dest)
                target = dest.relative_to(root).as_posix()
            else:
                rename_new(path(name), slot(action, len(done)))
                target = ''
            done.append(dict(source=name, target=target))
        except (OSError, ValueError) as error:
            return dict(done=done, error=f'{name}: {error}')
    return dict(done=done)


# Moves are reversible in both directions. An empty endpoint represents a
# private storage slot outside the workspace (creation, copy or deletion).
history_dir = root.parent / '.oxide-explorer'
history_limit = 100


def slot(action, index):
    import uuid
    return history_dir / f"{uuid.UUID(action['id']).hex}-{index}"


def replay(action, undo):
    moves = []
    done = []
    for index, change in enumerate(action['changes']):
        start, end = change['source'], change['target']
        if undo:
            start, end = end, start
        backup = slot(action, index)
        source = path(start) if start else backup
        dest = path(end) if end else backup
        if source.is_symlink() or not (source.is_file() or source.is_dir()):
            raise ValueError(f'Cannot find {start or end}. History was not changed.')
        if dest.exists() or dest.is_symlink():
            raise ValueError(f'{end or start} already exists. Move it first and try again.')
        if not dest.parent.is_dir():
            raise ValueError(f'Missing destination folder for {end or start}.')
        moves.append((source, dest))
        done.append(dict(source=start, target=end))
    # A conflict in any row must leave the entire group untouched.
    completed = []
    try:
        for source, dest in moves:
            rename_new(source, dest)
            completed.append((source, dest))
    except OSError:
        for source, dest in reversed(completed):
            rename_new(dest, source)
        raise
    return done


def record(req):
    import fcntl
    import uuid
    history_dir.mkdir(mode=0o700, exist_ok=True)
    if history_dir.is_symlink():
        raise ValueError('History cannot be a symbolic link')
    index = history_dir / 'history.json'
    lock = os.open(history_dir, os.O_RDONLY | os.O_DIRECTORY | os.O_NOFOLLOW)
    try:
        fcntl.flock(lock, fcntl.LOCK_EX)
        if index.is_symlink():
            raise ValueError('Invalid history file')
        state = json.loads(index.read_text()) if index.exists() else {'undo': [], 'redo': []}
        op = req['op']
        expired = []
        if op in ('undo', 'redo'):
            if not state[op]:
                return dict(done=[], label='')
            action = state[op].pop()
            result = dict(done=replay(action, op == 'undo'), label=action['label'])
            state['redo' if op == 'undo' else 'undo'].append(action)
        else:
            action = dict(id=uuid.uuid4().hex)
            if op == 'batch':
                result = batch(req, action)
                if not result['done']:
                    return result
                operation = req['operation']
                action['label'] = {'copy': 'copy', 'cut': 'move', 'delete': 'deletion'}[operation]
                action['changes'] = [dict(source='' if operation == 'copy' else row['source'],
                                          target=row['target']) for row in result['done']]
            else:
                result = handle(req)
                renaming = op == 'rename'
                action['label'] = 'rename' if renaming else 'creation'
                action['changes'] = [dict(source=req['path'] if renaming else '',
                                          target=req['dest'] if renaming else req['path'])]
            expired = state['redo']
            state['redo'] = []
            state['undo'].append(action)
            if len(state['undo']) > history_limit:
                expired.append(state['undo'].pop(0))
        try:
            with tempfile.NamedTemporaryFile(dir=history_dir, mode='w', delete=False) as stream:
                json.dump(state, stream)
                stream.flush()
                os.fsync(stream.fileno())
            os.replace(stream.name, index)
        except OSError:
            replay(action, op != 'undo')
            raise
        for old in expired:
            for i in range(len(old['changes'])):
                item = slot(old, i)
                try:
                    if item.is_dir() and not item.is_symlink():
                        shutil.rmtree(item)
                    else:
                        item.unlink(missing_ok=True)
                except OSError:
                    pass  # The operation is already committed.
        return result
    finally:
        os.close(lock)


def dispatch(req):
    root.mkdir(exist_ok=True)
    if root.is_symlink():
        raise ValueError('Workspace cannot be a symbolic link')
    if req['op'] in ('undo', 'redo', 'batch', 'rename', 'mkdir') or (
            req['op'] == 'write' and req.get('previous') is None):
        return record(req)
    return handle(req)


def handle(req):
    op = req['op']
    file = path(req.get('path', ''))
    if op == 'list':
        entries = []
        for f in file.iterdir():
            if f.is_symlink() or not (f.is_file() or f.is_dir()):
                continue
            entries.append(dict(name=f.name, directory=f.is_dir()))
        return sorted(entries, key=lambda x: (not x['directory'], x['name']))
    if file == root:
        raise ValueError('Choose a file or subdirectory')
    if op == 'seed':
        if not file.exists():
            file.parent.mkdir(parents=True, exist_ok=True)
            with tempfile.TemporaryDirectory(dir=file.parent) as temp:
                for name, text in req['files'].items():
                    target = path(str(Path(temp).relative_to(root)) + '/' + name)
                    save(target, text, None)
                os.rename(temp, file)
        return
    if op == 'read':
        return read(file)
    if op == 'write':
        return save(file, req['text'], req.get('previous'))
    if op == 'mkdir':
        return file.mkdir(parents=True)
    if op == 'remove':
        return file.unlink()
    if op == 'remove_tree':
        # path() rejects symlink ancestors and the workspace root is protected above.
        return shutil.rmtree(file)
    if op == 'copy':
        return copy_entry(file, path(req['dest']))
    if op == 'rename':
        dest = path(req['dest'])
        if dest.exists():
            raise ValueError('Destination already exists')
        rename_new(file, dest)
        return
    if op in ('project', 'check_context'):
        folder = file.parent
        while folder != root and not (folder / 'Cargo.toml').is_file():
            folder = folder.parent
        if not (folder / 'Cargo.toml').is_file():
            if op == 'check_context':
                return None
            raise ValueError('No Cargo.toml found. Create a project in the Linux terminal first.')
        if op == 'check_context':
            if not shutil.which('cargo') or not shutil.which('rustc'):
                raise ValueError('Install Rust and Cargo in the Linux terminal to check this project.')
            # rustc reports paths relative to the Cargo workspace, even in a member.
            result = subprocess.run(['cargo', 'locate-project', '--workspace', '--message-format', 'plain'],
                                    cwd=folder, capture_output=True, text=True, timeout=10)
            workspace = Path(result.stdout.strip()).parent if result.returncode == 0 else folder
            if not workspace.is_relative_to(root):
                raise ValueError('Cargo workspace is outside ~/workspace')
            def dependencies(directory):
                try:
                    manifest = tomllib.loads(read(directory / 'Cargo.toml'))
                except tomllib.TOMLDecodeError:
                    return False  # Cargo will report the syntax error.
                def has_deps(value):
                    return isinstance(value, dict) and any(
                        (key.endswith('dependencies') and bool(item)) or has_deps(item)
                        for key, item in value.items())
                return has_deps(manifest)
            return dict(cwd=str(folder), root=workspace.relative_to(root).as_posix(),
                        dependencies=dependencies(folder) or (workspace != folder and dependencies(workspace)))
        return str(folder)
    raise ValueError('Unknown file operation')


try:
    print(json.dumps(dispatch(json.load(sys.stdin))))
except Exception as error:
    sys.exit(str(error))
