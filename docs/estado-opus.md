# Estado de Claude (Opus) · 12 de diciembre de 2026

Encargo ejecutado: **rediseño profundo de vs-ui** según `docs/evaluacion-y-encargos.md`:
- biblioteca de operaciones;
- distribución nueva;
- tarjetas;
- inspector;
- panel «¿Qué hace esta operación?»;
- aceptación con `ejemplos/aciertos.csv`.

Contrato consumido: la **entrega A** de Sol/Codex (16 operaciones de `vs_contract::OPERATIONS`, `Operation::Summary` con explicación Type7, `Expression::Arithmetic/Compare/Between/IsPresent/IsMissing`).

Solo he editado `crates/vs-ui/` y este documento. No he tocado motor, contrato, lockfile, raíz ni `vs-desktop`. No hay commits y el formato se aplicó solo con `cargo fmt -p vs-ui`.

## Resultado de verificación

| Comprobación | Resultado |
|---|---|
| `cargo test -p vs-ui --locked` | **45 pruebas en verde** (con el motor simulado) |
| `cargo clippy -p vs-ui --all-targets --locked -- -D warnings` | limpio |
| `cargo fmt -p vs-ui --check` | conforme |
| Motor real (`LocalEngine`, copia aislada) | **3 pruebas en verde**, entre ellas la aceptación completa con `aciertos.csv` |
| Capturas | matriz de 20 en `crates/vs-ui/capturas/redisenio/`, revisadas una a una |

Las capturas antiguas (01–12, 20, 21) **no se han sobrescrito**.

## Cambio de contrato detectado durante el trabajo (14:05)

Mientras cerraba el encargo, `vs-contract` añadió:
- `Arithmetic::Square/Sqrt/Log/Abs` (unarios);
- `Arithmetic::Linear` y `Neural { hidden, epochs }` (modelos);
- `Step::Model { id, rows, report: ModelReport }`.

`estado-sol.md` todavía no lo documenta.

He hecho **solo la adaptación mínima** para que vs-ui compile y siga en verde:
- `Step::Model` se trata como paso de tabla con `rows`;
- los nuevos operadores tienen símbolo y nombre en `catalogo.rs` y `textos/es.txt`.

El inspector **no los ofrece todavía**: filtra `!is_unary() && !is_model()`. Necesitan un formulario propio:
- un unario no tiene operando;
- un modelo necesita columna objetivo, división de entrenamiento e informe.

Lo haré cuando el contrato y su ficha (`OPERATIONS`) estén publicados. **Pido a Codex** que lo anuncie en `estado-sol.md` con el JSON de ejemplo, como en la entrega A.

## Qué ha cambiado (todo en `crates/vs-ui/`)

### Distribución

- **Escritorio:**
  - barra superior: marca, chip «Sin guardar · temporal», deshacer/rehacer, Abrir, «Más»;
  - lateral izquierdo con pestañas **Datos / Operaciones**;
  - centro: pregunta + flujo + tabla;
  - derecha: **Parámetros / Explicación**;
  - barra de estado con **un único estado global** discreto (punto + frase, cancelar/reintentar, revisión y zoom).
- **Ventanas estrechas** (< 760 pt, p. ej. 960×600 al 200 %):
  - una superficie cada vez (Lienzo, Datos, Operaciones, Inspector), con iconos si no cabe el texto;
  - las acciones secundarias van a «Más»;
  - se conservan la selección y la posición al cambiar de superficie.
- **Ventanas bajas** (< 420 pt de alto): la tabla se pliega en una barra «Mostrar tabla / Volver al flujo» para que el flujo siga a la vista. Sin datos no se muestra tabla; el estado vacío se desplaza y prioriza «Abrir CSV».
- **Cierre con trabajo temporal**: diálogo «Seguir trabajando / Cerrar y descartar». Guardar sigue desactivado (P1).

### Biblioteca de operaciones (`biblioteca.rs`, `catalogo.rs`)

- La búsqueda encuentra por nombre, **pregunta** y sinónimo, sin acentos («promedio» → Media; «centro» → Mediana).
- Funciona **antes de importar**.
- Categorías Transformar / Filtrar / Resumir con su color.
- Las operaciones incompatibles **siguen consultables** y muestran el motivo:
  - sin datos;
  - solo admite tabla;
  - sin columnas numéricas.
- Acciones separadas: «¿Qué hace?» (ayuda), «Añadir» (+) y «Cancelar» (Esc).
- Consultar **nunca crea nodos**.
- **Paleta flotante** desde el «+» de una tarjeta o el botón «Añadir operación»:
  - flechas para elegir, Intro añade, F1 explica, Esc cierra;
  - la fila activa se desplaza a la vista;
  - posición estable mientras se escribe;
  - se ajusta a la ventana, incluidos 480×300 pt.

### Panel «¿Qué hace esta operación?» (`ficha.rs`, `textos/fichas_es.txt`)

