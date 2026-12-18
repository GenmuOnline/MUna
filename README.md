# MUna

Biblioteca privada en Rust para preparar equipos iniciales mediante Luau. El contrato de scripts tiene versión 1. El paquete usa `mlua 0.12.3` y todavía requiere un adaptador para integrarse con `mu-server`.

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

Un módulo registra exactamente una función al cargarse. Puede omitir argumentos finales. El módulo y la función terminan sin devolver valores, incluso un `return nil` se rechaza. Una regla que no llama a `add` aporta cero pedidos.

## Contrato que debe ofrecer el adaptador

| Miembro | Significado |
|---|---|
| `kit.class` | La misma referencia que la entrada de esa clase en `classes`. Se compara por igualdad. |
| `classes.dark_lord.key` | Clave de clase estable en esta generación. |
| `items.kris.key`, `items.kris.durability` | Clave y durabilidad base de una definición del catálogo. |
| `items.kris:required_strength(3)` | Fuerza necesaria para esa mejora sin opciones, calculada por el servidor. |
| `kit:add(item, settings?)` | Propone ejemplares de una definición prestada. El adaptador registra una copia de los ajustes por llamada. |

Los ajustes opcionales son `level` (0), `durability` (máximo válido), `count` (1), `slot` (primer lugar libre) y `options` (ninguna). Una casilla explícita requiere una sola copia. El adaptador valida tipos, enteros, cantidades, claves de opciones y límites de la generación. Mantiene las propuestas en privado hasta que todas las clases pasen la validación.

## Uso desde Rust

1. Delimitá la cantidad de archivos y bytes de texto antes de leerlos. Usá un plazo absoluto de tipo `Instant` para toda la revisión.
2. Llamá una vez a `Module::compile(name, source, deadline)` por texto. El motor conserva el bytecode en privado.
3. Llamá a `module.run(memory_bytes, deadline, bind)` por cada clase. La función `bind` recibe la VM y un ámbito de `muna::mlua` donde puede prestar definiciones y métodos. Devuelve `StarterArgs`. El motor sella las tres tablas superiores. El adaptador protege los miembros internos, valida la identidad de cada referencia y limita los pedidos antes de reservar memoria.
4. Descartá la revisión completa ante un error de cualquier clase. El error incluye archivo, fase y línea cuando Luau la informa. El servidor es el único responsable de publicar una revisión y de crear los ejemplares.
5. Generá el archivo de ayuda para el editor con `muna::declarations(classes, items)`, usando las claves de la generación validada. La función ordena y deduplica los nombres. Luau no admite propiedades con NUL.

[Las pruebas del contrato](tests/starter.rs) muestran un anfitrión mínimo con referencias prestadas. Solo implementa las operaciones que usan esos ejemplos. No hace falta una base de datos ni una copia del servidor para ejecutarlas.

## Aislamiento y límites

Cada ejecución crea una VM nueva con `MUna.on_starter`, `assert`, `error` e `ipairs`. La carga y la llamada comparten el límite de memoria de esa VM y el plazo de la revisión. El compilador, los archivos y las reservas del anfitrión quedan fuera del límite de la VM. La interrupción es cooperativa. Una operación nativa puede terminar tarde y en ese caso se rechaza la propuesta.

Las reglas son de operadores de confianza. El aislamiento limita errores accidentales. Ejecutar código hostil requeriría otras medidas, incluido aislamiento de proceso. La API de esta versión se limita a kits iniciales.

## Verificación

Se necesita Rust 1.97.1 mediante rustup y un compilador C++ para construir Luau.

```sh
cargo fmt --check
cargo clippy --all-targets --locked -- -D warnings
cargo test --locked
RUSTDOCFLAGS="-D warnings" cargo doc --no-deps --locked
cargo tree --locked
```

[Guía de colaboración](AGENTS.md) · [Vocabulario](GLOSSARY.md) · [Decisión de arquitectura](docs/adr/0001-rust-host.md)
