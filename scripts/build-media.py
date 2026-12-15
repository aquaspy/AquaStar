#!/usr/bin/env python3
"""Build the offline recording sidecar from pinned, minimal sources."""
import argparse
import hashlib
import json
import os
from pathlib import Path
import platform
import shutil
import socket
import sys
import subprocess
import tarfile
import time
import urllib.error
import urllib.request

SOURCES = {
    'ffmpeg': ('8.1.3', 'https://ffmpeg.org/releases/ffmpeg-8.1.3.tar.xz', '7138d28c96d9d3e3af4ee3d8cad72741f8ffb40da90c1112235dea3ecd3178a3'),
    'openh264': ('2.6.0', 'https://codeload.github.com/cisco/openh264/tar.gz/refs/tags/v2.6.0', '558544ad358283a7ab2930d69a9ceddf913f4a51ee9bf1bfb9e377322af81a69'),
    'x264': ('stable', 'https://code.videolan.org/videolan/x264/-/archive/stable/x264-stable.tar.bz2', '740126cb48549ca4e2f09b4ae13beed592d5b54744044e38f28662fd96d0ba56'),
}
EXTENSIONS = {'ffmpeg': 'tar.xz', 'openh264': 'tar.gz', 'x264': 'tar.bz2'}
ROOT = Path(__file__).resolve().parents[1]

def media_cache(repo_root: Path) -> Path:
    return repo_root.parent / 'AquaStar-workspace' / 'builds' / 'media'

def run(args, cwd, env):
    subprocess.run([str(a) for a in args], cwd=cwd, env=env, check=True)

def fetch(url, archive):
    previous = socket.getdefaulttimeout()
    socket.setdefaulttimeout(60)
    try:
        for attempt in range(1, 8):
            try:
                urllib.request.urlretrieve(url, archive)
                return
            except (urllib.error.URLError, TimeoutError, OSError) as error:
                archive.unlink(missing_ok=True)
                if attempt == 7:
                    raise
                wait = min(60, 15 * attempt)
                print(f'Download failed ({error}). Retrying in {wait}s.', flush=True)
                time.sleep(wait)
    finally:
        socket.setdefaulttimeout(previous)

