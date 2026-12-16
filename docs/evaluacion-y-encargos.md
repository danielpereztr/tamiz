# Tamiz · Evaluación y próxima entrega

12 de diciembre de 2026. Revisión del código Rust y de capturas de prueba existentes. Las capturas son de escenarios controlados, algunas anteriores a la integración del selector nativo. Verificar los cambios con capturas nuevas. La prioridad propuesta es que una persona descubra una operación, comprenda su efecto y compare resultados sin perder el contexto.

## Diagnóstico

| Evidencia | Consecuencia | Cambio y comprobación |
|---|---|---|
| [Datos abiertos](../crates/vs-ui/capturas/01-datos-abiertos.png) y paleta.rs | La acción principal queda en el inspector o en un pequeño +. Solo hay tres opciones. | Botón «Añadir operación» junto al lienzo. Buscador accesible también antes de importar. Buscar «promedio» y abrir la explicación sin crear nodos. |
| [Media](../crates/vs-ui/capturas/04-media.png) | La pregunta se corta y el origen de la cadena queda fuera de vista. La cifra se lee mejor en el inspector que en el lienzo. | Pregunta editable con ajuste de línea. Mantener el paso nuevo visible, ofrecer «Ver todo» y respetar el zoom manual. |
| [Comparación](../crates/vs-ui/capturas/07-rama-comparacion.png) | El mismo verde se repite en cada tarjeta y el estado compite con los valores 7 y 5. | Nodos de resultado con cifra grande, unidad, n y condición de la rama. Destacar el recorrido seleccionado. Un solo estado global discreto y avisos locales cuando haya incidencias. |
| [Ventana pequeña](../crates/vs-ui/capturas/09b-escala-200-ventana-pequena.png) | El icono de atajos invade «Datos». Queda poco espacio para los controles. | Priorizar la navegación, reunir acciones secundarias en «Más» y comprobar desplazamiento, foco y acceso al resultado a escala 200 %. |
| app.rs, inspector.rs y vs-contract | Guardar desactivado. El filtro y el cálculo tienen un operador cada uno. La ayuda breve y la fórmula aparecen en lugares distintos. | Señalar el carácter temporal del trabajo antes de cerrar. Priorizar persistencia en la siguiente entrega y reunir la ayuda en un panel contextual. |

Conservar la vista de lista, los atajos, deshacer, las explicaciones por fila y la selección de ramas. Aprovechar la tabla inferior como herramienta docente. Al elegir un nodo, resaltar las columnas utilizadas y ofrecer «Antes» y «Después» con el mismo identificador de fila. Para ver descartes y sus motivos hace falta ampliar Preview.

## Qué hace cada operación

Mostrar «¿Qué hace?» en la biblioteca y en el inspector. Es una acción independiente de «Añadir». Abrir con clic o F1 sobre la operación enfocada, cerrar con Escape y devolver el foco. Permitir fijar el panel mientras se edita. Sin datos, usar un ejemplo identificado como tal. Con datos, mostrar método, sustitución y recuentos del motor. Si cambia la revisión retirar la explicación anterior hasta recibir el nuevo resultado. Mantener «Ver fórmula y supuestos» plegable.

**Ejemplo de ficha para Mediana.** ¿Qué valor queda en el centro? Ordena los valores válidos. Si hay dos centrales, calcula su promedio. En 2, 4, 6 y 40 los centrales son 4 y 6. La mediana es 5 y la media es 13. El 40 desplaza más la media. Se conserva la unidad de la variable. Mostrar cuántos valores faltan y qué sucede si ninguno es válido. Con una tabla grande, pedir al motor los valores centrales reales en vez de calcularlos sobre una página.

## Alcance por entregas

1. **Entrega A.** Mantener Media. Añadir recuento válido, ausentes, suma, mínimo, máximo, rango, mediana, cuartiles, percentil configurable, rango intercuartílico, varianza y desviación típica. Ampliar Calcular con suma, resta, multiplicación y división entre columnas o con constante. Filtros =, ≠, <, ≤, >, ≥, entre inclusivo, presente y ausente. Lanzar primero un recorrido vertical de Mediana con ayuda. Completar después el resto de A.
2. **Entrega B.** Guardar y reabrir proyectos según arquitectura.md, CSV regional, categorías, agrupar, frecuencias, recodificar, estandarizar, logaritmo, raíz y redondeo. Añadir histogramas, diagramas de caja y dispersión conectados a la tabla. El gráfico de caja indica método de cuartiles y regla de bigotes.
3. **Entrega C.** Correlación de Pearson y Spearman, regresión lineal, intervalos y pruebas t con supuestos, diagnósticos y revisión docente. Seguir las fases del plan general.

## Instrucción para Codex · ejecutar primero

