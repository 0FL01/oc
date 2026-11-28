"""Compare stock and Rust Home in isolated PTYs, without sending a prompt.

The Rust role uses a scripted bridge peer, NOT the TS backend. Only stock runs
with a real private TS backend. Raw recordings stay in an owned disk TMPDIR.
"""
import argparse
import ctypes
import fcntl
import json
import os
from pathlib import Path
import pty
import re
import select
import signal
import socket
import struct
import subprocess
import sys
import tempfile
import termios
import time


def compare(mode, args):
    cwd = Path('/work') / mode
    cwd.mkdir()
    (cwd / 'project').mkdir()
    env = dict(PATH='/opt:/usr/bin:/bin', TERM='xterm-256color', LANG='C.UTF-8', HOME=str(cwd),
               OPENCODE_DISABLE_MODELS_FETCH='true', OPENCODE_DISABLE_AUTOUPDATE='true')
    if args.truecolor:
        env['COLORTERM'] = 'truecolor'
    if mode == 'stock-plugin':
        (cwd / 'project' / 'opencode.json').write_text(json.dumps({'plugins': ['/opt/plugin']}))
        # The production plugin resolves its child by PATH. Keep real exec
        # semantics if it is reached, but distinguish refusal from crash/return.
        (cwd / 'bin').mkdir()
        launcher = cwd / 'bin' / 'oc2'
        launcher.write_text('#!/bin/sh\n: > "$HOME/child-spawned"\nexec /opt/oc2 "$@"\n')
        launcher.chmod(0o700)
        env['PATH'] = f'{launcher.parent}:' + env['PATH']
    master, slave = pty.openpty()
    fcntl.ioctl(slave, termios.TIOCSWINSZ, struct.pack('HHHH', args.rows, args.cols, 0, 0))
    original = termios.tcgetattr(slave)
    host_write, child_read = socket.socketpair()
    host_read, child_write = socket.socketpair()
    cmd = ['/opt/oc2', '__opencode-tui'] if mode == 'rust' else ['/opt/opencode', '--standalone']
    pid = os.fork()
    if pid == 0:
        os.setsid()
        fcntl.ioctl(slave, termios.TIOCSCTTY, 0)
        for fd in (0, 1, 2):
            os.dup2(slave, fd)
        if mode == 'rust':
            os.dup2(child_read.fileno(), 3)
            os.dup2(child_write.fileno(), 4)
        os.chdir(cwd / 'project')
        os.execve(cmd[0], cmd, env)
    child_read.close()
    child_write.close()
    data = bytearray()

    def screen():
        return subprocess.check_output(['/opt/screen'], input=bytes(data), timeout=2).decode()

    def pump():
        if select.select([master], [], [], 0.05)[0]:
            chunk = os.read(master, 65536)
            data.extend(chunk)
            assert len(data) <= 8 * 1024**2, 'PTY capture limit'
            if b'\x1b[6n' in chunk:
                os.write(master, b'\x1b[1;1R')

    def until(predicate, seconds):
        deadline = time.monotonic() + seconds
        while not predicate():
            assert time.monotonic() < deadline, f'{mode}: PTY checkpoint timed out'
            pump()

    try:
        if mode == 'rust':
            host_read.settimeout(5)
            with host_read.makefile('rb') as reader:
                assert json.loads(reader.readline(4096)) == {'type': 'hello', 'version': 1}
            catalog = dict(models=[], agents=[], agent_models={}, selection=dict(agent=None, model=None))
            init = dict(location=str(cwd / 'project'), session=None, catalog=catalog)
            host_write.sendall(json.dumps(dict(type='activate', version=1, init=init)).encode() + b'\n')
        def home_painted():
            frame = screen()
            # Don't require the end of the hint: an overlapping version is a
            # geometry regression, not a readiness timeout.
            return 'ctrl+p' in frame and 'agents' in frame and '╹▀' in frame

        until(home_painted, 15)
        if mode == 'stock-plugin':
            # Assert the actual plugin ran (not just that a Home frame exists).
            until(lambda: 'awaited shutdown hook' in screen(), 10)
        (cwd / 'home.txt').write_text(screen())
        marker = 'parity-draft-42'
        os.write(master, marker.encode())  # no Enter, no generation
        until(lambda: marker in screen(), 5)
        draft = screen()
        (cwd / 'draft.txt').write_text(draft)
        cells = [(i + 1, line.index(marker) + 1) for i, line in enumerate(draft.splitlines()) if marker in line]
        # Compare version *placement*, not the identity of distinct binaries.
        versions = [(i, match.end()) for i, line in enumerate(draft.splitlines(), 1)
                    if (match := re.search(r'\d+\.\d+\.\d+$', line.rstrip()))]
        hints = [i for i, line in enumerate(draft.splitlines(), 1) if 'ctrl+p commands' in line]
        if mode == 'rust':
            os.write(master, b'\x7f' * len(marker) + b'/exit\r')
            with host_read.makefile('rb') as reader:
                assert json.loads(reader.readline(4096)) == {'type': 'return', 'session': None}
        else:
            os.kill(pid, signal.SIGHUP)
        status = None

        def exited():
            nonlocal status
            joined, status = os.waitpid(pid, os.WNOHANG)
            return joined == pid

        until(exited, 5)
        pid = None
        assert termios.tcgetattr(slave) == original, 'termios not restored'
        exit_code = os.waitstatus_to_exitcode(status)
        print(json.dumps(dict(mode=mode, draft_cells=cells, hint_rows=hints, version_ends=versions, termios_restored=True,
                              exit=exit_code)), flush=True)
        if mode == 'rust':
            assert exit_code == 0, 'Rust did not quit cleanly'
        if mode == 'stock-plugin':
            assert not (cwd / 'child-spawned').exists(), 'unpatched host launched a Rust child'
        assert len(cells) == 1, 'ambiguous draft marker'
        return dict(draft=cells[0], hints=hints, versions=versions)
    finally:
        if pid is not None:
            try:
                os.kill(pid, signal.SIGKILL)
            except ProcessLookupError:
                pass
            os.waitpid(pid, 0)
        (cwd / 'frames.vt').write_bytes(data)
        host_write.close()
        host_read.close()
        os.close(slave)
        os.close(master)


