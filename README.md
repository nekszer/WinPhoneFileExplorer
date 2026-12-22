# wmexplorer

Explorador de archivos local para **Windows** inspirado en el Explorador de Windows 10 Mobile: rail lateral, encabezado con ruta editable, orden por nombre/fecha/tamaño/tipo, vistas Lista/Cuadrícula/Iconos/Contenido, barra inferior de comandos y selección táctil/ratón.

Construido con **Rust + Tauri 2 + Svelte 5 + TypeScript**, 100 % offline, sin telemetría ni cuentas.

> **Estado:** v0.1 Windows (release candidate) y **base inicial de Android** en desarrollo (ver [`docs/ANDROID.md`](docs/ANDROID.md)).

[Licencia MIT](LICENSE) · [Contribuir](CONTRIBUTING.md) · [Seguridad](SECURITY.md) · [Usar en lugar del Explorador de Windows](docs/REEMPLAZAR-EXPLORADOR.md) · [Pruebas en VM y rendimiento](docs/PRUEBAS-VM.md) · [Android](docs/ANDROID.md)

## Funcionalidad

- **Ventana sin barra de título nativa** con controles Minimizar / Maximizar-Restaurar / Cerrar integrados en la barra de pestañas.
- **Pestañas** (`Ctrl+T`, `Ctrl+W`, `Ctrl+Tab`) con ruta, historial y título independientes; barra lateral que conserva su estado expandido/colapsado y muestra letras de unidad (`C:`, `D:`, …) cuando está colapsada.
- **Inicio "Este equipo"** con carpetas conocidas, unidades locales con capacidad usada/total, y ubicaciones de red (UNC o rutas montadas) agregadas manualmente.
- **Navegación** con rail/drawer, breadcrumb, subir, atrás (`Alt+Izq`/`Backspace`) e historial; barra de ruta editable (`Ctrl+L`) con sugerencias.
- **8 modos de vista**: Iconos muy grandes, Iconos grandes, Iconos medianos, Iconos pequeños, Lista, Detalles (columnas ordenables), Iconos (mosaicos) y Contenido.
  - El botón **Vista** cambia al siguiente modo con un clic; mantener presionado (long-press) o clic derecho abre las opciones.
  - Las vistas **Lista** y **Detalles** muestran solo iconos de tipo (sin miniaturas de imágenes o videos).
- **Selección**: clic sencillo selecciona; doble clic (o `Enter`) abre carpetas/archivos. Selección múltiple con `Ctrl`/`Shift`, arrastre (marquee), modo Seleccionar y pulsación larga táctil.
- **Paneles Detalles y Vista previa**: toggles en la fila superior derecha sobre el contenido; al fijar Detalles sin selección se muestran los datos de la carpeta actual. En escritorio; en Android el toque abre directamente.
- **Miniaturas** JPEG de imágenes con caché en disco (LRU 200 MB).
- **Búsqueda recursiva** por nombre con debounce, cancelación y límite de 500 resultados (botón Buscar).
- **Selección incremental al escribir (type-ahead)**: sin enfocar ningún campo, escribe en una carpeta/archivo para seleccionar el elemento cuyo nombre coincide con el prefijo, como el Explorador de Windows. `Backspace` edita el prefijo y `Escape` lo limpia sin abrir el cuadro de búsqueda.
- **Vista previa de archivos comprimidos e imágenes**: `.zip`, `.rar`, `.7z`, `.iso` e `.img` (ISO9660) se abren como una carpeta virtual, sin descomprimir, con breadcrumb, historial, pestañas y orden. Doble clic en un archivo interno extrae solo ese elemento a una carpeta temporal y lo abre con la app predeterminada. Botón "Abrir con app externa".
- **Operaciones de archivos**: crear carpeta, renombrar (`F2`), eliminar con confirmación a la Papelera (`Delete`), copiar/cortar/pegar (`Ctrl+C/X/V`) con confirmación al mover, resolución de conflictos (Reemplazar / Conservar ambos / Omitir / Cancelar), progreso, cancelación y resumen de errores parciales.
- **Ocultos** con ajuste global y acción Ocultar/Mostrar; **iconos personalizados** para unidades, ubicaciones de red y carpetas (iconos integrados o archivo `.ico`), persistidos en `%APPDATA%\com.wmexplorer.app\settings.json`.
- **Estilo Windows 10 Mobile (Metro)** y estilo **Windows 11 (Fluent)** con reveal, sombras y **Acrylic** en toda la ventana (transparencia con el escritorio detrás cuando el sistema lo soporta).
- **Color de acento** que sigue el acento de Windows por defecto o se elige de la paleta/color personalizado.
- **Tema** Sistema / Oscuro / Claro; mostrar extensiones; vista predeterminada; atajos de teclado y foco visible.
- **Apertura segura**: confirmación adicional para tipos de alto riesgo (ejecutables, instaladores, scripts, accesos directos, documentos con macros) directos o dentro de comprimidos; conservación de Mark-of-the-Web (`Zone.Identifier`) al copiar y extraer. La app no es un antivirus: delega la detección en Microsoft Defender/SmartScreen.

