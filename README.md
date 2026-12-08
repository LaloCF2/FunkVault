# FunkVault

**Tus mods de Friday Night Funkin' ordenados, descargados e instalados desde el celular.** Sin andar moviendo carpetas a mano.

Por **LaloCF** ([@lalo_cf](https://t.me/lalo_cf_mods)). Hecha para mí y, sobre todo, para ustedes: los que juegan FNF en el móvil y quieren que todo simplemente funcione.

- Mis ports, bases y scripts: https://lalocf-ports.xubi.org/
- Editor de spritesheets en el móvil: https://lalocf2.github.io/spritesheet-generator-fnf/
- Mi canal de Telegram (avisos y dudas): https://t.me/lalo_cf_mods

---

## Para qué sirve

Si juegas mods en el celular ya sabes cómo es: bajas un zip, lo abres con un gestor de archivos, buscas la carpeta del juego, metes el mod, activas el mod, y rezas para que no truene. FunkVault hace todo eso por ti y además te avisa cuando algo viene mal.

- Descargas el mod desde la app (o le compartes el enlace).
- La app detecta qué trae el zip y de qué motor es.
- Lo instala en la carpeta correcta.
- Lo activas o desactivas con un toque.
- Si algo viene dañado, te avisa y arregla lo que se pueda.

---

## Novedades de la 0.7.0

- **Descargas mucho más rápidas:** hasta 8 conexiones por archivo que se reparten el trabajo hasta el final, y el Wi-Fi ya no se va a "ahorro de energía" mientras bajas.
- **Siguen donde se quedaron:** si pausas, cancelas, se corta el internet o cierras la app, al tocar **Seguir** continúa con lo que ya llevaba. Si el archivo cambió en el servidor, empieza de cero solito (o tú eliges **Empezar de cero**).
- **Varias descargas a la vez** (1, 2 o 3, tú eliges) e **historial** de lo que ya bajaste.
- **Soporte para .rar.**
- **FNF oficial (V-Slice): rayitas para ordenar mods.** El juego los carga por nombre, así que FunkVault les pone 01-, 02-… al inicio de la carpeta.
- **Avisos de versiones nuevas:** vincula tus mods con su ficha de GameBanana (uno por uno o todos de una vez) y te aviso cuando los actualicen.
- **Modo creador:** estadísticas de descargas de LaloCF Ports (total, semana, hoy y los últimos 14 días), colores en el editor de código (Lua, HScript, JSON, XML, shaders) con atajos para comentar, duplicar línea y acomodar JSON, y en el explorador: juntar archivos de varias carpetas para el Spritesheet Generator, elegir en qué herramienta abrirlos e **importar el resultado** reemplazando el original en su misma ruta (o con otro nombre). También ordenar, filtrar por tipo, carpetas fijadas, duplicar, copiar ruta y crear archivos.

## Novedades de la 0.6.0

- **FNF oficial (V-Slice):** ya entra a sus mods usando la carpeta **Data Folder** del juego (sin root). Los activas, apagas, borras y renombras como en cualquier otra base.
- **Carpeta de apagados:** los mods que no quieres jugar se mueven a una carpeta aparte (tú eliges cuál) y regresan con un toque.
- **SwaggyMods** como fuente nueva en Explorar, además de LaloCF Ports y GameBanana (cada pestaña con su logo).
- **Descargas más rápidas:** los archivos grandes se bajan en varias partes a la vez, como en el navegador.
- **MediaFire arreglado:** la app toca el botón de descarga como si fueras tú, con las mismas cookies que Chrome.
- **Imágenes más rápidas** en Explorar (se piden ya achicadas).
- Cuando bajas uno de mis ports desde la app, **cuenta la descarga** igual que en la página.
- **Buscar al culpable del crasheo**, **instalar desde un archivo del celular**, aviso para **bajar solo con Wi-Fi**, temas y color de acento propio, y tarjetas de bases con hasta 5 colores y varios fondos.
- **Modo creador:** explorador de archivos de las bases (editar código, mover, renombrar, mayúsculas/minúsculas), editor de spritesheets dentro de la app y un montón de herramientas de porter (mayúsculas, cosas de PC, sprites, canciones, duplicados, reemplazar texto, archivos sin usar y **Revisar todo**).

---

## Cómo instalarla

1. Ve a **[Releases](../../releases)** y descarga el `.apk` más reciente.
2. Ábrelo. Si Android pide permiso para "instalar apps desconocidas", dáselo a tu navegador o gestor de archivos.
3. Listo. Las siguientes versiones te las avisa la app sola desde **Ajustes → Buscar actualizaciones**.

> Si tenías una versión de prueba anterior, desinstálala **una sola vez**. Desde esta versión las actualizaciones se instalan encima sin perder nada.

---

## Cómo se usa (rápido)

1. **Motores.** Al abrir, la app busca tus bases de FNF instaladas (Psych, P-Slice, NovaFlare, Codename, JS Engine…). Entra a la que quieras usar.
2. **Mods.** Ahí ves tus mods con su ícono y nombre. Los activas, desactivas, subes o bajas de prioridad, renombras, borras, o los mueves a otra base.
3. **Explorar.** Busca mods nuevos en **LaloCF Ports**, **GameBanana** o **SwaggyMods**. Tocas el mod, ves su ficha y sus enlaces de descarga. (SwaggyMods es una página de otra persona: algunos de sus mods puede que no se dejen bajar desde la app; en esos casos se abre su página.)
4. **Descargar.** Se baja en segundo plano con notificación. Al terminar, te pregunta dónde instalarlo.
5. **Jugar.** Botón **Jugar** y abre tu base directamente.

También puedes pegar un enlace (GameBanana, MediaFire, Google Drive, Dropbox o directo) o usar **Compartir → FunkVault** desde cualquier app. Y si tienes un `.zip` en tu gestor de archivos, **Abrir con → FunkVault**.

---

## Lo que hace

### Motores y mods
- Detecta Psych Engine y sus versiones, P-Slice, NovaFlare, Codename, JS Engine y cualquier carpeta oculta con `mods/`.
- Muestra solo los mods; las carpetas de personalización (fonts, images, scripts…) las esconde para que no estorben.
- Activa y desactiva mods respetando tu `modsList.txt`.
- Exporta un mod como `.zip` para compartirlo.
- **Perfiles:** guarda qué mods tienes activos y cámbialos todos de golpe (uno para jugar, otro para probar, etc.).

### Compatibilidad entre motores
Un mod puede funcionar en varios motores (por ejemplo Psych y P-Slice). Tú marcas cuáles y eliges cuál es el **principal**. Si alguien intenta usar el mod en un motor que no está marcado, la app le avisa y lo deja en el Registro. Si activas **"Bloquear motores no compatibles"** en Ajustes, ni lo deja. Esa info viaja dentro del zip, así que cuando compartes tu mod, los demás ya la reciben.

### Revisar y reparar
Revisa el mod (al instalar o cuando quieras) y busca:
- imágenes y audios dañados (por ejemplo un mp3 renombrado a .ogg),
- JSON con comas de más o comentarios,
- scripts Lua con errores típicos (`!=`, `&&`, `||`, `//`, bloques sin `end`),
- HScript con llaves sin cerrar,
- XML de spritesheets sin cerrar o sin su PNG.

Lo simple lo arregla solo, y guarda el archivo original en `FunkVault/Respaldos/Arreglos`. Lo difícil te lo avisa, no lo toca.

### Mods de PC a mod folder
Si bajas un zip que es un juego de PC (trae `.exe` y `assets/`), la app te ofrece **Convertir a mod folder**. Junta lo que importa, crea el `pack.json`, y si encuentra un ícono lo deja de 150×150 como `pack.png`. Solo lo deja funcionando, no lo optimiza. Funciona para Psych y derivados (para Codename no).

### GitHub
Pega o comparte un enlace de un repositorio y se abre una ficha con sus versiones y archivos (los de Android salen primero). Si el repo no parece de FNF, te pregunta antes de mostrarlo, para que no bajes cosas que no son.

### Herramientas
- **Espacio:** cuánto pesa cada motor y cada mod, y detecta mods duplicados.
- **Respaldos:** comprime los mods de un motor y los restaura cuando quieras.
- **Modo creador** (en Ajustes): revisa si tus mods están optimizados (PNG gigantes, audios pesados, videos, shaders) y genera la ficha `.txt` al exportar, lista para pegar en Telegram o YouTube.
- **Registro:** todo lo que pasó (descargas, instalaciones, errores) con botón para copiarlo, por si me tienes que mandar el error.

---

## Preguntas que me hacen seguido

**¿Funciona con V-Slice (el FNF oficial)?**
Sí. Entra a la base y toca **Dar acceso**. En el selector abre el menú (las tres rayitas), elige **FNF · Data Folder** y toca **Usar esta carpeta**. Es una sola vez.

**La descarga va lenta o MediaFire no baja.**
Prueba otra vez con Wi-Fi. Si un enlace de MediaFire sigue sin bajar, ábrelo en el navegador, descárgalo y luego ábrelo con **Abrir con → FunkVault**.

**¿Y los `.rar`?**
Por ahora esta versión abre `.zip` y `.7z`. El `.rar` depende de una librería que no compiló todavía; si tu mod viene en `.rar`, descomprímelo con tu gestor de archivos y vuelve a intentarlo.

**La app me dice que el mod no es compatible con mi base.**
Es un aviso, no un bloqueo (a menos que tú lo hayas activado en Ajustes). Si lo instalas igual y truena, es probable que sea por eso.

**¿Cuándo se actualiza?**
Cada vez que subo una versión nueva a Releases, la app te avisa en Ajustes.

**Algo no funciona.**
Abre el **Registro**, copia el error y mándamelo por Telegram con el nombre del mod. Mientras más detalles, más rápido lo arreglo. ¡Ánimo!

---

## Créditos y licencia

- FunkVault es un fork de **[Solar Launcher](https://github.com/Team-SolarEngine/solar-lanucher)** de Team Solar Engine, con ideas de [WeekBox](https://github.com/Crew-Awesome/Weekbox).
- Hecho por LaloCF con ayuda de Claude (Anthropic).
- Licencia **MIT**: puedes usarlo y modificarlo, pero conserva los avisos de copyright de arriba (Team Solar y LaloCF).

Los mods que descargas con la app son de sus respectivos creadores. Respeta sus créditos.
