# Vocabulario de MUna

Una persona que administra un mundo prepara el equipo inicial de los personajes. Estos términos distinguen lo que configura de lo que ya existe en el juego.

## Dónde se aplica una regla

**Generación** reúne el catálogo, las clases, las reglas de cálculo y los módulos disponibles para una familia de contenido.

**Perfil de protocolo** define cómo se representa el contenido ante un cliente. Una generación debe contar con un perfil compatible.

**Mundo** es el servidor que elige una generación y activa sus propios módulos. Dos mundos pueden compartir generación y dar equipos distintos.

**Módulo** es una unidad de reglas que el administrador puede incluir o retirar de un mundo por nombre.

**Revisión** identifica una configuración concreta de un mundo. Una revisión que se está probando es candidata. La que rige las altas es la activa.

## Qué recibe un personaje

**Clase** es un tipo de personaje de la generación, como Dark Lord o Fairy Elf. Un personaje individual pertenece a una clase.

**Definición** describe un tipo de ítem del catálogo. Dos personajes pueden recibir objetos de la misma definición.

**Ejemplar** es un objeto individual con identidad y propiedades propias. Cambiarlo de casilla conserva su identidad.

**Entrega** indica qué definición, cantidad y propiedades se piden para una clase. Se concreta al crear el personaje.

**Equipo inicial** o **kit** es el conjunto de objetos equipados y de mochila que le corresponde a una clase en la revisión activa. Una mochila vacía también es un resultado válido.

**Casilla** es una ubicación. El ejemplar que hoy la ocupa puede ser distinto del que la ocupaba ayer.

## Qué recibe un listener

**Listener** es la función que el módulo registra para una clase de evento. El servidor decide qué perfil puede invocarla.

**Personaje** agrupa los datos persistentes que el servidor presta para evaluar una regla. **Jugador** agrega la presencia actual en un mundo. La vista vence al terminar la llamada.

**Alias** es un nombre alternativo para un comando. Todos sus nombres comparten las comprobaciones del nombre original.

**Destino** es el mapa y la celda que el servidor resolvió para un viaje propio o un traslado administrativo.

**Propuesta** reúne los cambios solicitados por una llamada válida. El servidor confirma el resultado una vez que lo valida. El listener puede rechazar la solicitud sin alterar al jugador.

**Cotización** es el importe en Zen que devuelve una regla para una operación. El servidor decide si puede realizarla y confirma el movimiento y el cobro juntos.

**Pérdida al morir** es el Zen que pierde un personaje cuando lo mata un monstruo. El servidor calcula los importes por defecto. La regla puede elegir cuánto descontar de la mochila y de cada baúl disponible, desde cero hasta su saldo. El servidor confirma todos los descuentos juntos.

**Aportante** es quien hizo daño a un monstruo muerto. **Rematador** es quien el servidor toma como autor de la muerte. **Destinatario** es quien recibe una parte de experiencia, según el modo de reparto. Dentro de una llamada se lo identifica con un número que solo vale en ella.

**Experiencia base** es la que propone la regla para un destinatario antes de los topes, las tasas y los bonos del servidor. En grupo, el **total común** es la experiencia del grupo antes del reparto.

**Puntos por nivel** son los puntos de atributo libres que gana un personaje al alcanzar un nivel. El servidor tiene su tabla y la regla puede reemplazar el número dentro del máximo que él fija.

**Paleta** reúne los colores de presentación que la generación y el mundo habilitan para cada canal de chat. `Default` conserva el estilo nativo del canal.

**Grupo de premios** reúne las entradas y pesos que el servidor valida para un evento. La regla de premios puede solicitar una pieza de ese grupo para el ganador confirmado.

**Variante de tabla** es una alternativa completa a la tabla base de una caja. La regla de apertura puede seleccionarla antes de proponer ajustes.
