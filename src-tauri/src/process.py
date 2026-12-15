"""Run a stage in a guest process group. SSH EOF or Stop ends the group."""
import json
import os
import signal
import subprocess
import sys
import threading

commands = os.fdopen(os.dup(0))
args = json.loads(commands.readline())
os.chdir(args['cwd'])
if args['ignore_case']:
    os.environ['IGNORE_CASE'] = '1'
try:
    child = subprocess.Popen(args['argv'], stdin=subprocess.PIPE, start_new_session=True)
except FileNotFoundError:
    sys.exit('Install Rust and Cargo in the Linux terminal before running this project.')


def control():
    for line in commands:
        data = json.loads(line)
        if data is None:
            child.stdin.close()
        else:
            try:
                child.stdin.write(data.encode())
                child.stdin.flush()
            except (BrokenPipeError, ValueError):
                pass
    try:
        os.killpg(child.pid, signal.SIGKILL)
    except ProcessLookupError:
        pass


threading.Thread(target=control, daemon=True).start()
sys.exit(child.wait())