def main():
    if not __debug__:
        sys.exit('run without Python optimization so the isolation and parity checks remain enabled')
    assert os.getuid() != 0
    settings = argparse.ArgumentParser(add_help=False)
    settings.add_argument('--truecolor', action='store_true')
    settings.add_argument('--cols', type=int, choices=range(80, 201), metavar='80..200', default=140)
    settings.add_argument('--rows', type=int, choices=range(12, 81), metavar='12..80', default=40)
    settings.add_argument('--check-unpatched-host', action='store_true',
                          help='also exercise the real plugin refusal on a stock host without its required hook')
    if sys.argv[1:2] != ['--inner']:
        parser = argparse.ArgumentParser(description=__doc__, parents=[settings])
        for name in ('opencode', 'oc2', 'screen'):
            parser.add_argument('--' + name, type=Path, required=True)
        parser.add_argument('--network', action='store_true', help=argparse.SUPPRESS)
        args = parser.parse_args()
        program = Path(__file__).resolve()
        if not args.network:
            tmpdir = os.environ['TMPDIR']
            os.execvpe('unshare', ['unshare', '--user', '--map-current-user', '--net', '--keep-caps',
                       sys.executable, '-I', str(program), '--network', *sys.argv[1:]],
                       {'PATH': '/usr/sbin:/usr/bin:/bin', 'TMPDIR': tmpdir})
        # Only bring up the isolated namespace's loopback. Drop all capabilities
        # before invoking bwrap; never mount HOME, runtime sockets or the repo.
        assert socket.if_nameindex() == [(1, 'lo')]
        subprocess.run(['ip', 'link', 'set', 'lo', 'up'], check=True)
        assert ctypes.CDLL(None).capset(ctypes.create_string_buffer(struct.pack('II', 0x20080522, 0)),
                                       ctypes.create_string_buffer(bytes(24))) == 0
        root = tempfile.mkdtemp(prefix='oc2-home-pair-', dir=os.environ['TMPDIR'])
        print('artifacts:', root, flush=True)
        command = ['bwrap', '--unshare-user', '--uid', str(os.getuid()), '--gid', str(os.getgid()),
                   '--unshare-pid', '--die-with-parent', '--ro-bind', '/usr', '/usr',
                   '--symlink', 'usr/bin', '/bin', '--symlink', 'usr/lib', '/lib', '--symlink', 'usr/lib64', '/lib64',
                   '--dev', '/dev', '--proc', '/proc', '--tmpfs', '/tmp', '--bind', root, '/work']
        for name in ('opencode', 'oc2', 'screen'):
            command.extend(['--ro-bind', str(getattr(args, name).resolve(strict=True)), '/opt/' + name])
        if args.check_unpatched_host:
            command.extend(['--ro-bind', str(program.parents[1]), '/opt/plugin'])
        command.extend(['--ro-bind', str(program), '/opt/probe.py', '--clearenv', '--setenv', 'PATH',
                        '/usr/bin:/bin', '--chdir', '/work', '--', '/usr/bin/python3', '-I', '/opt/probe.py', '--inner',
                        '--cols', str(args.cols), '--rows', str(args.rows)])
        if args.truecolor:
            command.append('--truecolor')
        if args.check_unpatched_host:
            command.append('--check-unpatched-host')
        os.execvp(command[0], command)
    assert Path('/work').is_dir() and not Path('/home').exists() and socket.if_nameindex() == [(1, 'lo')]
    assert all(int(line.split()[1], 16) == 0 for line in Path('/proc/self/status').read_text().splitlines()
               if line.startswith(('CapEff:', 'CapPrm:', 'CapAmb:')))
    args = settings.parse_args(sys.argv[2:])
    stock = compare('stock', args)
    rust = compare('rust', args)
    assert stock['hints'], 'stock checkpoint did not contain the complete command hint'
    version = [] if args.rows < 14 else [(args.rows - int(args.rows >= 16), args.cols - 2)]
    assert stock['versions'] == version, f'unexpected stock footer checkpoint: {stock=} {version=}'
    assert stock == rust, f'Home composer/footer geometry differs: {stock=} {rust=}'
    if args.check_unpatched_host:
        fallback = compare('stock-plugin', args)
        assert fallback == stock, 'fallback changed the stock Home geometry'


if __name__ == '__main__':
    main()
