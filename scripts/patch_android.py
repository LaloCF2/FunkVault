"""Ajusta el proyecto Android que genera `tauri android init`.

- Copia FunkVaultPlugin.kt junto a MainActivity.kt.
- Agrega permisos y filtros de "Abrir con" / "Compartir" al AndroidManifest.xml.
- Agrega reglas de ProGuard para que R8 no borre el plugin.
- Copia los íconos de src-tauri/icons/android.

Uso: python3 scripts/patch_android.py  (desde la raíz del proyecto)
"""
import pathlib
import shutil
import sys

ROOT = pathlib.Path(__file__).resolve().parent.parent
GEN = ROOT / "src-tauri" / "gen" / "android"
APP = GEN / "app"


def fail(msg):
    print(f"[patch] ERROR: {msg}")
    sys.exit(1)


if not APP.is_dir():
    fail(f"No existe {APP}. ¿Se ejecutó 'tauri android init'?")

# 1. Plugin Kotlin
activities = list((APP / "src" / "main").rglob("MainActivity.kt"))
if not activities:
    fail("No se encontró MainActivity.kt")
target_dir = activities[0].parent
for kt in sorted((ROOT / "android-extra").glob("*.kt")):
    shutil.copy(kt, target_dir / kt.name)
    print(f"[patch] {kt.name} -> {target_dir}")
# El botón atrás pasa siempre por FunkVaultPlugin (onBackPressedDispatcher),
# así no se salta a la página anterior del WebView con una hoja abierta.
main_kt = activities[0]
mk = main_kt.read_text()
if "onKeyDown" not in mk and "class MainActivity" in mk:
    method = (
        "\n  // FunkVault: el botón atrás lo decide la interfaz (window.__fvBack)\n"
        "  override fun onKeyDown(keyCode: Int, event: android.view.KeyEvent?): Boolean {\n"
        "    if (keyCode == android.view.KeyEvent.KEYCODE_BACK) {\n"
        "      onBackPressedDispatcher.onBackPressed()\n"
        "      return true\n"
        "    }\n"
        "    return super.onKeyDown(keyCode, event)\n"
        "  }\n"
    )
    import re
    m = re.search(r"class MainActivity\s*:\s*TauriActivity\(\)\s*\{", mk)
    if m:
        mk = mk[: m.end()] + method + mk[m.end():]
    else:
        mk = re.sub(r"class MainActivity\s*:\s*TauriActivity\(\)", "class MainActivity : TauriActivity() {" + method + "}", mk, count=1)
    main_kt.write_text(mk)
print("[patch] MainActivity.kt:\n" + main_kt.read_text())

# 2. Permisos
manifest = APP / "src" / "main" / "AndroidManifest.xml"
text = manifest.read_text()
perms = [
    '<uses-permission android:name="android.permission.MANAGE_EXTERNAL_STORAGE" />',
    '<uses-permission android:name="android.permission.READ_EXTERNAL_STORAGE" android:maxSdkVersion="32" />',
    '<uses-permission android:name="android.permission.WRITE_EXTERNAL_STORAGE" android:maxSdkVersion="29" />',
    '<uses-permission android:name="android.permission.QUERY_ALL_PACKAGES" />',
    '<uses-permission android:name="android.permission.FOREGROUND_SERVICE" />',
    '<uses-permission android:name="android.permission.FOREGROUND_SERVICE_DATA_SYNC" />',
    '<uses-permission android:name="android.permission.POST_NOTIFICATIONS" />',
    '<uses-permission android:name="android.permission.REQUEST_INSTALL_PACKAGES" />',
    '<uses-permission android:name="android.permission.ACCESS_NETWORK_STATE" />',
    '<uses-permission android:name="android.permission.ACCESS_WIFI_STATE" />',
    '<uses-permission android:name="android.permission.WAKE_LOCK" />',
]
missing = [p for p in perms if p.split('"')[1] not in text]
if missing:
    idx = text.find("<application")
    if idx == -1:
        fail("AndroidManifest.xml sin <application>")
    text = text[:idx] + "\n    ".join(missing) + "\n    " + text[idx:]
if "enableOnBackInvokedCallback" not in text:
    text = text.replace("<application", '<application android:enableOnBackInvokedCallback="true"', 1)
