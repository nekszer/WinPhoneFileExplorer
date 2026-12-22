# Usar wmexplorer en lugar del Explorador de Windows

Windows no permite cambiar de forma oficial y soportada el "administrador de archivos predeterminado" para todas las ventanas del sistema. wmexplorer v0.1 se puede usar como explorador principal de varias formas; de la más segura a la más experimental.

## 1. Instalar y fijar wmexplorer (recomendado)

1. Instala con `wmexplorer_0.1.0_x64-setup.exe` o usa el portable `wmexplorer.exe`.
2. Abre wmexplorer, haz clic derecho en su icono de la barra de tareas y elige **Anclar a la barra de tareas**.
3. Opcional: copia un acceso directo a wmexplorer en el menú Inicio o en el escritorio.
4. Para abrir una carpeta con wmexplorer desde el Explorador de Windows, usa la integración del menú contextual (siguiente sección).

## 2. Integración con el menú contextual ("Abrir con wmexplorer")

wmexplorer acepta una ruta como argumento de línea de comandos:

```powershell
.\target\release\wmexplorer.exe "C:\Users\TuUsuario\Documentos"
```

Si se pasa un archivo, abre la carpeta que lo contiene. La integración se registra solo para el usuario actual (HKCU, sin administrador):

```powershell
# Desde la raíz del repositorio, después de compilar o instalar:
powershell -NoProfile -ExecutionPolicy Bypass -File .\scripts\install-explorer-integration.ps1

# Si instalaste con el instalador NSIS y quieres apuntar al ejecutable instalado:
powershell -NoProfile -ExecutionPolicy Bypass -File .\scripts\install-explorer-integration.ps1 -ExePath "$env:LOCALAPPDATA\wmexplorer\wmexplorer.exe"
```

Esto agrega **Abrir con wmexplorer** al hacer clic derecho sobre:

- una carpeta (`Directory\shell\wmexplorer`)
- una unidad (`Drive\shell\wmexplorer`)
- el fondo de una carpeta (`Directory\Background\shell\wmexplorer`)

En Windows 11 puede aparecer dentro de **Mostrar más opciones** (menú contextual clásico).

Para quitar la integración:

```powershell
powershell -NoProfile -ExecutionPolicy Bypass -File .\scripts\install-explorer-integration.ps1 -Uninstall
```

## 3. Abrir carpetas comunes con wmexplorer

Puedes crear accesos directos en el escritorio o en Inicio con destino:

```text
"C:\ruta\a\wmexplorer.exe" "C:\Users\TuUsuario\Documentos"
```

o usar el argumento para cualquier carpeta de trabajo.

## 4. Reemplazar la tecla Win+E (opcional)

Windows no permite reasignar `Win+E` de forma nativa sin herramientas externas. Si quieres que `Win+E` abra wmexplorer, usa **Microsoft PowerToys → Keyboard Manager** y reasigna `Win+E` para lanzar `wmexplorer.exe` (o `explorer.exe` si quieres conservar el original).

## 5. Reemplazar el shell de Windows (experimental, no recomendado en v0.1)

> **Advertencia:** wmexplorer no es un shell completo: no dibuja el escritorio, la barra de tareas, el menú Inicio ni las notificaciones. Cambiar `Shell` en Winlogon reemplaza a `explorer.exe` al iniciar sesión y puede dejarte sin barra de tareas ni escritorio. Hazlo solo en una máquina virtual o con un punto de restauración y acceso a otro método de recuperación.

Si aun así quieres probarlo manualmente:

1. Crea un punto de restauración de Windows o una instantánea de la VM.
2. Abre `regedit` y ve a:
   `HKEY_CURRENT_USER\Software\Microsoft\Windows NT\CurrentVersion\Winlogon`
3. Guarda una copia del valor `Shell` actual (normalmente `explorer.exe`).
4. Cambia `Shell` a la ruta completa de `wmexplorer.exe`.
5. Cierra sesión y vuelve a iniciarla.

Para recuperar el shell normal:

- Pulsa `Ctrl+Shift+Esc` (o `Ctrl+Alt+Supr` → Administrador de tareas) → **Archivo → Ejecutar nueva tarea** → escribe `explorer.exe`.
- O abre `regedit` y vuelve a poner `Shell` en `explorer.exe`.

En resumen: para el uso diario en v0.1 se recomienda **instalar + anclar + integración de menú contextual + Win+E opcional**; el reemplazo real del shell queda fuera del alcance soportado de esta versión.

## Verificación rápida

1. Ejecuta `scripts/install-explorer-integration.ps1` y confirma el mensaje de integración.
2. Clic derecho en una carpeta → **Abrir con wmexplorer** (o **Mostrar más opciones** en Windows 11): debe abrirse wmexplorer directamente en esa carpeta.
3. Clic derecho en el fondo de una carpeta → **Abrir con wmexplorer**: debe abrir la misma carpeta.
4. Clic derecho en una unidad (C:, D:) → **Abrir con wmexplorer**: debe abrir la raíz de la unidad.
5. Ejecuta el script con `-Uninstall` y confirma que las entradas desaparecen del menú contextual.
