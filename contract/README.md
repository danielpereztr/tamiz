# Contrato de integración P0 · v1

Los JSON son ejemplos normativos para pruebas de serialización y motor local. No hay HTTP. Los tipos Rust de `vs-contract` serán la única definición ejecutable compartida. En caso de divergencia detener el cambio incompatible y acordar una nueva versión con ambos equipos.

## Datos y semántica

Registrar `scores.csv` como dataset inmutable `scores` en la sesión. UTF-8, coma, encabezados únicos no vacíos, punto decimal, campo vacío ausente, columnas numéricas finitas f64 o categorías de texto. Admitir comillas CSV. Una línea vacía fuera de comillas representa un campo ausente en tablas de una columna. En tablas de varias columnas se rechaza por anchura irregular. El salto de línea final no añade un registro. Rechazar magnitudes no nulas que se redondeen a cero al leerlas como f64. Rechazar filas irregulares, infinitos y NaN. El id de fila interno es la posición original desde 1, independiente de la columna id. No incluir rutas en el grafo.

- `request.json` pide evaluar los ancestros de target y el propio target. IDs de nodo y dataset son cadenas opacas no vacías. revision es u64 creciente por edición, incluido deshacer. Validar versión, referencias, unicidad, ausencia de ciclos y compatibilidad de tipos antes de ejecutar. Orden del array irrelevante. Cada nodo salvo source tiene una entrada de tabla. Varias salidas pueden consumirla. mean es terminal.
- derive añade una columna nueva sin sobrescribir. mul multiplica columna por constante, propaga ausentes. filter conserva en orden solo predicados ge verdaderos, cuenta por separado falsos y ausentes. mean omite ausentes, devuelve suma compensada, n válido, ausentes en su entrada y suma/n sin redondear. Desbordamiento produce error. Tablas vacías válidas hasta la reducción.
- `result.json` muestra el terminal correcto con pasos en orden de dependencia. `error.json` corresponde a cambiar el umbral a 10 y revision a 2. Comparar estructuras ignorando orden de claves y equivalencia léxica de números. Recuentos enteros exactos. Tolerancia numérica en el plan de pruebas.
- Otros códigos mínimos VERSION_UNSUPPORTED, INVALID_GRAPH, CYCLE, UNKNOWN_COLUMN, DUPLICATE_COLUMN, TYPE_MISMATCH, INVALID_CSV, SOURCE_UNAVAILABLE, NUMERIC_OVERFLOW, RESOURCE_LIMIT. node y field admiten null para fallos globales. details solo contiene metadatos diagnósticos. La UI traduce códigos y ofrece una acción. Tratar códigos desconocidos con mensaje genérico y conservar el código visible.

## Interfaz Rust que debe publicar Sol en el primer cambio

Definir trait Engine con submit(job_id, command), cancel(job_id) y try_recv() no bloqueantes, errores inmediatos de cola llena o desconexión. IDs u64 únicos por sesión. Comandos y eventos de propiedad transferible entre hilos. Cada evento lleva job_id. Definir los nombres exactos en Rust y añadir un ejemplo compilable.

| Comando | Respuesta terminal correcta |
|---|---|
| Import con PathBuf elegido por usuario | Imported con dataset asignado, nombres, tipos, recuentos de filas y ausentes por columna |
| Evaluate con el cuerpo de request.json | Completed con el cuerpo de result.json |
| Preview con grafo, revisión, objetivo de tabla, offset desde 0 y limit de 1 a 200 | Page con revisión, nodo, total, columnas, filas con id original y celdas opcionales en orden |

Para cualquier trabajo aceptado emitir exactamente un terminal correcto, Failed o Cancelled. Failed de Evaluate contiene el cuerpo de error.json. Para Import sin grafo omitir revisión y objetivo. Eventos Progress opcionales con fracción conocida o indeterminada. Cancelación cooperativa e idempotente. Si se cruza con la finalización aceptar un único terminal. La UI descarta eventos de trabajos sustituidos y revisiones antiguas incluso si el motor terminó correctamente. El motor despierta la UI por callback de notificación sin depender de egui.

Prueba de Preview en f con offset 0 y limit 2 devuelve total 3, columnas id/aciertos/puntos, filas originales 2 y 4 con valores [2,2,4] y [4,3,6]. Solicitar página fuera del rango devuelve filas vacías. P1 amplía el contrato para inspeccionar descartes, persistencia y nuevas operaciones antes de exponerlas en pantalla.