## Instalación

Requisitos del sistema: **Windows 10 22H2+ o Windows 11 x64** con WebView2 Runtime.

Descarga los binarios desde la sección **Releases** del repositorio:

- **Instalador NSIS (Windows):** `wmexplorer_0.1.0_x64-setup.exe`
- **Portable (Windows):** `wmexplorer_0.1.0_x64-portable.exe`
- **Android (preview arm64):** `wmexplorer_0.1.0_android-arm64-preview.apk` (firmado con clave de depuración para sideload; requiere activar "Instalar apps desconocidas")

El workflow `.github/workflows/release.yml` compila y publica ambos artefactos al empujar un tag `v*` (o manualmente con `workflow_dispatch` para descargar los artifacts).

También puedes compilarlo desde el código fuente.

## Compilar desde el código fuente

Requisitos de desarrollo:

- Node.js 20+ (recomendado 22) y npm
- Rust estable con toolchain MSVC
- Visual Studio Build Tools con la carga de trabajo C++ (MSVC + Windows SDK)

```powershell
npm install
npm run tauri:dev     # desarrollo
npm run verify        # fmt + clippy + tests Rust + svelte-check + vitest + build web
npm run tauri:build   # release + instalador NSIS
```

En equipos sin Windows SDK instalado globalmente, los wrappers de `scripts/` (`winsdk-env.ps1`, `setup-winsdk.ps1`, `cargo.ps1`, `tauri-build.ps1`) configuran un SDK NuGet local sin permisos de administrador.

Salidas de `npm run tauri:build`:

- `target\release\wmexplorer.exe`
- `target\release\bundle\nsis\wmexplorer_0.1.0_x64-setup.exe`

### Android (base inicial)

La primera base Android usa el mismo código Rust/Svelte con un proveedor `AndroidFs`, permiso **All files access** en Android 11+ y compilación con Tauri Mobile. Requiere JDK 17, Android SDK (platform 37, build-tools 37, NDK `27.2.12479018`) y los targets Rust Android:

```powershell
npx tauri android build --debug --apk --target x86_64 --ci   # emulador
npx tauri android build --apk --target aarch64 --ci          # dispositivo arm64
```

Requisitos, estado y limitaciones actuales (abrir archivos con otra app y back del sistema están pendientes) en [`docs/ANDROID.md`](docs/ANDROID.md). El proyecto Android generado se versiona en `src-tauri/gen/android/`.

## Uso

- Doble clic en carpetas/archivos para abrir; clic sencillo solo selecciona y, si el panel Detalles está fijado, muestra la información del elemento o de la carpeta actual.
- `Alt+Izq` / `Backspace`: atrás; `F5`: actualizar; `F2`: renombrar; `Delete`: eliminar; `Ctrl+A`: seleccionar todo; `Ctrl+L`: editar ruta; `Escape`: cerrar búsqueda/menús/selección.
- Archivo comprimido o imagen ISO: doble clic para navegar dentro como carpeta; "Abrir con app externa" está en el encabezado y en los menús.
- Línea de comandos: `wmexplorer.exe "C:\ruta\a\carpeta"` abre esa carpeta; si se pasa un archivo, abre la carpeta que lo contiene.

## Usarlo en lugar del Explorador de Windows

Windows no permite cambiar de forma oficial el administrador de archivos predeterminado del sistema. En v0.1 se recomienda:

1. Instalar y anclar wmexplorer a la barra de tareas.
2. Agregar **Abrir con wmexplorer** al menú contextual de carpetas/unidades (solo HKCU, sin administrador):

   ```powershell
   powershell -NoProfile -ExecutionPolicy Bypass -File .\scripts\install-explorer-integration.ps1
   # quitar:
   powershell -NoProfile -ExecutionPolicy Bypass -File .\scripts\install-explorer-integration.ps1 -Uninstall
   ```

