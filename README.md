# FunkVault

Gestor de mods de **Friday Night Funkin'** para Android, hecho por lalo_cf con ayuda de Claude.
Fork de [Solar Launcher](https://github.com/Team-SolarEngine/solar-lanucher) de Team Solar Engine (licencia MIT),
con ideas de [WeekBox](https://github.com/Crew-Awesome/Weekbox).

## Qué hace

**Motores**
- Detecta `.PsychEngine`, `.PsychEnginev1.0.4`, `.PsychEngineOpt`, `.PsychEngineEK`, `.PsychEngineExtraKeys`,
  `.PSlice`, `.PSliceEngine`, `.NovaFlare`, `.CodenameEngine`, `.JSEngine` y cualquier carpeta oculta con `mods/` o `addons/`.
- Vincula cada carpeta con la app del juego: ícono, nombre completo y versión de la base (automático o a mano).
- Versión de FNF de cada motor (editable).
- Botón **Jugar** para abrir el juego.

**Mods**
- Solo muestra mods; las carpetas de personalización (fonts, images, scripts…) se ocultan.
- Ícono del mod (pack.png), nombre y descripción de pack.json.
- Activar/desactivar: en Psych y derivados cambia el `1`/`0` de `modsList.txt` (respeta todas las líneas).
- Prioridad (subir/bajar en `modsList.txt`), renombrar, borrar.
- Mover o copiar mods entre motores.
- Compatibilidad por mod guardada en `.funkvault.json` dentro del mod: varios motores compatibles y uno **principal**,
  con detección automática. Viaja dentro del .zip al exportar y se respeta al instalar (la del porter gana).
  Si alguien activa, mueve o instala el mod en un motor que no está marcado, se avisa y queda en el Registro
  (con "Bloquear motores no compatibles" en Ajustes, no lo deja).
- **Revisar y reparar**: archivos dañados (PNG/OGG falsos o vacíos), JSON con comas de más o comentarios,
  Lua con `!=`, `&&`, `||`, `!`, `//` y bloques sin `end`, HScript con llaves sin cerrar, XML sin `</TextureAtlas>`
  o sin su PNG. Arregla lo seguro y guarda los originales en FunkVault/Respaldos/Arreglos. También al instalar.
- Exportar un mod como .zip (FunkVault/Exportados) y compartirlo.
- **Perfiles**: guarda qué mods están activos y cámbialos de golpe (FunkVault/perfiles.json).

**Herramientas**
- **Espacio**: peso por motor y por mod, y detector de mods duplicados (mismo nombre o mismo contenido).
- **Respaldos**: comprime los mods de un motor con su `modsList.txt` en FunkVault/Respaldos y los restaura.
- **Modo creador** (Ajustes): revisión de optimización (PNG de más de 4096 px, WAV, OGG pesados, videos, shaders)
  y ficha `.txt` al exportar, lista para Telegram o YouTube.
- **Ajustes**: color de acento, animaciones, fondo, borrar tras instalar, abrir el juego al terminar,
  confirmar borrado, fuentes de Explorar y actualizaciones.

**Descargar e instalar**
- Descargas en segundo plano (servicio de Android) con notificación de progreso; una a la vez, en cola.
- Biblioteca en FunkVault/Descargas: instalar, descomprimir todo, compartir, renombrar o borrar.
- Explorar **LaloCF Ports** (bases, mods y scripts de lalocf-ports.xubi.org, como tarjetas con su ficha y enlaces)
  y **GameBanana**: categoría **Mod Folders** (nuevos, más gustados, actualizados) y todo FNF.
- Enlaces `?share=` de LaloCF Ports se abren en la app.
- .zip, .7z y .rar (el .rar depende de que compile UnRAR; si no, el workflow compila sin él y avisa).
- Si el comprimido trae un .apk, ofrece instalarlo (pide el permiso de instalar apps).
- **Mods de PC**: si el comprimido es un juego de PC (.exe + assets/), lo convierte en un mod folder de Psych Engine
  juntando `assets/` (shared, preload, librerías) y lo global de `mods/`, con `pack.json` y `pack.png` de 150×150
  si encuentra ícono. Solo lo deja funcionando; no optimiza.
- **GitHub**: los enlaces de repositorios abren una ficha con sus versiones y archivos (Android primero) y el código
  en .zip. Si no parece de FNF, pregunta antes de mostrarlo.
- FunkVault aparece en "Compartir directo" para enlaces.
- Enlaces de GameBanana, MediaFire, Google Drive, Dropbox o directos (pegar o **Compartir → FunkVault**).
- **Abrir con → FunkVault** para .zip del gestor de archivos.
- Detecta qué mods trae el comprimido (aunque vengan varios o dentro de otra carpeta) y de qué tipo son:
  Psych 0.6/0.7, Psych 1.0, Codename o V-Slice.
- Avisa si el mod no parece compatible con la base elegida (deja instalar igual).
- Registro de todo (descargas, instalaciones, errores) con opción de copiar.
- Botón atrás de Android: cierra solo lo último que se abrió (hoja, panel), luego vuelve a Motores y luego manda la app al fondo.

V-Slice no se toca: guarda sus mods en `Android/data` y tiene su propio botón en GameBanana.

## De dónde salen los datos de LaloCF Ports

La app lee `js/modules/data-mods.js`, `data-apks.js` y `data-scripts.js` de la página (sin ejecutarlos)
y lo creado o editado desde el panel en Firebase (`mods_custom`, `apks_custom`, `scripts_custom`,
`pinned_mods`, `new_mods_status`, `broken_links`, `downloads`), solo lectura.
No muestra borradores ni secretos. Si Firebase no responde, se ven solo los datos fijos.

## Compilar

GitHub Actions (`.github/workflows/main.yml`) compila en cada push a `main`
o a mano en **Actions → Compilar APK → Run workflow**. El APK queda en **Artifacts**.

Si el repo solo tiene `funkvault.zip`, el workflow lo descomprime antes de compilar.

### Firma

Sin configurar nada, cada compilación usa una llave temporal y hay que desinstalar antes de actualizar.
Para evitarlo, agrega los secretos `ANDROID_KEYSTORE` (keystore en base64) y `ANDROID_KEYSTORE_PASSWORD`.

La guía para crear esos secretos viene junto con la llave (`LEEME.txt`). La llave **no** va en el repo.

Con la llave fija, cada versión nueva (la de `tauri.conf.json`) se publica sola en **Releases**
como `FunkVault-vX.Y.Z.apk`, y la app avisa a los usuarios desde Ajustes.

## Estructura

- `src/` — interfaz (SvelteKit + Svelte 5).
- `src-tauri/src/` — Rust: motores y mods (`engines.rs`), descargas (`net.rs`),
  análisis (`analysis.rs`) y extracción (`archive.rs`) de comprimidos, registro (`logs.rs`),
  espacio, perfiles, respaldos y revisión de optimización (`tools.rs`), mods de PC (`pcport.rs`),
  revisar y reparar (`repair.rs`).
- `android-extra/FunkVaultPlugin.kt` — Android: permisos, apps instaladas, abrir con / compartir.
- `scripts/patch_android.py` — ajusta el proyecto Android que genera Tauri.
