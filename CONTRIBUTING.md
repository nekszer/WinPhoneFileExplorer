# Contribuir a wmexplorer

Gracias por tu interés en wmexplorer. Es un explorador de archivos local y offline para Windows; las contribuciones deben mantener ese enfoque, la simplicidad (KISS) y la seguridad de la app.

## Antes de empezar

1. Lee el [`README.md`](README.md) para conocer la funcionalidad y limitaciones actuales.
2. Busca en los issues existentes para evitar duplicados.
3. Para cambios grandes (nuevas funciones, cambios de arquitectura o de UX), abre primero un issue explicando el problema, la propuesta y el alcance.

## Requisitos del entorno

- Windows 10 22H2+ / Windows 11 x64
- Node.js 20+ (recomendado 22) y npm
- Rust estable con toolchain MSVC y Visual Studio Build Tools (carga de trabajo C++)
- Windows SDK; en equipos sin SDK global, los scripts `scripts/winsdk-env.ps1` y `scripts/setup-winsdk.ps1` configuran un SDK NuGet local sin administrador
- WebView2 Runtime (incluido en Windows 11; en Windows 10 puede requerir instalación)
- Android (opcional, ver [`docs/ANDROID.md`](docs/ANDROID.md)): JDK 17, Android SDK platform 37 / build-tools 37 / NDK `27.2.12479018` y targets Rust Android

## Flujo de desarrollo

```powershell
npm install
npm run tauri:dev     # desarrollo
npm run verify        # cargo fmt/clippy/test + svelte-check + vitest + build web
npm run tauri:build   # release + instalador NSIS
npx tauri android build --debug --apk --target x86_64 --ci   # APK Android (emulador)
```

`npm run verify` debe pasar antes de enviar un pull request.

## Cómo contribuir

1. Haz un fork del repositorio y crea una rama desde `main`:

   ```powershell
   git checkout -b fix/nombre-corto
   # o feat/nombre-corto, docs/nombre-corto
   ```

2. Implementa el cambio con pruebas cuando aplique.
3. Ejecuta `npm run verify` y, si tocaste el instalador o la integración con Windows, prueba también `npm run tauri:build`.
4. Actualiza la documentación pública (`README.md`, `docs/` o `CONTRIBUTING.md`) si cambia el comportamiento o la forma de uso.
5. Abre un pull request describiendo:
   - qué problema resuelve y cómo probarlo;
   - si aplica a Windows, Android o ambos;
   - capturas o pasos de reproducción si es un cambio visual;
   - limitaciones conocidas o trabajo pendiente.

## Reglas del proyecto

- **Idioma:** la interfaz y la documentación pública están en español de México (`es-MX`), sin voseo ni términos argentinos.
- **Offline y privacidad:** no agregar red, cuentas, analytics ni telemetría.
- **Dependencias:** evita nuevas dependencias innecesarias; justifica las que agregues.
- **Seguridad:** no suprimir advertencias de SmartScreen/Defender, no romper la propagación de `Zone.Identifier` y no ejecutar comandos de shell con entrada del usuario.
- **Arquitectura:** respeta la separación `crates/wm-core` (dominio), `crates/wm-platform` (Windows/FS), `src-tauri` (IPC/Tauri) y `src` (Svelte). Usa errores tipados en lugar de `unwrap()` sobre datos de usuario.
- **UI:** mantén los estilos Metro/Fluent existentes; las vistas Lista y Detalles muestran solo iconos de tipo, sin miniaturas superpuestas.
- **Ajustes del usuario:** nunca borres ni sobrescribas `%APPDATA%\com.wmexplorer.app\settings.json` en pruebas; usa directorios temporales o respalda/restaura el archivo.
- **Pruebas:** agrega o actualiza pruebas unitarias (Rust y Vitest) para lógica nueva o corregida; documenta las pruebas manuales de UI cuando aplique.

## Estilo de commits y PRs

- Un PR por tema; evita mezclar refactors grandes con correcciones.
- Mensajes de commit claros y en imperativo (por ejemplo `fix: conservar Zone.Identifier al copiar`, `feat: búsqueda al escribir`).
- Mantén el diff enfocado; no incluyas artefactos de compilación, capturas temporales ni archivos de configuración local.

## Reportes de bug y solicitudes de función

Usa las plantillas de issues del repositorio. Para bugs incluye:

- versión de wmexplorer y de Windows;
- si usas el portable o el instalador NSIS;
- si ocurre en máquina física o máquina virtual (tipo y recursos);
- pasos para reproducir, resultado esperado y resultado actual;
- evidencia (capturas, mensaje de error o detalle técnico).

## Seguridad

No publiques vulnerabilidades en issues públicos. Sigue las instrucciones de [`SECURITY.md`](SECURITY.md).

## Licencia

Al contribuir aceptas que tus aportaciones se publiquen bajo la licencia MIT de este repositorio.
