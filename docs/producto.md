# Diseño de la experiencia

## Primera práctica

Pregunta visible en el proyecto «¿Cuál es la puntuación media si cada acierto vale dos puntos y excluimos los valores inferiores a 4 puntos?». Usar [datos sintéticos](../contract/scores.csv). La regla es didáctica. Mostrar cómo la selección cambia la población analizada y evitar presentar el resultado como estimación de todo el grupo.

    Proyecto   Deshacer   Rehacer   Guardar                 Estado
    Datos       Lienzo de análisis                          Inspector
    aciertos ── Tabla → Calcular puntos → Filtrar → Media   Regla y fórmula
                        └→ Media sin filtro                 Casos incluidos
    Vista previa del paso seleccionado · entrada | salida | descartes

La rama de comparación se añade después del primer recorrido. No obligar a dibujar conexiones. Cada salida ofrece «Añadir paso» con acciones compatibles, buscador y alternativa por teclado. El lienzo y una lista ordenada representan el mismo proyecto. Permitir insertar entre pasos, duplicar ramas, reconectar, encuadrar selección, zoom y deshacer una operación completa. Al borrar un paso con dependientes mostrar el impacto y permitir cancelar.

1. Abrir CSV local. Mostrar encabezados, tipos, unidades si se conocen, separador, decimal, ejemplos y ausentes. Confirmar inferencia antes de calcular. En el primer corte solo se admite el dialecto del contrato. Ante un fallo indicar fila y columna sin modificar el último proyecto válido.
2. Seleccionar aciertos y «Calcular columna». En el inspector componer [aciertos] [×] [2] y nombrar puntos. Resaltar la misma columna en la tabla. Explicar por fila «3 × 2 = 6». Conservar el original. Permitir editar los operandos con teclado.
3. Añadir «Filtrar» y construir [puntos] [≥] [4]. Mostrar 3 de 5 filas, una por debajo y una sin dato. Permitir inspeccionar descartes sin borrarlos. No usar solo color para diferenciarlos.
4. Añadir «Media» sobre puntos. Mostrar 6 puntos, n = 3, y desplegar (4 + 6 + 8) / 3. Con tablas grandes distinguir ejemplos de la suma completa. La fórmula, el método y los recuentos proceden del motor. El inspector avanzado expone política de ausentes, precisión de presentación, procedencia y diagnóstico.
5. Conectar otra media directamente a Calcular. Da 5 con 4 observaciones válidas. Subir el umbral a 6 y verificar 7 frente a 5. Deshacer y recuperar 6. Guardar, cerrar, reabrir y reproducir con los mismos datos.
6. Cambiar a 10. Mostrar «Ninguna fila cumple el filtro», señalar el paso y ofrecer editarlo. Nunca mostrar el 6 anterior como vigente.

## Reglas comunes

Una acción de edición y su fórmula son dos vistas de una expresión tipada. Para la primera entrega usar bloques y fórmula de solo lectura. Después añadir editor textual que compile al mismo árbol, marque errores por fragmento y conserve paréntesis. Sin evaluación de código arbitrario. La ayuda guiada y los controles expertos comparten parámetros, resultados y proyecto. Ofrecer accesos rápidos, búsqueda de operaciones por sinónimos y plantillas editables.

Las tarjetas muestran nombre, resumen de parámetros, tipo de salida y estado. Diferenciar pendiente, ejecutando, vigente, obsoleto, cancelado y error con texto e icono. Al seleccionar un resultado resaltar sus orígenes. Cada gráfico tendrá tabla equivalente, unidades, tamaño muestral y aviso de muestreo. Cualquier selección gráfica que cambie el cálculo crea un filtro explícito y reversible.

## Catálogo incremental

| Etapa | Capacidades | Evidencia para avanzar |
|---|---|---|
| P0 | CSV numérico, multiplicar, filtrar, media, previsualizar | Recorrido 1–4 con motor real y prueba de accesibilidad básica |
| P1 | Ramas, histórico, persistencia, tipos categóricos, fechas, CSV regional, recodificar, agrupar, frecuencias, mediana, varianza, desviación, cuantiles, histogramas y cajas | Recorrido completo y práctica descriptiva sin asistencia |
| P2 | Probabilidad y simulación con semilla, intervalos, pruebas t pareada y Welch, tablas de contingencia, correlaciones, regresión lineal, dispersión y residuos, informe exportable | Prácticas revisadas por docentes y piloto acotado |
| P3 | ANOVA, regresión logística, métodos no paramétricos, remuestreo, combinaciones de tablas, Parquet y formatos priorizados por las facultades | Validación independiente por método y despliegue gradual |

Cada método incluye pregunta, tipos y escalas admitidos, supuestos, fórmula, definición de ausentes, ejemplo pequeño, advertencias, resultado estructurado, visualización y pruebas. Explicitar denominador muestral o poblacional, algoritmo de cuantil, hipótesis, colas, nivel, tamaño del efecto e incertidumbre donde proceda. No inferir causalidad ni recomendar una prueba solo por el tipo de columna.
