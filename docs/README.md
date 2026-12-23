# Guía de MUna

MUna ejecuta reglas de Luau dentro de una aplicación Rust. Podés preparar kits, resolver comandos y evaluar un reset con datos de prueba. La aplicación que llama al motor valida y confirma cada operación.

En `mu-world` ya podés configurar viajes, la comisión de retiro y la pérdida de Zen al morir. Para esta última regla usá el perfil `death-zen-vaults`. La [guía del servidor](https://github.com/GenmuOnline/mu-server/blob/832b4f2cdbad93345ae41136cbc823b6c7d5d769/docs/specs/perdida-de-zen.md) explica cómo activarlo, elegir los baúles y comprobar qué sucede ante un error.

| Si querés… | Empezá por… |
|---|---|
| Probar la biblioteca en tu máquina | [Demo de comandos y reset](../README.md#probar-los-listeners) |
| Escribir una regla de bienvenida | [Kit para Dark Lord](../examples/welcome.luau) y [opciones de entrega](../README.md#contrato-de-kits) |
| Agregar un alias a un comando | [Registro de ejemplo](../examples/commands.luau) y [reglas de resolución](../README.md#comandos-y-alias) |
| Elegir qué pasa con los puntos | [Redistribuir](../examples/reset.luau) o [acumular](../examples/cumulative.luau) |
| Cotizar un retiro del baúl | [Contrato de la comisión](../README.md#comisión-de-retiro-del-baúl) |
| Elegir cuánto Zen se pierde al morir | [Contrato de la pérdida](../README.md#pérdida-de-zen-al-morir) |
| Cobrar también a los baúles al morir | [Contrato y recetas](../README.md#cobrar-también-a-los-baúles) |
| Proponer la experiencia de cada monstruo | [Contrato de la experiencia](../README.md#experiencia-por-monstruo) |
| Decidir los puntos de atributo de cada nivel | [Contrato de los puntos](../README.md#puntos-de-atributo-por-nivel) |
| Integrar MUna desde Rust | [Anfitrión ejecutable](../examples/listeners.rs), [API pública](../src/lib.rs) y [decisión de arquitectura](adr/0001-rust-host.md) |
| Distinguir personaje, jugador, clase y ejemplar | [Glosario](../GLOSSARY.md) y [modelo de objetos](specs/muna.md#modelo-de-objetos-de-muna) |

## Seguir un pedido de principio a fin

Desde la raíz, ejecutá `cargo run --locked --example listeners`. La demo usa un Dark Lord de nivel 400 con diez resets, 120 puntos libres y ocho millones de Zen.

1. `/lvl` se resuelve como `nivel` y la función responde al autor. `/rr ahora` llega a `reset` con el argumento `ahora` y se rechaza.
2. Para `/rr` el filtro de comando devuelve `Allow`. El anfitrión debe comprobar los permisos del nombre original antes de ejecutar el filtro. En el servidor, el NPC y el comando autorizado deberán pasar por la misma política.
3. El perfil de reset calcula el cambio. La [regla elegida en la demo](../examples/reset.luau) propone cobrar 5.000.000 Zen, volver al nivel 1, restaurar las bases de la clase y reemplazar los 120 puntos libres por 3.300. La demo comprueba que el personaje conserva su saldo de Zen.
4. La [fórmula de precio de post](../examples/post_price.luau) calcula 9.000 Zen para ese personaje de nivel 400 con dos publicaciones previas en 60 segundos.
5. La [regla del baúl](../examples/vault_fee.luau) cotiza 0 Zen para un ítem y 1.000 Zen para un retiro de Zen, sin mover ni cobrar nada.
6. La [regla de experiencia](../examples/monster_experience.luau) propone 24 de experiencia base para un jugador de nivel 1 que hizo los 120 puntos de daño a un Bull Fighter de nivel 6. Son valores de ensayo.
7. La [regla de puntos](../examples/stat_points.luau) da 8 puntos de atributo a un Dark Lord que llega al nivel 221 con 7 en la tabla del servidor. También son valores de ensayo.

La [variante acumulativa](../examples/cumulative.luau) sumaría 400 a los 120 puntos libres y conservaría los atributos asignados. Podés comparar las dos propuestas con `cargo test --locked --test reset`. Esas pruebas tampoco requieren PostgreSQL.

## Elegir el perfil del editor

El anfitrión genera declaraciones a partir de los nombres disponibles en cada generación. Cargá un solo conjunto de declaraciones por entorno de edición. Los fragmentos de `src/*.d.luau` se completan al generar el perfil.

| Perfil | Función de Rust | Datos y acciones que recibe la regla |
|---|---|---|
| Kits | `muna::declarations(classes, items)` | Clase, definiciones y `kit:add` en `on_starter` |
| Comandos | `muna::command_declarations(classes)` | Jugador y decisión en `on_command` |
| Traslado | `muna::move_command_declarations(classes)` | `MovePlayer` y `MoveCommand` para el filtro de `/move` |
| Precio de `/post` | `muna::post_price_declarations()` | `PostPriceContext` y el registro `on_post_price` |
| Comisión de retiro del baúl (`vault-fee`) | `muna::vault_fee_declarations()` | `VaultWithdrawalFee` y el registro `on_vault_withdrawal_fee` |
| Pérdida de Zen al morir (`death-zen-loss`) | `muna::death_zen_loss_declarations()` | `DeathZenLoss` y el registro `on_death_zen_loss` |
| Pérdida al morir con baúles (`death-zen-vaults`) | `muna::death_zen_vault_declarations()` | `DeathZenLoss` con `vaults`, `DeathVault` y el registro `on_death_zen_loss` |
| Experiencia por monstruo (`monster-experience`) | `muna::monster_experience_declarations(classes)` | `MonsterExperience`, sus listas, `classes` como argumento y el registro `on_monster_experience` |
| Puntos de atributo por nivel (`stat-points`) | `muna::stat_points_declarations(classes)` | `StatLevelUp`, `classes` como argumento y el registro `on_stat_points` |
| Chat | `muna::chat_declarations(&profile)` | Remitente y propuesta visual en `on_chat` |
| Reset | `muna::reset_declarations(classes)` | Jugador y propuesta en `on_reset` |
| Premios | `muna::reward_declarations(items, groups)` | Ganador, grupos de premios y definiciones en `on_win` |
| Cajas | `muna::box_declarations(items, variants, events)` | Caja, variantes, definiciones y contexto en `on_box_open` |

`classes` e `items` son listas de claves para generar tipos. Los permisos efectivos los determina el perfil de ejecución. Las declaraciones exportan los tipos que podés nombrar en tus scripts, como `Player` y `PlayerCommand`. El [generador de ejemplo](../examples/declarations.rs) usa las clases y los ítems de prueba. Con Python 3 y `luau-lsp` 1.71.0 en el `PATH`, ejecutá desde la raíz el mismo comando que usa el CI.

```sh
python3 tools/check_editor.py
```

El comando analiza los ejemplos de cada perfil por separado. Cuando pasan todos los perfiles, reemplaza los archivos de definiciones en `target/`. Si falla el generador o el analizador, conservás los archivos previos.

En VS Code, esta configuración de proyecto carga el perfil de comandos con el mismo solver que usa el CI. El solver nuevo interpreta las propiedades de solo lectura de los perfiles. La configuración funciona con las flags en local. [Configuración de luau-lsp 1.71.0](https://github.com/JohnnyMorganz/luau-lsp/blob/1.71.0/editors/code/package.json#L302-L325)

```json
{
  "luau-lsp.platform.type": "standard",
  "luau-lsp.fflags.enableByDefault": false,
  "luau-lsp.fflags.enableNewSolver": true,
  "luau-lsp.fflags.sync": false,
  "luau-lsp.types.definitionFiles": {
    "@muna": "target/commands.d.luau"
  }
}
```

Cargá un solo archivo de definiciones por entorno de edición. Con `commands.d.luau`, `player.` ofrece `level` y `stats`. `command:` ofrece `deny`, `reply` y `allow`. El filtro de `reset` es el que admite `allow` en ejecución. Para `/move`, usá `target/move.d.luau`. Para el precio de `/post`, usá `target/post-price.d.luau`. Para la comisión del baúl, usá `target/vault-fee.d.luau`. Para la pérdida de Zen al morir, usá `target/death-zen-loss.d.luau`, o `target/death-zen-vaults.d.luau` si el servidor presta baúles. Para la experiencia por monstruo, usá `target/monster-experience.d.luau`. Para los puntos de atributo por nivel, usá `target/stat-points.d.luau`. Para presentación del chat, premios y cajas, usá `target/chat.d.luau`, `target/rewards.d.luau` y `target/boxes.d.luau`, respectivamente. Para el cálculo del reset, usá `target/reset.d.luau`. Para kits, usá `target/starter.d.luau`. Aplicá **Reload Language Server** cuando VS Code lo pida al cambiar el archivo. Si aparece `Unknown type`, verificá el solver, regenerá las declaraciones y comprobá qué perfil cargó el [servidor de lenguaje](../.agents/skills/muna-bindings/SKILL.md#when-a-script-runs-but-editor-types-fail).

## Diseño y próximas entregas

Los tres documentos de `specs/` conservan el diseño compartido en [mu-server #116](https://github.com/GenmuOnline/mu-server/pull/116). Se pueden leer desde este repositorio. Cada documento enlaza la revisión de origen. Los enlaces a código, reglas y pruebas de MU Server abren archivos de ese repositorio privado.

- [Especificación](specs/muna.md) con los [listeners por ámbito](specs/muna.md#listeners-por-ámbito), el [catálogo](specs/muna.md#cómo-crece-el-catálogo) y la [recarga propuesta](specs/muna.md#cómo-se-publica-una-revisión).
- [Plan por entregas](specs/planes/2026-12-18-muna.md#orden-y-archivos) con el estado de M1 y M2 en la biblioteca y las tareas S1, S2 y S3 en el servidor.
- [Evidencia y referencias](specs/evidencia/muna.md) con las [pruebas de M2](specs/evidencia/muna.md#bindings-y-listeners-de-m2), la [comparación con Eluna](specs/evidencia/muna.md#qué-aporta-eluna) y los [criterios de diseño modular](specs/evidencia/muna.md#configuración-modular).

La biblioteca permite probar la [presentación del chat](../README.md#presentación-del-chat), el [precio de las publicaciones](specs/muna.md#nivel-y-costo-de-post), los [premios de eventos](specs/muna.md#eventos-y-premios-en-muna) y las [propuestas de cajas](specs/muna.md#probabilidades-de-las-cajas-por-servidor) con datos de prueba. También la [experiencia por monstruo](../README.md#experiencia-por-monstruo). Su activación y sus efectos en el servidor siguen pendientes de integración.

Para saber qué podés ejecutar hoy, usá la [referencia de la biblioteca](../README.md) y las [pruebas de esta revisión](../tests). Una decisión nueva sobre el contrato se documenta aquí. Los cambios en configuración del servidor, persistencia o protocolo corresponden al plan de integración en MU Server.

## Trabajar con agentes

[AGENTS.md](../AGENTS.md#skills) reúne las instrucciones de las diez skills. Abrí el repositorio de MUna y usá el nombre con `$` en Codex o con `/` en Claude Code. Por ejemplo, escribí `$muna-luau Revisá si este reset funciona con una elfa sin mando` o `/muna-luau Revisá si este reset funciona con una elfa sin mando`.

| Skill | Ejemplo de pedido |
|---|---|
| [muna-rules](../.agents/skills/muna-rules/SKILL.md) | Dale dos Kris al Dark Lord, una en la casilla 12. Comprobá los pedidos antes de activarlos. |
| [muna-luau](../.agents/skills/muna-luau/SKILL.md) | Adaptá esta función de Lua a las operaciones disponibles en el perfil de reset. |
| [muna-luau-testing](../.agents/skills/muna-luau-testing/SKILL.md) | Probá que el reset se rechace en nivel 399 y sume 300 puntos a partir de 400. |
| [muna-luau-review](../.agents/skills/muna-luau-review/SKILL.md) | Revisá si este cambio al reset puede borrar puntos libres o atributos ya asignados. |
| [muna-luau-performance](../.agents/skills/muna-luau-performance/SKILL.md) | Medí por separado cuánto tardan el filtro de `/rr` y el cálculo del reset en la biblioteca. |
| [muna-bindings](../.agents/skills/muna-bindings/SKILL.md) | Compará la misma clave de ítem en dos catálogos y revisá los tipos generados. |

Para Rust, elegí la guía según la tarea.

| Skill | Cuándo usarla |
|---|---|
| [rust-best-practices](../.agents/skills/rust-best-practices/SKILL.md) | Diseñar una interfaz o refactorizar el motor. |
| [rust-testing](../.agents/skills/rust-testing/SKILL.md) | Reproducir un fallo desde la API pública. |
| [rust-review](../.agents/skills/rust-review/SKILL.md) | Revisar un cambio y ordenar los hallazgos por impacto. |
| [rust-async-patterns](../.agents/skills/rust-async-patterns/SKILL.md) | Revisar colas, cancelación y tareas de Tokio en la aplicación que llama a MUna. La biblioteca sigue siendo síncrona. |

Codex y Claude Code leen las mismas guías. Si tu copia de Git no admite enlaces simbólicos, pedile al agente que lea `.agents/skills/<nombre>/SKILL.md` directamente. Consultá las [referencias y licencias](../.agents/skills/ORIGINS.md) antes de actualizar las skills.
