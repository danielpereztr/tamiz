# Validación y despliegue

## Aceptación P0

- Cargar los tres JSON como tipos Rust, evaluar request con scores.csv y comparar con result. Cambiar umbral a 10 y revisión a 2 para error. Verificar la página de ejemplo y la referencia R. Probar también entrada desordenada, ciclo, columna inexistente, todo ausente, una fila, columna constante, magnitudes extremas, CSV inválido y fallo de lectura.
- Cambiar 4 → 6 rápidamente. Forzar que llegue tarde el primer resultado y comprobar que la pantalla termina en 7. Cancelar una importación larga, reintentar y verificar ausencia de trabajos huérfanos. Desconectar el motor simulado y comprobar recuperación sin bloqueo.
- Crear el análisis desde cero con ratón y repetir solo con teclado. Probar lector de pantalla en la plataforma piloto, foco visible, zoom del sistema al 200 %, contraste y ventana pequeña. Registrar incidencias y pasos para reproducirlas.
- Mostrar el resultado con el motor real y datos distintos del ejemplo para descartar valores precargados. Guardar evidencia de versión, equipo y tiempos.

## Calidad estadística continua

Para cada operación comparar contra una implementación independiente en R con parámetros explícitos y versión registrada. Conservar entradas, resultados esperados y justificación de tolerancias. En P0 usar |obtenido − referencia| ≤ 1e-12 + 1e-10 × |referencia| para valores ordinarios. Exigir recuentos exactos y revisar por separado casos mal condicionados. Probar invariantes como media entre extremos, traslación y conservación de filas. Añadir casos de cancelación numérica, degeneración y valores no finitos. Desde P2 validar también grados de libertad, colas, intervalos y diagnósticos. Revisión docente independiente antes de publicar cada método.

## Presupuesto inicial de rendimiento

Equipo provisional de 4 núcleos, 8 GiB de RAM, SSD y gráfica integrada. Generar en Rust 10 mil, 100 mil y 1 millón de filas con id y siete columnas numéricas, semilla fija y 5 % de ausentes. Medir en release sin depurador. Separar primera ejecución, caché caliente y recomputación cambiando umbrales. Registrar sistema, CPU, RAM, GPU, compilador, commit, tamaño del CSV, semilla y consumo pico del proceso. Tras tres calentamientos reportar mediana y p95 de 30 repeticiones por escenario.

| Escenario | Objetivo provisional para 1 millón |
|---|---|
| Importación CSV completa desde SSD | p95 ≤ 5 s |
| Multiplicar, filtrar y calcular media con datos residentes y sin caché de resultados | p95 ≤ 500 ms |
| Edición hasta respuesta visual de pendiente | p95 ≤ 100 ms |
| Cancelación hasta terminal | p95 ≤ 250 ms |
| Memoria residente máxima del proceso | ≤ 1 GiB |
| Desplazar lienzo de 100 nodos | p95 ≤ 33 ms por fotograma |

Investigar regresiones superiores al 15 % en el mismo equipo. No aceptar mejoras que alteren resultados o silencien ausentes. Ajustar objetivos con equipos reales y documentar el motivo.

## Paso a la universidad

1. **Antes del piloto.** Informática confirma plataformas, instalación por usuario o gestionada, entornos VDI, cuotas y acceso sin red. En escritorios compartidos medir concurrencia por host. Revisar privacidad, accesibilidad, licencias y dependencias con los responsables institucionales. Preparar compilaciones reproducibles en CI con lockfile, inventario de componentes, instaladores firmados, sumas de verificación, manual docente y canal de incidencias sin datos personales.
2. **Prueba de uso.** Observar al menos a cinco principiantes y cinco personas avanzadas. Pedir que construyan el flujo, expliquen exclusiones y cambien el umbral. Objetivo inicial de cuatro de cinco por grupo sin ayuda en diez minutos. Registrar errores de interpretación incluso si el número es correcto. Repetir tras cambios.
3. **Piloto P2.** Una asignatura de 30–50 personas, después varias facultades con 300–500. Probar instalación masiva, apertura de proyectos antiguos, equipo desconectado, límites de memoria y reversión. Medir incidencias por instalación, fallos de apertura y resolución de prácticas mediante pruebas supervisadas y soporte.
4. **Distribución gradual.** Ampliar por facultad o parque de equipos con versión estable por semestre, paquete anterior disponible y responsable de soporte asignado. Detener ante pérdida de datos, error estadístico confirmado, bloqueo de accesibilidad esencial o fallo de reversión. Corregir, repetir pruebas y obtener conformidad docente y técnica antes de ampliar. Probar restauración de documentos previos sin sobrescribirlos.

No fijar fechas globales hasta medir P0 y conocer personal, plataformas y calendario académico.

## Evidencia del piloto local · 12 de diciembre de 2026

El paquete Linux x86-64 se extrajo a un directorio temporal y se inició desde fuera del repositorio con un PATH sin Cargo. El ejemplo interactivo produjo 5 y 6. Al abrir el archivo de proyecto incluido, la ventana nativa bajo Xwayland mostró el umbral 6 y las medias 5 y 7, con dos casos incluidos, dos rechazados por la regla y uno sin dato. [Captura de la reapertura](../crates/vs-ui/capturas/revision/reapertura.png).

En este equipo, `cargo run -p vs-engine --release --example benchmark --locked` generó ocho columnas con semilla 42 y realizó 3 calentamientos y 30 mediciones por tamaño. Tiempos en milisegundos para la importación y el cálculo de puntos, filtro y media.

| Filas | Importar, mediana | Importar, p95 | Calcular, mediana | Calcular, p95 |
|---:|---:|---:|---:|---:|
| 10 000 | 2,74 | 2,90 | 0,31 | 0,31 |
| 100 000 | 26,72 | 29,56 | 2,05 | 2,37 |
| 1 000 000 | 268,39 | 277,75 | 19,91 | 22,73 |

70 pruebas del espacio de trabajo y una prueba de portapapeles en una pantalla aislada superadas. Se verificaron también formato, Clippy, compilación optimizada y referencia de R. El selector de destino en las pruebas de guardado fue simulado. No se midieron aquí rendimiento de modelos, memoria máxima, accesibilidad con lectores de pantalla ni compatibilidad en otros equipos. No se ha desplegado el paquete.
