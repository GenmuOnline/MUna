# MUna

Biblioteca independiente en Rust con `mlua 0.12.3` y Luau. M1 conserva la API 1 de kits. M2 agrega entradas separadas para comandos y reset. Podés probar las reglas sin PostgreSQL ni un servidor instalado.

En `mu-world` ya se pueden configurar [viajes](https://github.com/GenmuOnline/mu-server/pull/123), [comisiones de retiro](https://github.com/GenmuOnline/mu-server/blob/832b4f2cdbad93345ae41136cbc823b6c7d5d769/docs/specs/comision-de-baul.md) y [pérdidas de Zen al morir](https://github.com/GenmuOnline/mu-server/blob/832b4f2cdbad93345ae41136cbc823b6c7d5d769/docs/specs/perdida-de-zen.md). Cada mundo elige qué reglas activa. El servidor comprueba los saldos y guarda los cambios.

[Guía de MUna](docs/README.md) · [Especificación](docs/specs/muna.md) · [Plan](docs/specs/planes/2026-12-18-muna.md) · [Evidencia](docs/specs/evidencia/muna.md) · [Glosario](GLOSSARY.md)

## Probar los listeners

Con Rust 1.97.1 y un compilador de C++, ejecutá `cargo run --locked --example listeners`. El [anfitrión de ejemplo](examples/listeners.rs) presta un Dark Lord de nivel 400 con diez resets. `/lvl` informa el nivel, `/rr ahora` rechaza los argumentos y `/rr` propone el nivel 1, las bases de su clase y 3.300 puntos libres por 5.000.000 Zen. El saldo queda intacto. También propone 24 de experiencia base para un Bull Fighter y 8 puntos de atributo para un Dark Lord que llega al nivel 221 con 7 en la tabla del servidor.

| Perfil | Módulo de ejemplo | Entrada desde Rust | Declaraciones para el editor |
|---|---|---|---|
| Equipo inicial | [welcome](examples/welcome.luau) | `Module::prepare_kit` | `declarations` |
| Comandos | [commands](examples/commands.luau) | `CommandRegistry::prepare`, `resolve` y `CommandRequest::execute` | `command_declarations` |
| Filtro de traslado | [move](examples/move.luau) | `CommandRegistry::prepare_with_move`, `resolve` y `CommandRequest::execute_move` | `move_command_declarations` |
| Precio de `/post` | [post_price](examples/post_price.luau) | `Module::validate_post_price` y `Module::post_price` | `post_price_declarations` |
| Comisión de retiro del baúl | [vault_fee](examples/vault_fee.luau) | `Module::validate_vault_withdrawal_fee` y `Module::vault_withdrawal_fee` | `vault_fee_declarations` |
| Pérdida de Zen al morir | [death_zen_loss](examples/death_zen_loss.luau) | `Module::validate_death_zen_loss` y `Module::death_zen_loss` | `death_zen_loss_declarations` |
| Pérdida de Zen al morir con baúles | [death_zen_selected_vault](examples/death_zen_selected_vault.luau) | `Module::validate_death_zen_loss` y `Module::death_zen_losses` | `death_zen_vault_declarations` |
| Experiencia por monstruo | [monster_experience](examples/monster_experience.luau) | `Module::validate_monster_experience` y `Module::monster_experience` | `monster_experience_declarations` |
| Puntos de atributo por nivel | [stat_points](examples/stat_points.luau) | `Module::validate_stat_points` y `Module::stat_points` | `stat_points_declarations` |
| Chat | [chat](examples/chat.luau) | `Module::prepare_chat` y `PreparedChat::present` | `chat_declarations` |
| Reset | [redistribución](examples/reset.luau) o [acumulación](examples/cumulative.luau) | `Module::reset` | `reset_declarations` |
| Premios | [grupo](examples/reward-ancient.luau), [ajustes](examples/reward-excellent.luau) o [pieza fija](examples/reward-fixed.luau) | `Module::on_win` | `reward_declarations` |
| Cajas | [festival y VIP](examples/kundun-event.luau) | `Module::on_box_open` | `box_declarations` |

Cada perfil tiene su propio archivo de tipos. Generá uno con las claves de la generación para el módulo que editás. La API de kits sigue limitada a `MUna.on_starter`. El llamador elige un perfil por ejecución y suministra un plazo absoluto y un presupuesto de memoria por VM.

### Jugador y personaje

En M2, la vista `Player` expone los datos de `Character` y agrega el número del mundo. La función recibe `player.name`, `class`, `level`, `resets`, `zen`, `vip`, `unspent_points`, `stats` y `world`. La clase se compara por identidad con `classes.dark_lord`. El mando aparece como `player.stats.command` y es `nil` en una clase sin ese atributo. Los demás atributos son `strength`, `agility`, `vitality` y `energy`. Todos son de lectura. La biblioteca presta estas vistas durante la llamada. Vencen también si la regla falla.

### Comandos y alias

Cada módulo registra una o más funciones con `MUna.on_command(nombre, función)` o `MUna.on_command(nombre, { aliases = { "rr" } }, función)`. El nombre se escribe sin barra, espacios ni caracteres de control. Las mayúsculas ASCII se normalizan al comparar el primer término completo. `command.arguments` conserva los espacios interiores y las mayúsculas. El adaptador entrega los alias efectivos de cada mundo mediante `CommandConfig`. Omitir una entrada hereda la lista del módulo, indicarla la reemplaza y pasar una lista vacía la quita. La biblioteca recibe datos tipados. Leer y validar TOML pertenece al servidor.

El anfitrión declara nombres administrativos reservados y comandos desactivados, incluidos los nativos `reset` y `post` cuando corresponda. El registro rechaza duplicados y alias encadenados. `post` conserva su propia ruta. Prepará un registro nuevo antes de sustituir el activo. Si falla, conservá el anterior. Cada solicitud usa una VM nueva y vuelve a comprobar los registros del módulo.

1. Resolvé la línea con `resolve`. Revisá la sesión, los permisos y la frecuencia usando `request.name()` antes de ejecutar.
2. Una consulta puede devolver `command:reply(texto)` o `command:deny(motivo)`. El filtro de `reset` puede devolver `command:allow()`. Se exige exactamente una decisión propia y mensajes UTF-8 no vacíos sin NUL.
3. `Allow` permite continuar con las comprobaciones del servidor. Una operación nativa sin filtro también devuelve `Allow`. El servidor conserva la responsabilidad por límites del cliente, cobro y confirmación única.

### Filtro de traslado

El ejemplo [move.luau](examples/move.luau) habilita viajes propios a Lorencia y Noria y pide nivel 50, o nivel 32 para Magic Gladiator, y 2.000 Zen. El servidor prepara la ruta nativa con `CommandRegistry::prepare_with_move`, que exige un filtro registrado. Usá el nombre canónico `move` al registrar el filtro para que coincida con el perfil del editor. Los alias definidos con `CommandConfig` resuelven al mismo nombre canónico.

El servidor le pasa a `execute_move` el jugador, el estado `GmContext` con los permisos ya resueltos para el actor y el mundo actual, el traslado resuelto en `MoveContext` y los límites de ejecución. MUna exige el modo GM activo y el permiso `player.move` antes de ejecutar el filtro de un traslado administrativo. El filtro recibe los siguientes miembros de solo lectura durante la llamada.

| Miembro | Valor |
|---|---|
| `player.gm_active` | Booleano proporcionado por el servidor. Indica si el modo GM está activo y habilitado para el jugador en ese mundo. |
| `player:has_permission(nombre)` | Consulta por una sola cadena UTF-8 no vacía y sin NUL. Devuelve `true` si el jugador tiene el permiso y `false` si el permiso es conocido y no lo tiene. Un nombre desconocido produce un error. |
| `command.arguments` | Texto de los argumentos, solo para información. Las reglas de traslado usan el destinatario y el destino canónicos. |
| `command.target` | Nombre canónico del personaje en la forma administrativa, incluso cuando el GM se nombra a sí mismo, o `nil` en un viaje propio. |
| `command.destination` | Vista con `map`, el nombre canónico del mapa, y `x` e `y`, las coordenadas enteras de la celda. Rust admite valores de 0 a 65.535 en la interfaz. El perfil del servidor determina los límites efectivos. |

El filtro de traslado admite `allow()`, `deny(motivo)` y `reply(texto)`. `allow()` propone un costo de cero Zen. Para un viaje propio, `allow_with_zen_cost(zen)` propone descontar un importe entero entre 0 y 4.294.967.295 Zen. Invocar ese método en un traslado administrativo produce un error.

El servidor debe comprobar la sesión y la autorización, resolver los argumentos a un destinatario y un destino canónicos y validar la celda según el perfil antes de invocar el filtro. Antes de aplicar un `Allow`, debe volver a comprobar la sesión, la autorización y el destino, y validar el saldo. El servidor debe confirmar el traslado y cualquier cobro juntos. Las pruebas de MUna ejercitan el filtro en memoria.

### Comisión de retiro del baúl

`Module::vault_withdrawal_fee` ejecuta un único registro `MUna.on_vault_withdrawal_fee` en un entorno nuevo. El anfitrión presta una instantánea sellada: `level`, `has_pin`, `kind` (`"item"` o `"zen"`), `default_fee_zen` y `max_zen`. Solo `has_pin` indica si existe un PIN. La fórmula devuelve un entero de 0 a `max_zen`, en Zen.

```luau
MUna.on_vault_withdrawal_fee(function(withdrawal)
    if withdrawal.kind == "item" then return 0 end
    return withdrawal.default_fee_zen
end)
```

`Module::validate_vault_withdrawal_fee` comprueba el registro con los límites del anfitrión. Una falla de evaluación no produce una cotización. El servidor conserva la autorización, la verificación del PIN, la selección de saldo y la transacción. Para el editor, obtené las declaraciones con `cargo run --locked --example declarations -- vault-fee`.

### Pérdida de Zen al morir

`MUna.on_death_zen_loss` registra una sola fórmula para la muerte de un personaje a manos de un monstruo. Desde [mu-server #182](https://github.com/GenmuOnline/mu-server/pull/182), `mu-world` usa el [perfil con baúles](#cobrar-también-a-los-baúles) cuando se configura `[death_zen_module]`. El perfil del repack cobra solo a la mochila por defecto.

```luau
MUna.on_death_zen_loss(function(death)
    return death.default_loss_zen
end)
```

La fórmula recibe estos campos de solo lectura.

| Campo | Valor |
| --- | --- |
| `death.level` | Nivel del personaje al morir, de 0 a 65.535. |
| `death.reputation` | Valor de reputación que entrega el servidor, de 0 a 255. MUna no lo interpreta. |
| `death.map_number` | Número del mapa donde murió, de 0 a 65.535. |
| `death.carried_zen` | Zen de la mochila, de 0 a 4.294.967.295. |
| `death.default_loss_zen` | Pérdida que calculó el servidor con su configuración. No debe superar `carried_zen`. |

En el perfil de mochila, `Module::death_zen_loss`, la fórmula solo recibe estos cinco campos y devuelve un entero entre 0 y `carried_zen`. Cero exime a la mochila. En el perfil con baúles, devolver un solo número conserva los descuentos configurados para los baúles.

`Module::validate_death_zen_loss` comprueba el registro. Probá la fórmula con saldos representativos antes de activarla. Para editar el perfil de mochila, generá las declaraciones con `cargo run --locked --example declarations -- death-zen-loss`.

#### Cobrar también a los baúles

Con `Module::death_zen_losses`, el servidor entrega en `death.vaults` todos los baúles disponibles de la cuenta, desde el principal (0) hasta el último que habilita el mundo. El administrador elige en Luau a cuáles cobrar y bajo qué condiciones. La regla usa el mismo registro `MUna.on_death_zen_loss` y recibe también los cinco campos de la mochila.

Si la evaluación falla, se agota el tiempo o la respuesta es inválida, `mu-world` registra el error y aplica los importes de `[death]` del TOML para todos los saldos. Si ya pidió el cobro y PostgreSQL no lo confirma, [consulta el recibo de esa operación](https://github.com/GenmuOnline/mu-server/blob/832b4f2cdbad93345ae41136cbc823b6c7d5d769/docs/specs/perdida-de-zen.md#si-postgresql-no-confirma-el-cobro) para evitar cobrar dos veces.

`death.vaults` es una lista de solo lectura, ordenada por posición, con índices de 1 a `#death.vaults`. Usá `vault.position` como clave de los descuentos. El primer elemento de la lista corresponde al baúl 0 cuando está disponible. Un índice numérico fuera de la lista devuelve `nil`. Una clave de otro tipo, incluso `nil`, invalida la regla. Si buscás el baúl seleccionado, contemplá que puede no haber ninguno antes de usar el índice.

| Campo | Valor |
| --- | --- |
| `vault.position` | Identificador real del baúl, de 0 a 65.535. El 0 es el principal. |
| `vault.zen` | Saldo del baúl en Zen. |
| `vault.selected` | Verdadero en el baúl seleccionado. Puede no haber ninguno. |
| `vault.default_loss_zen` | Pérdida por defecto que calculó el servidor. |

La regla devuelve una de estas dos formas.

- `return mochila`. Cada baúl conserva su `default_loss_zen`.
- `return mochila, { [0] = importe, [2] = importe }`. Las claves son posiciones. La tabla reemplaza todos los valores por defecto y un baúl omitido pierde cero.

Escribí siempre las claves. `{ 5, 9 }` significa las posiciones 1 y 2. `ipairs(death.vaults)` recorre todos y termina al final de la lista. Una posición que no está en `death.vaults`, un importe mayor que el saldo, un decimal, un negativo, un texto o un tercer valor rechazan toda la evaluación. La regla no ve cuentas, ítems ni PIN y no modifica saldos.

Los ejemplos de [cobrar a los baúles 0 y 2](examples/death_zen_two_vaults.luau) y [cobrar solo al seleccionado](examples/death_zen_selected_vault.luau) usan un 1 % ilustrativo y conservan la pérdida de la mochila. Para eximir a todos los baúles, incluso al principal, devolvé `return death.default_loss_zen, {}`. Para el editor, usá `cargo run --locked --example declarations -- death-zen-vaults`.

El editor permite algunas expresiones que el servidor rechaza al evaluar la regla, como sustituir un elemento de la lista o devolver más de una tabla. Probá la regla con una mochila vacía, varios baúles y saldos que obliguen a redondear.

### Experiencia por monstruo

`MUna.on_monster_experience` registra una sola fórmula que propone la experiencia base de una muerte. Esta es la primera revisión del perfil, independiente de `muna::API`, que versiona los kits. MUna ofrece el contrato. `mu-world` todavía no lo conecta, así que hoy solo se prueba con datos de ensayo. La propuesta es la base anterior a los topes, las tasas y los bonos del servidor, que no otorga nada por sí sola.

El ejemplo [monster_experience.luau](examples/monster_experience.luau) usa valores fijos de ensayo. No es la fórmula de un mundo real.

```luau
MUna.on_monster_experience(function(kill)
    local shares = {}
    if kill.mode == "individual" then
        for index, contribution in ipairs(kill.contributions) do
            shares[index] = { recipient = contribution.recipient, base_experience = 24 }
        end
        return { shares = shares }
    end

    for index, member in ipairs(kill.party_members) do
        shares[index] = { recipient = member.recipient, base_experience = 14 }
    end
    return { shares = shares, party_total = if #shares == 0 then 0 else 24 }
end)
```

La fórmula recibe `kill` y `classes`, el catálogo de clases de la generación, ambos de solo lectura durante la llamada. Puede declarar solo `kill`. Una regla con más de dos parámetros, o con `...`, se rechaza al registrarla.

| Campo | Valor |
| --- | --- |
| `kill.mode` | `"individual"` o `"party"`. |
| `kill.monster_level` | Nivel del monstruo, de 0 a 65.535. |
| `kill.monster_max_life` | Vida máxima del monstruo, de 1 a 4.294.967.295. |
| `kill.finisher_level` | Nivel del rematador efectivo, de 1 a 65.535. Puede no figurar en ninguna lista. |
| `kill.contributions` | Lista de quienes hicieron daño, en el orden del servidor. Cada uno trae `recipient`, `level`, `class` y `damage`. |
| `kill.party_members` | Lista de miembros del grupo que cuentan, con `recipient`, `level` y `class`. En modo individual está vacía. |

`level` es el nivel del personaje, de 1 a 65.535. `damage` son los puntos de vida que le quitó al monstruo, de 1 a 4.294.967.295. `class` es el objeto de su clase en `classes`: se compara por igualdad, y `class.key` da la clave estable. Una clave desconocida en `classes` detiene la regla. Si hay una clave parecida, MUna la sugiere. El [ejemplo con clases](examples/monster_experience_classes.luau) da 16 a la elfa de un grupo y 14 al resto, también con valores de ensayo.

```luau
MUna.on_monster_experience(function(kill, classes)
    local shares = {}
    if kill.mode == "individual" then
        for index, contribution in ipairs(kill.contributions) do
            shares[index] = { recipient = contribution.recipient, base_experience = 24 }
        end
        return { shares = shares }
    end

    for index, member in ipairs(kill.party_members) do
        local experience = if member.class == classes.fairy_elf then 16 else 14
        shares[index] = { recipient = member.recipient, base_experience = experience }
    end
    return { shares = shares, party_total = if #shares == 0 then 0 else 24 }
end)
```

`recipient` es un número de 1 a 65.535 que identifica a un personaje dentro de esta llamada. Si el mismo personaje está en las dos listas, el servidor le presta el mismo número.

| Método | Sorteo |
| --- | --- |
| `kill:roll_for(recipient)` | En modo individual, un valor de 0 a 32.767 para ese aportante. |
| `kill:party_roll()` | En modo grupo, un único valor de 0 a 32.767 para todo el grupo. Requiere al menos un miembro. |

Cada sorteo se pide como máximo una vez. Pedirlo de nuevo, hacerlo en el otro modo o nombrar a quien no aportó invalida la evaluación. Si la regla no llama al método, el servidor no sortea.

La regla devuelve una sola tabla.

- En modo individual, `{ shares = { { recipient = 1, base_experience = 24 } } }`, con exactamente una parte por aportante.
- En modo grupo, `{ shares = { ... }, party_total = 24 }`, con exactamente una parte por miembro y el total común antes del reparto. `party_total` es obligatorio aunque el grupo esté vacío, y en ese caso debe ser cero. Con miembros, MUna no comprueba que coincida con la suma de las partes.

La regla puede listar las partes en cualquier orden. El servidor las recibe en el orden de la lista que prestó: `contributions` en individual y `party_members` en grupo. La tabla devuelta, `shares` y cada parte son tablas planas, sin metatabla, así que no se puede devolver una vista de `kill`. Las partes con cero se escriben igual. `base_experience` y `party_total` son enteros desde 0 y menores que 2^64. Como decisión explícita del contrato, `-0.0` se acepta como 0. Por encima de 2^53 Luau no puede representar todos los enteros, y se recibe el valor que Luau haya calculado. Una fracción, un negativo, un texto, `NaN`, infinito, un campo de más, un hueco en la lista, un destinatario repetido, ajeno o ausente, o un segundo valor de retorno rechazan la propuesta completa.

`Module::validate_monster_experience` comprueba el registro. `Module::monster_experience` recibe además las claves de clase de la generación. El mensaje de un error empieza con la fase que falló.

| Fase | Qué cubre |
| --- | --- |
| `validation` | Los datos del servidor, antes de cargar el módulo: claves de clase vacías o repetidas, un ordinal repetido en una lista o una clase que no está entre las claves. |
| `load` | Crear la máquina, ejecutar el módulo y comprobar el registro y sus parámetros. `validate_monster_experience` informa siempre esta fase. |
| `lend` | Construir `kill` y `classes` en la máquina. |
| `call` | Ejecutar la regla, incluidos los pedidos de sorteo. |
| `decode` | Comprobar y copiar la propuesta. |

Probá la fórmula en los dos modos antes de activarla. Para el editor, el servidor genera `monster_experience_declarations(classes)` con las claves que ya validó. Con las clases de prueba, usá `cargo run --locked --example declarations -- monster-experience`.

### Puntos de atributo por nivel

`MUna.on_stat_points` registra una sola fórmula que decide cuántos puntos de atributo gana un personaje al subir a un nivel, para cuando la tabla del TOML no alcanza. Es un contrato nuevo, en su primera revisión, independiente de `muna::API`, que versiona los kits. MUna ofrece el contrato. `mu-world` todavía no lo conecta, así que hoy solo se prueba con datos de ensayo. La regla no otorga nada por sí sola ni ve al personaje: recibe solo los tres datos de la tabla de abajo.

El ejemplo [stat_points.luau](examples/stat_points.luau) usa valores de ensayo. No es la regla de un mundo real.

```luau
MUna.on_stat_points(function(level_up, classes)
    if level_up.class == classes.dark_lord and level_up.level >= 221 then
        return level_up.default_points + 1
    end
    return level_up.default_points
end)
```

La fórmula recibe `level_up` y `classes`, el catálogo de clases de la generación, ambos de solo lectura durante la llamada. `classes` llega como segundo argumento: no existe como variable global. La función puede declarar solo `level_up`. Declarar más de dos parámetros, o `...`, se rechaza al registrarla. Una clave que la generación no tiene, como `classes.dark_lrod`, detiene la regla y, si hay una parecida, MUna la sugiere.

| Campo | Valor |
| --- | --- |
| `level_up.class` | El objeto de la clase del personaje en `classes`. Se compara por igualdad, y `class.key` da la clave estable. |
| `level_up.level` | El nivel recién alcanzado, de 1 a 65.535. |
| `level_up.default_points` | Los puntos de la tabla TOML del servidor para esa clase y ese nivel, sin bonos de ningún personaje, de 0 a 65.535. |

La regla devuelve exactamente un número: un entero entre 0 y el máximo que el servidor fija en cada llamada. Un negativo, una fracción, un texto, una tabla, `NaN`, infinito, un número mayor que el máximo, ningún valor o más de uno rechazan la evaluación. El mensaje dice qué devolvió la regla, o cuántos valores si no fue uno solo, y cuál era el máximo. MUna no compara `default_points` con ese máximo: si la tabla del servidor lo supera, devolverlo tal cual se rechaza.

Decisión: `-0.0` se acepta como 0, igual que en la experiencia por monstruo. Es lo que da en Luau una cuenta como `-(a - b)` cuando `a` es igual a `b`.

Para redondear hacia abajo usá `//`, por ejemplo `level_up.default_points * 12 // 10`. La biblioteca `math` no está disponible.

`Module::validate_stat_points` comprueba el registro. `Module::stat_points` recibe además las claves de clase de la generación y rechaza una clase del servidor que no esté en ellas. Cada llamada usa una VM nueva y lleva su propio presupuesto. El mensaje de un error empieza con la fase que falló, con los mismos nombres que la experiencia por monstruo: `validation` (claves de clase vacías o repetidas, o una clase que no está entre ellas, antes de cargar el módulo), `load`, `lend` (construir `level_up` y `classes`), `call` o `decode`. `validate_stat_points` informa siempre `load`. Probá la regla con cada clase y con los niveles donde cambia.

En el servidor está previsto, y todavía no conectado, que la regla se evalúe al arrancar para cada clase y nivel. Si falla una sola evaluación se rechaza el conjunto completo y el mundo no abre: la tabla TOML no se usa como respaldo. Para el editor, el servidor genera `stat_points_declarations(classes)`. Con las clases de prueba, usá `cargo run --locked --example declarations -- stat-points`.

### Precio de /post

`MUna.on_post_price(function(post) … end)` registra una sola fórmula en su propio perfil. Durante la llamada, el ejemplo [post_price.luau](examples/post_price.luau) consulta estos campos de solo lectura.

| Campo | Valor |
| --- | --- |
| `post.sender.level` | Nivel actual del remitente, suministrado como entero de 16 bits sin signo. |
| `post.recent_posts` | Publicaciones aceptadas de ese personaje en ese mundo durante la ventana anterior a la solicitud. El servidor calcula el contador. |
| `post.window_seconds` | Duración de la ventana en segundos. |
| `post.max_zen` | Precio máximo en Zen que admite la configuración validada del mundo y su generación. |

Los últimos tres campos usan enteros de 32 bits sin signo. La fórmula devuelve exactamente un entero entre cero y `post.max_zen`. Cero expresa un envío gratuito. Un retorno inválido, una excepción o un exceso del presupuesto devuelve un error de evaluación.

El anfitrión usa `Module::validate_post_price` para comprobar el registro de una revisión candidata y `Module::post_price` con datos representativos para comprobar la fórmula. El servidor decide qué revisión publica, comprueba el nivel mínimo y el saldo y coordina el cobro con una sola entrega. Con precio fijo, el servidor omite la VM. La integración de la configuración, ventana, recarga, cobro y entrega queda pendiente en el servidor. [Contrato de publicación](docs/specs/muna.md#nivel-y-costo-de-post)

### Reset

`MUna.on_reset` acepta una sola función, local o anónima. El servidor debe invocar la misma política desde un comando autorizado o un NPC. Este listener termina sin devolver valores. `return reset:deny(motivo)` interrumpe la función y descarta el borrador. Una excepción, un vencimiento, un segundo ajuste del mismo tipo o un pedido posterior al rechazo también impiden publicar cambios.

| Método de M2 | Resultado propuesto |
|---|---|
| `set_level(n)` | Nivel de 1 a 65.535. Obligatorio para aceptar. |
| `set_cost(n)` | Zen a cobrar. Por defecto, cero. |
| `restore_base_stats()` | Restaurar las bases de la clase. Al omitirlo se conservan los atributos. |
| `set_points(n)` o `add_points(n)` | Reemplazar el saldo de puntos libres o sumar. Omitir ambos conserva el saldo. |
| `move_to_town()` | Traslado al pueblo dentro del juego. Al omitirlo se conserva la celda. |

Costo y puntos usan enteros de 0 a 4.294.967.295 en la interfaz. Los límites efectivos dependen del mundo y del perfil. El servidor debe comprobar versión, sesión, precio, saldo, topes, equipo y desbordamiento de sumas antes de confirmar todo junto. M2 no accede a la base ni envía mensajes. El consumo de ítems y el ajuste individual de atributos requieren contratos posteriores.

### Premio para un ganador confirmado

`MUna.on_win(function(winner, rewards, items) ... end)` registra una función. `winner:give(item, settings?)` solicita una pieza del catálogo de la generación y `winner:give_random(group, settings?)` solicita una pieza de un grupo de premios validado para el evento. `items` y `rewards` exponen las claves que presta el anfitrión. La referencia de un ítem solo permite leer su `key`. La llamada Rust queda asociada al ganador confirmado por el anfitrión. `winner` solo ofrece estos dos métodos y cada evaluación admite cero o un pedido.

`settings` es una tabla opcional que se copia al solicitar el premio. `level` es el nivel final de mejora y `excellent_count` es la cantidad exacta de opciones Excellent distintas. Aceptan enteros de 0 a 255 en la interfaz. Al omitir un campo se conserva el valor configurado. El servidor valida los límites y capacidades de cada entrada elegible, resuelve el sorteo y confirma una entrega única. El grupo de prueba `ancient` ilustra la firma del listener. Su disponibilidad y compatibilidad en un cliente real requieren comprobación en el servidor.

### Propuesta para una apertura

`MUna.on_box_open(function(box, loot, items, context) ... end)` registra una función. `box` es una referencia opaca al ámbito de una apertura y todavía carece de propiedades públicas. `context.is_vip` y `context.events.<clave>.active` son booleanos de solo lectura. El anfitrión presta las claves de eventos autorizadas para la apertura. Cada referencia de `items` solo permite leer su `key`. Un evento inactivo tiene valor `false` y consultar una clave ausente da error.

| Método | Propuesta |
|---|---|
| `loot:use_table(loot.tables.festival)` | Selecciona una variante de esa caja. Se admite una selección, antes de cualquier ajuste. Al omitirla se usa la base TOML. |
| `loot:multiply_item_chance(factor)` | Multiplica la tasa de obtención de una pieza en modo `grouped`. El factor acumulado debe ser finito y no negativo. |
| `loot:set_chance_percent(item, value)` | Reemplaza el porcentaje de un ítem presente en la tabla seleccionada si usa porcentajes. Acepta un número finito de 0 a 100. |
| `loot:set_weight(item, value)` | Reemplaza el peso de un ítem presente en una tabla agrupada por pesos. Acepta un número finito mayor que cero. |

En modo `absolute`, cada porcentaje se aplica a toda la apertura. En modo `grouped`, reparte la probabilidad dentro del grupo de piezas. El servidor resuelve el modo explícito de la caja, luego el predeterminado del mundo y finalmente `grouped`. Conserva las tablas TOML, valida el reparto final y el Zen, ejecuta el sorteo y confirma en conjunto el consumo y el resultado.

Los dos perfiles de propuestas se ofrecen en la biblioteca a partir de esta revisión. Comparten la VM nueva, las referencias de una sola llamada y la exigencia de terminar sin devolver valores. Una excepción, una llamada inválida o un exceso de presupuesto descartan la propuesta completa. El [contrato se prueba con datos sintéticos](tests/events.rs). La integración con `mu-server` sigue pendiente.

Antes de publicar una revisión, compilá los módulos candidatos con el plazo absoluto de preparación. Para cada regla de premios, ejecutá `on_win` con las claves reales de ítems y grupos validados para ese evento. Para cada regla de cajas, ejecutá `on_box_open` con las claves reales de ítems, tablas y eventos autorizados. Probá estados representativos de actividad y VIP, incluidas las combinaciones que cambian el resultado.

Validá los pedidos y repartos que recibas y descartá esas propuestas de prueba sin efectuar sorteos, entregas ni consumos. Las pruebas previas a la publicación comparten el plazo absoluto de la candidata. Si falla la carga, una llamada o la validación del servidor, conservá la revisión activa.

## Una regla de bienvenida

Este [ejemplo ejecutable](examples/welcome.luau) pide un anillo de cada variante para la clase Dark Lord. Las pruebas le prestan un catálogo mínimo. El ejemplo presupone que la generación ofrece ambas variantes y esa clase.

```luau
MUna.on_starter(function(kit, items, classes)
    if kit.class == classes.dark_lord then
        kit:add(items.ring_of_warrior_40)
        kit:add(items.ring_of_warrior_80)
    end
end)
```

Un módulo de kits registra exactamente una función al cargarse. Puede omitir argumentos finales. El módulo y la función terminan sin devolver valores, incluso un `return nil` se rechaza. Una regla que no llama a `add` aporta cero pedidos.

## Presentación del chat

[chat.luau](examples/chat.luau) registra `MUna.on_chat(Chat.Channel.Whisper, callback)` en el perfil de presentación H2. Cada canal habilitado permite una regla. El anfitrión construye `ChatProfile` con los canales y colores compatibles de la generación y el mundo. Cada canal habilitado incluye `Default`. El registro y el editor ven la unión de esas paletas mediante `Chat.Color`. `message:set_color(color)` comprueba que el color esté disponible en el canal de la llamada.

| Miembro | Contrato de la llamada |
|---|---|
| `message.sender` | Vista de solo lectura con `name` (texto), `world` (identificador del mundo como entero de 0 a 65.535) y `gm_active` (booleano). El anfitrión presta el estado efectivo de GM tras comprobar el permiso del mundo y el modo activo. |
| `message:set_color(color)` | Acepta un objeto `Chat.Color`. La última selección prevalece. Omitir la llamada o elegir `Default` conserva el color nativo. |
| `message:show_world()` | Solicita mostrar el mundo del remitente. |
| `message:show_gm_badge()` | Solicita la marca oficial. La llamada falla si `sender.gm_active` es falso. |

Los métodos devuelven cero valores. Las dos solicitudes de marca admiten repeticiones. La función termina sin devolver valores y las vistas vencen después de la llamada. El módulo recibe la identidad del remitente. El texto, los destinatarios y la entrega quedan en el anfitrión.

`Module::prepare_chat` devuelve una candidata `PreparedChat` después de cargar las reglas y probar cada canal registrado con el nombre y mundo de prueba suministrados, con el GM activo e inactivo. Todas las pruebas comparten el plazo absoluto. El anfitrión puede probar más remitentes con `PreparedChat::present` antes de publicar. Un error deja disponible la revisión anterior.

`PreparedChat::present` devuelve `Ok(ChatPresentation)` con la propuesta visual o la presentación nativa si el canal habilitado carece de regla. `color: None` conserva el color del canal y las dos marcas desactivadas conservan el encabezado original. Ante `Err(ListenerError)` el anfitrión descarta la propuesta y conserva la presentación nativa del mensaje autorizado. El anfitrión revalida la autoridad de GM antes de aplicar la marca y conserva el estilo nativo si el cliente receptor carece del color elegido. H1 y H3 cubren la configuración, el envío y la verificación en cliente.

## Contrato de kits

`Module::prepare_kit` recibe un `Catalog` con nombres de clase y definiciones que implementan `ItemDefinition`. La durabilidad base usa un byte. La consulta de fuerza delega el cálculo al anfitrión y recibe el nivel como entero de 0 a 255. El resultado es una lista privada de `StarterGrant` con la línea de cada llamada a `kit:add`. Ante un error se descarta entera. El anfitrión indica cuántas copias quedan para la clase y descuenta las que acepte antes de evaluar el módulo siguiente.

### Contrato que debe ofrecer el adaptador

| Miembro | Significado |
|---|---|
| `kit.class` | La misma referencia que la entrada de esa clase en `classes`. Se compara por igualdad. |
| `classes.dark_lord.key` | Clave de clase estable en esta generación. |
| `items.kris.key`, `items.kris.durability` | Clave y durabilidad base de una definición del catálogo. |
| `items.kris:required_strength(3)` | Fuerza necesaria para esa mejora sin opciones, calculada por el servidor. |
| `kit:add(item, settings?)` | Propone ejemplares de una definición prestada. El adaptador registra una copia de los ajustes por llamada. |

Los ajustes opcionales son `level` (0), `durability` (máximo válido), `count` (1), `slot` (primer lugar libre) y `options` (ninguna). Una casilla explícita requiere una sola copia. La ruta tipada exige enteros de 0 a 255 en estos campos y grados, con cantidad mínima 1. El adaptador valida opciones y límites efectivos de la generación. Mantiene las propuestas en privado hasta que todas las clases pasen la validación.

## Uso desde Rust

Para integrar los kits en `mu-server`, delimitá la cantidad de archivos y bytes antes de leerlos. Fijá un plazo absoluto de tipo `Instant` para toda la revisión. Compilá cada módulo una vez y reutilizalo para preparar la propuesta de cada clase.

```rust
let module = muna::Module::compile(name, source, deadline)?;
let grants = module.prepare_kit(catalog, class, remaining, memory_bytes, deadline)?;
```

Pasá el catálogo de la generación, el cupo restante de la clase y el presupuesto de memoria de la VM. El adaptador valida los `StarterGrant` con las reglas del servidor y descuenta las copias aceptadas antes de evaluar el siguiente módulo. Publicá la revisión cuando pasen todas las clases. Ante un error, descartá la candidata completa. El error incluye archivo, fase y línea cuando Luau la informa. [Ejemplo con un catálogo mínimo](tests/catalog.rs)

Generá la ayuda del editor con `muna::declarations(classes, items)` a partir de las claves de la generación validada. La función ordena y deduplica los nombres. Luau no admite propiedades con NUL.

### API de bajo nivel

La API 1 ofrece `Module::run(memory_bytes, deadline, bind)` a los adaptadores que construyen sus propias vistas. `bind` recibe la VM y un ámbito de `muna::mlua` para prestar definiciones y métodos, y devuelve `StarterArgs`. MUna sella las tres tablas superiores. El adaptador protege sus miembros, valida las referencias y limita los pedidos antes de reservar memoria. [Pruebas con vistas prestadas](tests/starter.rs)

## Aislamiento y límites

Cada ejecución crea una VM nueva con el listener elegido para su perfil, `assert`, `error` e `ipairs`. La carga y la llamada comparten el límite de memoria de esa VM y el plazo de la revisión. El compilador, los archivos y las reservas del anfitrión quedan fuera del límite de la VM. La interrupción es cooperativa. Una operación nativa puede terminar tarde y en ese caso se rechaza la propuesta.

Las reglas son de operadores de confianza. El aislamiento limita errores accidentales. Ejecutar código hostil requeriría otras medidas, incluido aislamiento de proceso.

## Verificación

Se necesita Rust 1.97.1 mediante rustup y un compilador C++ para construir Luau.

```sh
cargo fmt --check
cargo clippy --all-targets --locked -- -D warnings
cargo test --locked
RUSTDOCFLAGS="-D warnings" cargo doc --no-deps --locked
cargo tree --locked
```

[Guía de colaboración](AGENTS.md) · [Skills para Codex y Claude Code](docs/README.md#trabajar-con-agentes) · [Vocabulario](GLOSSARY.md) · [Decisión de arquitectura](docs/adr/0001-rust-host.md)