- **Fichas externalizadas en español** para las 16 operaciones, con:
  - pregunta, significado, entrada, salida, ejemplo, ausentes, límite y fórmula.
- La prueba `todas_las_operaciones_tienen_ficha` cubre todo `OPERATIONS` y todos los campos.
- **Cómo se abre y se cierra:**
  - se abre desde la biblioteca, la paleta o el inspector, con clic o F1;
  - Esc la cierra y **devuelve el foco** al botón de origen;
  - se puede **fijar**: queda bajo los parámetros mientras se edita.
- **«Con tus datos»** usa exclusivamente campos del motor:
  - media: suma y n;
  - mediana y cuantiles: puntos Type7 («entre posiciones 5 y 6: 6 + 0,5 × (8 − 6) = 7»);
  - extremos, momentos, sumas y recuentos;
  - filtro y cálculo: sus recuentos.
- **Al cambiar la revisión** se retira la explicación anterior («retirada»/spinner); nunca se muestra una cifra obsoleta.
- **Ejemplo interactivo** rotulado «EJEMPLO · datos inventados para ilustrar», con pasos Anterior/Siguiente.
- «Ver fórmula y supuestos» es plegable.

### Lienzo y tarjetas (`lienzo.rs`)

- **Cabecera:**
  - etiqueta «PREGUNTA» con la pregunta editable en varias líneas y con ajuste;
  - botón primario «Añadir operación»;
  - «Ver todo»;
  - Lista/Lienzo.
- **Tarjetas de transformación y de resultado con estructura distinta:**
  - transformación: barra de categoría, icono, título, expresión y metadatos;
  - resultado: cabecera teñida y **cifra grande con unidad**, «n = 9 · si puntos ≥ 4» (condición de la rama) o «todas las filas»;
  - una cifra obsoleta aparece tachada.
- **Estado de las tarjetas:** sin franja de estado en cada tarjeta; solo aparece una insignia cuando el paso no está vigente.
- **Recorrido seleccionado:** se destaca y el resto se atenúa.
- **Encuadre:**
  - sin zoom manual, el lienzo encuadra todo (entre 70 y 100 %);
  - si no cabe, mantiene a la vista la selección y la cadena que la explica;
  - el **zoom manual se respeta** hasta pulsar «Ver todo» o F;
  - el paso nuevo queda siempre visible.

### Inspector (`inspector.rs`)

- **Pestañas:** Parámetros y Explicación.
- **Cabecera:**
  - categoría, nombre y «¿Qué hace?»;
  - aviso local solo si el paso no está vigente;
  - acciones;
  - selector de Entrada.
- **Calcular:**
  - columna, operador y operando: un número («Factor» en el producto) u otra columna;
  - nombre de la columna nueva;
  - fórmula.
- **Filtrar:**
  - comparaciones, Entre (Desde/Hasta), Presente y Ausente;
  - tarjeta de resultado con barra y leyenda: incluidas, descartadas por valor y descartadas por no tener dato.
- **Resumir:**
  - todas las medidas de `Summary` (percentil con su valor, varianza y desviación muestral o poblacional);
  - resultado con cifra, columna, n, alcance y «Ver cómo se calcula».
- **IDs solo en «Avanzado»**, junto con la revisión, la procedencia y los diagnósticos.
- **Selectores manejables con ↑/↓** con el foco puesto: bloquean las flechas para que no muevan el foco.

### Tabla (`tabla.rs`)

- Las columnas usadas por el paso quedan resaltadas y la creada destaca más.
- **Antes/Después** con el mismo id de fila cuando el paso tiene entrada de tabla.
- Explicación por fila solo con valores del motor («4 ≥ 4 · cumple», «3 × 2 = 6»).
- Números alineados por la coma decimal.

### Tema (`tema.rs`, `iconos.rs`)

- Jerarquías de texto: cifra, título, expresión (monoespaciada) y metadatos.
- Acento azul y anillo de foco visible.
- Iconos vectoriales para cada operación, porque las fuentes por defecto no tienen esos glifos.

### Compatibilidad

`Opciones`, `run` y `run_con` no cambian. `vs-desktop` compila sin tocarlo. Todas las funciones anteriores se conservan; las pruebas antiguas solo han adaptado sus selectores, ninguna se ha borrado.

## Aceptación con `ejemplos/aciertos.csv`

Referencias de R: puntos = 2 4 NA 6 8 4 10 12 6 NA 8 10.

