# Android (base inicial)

wmexplorer incluye una **primera base funcional para Android** construida con el mismo backend Rust + Tauri 2 y la misma UI Svelte 5. Es una vista previa para desarrollo y pruebas sideload; no todas las funciones de Windows están completas.

## Estado actual

- Proveedor de archivos `AndroidFs` (`crates/wm-platform/src/android.rs`) sobre almacenamiento compartido:
  - volúmenes: almacenamiento interno (`/storage/emulated/0`) y tarjetas SD detectadas en `/storage/XXXX-XXXX`;
  - ubicaciones conocidas: Documentos, Descargas, Imágenes, Música y Videos;
  - listar, crear carpeta, renombrar y eliminar (permanente);
  - búsqueda recursiva, miniaturas de imágenes, vista previa de comprimidos (ZIP/RAR/7Z/ISO) y ajustes persistentes funcionan con el mismo código que en Windows.
- Permisos:
  - Android 11+ (API 30+): al iniciar solicita **All files access** (`MANAGE_EXTERNAL_STORAGE`) mediante la pantalla de Ajustes del sistema.
  - Android 8–10 (API 26–29): solicita permisos clásicos de lectura/escritura y usa `requestLegacyExternalStorage`.
- UI táctil: las vistas Lista/Detalles muestran iconos de tipo; en Android un toque abre directamente (sin paneles de Detalles/Vista previa de escritorio), pulsación larga abre el menú contextual.
- Sin permiso de `INTERNET` en el manifiesto: la app es 100% offline.
- Iconos de la app derivados de `src/assets/folder.png` (mipmaps Android generados con `npx tauri icon`).

## Probado en este corte

- Compilación debug x86_64 y release arm64 con Tauri CLI + NDK `27.2.12479018` + platform/build-tools 37.
- APK debug x86_64 instalado y ejecutado en emulador Android 14 (API 34, imagen `google_apis` x86_64): la pantalla de Inicio muestra carpetas conocidas y "Almacenamiento interno"; se navegó a `/storage/emulated/0/Download`, se listaron `hola.txt` y `prueba.zip`, y un toque abrió `prueba.zip` como carpeta virtual mostrando `hola.txt`.
- El APK release arm64 (`app-universal-release-unsigned.apk`, ~8.9 MB) requiere firma; el workflow de GitHub lo firma con la clave de depuración para la primera preview y lo publica como `wmexplorer_0.1.0_android-arm64-preview.apk`.
- En el emulador API 37 con páginas de 16 KB, Android muestra un aviso de compatibilidad porque la librería nativa generada por Rust no está alineada a 16 KB; se recomienda usar API 34/35 para las pruebas de esta preview.

## Limitaciones de esta primera base

- **Abrir archivos con otra app** todavía no está implementado en Android (`open_entry` devuelve un mensaje de no soportado); falta el puente Kotlin con `FileProvider` + `Intent.ACTION_VIEW` y permisos de lectura de URI.
- La eliminación en Android es permanente (sin Papelera), con confirmación en la UI.
- No se usa SAF/MediaStore; el acceso es por `MANAGE_EXTERNAL_STORAGE` (sideload). Para una eventual publicación en Google Play habría que migrar a SAF/MediaStore.
- No hay pantalla de diagnóstico de permiso dentro de la app: si se deniega, las operaciones de almacenamiento muestran error de permiso. Al volver de Ajustes puede ser necesario actualizar (`F5`/Actualizar) o reabrir.
- Estados de navegación/back del sistema Android y compartir archivos quedan pendientes de pulir.
- No se ha validado todavía en dispositivo físico ni en matriz de emuladores API 26/29/30+; ver `docs/PRUEBAS-VM.md` y el plan de pruebas Android.

## Requisitos para compilar

- JDK 17
- Android SDK con:
  - `platforms;android-37.0`
  - `build-tools;37.0.0`
  - `ndk;27.2.12479018`
- Rust con targets Android:
  - `aarch64-linux-android` (dispositivos arm64)
  - `armv7-linux-androideabi`
  - `i686-linux-android`
  - `x86_64-linux-android` (emulador)
- Node.js 20+ y npm

Variables de entorno recomendadas:

```powershell
$env:ANDROID_HOME = "C:\ruta\android-sdk"
$env:ANDROID_SDK_ROOT = $env:ANDROID_HOME
$env:NDK_HOME = "C:\ruta\android-sdk\ndk\27.2.12479018"
$env:JAVA_HOME = "C:\Archivos de programa\Eclipse Adoptium\jdk-17..."
```

El proyecto Android generado se versiona en `src-tauri/gen/android/` (con sus exclusiones de build en `.gitignore`). Si se modifica la configuración de Tauri o se parte de un clon sin `gen/android`, se regenera con:

```powershell
npx tauri android init --ci --skip-targets-install
```

## Compilar

APK debug para emulador x86_64:

```powershell
npx tauri android build --debug --apk --target x86_64 --ci
```

APK release para arm64 (dispositivos):

```powershell
npx tauri android build --apk --target aarch64 --ci
```

Salida aproximada:

- `src-tauri/gen/android/app/build/outputs/apk/universal/debug/app-universal-debug.apk` (el log de Rust indica la única ABI compilada, p. ej. `x86_64` o `arm64-v8a`)
- `src-tauri/gen/android/app/build/outputs/apk/universal/release/app-universal-release-unsigned.apk` (firmar con `apksigner` o configurar un keystore de release)

Instalar por ADB:

```powershell
adb install -r ruta\al\apk.apk
```

Al abrir por primera vez, conceder "Permiso para administrar todos los archivos" en Ajustes y volver a wmexplorer.

## Pruebas sugeridas en emulador/dispositivo

1. Sin permiso: la app abre, solicita el permiso; si se deniega, muestra error controlado al listar.
2. Con permiso: "Este equipo" muestra almacenamiento interno; navegar a Download/Documents y listar archivos.
3. Crear carpeta, renombrar, copiar/mover, eliminar (confirmación permanente) y buscar.
4. Probar vistas Lista/Cuadrícula/Detalles y selección táctil (toque = abrir; pulsación larga = menú).
5. Abrir un ZIP y navegar dentro; doble toque en un archivo interno (extracción puntual) y confirmar que el archivo de alto riesgo pide confirmación.
6. Desconectar red del emulador y confirmar que la app sigue funcionando sin solicitudes de red.
7. Revisar `adb logcat` ante errores de permisos (`SecurityException`, `EACCES`).

## Próximos pasos Android

- Plugin Kotlin local para `FileProvider` + `Intent.ACTION_VIEW` (solo lectura) y bloqueo de instaladores (`REQUEST_INSTALL_PACKAGES` no solicitado).
- Manejo del botón/gesto Atrás del sistema y ciclo de vida/reanudación.
- Pantalla de permiso integrada y reintento tras conceder acceso.
- Pruebas en API 26, 29, 30+ y dispositivo físico arm64.
- Evaluar SAF/MediaStore si se busca distribución en Google Play.
