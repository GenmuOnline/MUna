# 0001 · MUna en Rust con un adaptador en mu-server

El 18 de diciembre de 2026 el responsable del proyecto eligió este límite para el diseño. Se aprobó un repositorio privado sin licencia pública y un primer contrato de equipos iniciales.

## Contexto

Un administrador quiere programar reglas de MU con objetos reconocibles y recargarlas sin desconectar jugadores. El catálogo, los cálculos y las operaciones persistentes ya pertenecen al servidor en Rust. Una copia independiente de esos cálculos podría producir un equipo que el servidor rechace.

## Decisión

Diseñar GenmuOnline/MUna como biblioteca independiente en Rust para el contrato y la ejecución de reglas. El adaptador de mu-server presta las vistas del juego durante una llamada. El servidor reconstruye y valida los equipos, decide cuándo activar una revisión y conserva la única escritura de inventario. El motor ejecuta Luau mediante `mlua 0.12.3`.

## Alternativas consideradas

| Opción | Ventaja | Coste |
|---|---|---|
| Motor interno en mu-server | Un solo cambio puede probar ambos lados | La evolución y las publicaciones del motor quedan ligadas a las del servidor |
| Puente escrito en C++ al estilo de Eluna | Hay precedentes documentados para registrar objetos y eventos | Hay que definir además una interfaz nativa con Rust para tipos, errores y vigencia de referencias |
| Biblioteca independiente en Rust | El adaptador puede prestar tipos del servidor sin una segunda implementación del juego | Exige versionar el contrato y probar las revisiones compatibles de ambos repositorios |

## Consecuencias

La dependencia va del adaptador al motor. El servidor fija una revisión de MUna como dependencia requerida de `mu-world`. Cada mundo activa los módulos de sus sistemas. El adaptador se verifica con y sin módulos activos. Una versión de la API de scripts no identifica por sí sola una revisión del código ni una generación del juego. La implementación de Luau requiere una herramienta de compilación de C++ aunque la interfaz se escriba en Rust.

Revisar la decisión si aparece un segundo anfitrión que necesita compartir otra interfaz nativa, o si la coordinación de versiones impide desplegar cambios compatibles.
