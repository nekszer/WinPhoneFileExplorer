# Política de seguridad

wmexplorer es un explorador de archivos local y offline. No es un antivirus: la detección de malware depende de Microsoft Defender/SmartScreen y de las aplicaciones con las que se abren los archivos.

## Cómo reportar una vulnerabilidad

Si encuentras una vulnerabilidad (por ejemplo, una forma de saltar la confirmación de archivos de alto riesgo, perder `Zone.Identifier`, escapar de la validación de rutas o romper la CSP/capabilities), no publiques los detalles en un issue público.

- Usa **Security → Report a vulnerability** (GitHub Security Advisory) en este repositorio.
- Incluye versión de wmexplorer, versión de Windows, pasos para reproducir, impacto y evidencia (sin datos personales).

## Modelo de seguridad

- Sin red, sin telemetría y sin cuentas.
- Sin ejecución de comandos de shell con entrada del usuario.
- Validación de nombres y rutas en Rust; symlinks/junctions no seguidos en operaciones recursivas.
- Apertura de archivos mediante el shell de Windows, sin suprimir advertencias de SmartScreen/Defender.
- Confirmación adicional para tipos de alto riesgo (ejecutables, instaladores, scripts, accesos directos, documentos con macros) directos o extraídos de comprimidos.
- Propagación de `Zone.Identifier` (Mark-of-the-Web) al copiar y extraer archivos.
- Temporales de vista previa en `%TEMP%\wmexplorer-preview` con límite de tamaño y limpieza al iniciar.

## Alcance

Quedan fuera de esta política Android (aún no implementado), el contenido de terceros que el usuario decida abrir con otra aplicación y ataques que requieran una cuenta de administrador ya comprometida.