## Selección de Excel

`Command::ImportRange` recibe la ruta de origen y los bytes CSV de la selección, con nombres únicos. El motor lee estos bytes directamente con las mismas reglas de tipos, ausentes y límites que aplica a un CSV. La ruta identifica la fuente. El motor no vuelve a abrir el libro.

## Proyectos locales · .tamiz v1

El campo `version` identifica el formato del proyecto y `tamiz` registra la versión del programa que lo guardó. El lector admite la ausencia de `tamiz` en los proyectos anteriores y rechaza formatos desconocidos antes de sustituir el análisis abierto. Los archivos antiguos .vstats se pueden abrir y guardar como .tamiz.

`Derive.keep` enumera las columnas que acompañan al resultado. Una lista vacía emite únicamente el cálculo. La ausencia del campo conserva las columnas de entrada. `Join` añade una columna de otra rama por una clave numérica única y una unidad opcional. Se conservan las coincidencias en el orden de la tabla de destino. Las claves duplicadas causan un error.

La primera línea UTF-8 contiene el JSON de [Proyecto](../crates/vs-ui/src/proyecto.rs). El resto contiene la tabla fuente como CSV. [Ejemplo completo](../ejemplos/medias.tamiz). Los identificadores de sesión y las rutas locales se quedan fuera del archivo. Cada apertura crea otra fuente y recalcula los resultados. El historial y los cambios de texto sin aplicar no se guardan.

La interfaz envía al motor `Command::Save` con el identificador de la tabla, la ruta elegida y la cabecera. El motor escribe la tabla importada en memoria dentro de un archivo temporal en el mismo directorio, sincroniza y sustituye el destino. Solo `EventKind::Saved` confirma la escritura. Un cambio posterior al inicio del guardado sigue marcado como pendiente.

Límites de esta versión: 512 pasos, 2 MiB de cabecera y 256 MiB por archivo completo. Al abrir se comprueban la versión, las dimensiones, los nombres de columnas y las conexiones del grafo. Estas comprobaciones no detectan todas las alteraciones de valores. El documento contiene datos sin cifrar. La validación estadística corresponde al motor.

## Preparación de tablas y análisis de pares

`Operation::Shape` recibe una tabla y una lista ordenada de columnas distintas. `select` conserva la lista en ese orden. `sort` ordena ascendentemente por esas claves con ausentes al final y conserva el orden de los empates. `complete` exige datos en todas las columnas marcadas. `distinct` conserva la primera fila de cada combinación de claves. Estas operaciones mantienen los identificadores de fila.

`long` conserva las columnas sin marcar y añade `variable` (posición desde 1 en la lista) y `valor`. Recorre las filas en orden y dentro de cada una las medidas en orden, incluidos los ausentes. La salida tiene identificadores nuevos desde 1. Para conservar la procedencia deja sin marcar una columna de identificación. `Shape::output` define las cabeceras compartidas por la interfaz y el motor.

`Operation::Pair` usa las filas con X e Y observadas. `correlation=false` calcula la covarianza muestral con denominador n − 1. Con `true` calcula Pearson. `Step::Pair` incluye n, filas omitidas y resultado. Se requieren dos pares completos y, para Pearson, variación en ambas columnas. Los puertos asignan columnas a parámetros dentro de una misma entrada de tabla.

## Resumen de regresión lineal

`ModelReport.fit` se calcula sobre las filas de entrenamiento. Se omite para otros modelos y cuando no quedan grados de libertad residuales. `r_squared` en la raíz sigue midiendo validación. Cada quinta fila completa se reserva para validar.

`LinearFit.terms` empieza por la constante y conserva después el orden de `coefficients`. Contiene errores típicos clásicos, pruebas t bilaterales e intervalos del 95 %. La prueba F compara el ajuste con el modelo de solo constante. En ajustes sin variación residual apreciable se omiten las pruebas t y F. Una respuesta constante tampoco tiene R² definido.

Para reproducir el ejemplo en R ejecuta desde la raíz del proyecto

```r
d <- read.csv("ejemplos/prediccion.csv")
m <- lm(curva ~ horas + practicas, data = d[seq_len(nrow(d)) %% 5 != 0, ])
summary(m)
confint(m)
```

## Construir tabla y exportar nodos