if "requestLegacyExternalStorage" not in text:
    text = text.replace("<application", '<application android:requestLegacyExternalStorage="true"', 1)

# "Abrir con" para comprimidos, "Compartir" de archivos/enlaces y enlaces de GameBanana.
ARCHIVE_MIMES = [
    "application/zip",
    "application/x-zip-compressed",
    "application/x-7z-compressed",
    "application/x-rar-compressed",
    "application/vnd.rar",
    "application/octet-stream",
]
filters = (
    "\n        <!-- FunkVault: abrir con -->\n"
    "        <intent-filter>\n"
    '            <action android:name="android.intent.action.VIEW" />\n'
    '            <category android:name="android.intent.category.DEFAULT" />\n'
    '            <category android:name="android.intent.category.BROWSABLE" />\n'
    '            <data android:scheme="content" />\n'
    '            <data android:scheme="file" />\n'
    + "".join(f'            <data android:mimeType="{m}" />\n' for m in ARCHIVE_MIMES)
    + "        </intent-filter>\n"
    "        <!-- FunkVault: compartir -->\n"
    "        <intent-filter>\n"
    '            <action android:name="android.intent.action.SEND" />\n'
    '            <category android:name="android.intent.category.DEFAULT" />\n'
    '            <data android:mimeType="text/plain" />\n'
    + "".join(f'            <data android:mimeType="{m}" />\n' for m in ARCHIVE_MIMES)
    + "        </intent-filter>\n"
    "        <!-- FunkVault: enlaces de GameBanana -->\n"
    "        <intent-filter>\n"
    '            <action android:name="android.intent.action.VIEW" />\n'
    '            <category android:name="android.intent.category.DEFAULT" />\n'
    '            <category android:name="android.intent.category.BROWSABLE" />\n'
    '            <data android:scheme="https" android:host="gamebanana.com" android:pathPrefix="/mods/" />\n'
    "        </intent-filter>\n"
    "        <!-- FunkVault: enlaces de LaloCF Ports (?share=) -->\n"
    "        <intent-filter>\n"
    '            <action android:name="android.intent.action.VIEW" />\n'
    '            <category android:name="android.intent.category.DEFAULT" />\n'
    '            <category android:name="android.intent.category.BROWSABLE" />\n'
    '            <data android:scheme="https" android:host="lalocf-ports.xubi.org" />\n'
    "        </intent-filter>\n"
    "        <!-- FunkVault: versiones de GitHub (…/releases) -->\n"
    "        <intent-filter>\n"
    '            <action android:name="android.intent.action.VIEW" />\n'
    '            <category android:name="android.intent.category.DEFAULT" />\n'
    '            <category android:name="android.intent.category.BROWSABLE" />\n'
    '            <data android:scheme="https" android:host="github.com" android:pathPattern="/.*/.*/releases.*" />\n'
    "        </intent-filter>\n        "
)
if "FunkVault: abrir con" not in text:
    end = text.find("</activity>")
    if end == -1:
        fail("AndroidManifest.xml sin </activity>")
    text = text[:end] + filters + text[end:]

# Atajo para "Compartir directo" (que FunkVault salga arriba al compartir).
if "android.app.shortcuts" not in text:
    end = text.find("</activity>")
    text = text[:end] + '    <meta-data android:name="android.app.shortcuts" android:resource="@xml/fv_shortcuts" />\n        ' + text[end:]

# Servicio de descargas y proveedor de archivos (instalar APK / compartir).
if "DownloadService" not in text:
    app_extra = (
        '    <service android:name=".DownloadService" android:exported="false" '
        'android:foregroundServiceType="dataSync" />\n'
        '        <provider android:name=".FvFileProvider" '
        'android:authorities="${applicationId}.fvprovider" '
        'android:exported="false" android:grantUriPermissions="true">\n'
        '            <meta-data android:name="android.support.FILE_PROVIDER_PATHS" '
        'android:resource="@xml/fv_file_paths" />\n'
        '        </provider>\n    '
    )
    end = text.find("</application>")
    if end == -1:
        fail("AndroidManifest.xml sin </application>")
    text = text[:end] + app_extra + text[end:]