3. Opcional: reasignar `Win+E` con Microsoft PowerToys Keyboard Manager para lanzar `wmexplorer.exe`.

El reemplazo del shell de Winlogon (`Shell` = wmexplorer) es **experimental y no soportado** en v0.1 porque wmexplorer no dibuja escritorio, barra de tareas ni menú Inicio. Instrucciones completas, advertencias y recuperación en [`docs/REEMPLAZAR-EXPLORADOR.md`](docs/REEMPLAZAR-EXPLORADOR.md).

## Seguridad

- 100 % offline; sin conexiones de red, cuentas ni telemetría.
- La apertura de archivos se delega al shell de Windows sin suprimir advertencias de SmartScreen/Defender.
- Los tipos de alto riesgo piden confirmación adicional antes de abrirse (también si están dentro de un comprimido).
- `Zone.Identifier` (Mark-of-the-Web) se conserva al copiar archivos y al extraer un elemento de un comprimido a la carpeta temporal de vista previa.
- Temporales de vista previa en `%TEMP%\wmexplorer-preview` con límite de tamaño y limpieza al iniciar.

Para reportar una vulnerabilidad, consulta [`SECURITY.md`](SECURITY.md).

## Pruebas y rendimiento

- `npm run verify` ejecuta todas las comprobaciones automáticas (Rust + frontend).
- La guía [`docs/PRUEBAS-VM.md`](docs/PRUEBAS-VM.md) describe la matriz de pruebas en máquinas virtuales limpias (Windows 10 22H2 / Windows 11), el smoke test funcional y la medición de rendimiento con 10,000 entradas.
- Para generar un fixture de rendimiento:

  ```powershell
  powershell -NoProfile -ExecutionPolicy Bypass -File .\scripts\make-perf-fixture.ps1 -Path C:\perf-10k -Count 10000
  ```

## Estructura del proyecto

```text
src/                     UI Svelte 5 (App.svelte, lib/components, lib/format.ts, lib/ipc.ts, lib/types.ts)
src-tauri/               App Tauri 2: comandos IPC, jobs, ajustes, CSP/capabilities
crates/wm-core/          Dominio, validación de nombres, motores copy/move/search, propiedades
crates/wm-platform/      Proveedor Windows (FS, unidades, miniaturas, papelera, abrir, archivos comprimidos)
scripts/                 Wrappers de entorno Windows SDK, dev/build/verify, integración con Explorer, fixture de rendimiento
docs/                    Guías públicas (Explorador de Windows, pruebas en VM)
```

## Contribuir

Las contribuciones son bienvenidas. Lee [`CONTRIBUTING.md`](CONTRIBUTING.md) antes de abrir un issue o pull request; ahí se describen el flujo de desarrollo, las reglas de código, las pruebas requeridas y cómo proponer cambios.

## Limitaciones conocidas de v0.1

- Android: base inicial en desarrollo (ver `docs/ANDROID.md`); abrir archivos con otra app, back del sistema y pruebas en API 26/29/30+ están pendientes.
- Miniaturas nativas solo para imágenes (videos/documentos muestran icono de tipo; en Lista y Detalles todos los archivos muestran solo icono).
- Sin logs a archivo.
- Las ubicaciones de red se agregan manualmente por ruta; no hay descubrimiento automático.
- El panel de vista previa muestra imágenes y un icono grande para el resto de tipos (no previsualiza PDF/Office/video).
- Copiar dentro de la misma carpeta genera sufijo `- Copia`; "Conservar ambos" en conflictos usa `(2)`.
- La personalización de iconos aplica a unidades, ubicaciones de red y carpetas por ruta; las tarjetas de carpetas conocidas en Inicio conservan su icono del sistema.
- Vista previa de comprimidos: ZIP/RAR/7Z e ISO9660 (`.iso`/`.img`); `.img` con otros sistemas de archivos muestra error; se listan hasta 3000 entradas y se extraen hasta 512 MB por elemento; los elementos cifrados no se abren; RAR multivolumen o formatos exóticos pueden no ser compatibles.
- No es un antivirus: la detección de malware depende de Microsoft Defender/SmartScreen y de las apps con las que se abren los archivos.

## Licencia

[MIT](LICENSE) © 2026 wmexplorer contributors.
