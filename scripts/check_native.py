#!/usr/bin/env python3
"""Revisa que las librerías nativas del APK abran en el celular.

Android deja compilar una librería con funciones "pendientes" y solo las busca
al abrir la app: si falta una, la app se cierra sola al iniciar. Aquí se revisa:
  1. Que cada librería que pide (NEEDED) venga en el APK o sea del sistema.
  2. Que cada función pendiente exista en Android (API mínima) o en el APK.
Uso: check_native.py <apk> [api_minima]
Sale con 1 si algo falta.
"""
import os
import pathlib
import subprocess
import sys
import tempfile
import zipfile

SYSTEM = {
    "libc.so", "libm.so", "libdl.so", "liblog.so", "libandroid.so", "libEGL.so", "libGLESv1_CM.so",
    "libGLESv2.so", "libGLESv3.so", "libjnigraphics.so", "libz.so", "libOpenSLES.so", "libaaudio.so",
    "libvulkan.so", "libmediandk.so", "libnativewindow.so", "libsync.so", "libcamera2ndk.so",
    "libneuralnetworks.so", "libbinder_ndk.so", "libicu.so", "libamidi.so",
}


def tool(name):
    ndk = os.environ.get("NDK_HOME") or os.environ.get("ANDROID_NDK_HOME") or ""
    found = sorted(pathlib.Path(ndk).glob(f"toolchains/llvm/prebuilt/*/bin/{name}"))
    return str(found[0]) if found else name


def run(*args):
    return subprocess.run(args, capture_output=True, text=True, check=False).stdout


def needed(so):
    out = []
    for line in run(tool("llvm-readelf"), "-d", so).splitlines():
        if "(NEEDED)" in line and "[" in line:
            out.append(line.split("[", 1)[1].split("]", 1)[0])
    return out


def syms(so, undefined):
    flag = "--undefined-only" if undefined else "--defined-only"
    out = set()
    for line in run(tool("llvm-nm"), "-D", flag, so).splitlines():
        parts = line.split()
        if not parts:
            continue
        kind, name = (parts[-2], parts[-1]) if len(parts) >= 2 else ("U", parts[-1])
        # Las débiles (w/v) pueden faltar sin problema.
        if undefined and kind not in ("U",):
            continue
        out.add(name.split("@")[0])
    return out


def main():
    apk = sys.argv[1]
    api = sys.argv[2] if len(sys.argv) > 2 else "24"
    ndk = os.environ.get("NDK_HOME") or os.environ.get("ANDROID_NDK_HOME") or ""
    sysroot = sorted(pathlib.Path(ndk).glob(f"toolchains/llvm/prebuilt/*/sysroot/usr/lib/aarch64-linux-android/{api}"))
    if not sysroot:
        print(f"::warning::No encontré las librerías de Android API {api} en el NDK; no se puede revisar.")
        return 0
    sysroot = sysroot[0]

    with tempfile.TemporaryDirectory() as tmp:
        with zipfile.ZipFile(apk) as z:
            libs = [n for n in z.namelist() if n.startswith("lib/arm64-v8a/") and n.endswith(".so")]
            for n in libs:
                z.extract(n, tmp)
        bundled = {pathlib.Path(n).name: os.path.join(tmp, n) for n in libs}
        print("Librerías en el APK:", ", ".join(sorted(bundled)) or "ninguna")

        provided = set()
        for so in bundled.values():
            provided |= syms(so, False)
        for name in SYSTEM:
            p = sysroot / name
            if p.exists():
                provided |= syms(str(p), False)

        problems = []
        for name, so in sorted(bundled.items()):
            for dep in needed(so):
                if dep not in bundled and dep not in SYSTEM:
                    problems.append(f"{name} necesita {dep}, que no viene en el APK")
            missing = sorted(s for s in syms(so, True) if s not in provided)
            if missing:
                more = f" (y {len(missing) - 12} más)" if len(missing) > 12 else ""
                problems.append(f"{name}: funciones que no existen en Android {api}: {', '.join(missing[:12])}{more}")

    for p in problems:
        print(f"::error::Librería nativa: {p}")
    if problems:
        print("La app se cerraría al abrir.")
        return 1
    print("Librerías nativas bien: la app debe abrir.")
    return 0


if __name__ == "__main__":
    sys.exit(main())
