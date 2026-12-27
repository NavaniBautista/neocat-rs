# Gentleman en NeoCat

[Inicio](../README.md) · [Manual](manual.md) · [Verificación](pruebas.md)

Neo es un agente independiente. Su flujo de trabajo se inspira en [Organic Driven Development de Gentle AI](https://github.com/Gentleman-Programming/gentle-ai/blob/main/docs/usage.md#organic-driven-development-odd). La [guía de componentes](https://github.com/Gentleman-Programming/gentle-ai/blob/main/docs/components.md) describe la transición desde SDD y la función de las herramientas de su ecosistema. La implementación de Neo es propia y se puede utilizar sin instalar un segundo agente.

| Función | Dentro de Neo | Requisito |
| --- | --- | --- |
| Objetivo, tareas, comprobaciones y archivo | `/plan` y `/odd` | El binario de Neo |
| Memoria por carpeta | `/recordar` y `/memoria` | El binario de Neo |
| Skills | `/skills` y `/skill nombre` | Un directorio con `SKILL.md` |
| Memoria externa | `/engram`, `/guardar` y `/odd engram` | [Engram](https://github.com/Gentleman-Programming/engram) activado |
| Revisión de lo preparado en Git | `/gga` | [Guardian Angel](https://github.com/Gentleman-Programming/gentleman-guardian-angel), Git, reglas y API local |
| Diagnóstico del ecosistema | `/gentleman` y `/gentle` | El segundo comando requiere [Gentle AI](https://github.com/Gentleman-Programming/gentle-ai) |
| Documentación y herramientas externas | `/mcp` | Servidor MCP local por entrada y salida estándar |

## Un objetivo que puedes retomar

Imagina que estás cambiando un programa en Rust. Escribe cada línea en Neo, cierra la vista de detalle con **Enter** y revisa el resultado antes de continuar.

```text
/plan Mostrar el saludo correcto para cada persona
/odd tarea Leer el nombre enviado por el usuario | cargo test saludo
/odd tarea Mantener los acentos | Comprobar el saludo de María
/odd
```

Luego puedes pedir el cambio en lenguaje natural. Una tarea simple también se puede resolver directamente sin abrir un plan. Para probar una modificación en Rust, `/probar` propone `cargo test --locked`. Si la prueba pasa, Neo registra el comando y parte de su salida en el objetivo abierto. Usa `/odd` para ver los identificadores verdaderos de tus evidencias.

```text
/odd verificar T1 E1
/evidencia Ejecuté el ejemplo con María y conservó el acento
/odd verificar T2 E2
/odd exportar
/odd engram
/cerrar
```

El ejemplo supone que la prueba automática generó E1 y que observaste el resultado de E2. **Vincular una tarea a su comprobación es una decisión tuya.** Neo no deduce que una prueba cualquiera cubra una tarea concreta. Si el requisito cambia antes del cierre, `/odd corregir T2 Aceptar ñ y acentos | Verificar el saludo de Toño` reabre solo T2 y exige evidencia posterior a la corrección.

- `/paso texto` registra un avance. `/evidencia texto` documenta una observación manual.
- `/odd exportar` propone crear o actualizar `odd/tasks/<nombre>.md` con las secciones `Specs`, `Tasks` y `Log`. Incluye el objetivo original, las tareas y la evidencia. Revisa el contenido antes de guardarlo. Si editaste el documento a mano, Neo conserva esa versión.
- `/odd engram` ofrece copiar el documento actual al tema `odd/<nombre>/tasks`. La exportación al repositorio y la copia externa se autorizan por separado. Ambas son instantáneas que puedes volver a solicitar después de avanzar.
- `/cerrar` requiere evidencia y, si hay tareas definidas, cada una debe tener una comprobación vinculada. `/odd ultimo` enseña el último documento archivado y `/terminados` permite consultar los anteriores.
- Por consola, usa `neo odd iniciar "Mi objetivo"`, `neo odd tarea "Nombre | Comprobación"`, `neo odd evidencia "Resultado observado"` y `neo odd verificar T1 E1`. Entrecomilla la barra vertical para mantenerla dentro del argumento.

Esta adaptación deja el plan bajo tu control. No crea ramas, commits o solicitudes de cambio automáticamente ni emite una certificación de Review Driven Development. Una aprobación de GGA se refiere al índice que recibió y a los filtros de revisión configurados.

## Instalar solo lo que necesites

Primero revisa `neo gentleman`. Si ya tienes los programas en tu `PATH` puedes usarlos. También puedes indicar rutas absolutas en `[gentleman]`. Para instalar las versiones que conoce Neo en Linux x86-64, ejecuta el primer comando para ver el plan y el segundo para aplicarlo.

```sh
neo instalar --gentleman
neo instalar --gentleman --aplicar
neo gentleman
```

Para una sola herramienta, añade `gga`, `engram` o `gentle-ai` después de `--gentleman`. Por ejemplo, `neo instalar --gentleman engram --aplicar`. El [instalador en Rust](../src/install.rs) guarda cada herramienta en una carpeta con versión. Comprueba la suma SHA-256 antes de extraer o activar un paquete. No cambia tu perfil de shell, instala hooks de Git ni ejecuta un instalador global de agentes. Una ruta personalizada en el TOML tiene prioridad sobre las copias de Neo.

| Programa | Fuente fijada | Material para `--desde /directorio` |
| --- | --- | --- |
| Engram | [v3.9.0](https://github.com/Gentleman-Programming/engram/releases/tag/v3.9.0) | `engram_3.9.0_linux_amd64.tar.gz` |
| Gentle AI | [v5.4.0](https://github.com/Gentleman-Programming/gentle-ai/releases/tag/v5.4.0) | `gentle-ai_5.4.0_linux_amd64.tar.gz` |
| Guardian Angel | [v2.10.1](https://github.com/Gentleman-Programming/gentleman-guardian-angel/tree/1124c3672f082c56b033c4e23a30e95d0e8cd593) | Carpeta `guardian-2.10.1` con `LICENSE`, `bin/gga` y los tres archivos de `lib/` de esa versión |

El modo de descarga utiliza `curl` por HTTPS. En ambos modos se requiere `sha256sum` y para los archivos comprimidos también `tar`. Si un paquete falla, los demás se informan por separado. Las instalaciones ya presentes se conservan. En otras arquitecturas, instala las herramientas según sus proyectos y configura los binarios correspondientes.

## Memoria y skills

En `neo.toml` puedes activar Engram y elegir los directorios que ya usas. Si la sección existe, modifica sus claves.

```toml
[gentleman]
engram = true
bin_engram = "engram"
bin_gga = "gga"
bin_gentle = "gentle-ai"
skills = ["~/.agents/skills", "~/.config/neo/skills"]
```

La [interfaz de Engram](https://github.com/Gentleman-Programming/engram/blob/main/DOCS.md) recibe la clave de la carpeta mediante `--project`. `/engram` muestra contexto y `/engram teclado` busca en ese proyecto. `/guardar Elegimos F9 para dictar` propone guardar una nota. Con Engram activo, los turnos locales habituales consultan contexto externo. Si el programa falla, Neo señala el problema y continúa con memoria local. El modo de revisión omite esa consulta.

Neo también descubre `.agents/skills/<nombre>/SKILL.md` y `skills/<nombre>/SKILL.md` dentro de la carpeta. En caso de nombres repetidos gana el primer directorio registrado. `/skills` muestra las rutas que se usarán. `/skill revisar-neo` selecciona las [instrucciones de revisión de este proyecto](../skills/revisar-neo/SKILL.md) para el próximo turno local. `/skill` sin nombre retira la selección. Por consola puedes usar `neo preguntar --skill revisar-neo --solo-lectura "Revisa cómo se acepta un permiso"`.

Puedes añadir instrucciones del catálogo de [Gentleman Skills](https://github.com/Gentleman-Programming/Gentleman-Skills) que hayas revisado. Neo carga el texto del archivo seleccionado. Las referencias a scripts, comandos exclusivos de otros productos y recursos auxiliares requieren adaptación.

## Revisar con Guardian Angel

Si no tienes un servidor HTTP, prueba `neo revisar` con tu modelo GGUF. Es una revisión independiente de los cambios locales con las herramientas de lectura de Neo. No marca el plan como verificado.

Selecciona en Git los archivos que quieres revisar. Comprueba `git diff --cached` y después usa `neo gga` o `/gga`. La [configuración de este proyecto](../.gga) usa [el proveedor compatible con LM Studio](https://github.com/Gentleman-Programming/gentleman-guardian-angel/blob/main/docs/providers.md) contra la API local. Para este flujo necesitas un servidor de Chat Completions disponible, aunque en el chat estés usando GGUF directo.

Neo muestra los nombres preparados, solicita permiso y ejecuta `gga run --no-cache` con el modelo y la URL locales. Revisa `.gga`, `AGENTS.md` y la [configuración de GGA](https://github.com/Gentleman-Programming/gentleman-guardian-angel/blob/main/docs/configuration.md) de cada proyecto de confianza. El programa externo tiene su propio comportamiento y sus propios filtros. Neo registra evidencia si GGA confirma la aprobación, sale correctamente y el índice sigue igual. Un conjunto vacío, una revisión omitida o un cambio del índice no cuentan como aprobación.

`neo gentleman --doctor` y `/gentle` solicitan ejecutar `gentle-ai doctor`. Puedes inspeccionar el inventario sin ejecutar ningún programa con `neo gentleman`.

## Conectar un servidor MCP

Neo implementa [MCP sobre stdio](https://modelcontextprotocol.io/specification/2025-11-25/basic/transports) en Rust. El servidor debe estar instalado y declarar herramientas. Este ejemplo usa los nombres publicados por [Context7](https://github.com/upstash/context7#mcp-tools). Sustituye la ruta por un ejecutable local compatible con stdio, configurado para tu cuenta.

```toml
[mcp.context7]
programa = "/ruta/absoluta/context7-mcp"
argumentos = []
variables = ["CONTEXT7_API_KEY"]
herramientas = ["resolve-library-id", "query-docs"]
```

`variables` enumera los nombres de variables que se pasan al servidor además del entorno básico. Si tu servidor no necesita una credencial, deja la lista vacía. Mantén las claves fuera del TOML. Consulta el esquema que anuncia tu versión antes de enviar datos.

```sh
neo mcp context7
neo mcp context7 resolve-library-id '{"libraryName":"tokio","query":"Cómo aplicar timeout a una tarea"}'
```

En la interfaz puedes escribir `/mcp context7` y `/mcp context7 query-docs {"libraryId":"/tokio-rs/tokio","query":"timeout"}` si tu catálogo admite esa biblioteca y esos parámetros. El agente en modo de edición local también puede proponer llamadas. Cada conexión requiere autorización. El servidor se inicia para esa operación y recibe solamente las herramientas solicitadas. Neo admite el catálogo paginado y resultados de texto o JSON. No conecta directamente servidores HTTP remotos.