> Lee docs/evaluacion-y-encargos.md, los dos estados, contract/ y el código vigente. Implementa la entrega A en vs-contract, vs-engine y las pruebas de integración. Publica primero en docs/estado-sol.md los tipos y ejemplos compilables para Mediana, la lista de identificadores estables y un comando de verificación. Continúa con el resto de A. Mantén legibles los tres JSON v1 y conserva el flujo existente. Coordina cambios de enums exhaustivos con Claude mediante un adaptador o una migración atómica. Mantén compilable la rama compartida. Actualiza Cargo.lock si hacen falta dependencias. Registra pruebas, rendimiento y limitaciones.

- Establecer un catálogo tipado con id estable, categoría, parámetros, dominios, entradas, salida, disponibilidad y clave de ayuda. Los nombres traducidos viven en vs-ui. Distinguir resultados escalares, tablas y resúmenes de varios valores. Mantener separado el catálogo de operadores internos del de pasos.
- Devolver resultados y explicación estructurada en el mismo trabajo, con revisión, nodo, n válido, ausentes, método y operandos relevantes. Para mediana devolver posiciones desde 1 y valores centrales. Limitar muestras explicativas y marcar truncamiento. No enviar columnas enteras al hilo gráfico.
- Cuantiles con interpolación lineal equivalente a R type 7, p entre 0 y 100 en la UI. Varianza y desviación muestrales por defecto, opción poblacional explícita. Exigir n ≥ 2 para muestral y n ≥ 1 para poblacional. Recuentos pueden dar cero. Las demás reducciones sin válidos devuelven diagnóstico. Definir igualdad numérica sobre el valor almacenado. División por cero y desbordamiento detienen el paso con diagnóstico y fila. Propagar ausentes y separar exclusiones falsas de ausentes.
- Probar contra R, orden de nodos, empates, negativos, cancelación, datos constantes y ausentes. Medir memoria y p95 en release. Para ordenar o seleccionar cuantiles trabajar sobre una copia de valores válidos sin alterar las filas originales.

## Instrucción para Claude Code · iniciar en paralelo

> Lee docs/evaluacion-y-encargos.md, docs/estado-sol.md y el código actual. Implementa en crates/vs-ui el rediseño y la ayuda de la entrega A. Empieza por las tres operaciones existentes. Consume el catálogo de Codex en cuanto esté publicado. Registra dependencias y evidencias en docs/estado-opus.md. Usa cargo con --locked. Mantén el motor como única fuente de resultados estadísticos.

- Sustituir el array fijo en paleta.rs por una biblioteca con búsqueda por nombre, pregunta y sinónimo. Organizar por Transformar, Filtrar y Resumir. Permitir consultar incompatibles y explicar qué falta. Distinguir abrir la ayuda, añadir y cancelar. Nunca insertar un nodo por consultar su ficha.
- En escritorio alternar Datos y Operaciones en el lateral izquierdo. Reservar el centro para el flujo y la tabla ajustable, y la derecha para Parámetros y Explicación. En ventanas estrechas mostrar una superficie principal por vez. Mantener la selección y la posición al cambiar de vista.
- En tema.rs definir jerarquías reutilizables para cifra, título, expresión y metadatos. Cifras alineadas por decimal en tablas, expresiones legibles, acento azul para selección, borde de foco visible. Ocultar IDs técnicos en Avanzado. Diferenciar nodos de transformación y resultados por estructura. Evitar que el estado de vigencia ocupe una franja en cada tarjeta.
- Externalizar cada ficha en español con pregunta, significado, entrada, salida, ejemplo resuelto, efecto de ausentes, límite y fórmula. Añadir prueba de cobertura del catálogo. Preservar el acceso por teclado y lista. Documentar capturas del primer uso, biblioteca, ayuda, comparación y error en 1440 × 900 y 960 × 600 al 100 % y 200 %.

## Aceptación conjunta

Con [aciertos.csv](../ejemplos/aciertos.csv), calcular puntos = aciertos × 2 y conservar puntos ≥ 4. Deben quedar 9 de 12 filas, con una exclusión por valor y dos por ausencia. Comparar media 68/9 y mediana 8. Antes del filtro la mediana es 7 con 10 válidos. Confirmar que abrir y cerrar ayuda conserva el grafo y el historial. Probar con teclado y ratón. Cambiar umbral a 20, comprobar ausencia de resultados obsoletos y deshacer. Repetir con otra tabla y con el motor real.

Codex cierra la integración con cargo fmt --all -- --check, cargo clippy --workspace --all-targets --locked -- -D warnings, cargo test --workspace --locked y cargo build --release --locked. Claude comprueba el recorrido visual y adjunta capturas. No dar por validado el aprendizaje hasta observar si estudiantes pueden explicar por qué cambia n y distinguir media y mediana.