# Una sola ventana: los archivos nuevos llegan a la app ya abierta.
act = text.find("<activity")
if act != -1:
    close = text.find(">", act)
    tag = text[act:close]
    if "android:launchMode" in tag:
        import re
        tag2 = re.sub(r'android:launchMode="[^"]*"', 'android:launchMode="singleTask"', tag)
    else:
        tag2 = tag.replace("<activity", '<activity android:launchMode="singleTask"', 1)
    text = text[:act] + tag2 + text[close:]

manifest.write_text(text)
print("[patch] AndroidManifest.xml:\n" + text)

# 3. ProGuard
rules = APP / "proguard-rules.pro"
extra = (
    "\n# FunkVault: el plugin se carga por reflexión desde Rust\n"
    "-keep class com.lalocf.funkvault.** { *; }\n"
    "-keep @app.tauri.annotation.TauriPlugin class * { *; }\n"
    "-keepclassmembers class * { @app.tauri.annotation.Command public *; }\n"
    "-keepclassmembers class * { @app.tauri.annotation.ActivityCallback public *; }\n"
)
old = rules.read_text() if rules.exists() else ""
if "FunkVault" not in old:
    rules.write_text(old + extra)
print("[patch] proguard-rules.pro listo")

# 3a. Recursos XML (rutas del FileProvider y atajo de compartir).
xml_dir = APP / "src" / "main" / "res" / "xml"
xml_dir.mkdir(parents=True, exist_ok=True)
(xml_dir / "fv_file_paths.xml").write_text(
    '<?xml version="1.0" encoding="utf-8"?>\n'
    '<paths>\n'
    '    <external-path name="almacenamiento" path="." />\n'
    '    <cache-path name="cache" path="." />\n'
    '    <files-path name="archivos" path="." />\n'
    '</paths>\n'
)
(xml_dir / "fv_shortcuts.xml").write_text(
    '<?xml version="1.0" encoding="utf-8"?>\n'
    '<shortcuts xmlns:android="http://schemas.android.com/apk/res/android">\n'
    '    <share-target android:targetClass="com.lalocf.funkvault.MainActivity">\n'
    '        <data android:mimeType="text/plain" />\n'
    '        <category android:name="com.lalocf.funkvault.category.SHARE_TARGET" />\n'
    '    </share-target>\n'
    '</shortcuts>\n'
)
print("[patch] res/xml listo")

# 3b. Que las advertencias de lint no detengan la compilación.
gradle = APP / "build.gradle.kts"
if gradle.exists():
    g = gradle.read_text()
    if "FunkVault lint" not in g:
        g += "\n// FunkVault lint\nandroid {\n    lint {\n        abortOnError = false\n        checkReleaseBuilds = false\n    }\n}\n"
        g += "\n// FunkVault dependencias\ndependencies {\n    implementation(\"androidx.core:core-ktx:1.13.1\")\n    implementation(\"androidx.activity:activity-ktx:1.9.3\")\n}\n"
        gradle.write_text(g)
        print("[patch] lint ajustado")

# 4. Íconos
icons = ROOT / "src-tauri" / "icons" / "android"
res = APP / "src" / "main" / "res"
if icons.is_dir():
    for sub in icons.iterdir():
        if sub.is_dir():
            dest = res / sub.name
            dest.mkdir(parents=True, exist_ok=True)
            for f in sub.iterdir():
                shutil.copy(f, dest / f.name)
    print("[patch] íconos copiados")

# 5. libc++_shared.so (lo necesita el soporte .rar, que está en C++).
import os
ndk = os.environ.get("NDK_HOME") or os.environ.get("ANDROID_NDK_HOME")
if ndk:
    found = sorted(pathlib.Path(ndk).glob("toolchains/llvm/prebuilt/*/sysroot/usr/lib/aarch64-linux-android/libc++_shared.so"))
    if found:
        jni = APP / "src" / "main" / "jniLibs" / "arm64-v8a"
        jni.mkdir(parents=True, exist_ok=True)
        shutil.copy(found[0], jni / "libc++_shared.so")
        print(f"[patch] libc++_shared.so copiado desde {found[0]}")
    else:
        print("[patch] aviso: no encontré libc++_shared.so en el NDK")

print("[patch] listo")
