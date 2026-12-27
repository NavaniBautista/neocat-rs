---
name: revisar-neo
description: Revisa cambios de NeoCat que afecten a los permisos, el dictado, la separación de sesiones o las vistas de terminal. Úsala para investigar un fallo de esos flujos o antes de integrar cambios en ellos.
---

# Revisar una interacción de Neo

Localiza primero el recorrido que toca la petición. Si el usuario pide una revisión, presenta hallazgos con archivo, línea, impacto y un caso que los reproduzca. Separa las observaciones del código de las comprobaciones que hayas ejecutado.

- **Permiso**. Sigue la propuesta desde `src/agent.rs` hasta la respuesta de `src/ui/app.rs` o `src/cli.rs` y el guardado en `src/workspace.rs`. Prueba cancelar, pegar texto con teclas de control y modificar el archivo después de ver la propuesta.
- **Voz**. Sigue la captura, el texto provisional, la revisión del editor y la transcripción final. Comprueba qué pasa si el usuario tenía un borrador, cambia de idea o seleccionó NVIDIA. Los casos de terminal viven en `tests/terminal.rs`.
- **Sesiones**. Contrasta dos carpetas y dos motores. Examina qué se inyecta en los mensajes, qué se persiste en el diario y qué muestra el estado público.
- **Vistas**. Distingue el lienzo de píxeles de las celdas de texto. Una fila de terminal representa dos filas del gato. Comprueba la vista compacta y la versión quieta con `tests/vistas.rs`.

Para una corrección, elige la prueba más pequeña que reproduzca el fallo. Si no puedes ejecutarla, explica el límite y deja el resultado pendiente. Una revisión de código puede ser útil sin cambiar un archivo.
