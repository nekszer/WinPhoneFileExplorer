# Pruebas de funcionamiento y rendimiento en máquinas virtuales

Esta guía describe cómo validar wmexplorer v0.1 Windows en entornos limpios (Hyper-V, VirtualBox, VMware o Windows Sandbox) y cómo medir el rendimiento con 10,000 entradas.

## 1. Matriz de entornos

| Entorno | Versión | Notas |
|---|---|---|
| VM limpia Windows 11 | 23H2 / 24H2 x64 | Prueba principal de instalador, Acrylic y SmartScreen |
| VM limpia Windows 10 | 22H2 x64 | Compatibilidad mínima soportada |
| Windows Sandbox | Windows 11/10 Pro | Prueba rápida de instalación/desinstalación (no persiste) |
| Máquina física Windows 11 | x64 | Confirmar Acrylic real y rendimiento con disco SSD |

Recursos sugeridos de VM: 2 vCPU, 4 GB RAM, disco SSD virtual, aceleración 3D activada y WebView2 Runtime instalado.

> **Acrylic en VM:** el efecto Acrylic depende de DWM y de la composición gráfica. En VM sin aceleración 3D, en Escritorio remoto o en Windows Sandbox puede no verse igual que en una máquina física; primero desactívalo/actívalo cambiando el estilo en Ajustes y confirma `data-acrylic="on"` (o al menos que la app no falle si el sistema no lo soporta).

## 2. Preparación de la VM

1. Crear instantánea/checkpoint con Windows actualizado y sin wmexplorer instalado.
2. Verificar que exista WebView2 Runtime (Windows 11 ya lo incluye; en Windows 10 puede requerir el bootstrapper del instalador NSIS).
3. Copiar al entorno:
   - `wmexplorer_0.1.0_x64-setup.exe`
   - `wmexplorer.exe` (portable) para comparar
   - `scripts\make-perf-fixture.ps1`
   - `scripts\install-explorer-integration.ps1`
4. Anotar datos de la VM: versión de Windows, CPU/RAM, tipo de disco, si hay aceleración 3D.

## 3. Pruebas funcionales (smoke test)

| # | Prueba | Resultado esperado |
|---|---|---|
| 1 | Instalar con el instalador NSIS | Instala sin error; aparece en Inicio; icono de carpeta |
| 2 | Abrir desde Inicio y desde acceso directo | Ventana 1180×780 centrada; título wmexplorer; sin marco nativo |
| 3 | Navegar a Documentos y Descargas | Breadcrumb correcto; lista y cuadrícula muestran los mismos elementos |
| 4 | Cambiar las 8 vistas con el botón Vista (clic) | Cicla modos; long-press/clic derecho abre opciones; Vista no incluye paneles |
| 5 | Activar toggles Detalles / Vista previa | Panel lateral aparece/oculta; sin selección Detalles muestra la carpeta actual |
| 6 | Clic sencillo vs doble clic | Clic solo selecciona; doble clic abre archivo/carpeta; en Lista y Detalles solo iconos |
| 7 | Selección al escribir (type-ahead) | Escribir en carpeta selecciona el elemento cuyo nombre coincide sin abrir búsqueda; Backspace edita, Escape limpia |
| 7b | Búsqueda | El botón Buscar abre el campo y busca recursivamente; Escape sale |
| 8 | Crear carpeta, renombrar, copiar, mover, pegar, eliminar | Confirmaciones y conflictos funcionan; eliminar va a Papelera |
| 9 | Archivo comprimido (.zip/.rar/.7z/.iso) | Se abre como carpeta; doble clic en archivo interno extrae solo ese archivo |
| 10 | Archivo de alto riesgo (.exe/.ps1 dentro y fuera de zip) | Aparece “¿Abrir archivo de riesgo?” y solo abre tras confirmar |
| 11 | Archivo con Mark-of-the-Web | Copia/extracción conserva advertencia de Windows (propiedades/Zone.Identifier) |
| 12 | Modo Fluent, tema oscuro y claro | Acrylic/transparencia visible en máquina física o VM con 3D; si no hay soporte, fondo opaco sin errores |
| 13 | Red y ajustes | Ubicaciones de red y ajustes persisten tras cerrar y reabrir |
| 14 | Desinstalar | Se eliminan ejecutable/accesos directos; `%APPDATA%\com.wmexplorer.app\settings.json` no se corrompe |

## 4. Prueba de rendimiento

### Crear los datos de prueba

En la VM, ejecutar:

```powershell
powershell -NoProfile -ExecutionPolicy Bypass -File .\scripts\make-perf-fixture.ps1 -Path C:\perf-10k -Count 10000 -Folders 50
```

Esto crea 10,000 archivos pequeños y 50 carpetas. Para una prueba más realista, copiar además algunas imágenes (20–50 MB en total) y comprimidos.

### Medición

1. Cerrar wmexplorer y abrir de nuevo (caché de miniaturas vacía o controlada).
2. Activar la vista **Lista** o **Cuadrícula** y navegar a `C:\perf-10k`.
3. Medir con cronómetro de alta resolución o con las herramientas de desarrollo (WebView2/DevTools):
   - Tiempo desde Enter en la barra de ruta hasta que aparece el **primer lote visible** (objetivo < 300 ms en SSD, caché tibia).
   - Fluidez de scroll (sin saltos ni bloqueo de UI).
   - Tiempo hasta completar el listado.
   - Uso de memoria de wmexplorer en el Administrador de tareas (objetivo de caché de miniaturas ≤ 200 MB en disco; memoria del frontend acotada).
4. Repetir con la vista **Cuadrícula** y con miniaturas de imágenes visibles; anotar resultados.
5. Repetir con búsqueda (`Ctrl+F` o escribiendo) en `C:\perf-10k` y medir cuándo aparecen resultados y si la UI sigue respondiendo.

### Tabla de resultados sugerida

| Escenario | Entorno | Primer lote | Listado completo | Memoria | Notas |
|---|---|---|---|---|---|
| Lista, 10k archivos | VM Win11 2vCPU/4GB | | | | |
| Cuadrícula, 10k archivos | VM Win11 2vCPU/4GB | | | | |
| Lista, 10k archivos | VM Win10 22H2 | | | | |
| Lista + búsqueda | VM Win11 | | | | |

## 5. Pruebas offline y seguridad

1. Desconectar la red de la VM (adaptador desconectado) y repetir navegación, búsqueda, vistas, iconos, comprimidos y operaciones locales. Todo debe funcionar.
2. Con herramientas de red/DevTools, confirmar que no hay solicitudes salientes ni telemetría.
3. Revisar que abrir un `.exe`/`.ps1` dispare la confirmación de riesgo y que cancelar no lance nada.
4. Crear un archivo de prueba con `Zone.Identifier` (por ejemplo descargándolo desde un servidor local o copiando el stream con PowerShell), copiarlo y extraerlo de un zip; confirmar que el stream se conserva.

## 6. Registro de resultados

Guardar los resultados (capturas, tabla y fecha) junto al release o en un issue/PR de GitHub. Si algo falla, adjuntar versión de Windows, tipo de VM, pasos y si ocurre con el portable o con el instalador.