`Shape::Assemble` proyecta las columnas en orden de conexión. Admite una lista vacía durante la edición. Las columnas actuales tienen prioridad. También acepta columnas de la fuente si la rama conserva la identidad de fila. Se proyectan sobre los mismos índices, incluso tras filtros y ordenaciones. `Long` rompe esta correspondencia y desactiva la recuperación desde la fuente.

`Command::Export { request, path }` evalúa el nodo indicado en el trabajador y escribe su salida CSV sin paginar. Se confirma con `EventKind::Saved` tras persistir el temporal. Un nodo vacío no es exportable. Exportar no modifica el estado de guardado del proyecto.


## Columnas de texto

El motor conserva las etiquetas de texto en un diccionario por columna. Una columna mixta se importa como categoría. Los campos vacíos siguen siendo ausentes. En la vista previa, consultar `Page::label` para columnas presentes en `Page::categories`. Los índices internos carecen de significado cuantitativo y no se pueden usar en operaciones aritméticas ni regresiones. `TextEquals` selecciona etiquetas por coincidencia exacta. La exportación y el proyecto incluyen los textos originales.

### Una predictora de otra rama

En `Expression::Fit`, el campo opcional `link` sustituye la primera X. `inputs[0]` es su nombre único en la tabla de salida. Las demás X y la Y siguen en la rama principal. `branch` contiene la petición que produce la tabla de origen, sin enlaces anidados. `column` identifica la X en esa tabla y `key` identifica una clave numérica común, por ejemplo `TIME_PERIOD`. El par opcional `unit` contiene el nombre de la columna categórica y el valor que se debe filtrar en ambas ramas antes de emparejar.

Solo pasan las claves presentes en ambas tablas, en el orden de Y. Una clave repetida en cualquier rama detiene el ajuste con `AMBIGUOUS_KEY`. Si no hay coincidencias se devuelve `NO_PAIRS`. La exportación conserva las columnas de Y y añade X y la predicción.

### Conexiones y filtros compuestos

Una regresión sin X o sin Y es un borrador local. El proyecto conserva sus puertos y su posición. El motor solo recibe la petición cuando se completan ambas entradas.

En un filtro, `Expression::All { conditions }` combina predicados simples con Y. Una fila se descarta una sola vez. Si una condición es falsa se registra como descarte por condición. Si ninguna es falsa y falta algún dato necesario, se registra como descarte por ausencia.

`Operation::Rename { input, names }` cambia encabezados en la rama que consume la tabla. El mapa relaciona cada nombre de origen con su nombre local. Los datos se comparten y los nombres de salida deben ser únicos. En el proyecto, `alias` guarda ese mapa en el nodo receptor y `y` guarda las condiciones adicionales.

### Modelos de predicción

En `Expression::Fit`, `multinomial` acepta una Y numérica discreta o categórica con 3 a 16 clases representadas en entrenamiento. La salida contiene la clase más probable. `ModelReport.multiclass` incluye etiquetas, recuentos por clase real y predicha, exactitud y pérdida logarítmica de validación. Se optimiza la entropía cruzada con gradiente acelerado hasta 500 iteraciones o gradiente máximo inferior a 1e-7. No se estiman errores típicos multinomiales.

`ridge` minimiza la suma de cuadrados residual más λ por la suma de cuadrados de los coeficientes estandarizados, sin penalizar la constante. `neighbors` predice la media de los k vecinos de menor distancia euclídea y desempata por orden de entrenamiento. Ambos estandarizan X con la media y desviación de entrenamiento. La red de una o dos capas conserva las representaciones `neural` y `deep` de los archivos existentes.

### Contrastes

`Operation::Test { input, test }` es un nodo terminal. [Hypothesis](../crates/vs-contract/src/hypothesis.rs) guarda el método, X, Y, la referencia nula, α y la alternativa. En una muestra se ignora Y. Para grupos independientes Y es el factor y para pares es la segunda medición. La cola `both` indica el contraste global en ANOVA, Kruskal–Wallis, independencia y McNemar.

`Step::Test` devuelve el estadístico, p sin redondear, tamaño efectivo, ausentes y, según el método, grados de libertad, estimación, intervalo bilateral, resúmenes por grupo o recuentos cruzados. En Wilcoxon, `zeros` cuenta las diferencias nulas excluidas además de los ausentes. Los valores del [patrón de R](hypotheses.tsv) se regeneran con [hypotheses.R](hypotheses.R). Véase la [guía](../docs/contrastes.md) para supuestos y aproximaciones.
