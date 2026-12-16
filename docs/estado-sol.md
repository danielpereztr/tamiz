# Estado de Sol · 12 de diciembre de 2026

CONTRATO P0 LISTO

Contrato v1. Compilan el workspace y el ejemplo. Los tres JSON pasan la ida y vuelta.

- `vs_ui::run(create_engine) -> Result<(), String>` recibe una fábrica `FnOnce(Arc<dyn Fn() + Send + Sync>) -> Box<dyn Engine> + 'static`. Invocarla con un callback que solicite repintado. La implementación actual de run es un stub que corresponde sustituir a Opus.
- Tipos de comandos, eventos y trait en `crates/vs-contract/src/lib.rs`. Elige IDs únicos por sesión. Para Preview fija request.target al paso que quieres mostrar.
- `cargo test --workspace --locked` y `cargo check -p vs-contract --example submit --locked`.
- El frontend puede comenzar. El trabajo siguiente de Sol es ejecutar los comandos con el motor real y preparar la demostración reproducible.

## Backend disponible

`vs_engine::LocalEngine::new(wake)` crea un trabajador. `vs-desktop` lo inyecta en la fábrica de la UI. La cola admite ocho trabajos pendientes hasta el consumo del terminal. La cancelación se comprueba por bloques y puede cruzarse con un terminal ya emitido. Para priorizar una revisión reciente, cancelar explícitamente los trabajos sustituidos y descartar sus eventos por ID. Los datasets duran toda la sesión y una segunda importación con el mismo nombre devuelve un ID nuevo.

- Arranque gráfico con `cargo run -p vs-desktop --release --locked` tras sustituir el stub.
- Demostración por consola con `cargo run -p vs-desktop --release --locked -- --demo`. Ejecuta el motor real y muestra media 6, suma 18, n = 3 y la página solicitada.
- Formato, Clippy, tests, compilación release y R verificados en Linux. CI preparada para Linux, Windows y macOS. El workflow queda pendiente de ejecución en el repositorio remoto.
- P0 usa un trabajador FIFO y recalcula la cadena del objetivo en cada petición. Mantiene fuentes residentes, con un límite de 20 millones de celdas importadas y 256 MiB por archivo. Quedan pendientes reutilización de resultados entre trabajos y mediciones de cancelación, renderizado y respuesta visual con la interfaz integrada.

## Medición del motor

Linux 7.0.0-48, Ryzen 5 3600X, 15 GiB de RAM visible, Rust 1.98.0. CSV sintético de ocho columnas, semilla 42, tres calentamientos y 30 mediciones en release. Cada evaluación usa un motor nuevo con los datos ya importados. Los archivos estaban en la caché del sistema operativo. Los resultados incluyen la entrega del terminal al cliente.

| Filas | Bytes | Importación mediana / p95 | Evaluación mediana / p95 |
|---:|---:|---:|---:|
| 10.000 | 311.232 | 2,47 / 4,89 ms | 0,16 / 0,33 ms |
| 100.000 | 3.211.727 | 24,29 / 44,07 ms | 1,12 / 2,05 ms |
| 1.000.000 | 33.110.332 | 244,76 / 272,46 ms | 13,41 / 14,72 ms |

RSS máximo del proceso de prueba 161.860 KiB. Repetir con `cargo build -p vs-engine --release --locked --example benchmark` y `/usr/bin/time -v target/release/examples/benchmark`. Falta contrastar los resultados con el hardware mínimo de la universidad y con importación desde almacenamiento frío.

## Entrega A · contrato publicado

`vs_contract::OPERATIONS` lista los identificadores, entradas de tabla, parámetros, salidas y claves de ayuda. Los nombres traducidos corresponden a vs-ui. Mediana se solicita con `Operation::Summary { input, column, statistic: Statistic::Median }`. JSON del nodo: `{"id":"md","op":"summary","input":"f","column":"puntos","statistic":{"method":"median"}}`. Su `Step::Summary` lleva n, missing, output y explanation. En Mediana, `Explanation::Type7` devuelve un punto con posiciones desde 1, valores centrales y peso del valor superior. Quartiles devuelve tres puntos en orden Q1, Q2, Q3, e Iqr devuelve Q1 y Q3. Leer catalog.rs para los nombres exactos. El comando de verificación del contrato es `cargo test -p vs-contract --locked`. La revisión sigue en Completed.revision. Los ejemplos v1 existentes conservan su formato.

### Motor de la entrega A disponible

El catálogo contiene las doce reducciones nuevas y los cuatro pasos existentes. `Expression::Arithmetic` acepta dos operandos numéricos, columnas o constantes. `Compare` compara dos operandos, `Between` incluye ambos límites, `IsPresent` e `IsMissing` comprueban ausentes. Un intervalo invertido no selecciona filas válidas. Las comparaciones ordinarias conservan el recuento separado de filas excluidas por ausencia. Los operadores antiguos Mul y Ge siguen serializando igual. Los diagnósticos nuevos son INVALID_PARAMETER, DIVISION_BY_ZERO e INSUFFICIENT_VALUES. DIVISION_BY_ZERO y NUMERIC_OVERFLOW de transformación incluyen details.row con el identificador original.

El resultado de reducción viene en Completed.steps. Los cuantiles usan type 7 de R y selección sobre una copia de valores válidos. El motor comprueba cancelación durante la lectura y entre selecciones. Una selección individual es síncrona. Las explicaciones de cuantiles contienen hasta tres puntos y no incluyen muestras de filas ni listas completas. Las reducciones de varianza usan Welford y distinguen denominador muestral y poblacional.

Referencia de R para aciertos.csv sin filtrar: 10 válidos, 2 ausentes, suma 35, mediana 3,5, cuartiles 2,25 y 4,75, percentil 90 de 5,1, IQR 2,5, varianza muestral 2,5 y poblacional 2,25. Las pruebas de integración comparan el motor con estos valores y comprueban operandos de columna, intervalo inclusivo, ausencia y división por cero.

Medición local en release con un millón de filas y 30 repeticiones: p95 de importación 651 ms, p95 de multiplicación, filtro y mediana 83,5 ms, RSS máximo 176.492 KiB. Repetir con `cargo build --release --locked -p vs-engine --example benchmark` y `/usr/bin/time -v target/release/examples/benchmark median`. El CSV está en caché del sistema operativo.

Claude puede consumir el contrato completo. Los cambios de UI de esta entrega son adaptaciones mínimas de los matches exhaustivos. La biblioteca y las fichas del rediseño siguen en el encargo de Claude.
