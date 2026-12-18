# Guía de MUna

MUna ejecuta reglas de Luau dentro de una aplicación Rust. En esta revisión podés preparar kits, resolver comandos y evaluar un reset con datos de prueba. La aplicación que llama al motor valida y confirma cada operación. **El adaptador de MU Server está pendiente.**

| Si querés… | Empezá por… |
|---|---|
| Probar la biblioteca en tu máquina | [Demo de comandos y reset](../README.md#probar-los-listeners) |
| Escribir una regla de bienvenida | [Kit para Dark Lord](../examples/welcome.luau) y [opciones de entrega](../README.md#contrato-de-kits) |
| Agregar un alias a un comando | [Registro de ejemplo](../examples/commands.luau) y [reglas de resolución](../README.md#comandos-y-alias) |
| Elegir qué pasa con los puntos | [Redistribuir](../examples/reset.luau) o [acumular](../examples/cumulative.luau) |
| Integrar MUna desde Rust | [Anfitrión ejecutable](../examples/listeners.rs), [API pública](../src/lib.rs) y [decisión de arquitectura](adr/0001-rust-host.md) |
| Distinguir personaje, jugador, clase y ejemplar | [Glosario](../GLOSSARY.md) y [modelo de objetos](specs/muna.md#modelo-de-objetos-de-muna) |

## Seguir un pedido de principio a fin

Desde la raíz, ejecutá `cargo run --locked --example listeners`. La demo usa un Dark Lord de nivel 400 con diez resets, 120 puntos libres y ocho millones de Zen.

1. `/lvl` se resuelve como `nivel` y la función responde al autor. `/rr ahora` llega a `reset` con el argumento `ahora` y se rechaza.
2. Para `/rr` el filtro de comando devuelve `Allow`. El anfitrión debe comprobar los permisos del nombre original antes de ejecutar el filtro. En el servidor, el NPC y el comando autorizado deberán pasar por la misma política.
3. El perfil de reset calcula el cambio. La [regla elegida en la demo](../examples/reset.luau) propone cobrar 5.000.000 Zen, volver al nivel 1, restaurar las bases de la clase y reemplazar los 120 puntos libres por 3.300. La demo comprueba que el personaje conserva su saldo de Zen.

La [variante acumulativa](../examples/cumulative.luau) sumaría 400 a los 120 puntos libres y conservaría los atributos asignados. Podés comparar las dos propuestas con `cargo test --locked --test reset`. Esas pruebas tampoco requieren PostgreSQL.

## Elegir el perfil del editor

El anfitrión genera declaraciones a partir de los nombres disponibles en cada generación. Cargá un solo conjunto de declaraciones por entorno de edición. Los fragmentos de `src/*.d.luau` se completan al generar el perfil.

| Perfil | Función de Rust | Datos y acciones que recibe la regla |
|---|---|---|
| Kits | `muna::declarations(classes, items)` | Clase, definiciones y `kit:add` en `on_starter` |
| Comandos | `muna::command_declarations(classes)` | Jugador y decisión en `on_command` |
| Reset | `muna::reset_declarations(classes)` | Jugador y propuesta en `on_reset` |

`classes` e `items` son listas de claves para generar tipos. Los permisos efectivos los determina el perfil de ejecución. El analizador de Luau acepta los archivos de declaraciones de M2 por separado. Al anotar una función con nombre, esta revisión puede informar `Unknown type` para `Player` y `PlayerCommand`. La exportación de esos tipos y su prueba conjunta se incorporan en [MUna #7](https://github.com/GenmuOnline/MUna/pull/7).

## Diseño y próximas entregas

Los tres documentos de `specs/` conservan el diseño compartido en [mu-server #116](https://github.com/GenmuOnline/mu-server/pull/116). Se pueden leer desde este repositorio. Cada documento enlaza la revisión de origen. Los enlaces a código, reglas y pruebas de MU Server abren archivos de ese repositorio privado.

- [Especificación](specs/muna.md) con los [listeners por ámbito](specs/muna.md#listeners-por-ámbito), el [catálogo](specs/muna.md#cómo-crece-el-catálogo) y la [recarga propuesta](specs/muna.md#cómo-se-publica-una-revisión).
- [Plan por entregas](specs/planes/2026-12-18-muna.md#orden-y-archivos) con el estado de M1 y M2 en la biblioteca y las tareas S1, S2 y S3 en el servidor.
- [Evidencia y referencias](specs/evidencia/muna.md) con las [pruebas de M2](specs/evidencia/muna.md#bindings-y-listeners-de-m2), la [comparación con Eluna](specs/evidencia/muna.md#qué-aporta-eluna) y los [criterios de diseño modular](specs/evidencia/muna.md#configuración-modular).

El [chat y el precio de las publicaciones](specs/muna.md#colores-del-chat-por-generación), los [premios de eventos](specs/muna.md#eventos-y-premios-en-muna) y las [cajas](specs/muna.md#probabilidades-de-las-cajas-por-servidor) siguen en diseño. Sus ejemplos describen contratos futuros.

Para saber qué podés ejecutar hoy, usá la [referencia de la biblioteca](../README.md) y las [pruebas de esta revisión](../tests). Una decisión nueva sobre el contrato se documenta aquí. Los cambios en configuración del servidor, persistencia o protocolo corresponden al plan de integración en MU Server.

## Trabajar con agentes

[AGENTS.md](../AGENTS.md#skills) reúne las instrucciones para Codex y Claude Code. Las cinco skills están en el repositorio y comparten una sola copia. Abrí la carpeta de MUna en la rama que las contiene.

| Objetivo | Ejemplo en Codex | Ejemplo en Claude Code |
|---|---|---|
| Probar una regla | `$muna-rules Probá un reset que conserve los atributos y sume 300 puntos libres.` | `/muna-rules Probá un reset que conserve los atributos y sume 300 puntos libres.` |
| Revisar una propiedad | `$muna-bindings Verificá player.stats.command para una clase sin mando.` | `/muna-bindings Verificá player.stats.command para una clase sin mando.` |

También podés usar `rust-best-practices`, `rust-testing` y `rust-review` con el mismo prefijo. Si tu copia de Git no admite enlaces simbólicos, pedile al agente que lea el archivo `.agents/skills/<nombre>/SKILL.md` directamente. La [procedencia de las skills](../.agents/skills/ORIGINS.md) incluye las licencias de las tres guías de Rust.