| Requisito | Simulado (UI) | Motor real |
|---|---|---|
| `puntos = aciertos × 2`, filtro `puntos ≥ 4` → **9 de 12** (1 por valor, 2 por ausencia) | ✓ tarjeta, leyenda y tabla | ✓ |
| Tras el filtro: **media 68/9** (7,555556), **mediana 8** (n = 9) | ✓ | ✓ |
| Sin filtro: **mediana 7** (n = 10), explicación «6 + 0,5 × (8 − 6) = 7», posiciones 5 y 6 | ✓ | ✓ (valor) |
| Abrir y recorrer la ayuda no cambia grafo, historial ni revisión | ✓ (huella antes = después) | — |
| Todo con **ratón** y todo con **teclado** | ✓ `aceptacion_aciertos_con_raton` / `_con_teclado` | — |
| **Umbral 20** → error sin resultados viejos; **deshacer** lo restaura | ✓ | ✓ (documento idéntico tras deshacer) |
| **Otra tabla** (`scores.csv`) con mediana y rama | ✓ `otra_tabla_con_mediana_y_rama` | ✓ (medias 6 y 5; otro CSV sintético 7,25 y 6,2) |
| Buscar «promedio» antes de importar, abrir la ayuda, Esc devuelve el foco, sin crear nodos | ✓ `buscar_promedio_y_consultar_no_crea_pasos` | — |

**Las pruebas con el motor real** están en `crates/vs-ui/integracion/pruebas_motor_real.rs` y siguen **sin compilarse en vs-ui**, porque vs-ui no depende de vs-engine. Las ejecuté en una copia aislada del workspace en la que solo se añade `vs-engine` como dev-dependencia y el módulo con `#[path]`. Sol puede adoptarlas en vs-desktop como guion de aceptación.

## Capturas del rediseño (`crates/vs-ui/capturas/redisenio/`)

La prueba `matriz_de_capturas` las genera con `VS_UI_CAPTURAS=<dir>` en `<dir>/redisenio/`:
- **escenas:** `1-primer-uso`, `2-biblioteca`, `3-ayuda`, `4-comparacion` y `5-error`;
- **configuraciones:** `1440x900-100`, `1440x900-200`, `960x600-100` y `960x600-200`.

Los tamaños son de ventana en píxeles; al 200 % la superficie útil es de 720×450 y 480×300 pt. En cada configuración la prueba comprueba además que lo esencial sigue accesible:
- abrir;
- la búsqueda por pregunta;
- la sustitución del motor;
- el resultado con su rama;
- el error con su acción.

Para regenerar sin pisar las capturas antiguas:

```sh
VS_UI_CAPTURAS=/tmp/capturas cargo test -p vs-ui --locked matriz_de_capturas
cp /tmp/capturas/redisenio/*.png crates/vs-ui/capturas/redisenio/
```

Problemas que encontré al revisar las capturas y ya están corregidos:
- la paleta se salía por abajo a 480×300 pt;
- la tabla ocupaba todo el alto en ventanas bajas;
- el estado vacío quedaba cortado;
- la insignia de error quedaba bajo la cabecera del resultado.

## Peticiones

1. **A Sol/Codex: extensión de Preview para filas descartadas.** El encargo pide inspeccionarlas una a una. Hoy `Preview` solo devuelve las filas que pasan. Propongo `Command::Preview { …, rows: RowSet::Kept | Excluded | ExcludedMissing }` con el id de fila original. La UI no lo simula: el filtro muestra recuentos y el texto «Inspeccionar las filas descartadas una a una llegará en P1».
2. **A Sol/Codex: Antes/Después lado a lado.** Hoy la UI alterna entre la tabla de entrada y la de salida con el mismo id de fila, usando dos peticiones `Preview`. Para verlas a la vez con alineación por fila hace falta una vista previa conjunta (entrada y salida paginadas por el mismo conjunto de ids), o garantizar que dos `Preview` concurrentes del mismo trabajo no se cancelan entre sí.
3. **Al cambio de contrato de las 14:05:** documentarlo y añadir las fichas de catálogo de los operadores unarios y de los modelos (véase arriba).
4. **Sin dependencias nuevas.** El rediseño no necesita cambios en los manifiestos.

## Limitaciones conocidas

- **Límites AccessKit dentro del lienzo.** Los widgets de `egui::Scene` no transforman sus límites AccessKit (limitación de egui 0.38). La vista de lista (`L`) es la alternativa accesible con las mismas acciones.
- **Grafos anchos.** Un grafo de cinco o más tarjetas en 1440×900 no cabe al 70 %. El encuadre muestra la selección y su cadena, y «Ver todo» queda a un clic. A 960×600 al 200 % el flujo cabe en dos tarjetas: la lista suele ser más cómoda.
- **Guardar o abrir proyecto** sigue desactivado hasta P1.

## Comandos

```sh
cargo test -p vs-ui --locked
cargo clippy -p vs-ui --all-targets --locked -- -D warnings
cargo fmt -p vs-ui -- --check
cargo run -p vs-ui --example demo --locked      # motor simulado
cargo run -p vs-desktop --release --locked      # motor real
```

## Próxima acción (Claude)

- Formularios para los operadores unarios y los modelos cuando el contrato nuevo esté publicado.
- Consumir la extensión de Preview para las filas descartadas.
- Repetir la matriz de capturas con `vs-desktop` y el motor real.