def main():
    parser = argparse.ArgumentParser(description=__doc__)
    parser.add_argument('--work', type=Path, default=media_cache(ROOT))
    parser.add_argument('--source-bundle', action='store_true', help='Archive corresponding sources, notices and the build recipe beside the build cache')
    parser.add_argument('--arch', choices=['x86_64', 'aarch64'], default='aarch64' if platform.machine().lower() in ('arm64','aarch64') else 'x86_64')
    args = parser.parse_args()
    host = {'Linux':'linux', 'Darwin':'macos', 'Windows':'windows'}.get(platform.system())
    if host is None:
        raise RuntimeError('Unsupported media build platform')
    tag = f'{host}-{args.arch}'
    work = args.work.resolve() / tag
    work.mkdir(parents=True, exist_ok=True)
    print(f'Preparing offline recording component for {tag}', flush=True)
    env = os.environ.copy()
    prefix = work / 'install'
    env['PKG_CONFIG_PATH'] = (prefix / 'lib/pkgconfig').as_posix()
    env.pop('PKG_CONFIG_SYSROOT_DIR', None)
    sources = {}
    for name, (version, url, digest) in SOURCES.items():
        archive = work / f'{name}-{version}.{EXTENSIONS[name]}'
        if not archive.exists():
            print(f'Downloading {name} {version} source…', flush=True)
            fetch(url, archive)
        if hashlib.sha256(archive.read_bytes()).hexdigest() != digest:
            raise RuntimeError(f'{name} source checksum mismatch')
        tree = work / f'{name}-{version}'
        if not tree.exists():
            with tarfile.open(archive) as handle:
                handle.extractall(work, filter='data')
        sources[name] = tree
    jobs = str(min(os.cpu_count() or 2, 8))
    arch = 'arm64' if args.arch == 'aarch64' and host == 'macos' else args.arch
    make_args = [f'PREFIX={prefix.as_posix()}', f'ARCH={arch}', 'BUILDTYPE=Release']
    if shutil.which('nasm', path=env.get('PATH')) is None:
        make_args.append('USE_ASM=No')
    if host == 'macos':
        env['MACOSX_DEPLOYMENT_TARGET'] = '12.3'
        env['CC'] = f'clang -arch {arch}'
        env['CXX'] = f'clang++ -arch {arch}'
        make_args += [f'CC={env["CC"]}',f'CXX={env["CXX"]}', 'OS=darwin']
    elif host == 'windows':
        make_args += ['OS=mingw_nt', 'CC=gcc', 'CXX=g++']
    run(['make','-j'+jobs,*make_args,'libraries'],sources['openh264'],env)
    run(['make',*make_args,'install-static'],sources['openh264'],env)
    bash = 'bash'
    if host == 'windows':
        msys_bash = Path(sys.executable).resolve().parents[2] / 'usr/bin/bash.exe'
        if not msys_bash.is_file():
            raise RuntimeError('Run the Windows media build using the MSYS2 MINGW64 Python toolchain.')
        bash = str(msys_bash)
    x264_env = env.copy()
    if host == 'macos':
        x264_env['CC'] = f'clang -arch {arch}'
        x264_env['CXXFLAGS'] = f'-arch {arch}'
        x264_env['CFLAGS'] = f'-arch {arch}'
    elif host == 'windows':
        x264_env['CC'] = 'gcc'
    x264_options = [f'--prefix={prefix.as_posix()}','--enable-static','--disable-opencl','--disable-avs','--disable-cli']
    if host == 'macos':
        # x264 picks its architecture from --host/config.guess, not from the
        # compiler's -arch flag, so an x86_64 build on an Apple Silicon host
        # would otherwise be configured (and assembled) as AARCH64.
        x264_options.append('--host=aarch64-apple-darwin' if arch == 'arm64' else '--host=x86_64-apple-darwin')
    if shutil.which('nasm', path=env.get('PATH')) is None:
        x264_options.append('--disable-asm')
    run([bash,'configure',*x264_options],sources['x264'],x264_env)
    run(['make','-j'+jobs],sources['x264'],x264_env)
    run(['make','install'],sources['x264'],x264_env)
    options = [f'--prefix={prefix.as_posix()}', '--disable-everything','--disable-autodetect','--disable-network',
        '--disable-doc','--disable-debug','--enable-small','--disable-shared','--enable-static',
        '--enable-ffmpeg','--enable-ffprobe','--enable-protocol=file,pipe','--enable-demuxer=rawvideo,mov',
        '--enable-muxer=mp4','--enable-decoder=rawvideo,h264',
        '--enable-gpl','--enable-libx264',
        '--enable-encoder=libopenh264,libx264','--enable-parser=h264',
        '--enable-filter=format,scale,null','--enable-swscale','--disable-swresample',
        '--enable-libopenh264', f'--extra-cflags=-I{(prefix / "include").as_posix()}', f'--extra-ldflags=-L{(prefix / "lib").as_posix()}',
        '--extra-libs=-lc++' if host == 'macos' else '--extra-libs=-lstdc++']
    if shutil.which('nasm', path=env.get('PATH')) is None:
        options.append('--disable-x86asm')
    if host == 'macos':
        options += [f'--arch={arch}',f'--cc=clang -arch {arch}',f'--cxx=clang++ -arch {arch}', '--enable-cross-compile', '--target-os=darwin']
    if host == 'windows':
        options += ['--target-os=mingw32', '--extra-ldexeflags=-static']
    run([bash,'configure',*options],sources['ffmpeg'],env)
    run(['make','-j'+jobs],sources['ffmpeg'],env)
    destination = ROOT / 'src-tauri/media'
    destination.mkdir(exist_ok=True)
    suffix = '.exe' if host == 'windows' else ''
    binary = destination / f'ffmpeg-{tag}{suffix}'
    shutil.copy2(sources['ffmpeg'] / f'ffmpeg{suffix}', binary)
    binary.chmod(0o755)
    if host == 'macos':
        helper = destination / f'capture-{tag}'
        run(['swiftc', '-O', '-target', f'{arch}-apple-macosx12.3', '-Xlinker', '-weak_framework', '-Xlinker', 'ScreenCaptureKit', ROOT / 'native/capture-macos.swift', '-o', helper], work, env)
        run(['codesign','--force','--sign','-',helper],work,env)
    notices = destination / f'licenses-{tag}' 
    notices.mkdir(exist_ok=True)
    shutil.copy2(sources['ffmpeg'] / 'COPYING.LGPLv2.1', notices / 'FFmpeg-LGPL-2.1.txt')
    shutil.copy2(sources['ffmpeg'] / 'COPYING.GPLv2', notices / 'FFmpeg-GPLv2.txt')
    shutil.copy2(sources['openh264'] / 'LICENSE', notices / 'OpenH264-BSD.txt')
    shutil.copy2(sources['x264'] / 'COPYING', notices / 'x264-GPLv2.txt')
    manifest = {'sources': SOURCES, 'configure': options, 'binarySha256': hashlib.sha256(binary.read_bytes()).hexdigest()}
    (notices / 'build.json').write_text(json.dumps(manifest, indent=2)+'\n')
    if args.source_bundle:
        bundle = args.work.resolve() / 'AquaStar-media-sources.tar.xz'
        with tarfile.open(bundle, 'w:xz') as archive:
            for name, (version, _, _) in SOURCES.items():
                source = work / f'{name}-{version}.{EXTENSIONS[name]}'
                archive.add(source, arcname=source.name)
            archive.add(Path(__file__), arcname='build-media.py')
            archive.add(notices, arcname='licenses-and-build')
        print(f'Corresponding sources: {bundle}')
    machine_arch = 'aarch64' if platform.machine().lower() in ('arm64','aarch64') else 'x86_64'
    if machine_arch == args.arch:
        run([binary,'-hide_banner','-encoders'],work,env)
    else:
        print('Cross-architecture component built; runtime validation requires its target architecture.')
    print(f'Bundled media: {binary} ({binary.stat().st_size} bytes)')

if __name__ == '__main__':
    main()
