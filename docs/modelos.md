# Práctica de transformación y predicción

Abre [modelos.csv](../ejemplos/modelos.csv) y confirma la importación. Son 81 observaciones sintéticas. Crea tres ramas desde la tabla con «Añadir paso» y «Calcular columna». Dale a cada salida un nombre distinto.

1. Elige entrada como variable, despliega el operador y selecciona cuadrado. Compara la columna calculada con curva. Ambas representan el mismo valor, salvo redondeo.
2. Elige Regresión lineal. Usa entrada como X y recta como Y. Espera una ordenada de 2 y una pendiente de 3. Cambia Y a curva para ver los límites de la recta.
3. En otra rama elige Red neuronal sobre entrada y curva. Prueba 6 neuronas y 150 épocas. Compara las curvas y los errores de validación. Usa el mismo conjunto de filas en las dos ramas.

Para estudiar el error fila a fila, añade después del modelo otro cálculo y resta la predicción al objetivo. Las filas de entrenamiento y validación aparecen juntas en la tabla. El RMSE del inspector usa solo validación. Es la raíz de la media de los errores al cuadrado y está en las unidades del objetivo. El error de referencia usa la media de entrenamiento como predicción constante.

Cada quinto par completo se reserva para validación en el orden de entrada. El ajuste requiere al menos diez pares y variación en X de entrenamiento. La red normaliza X e Y con estadísticas de entrenamiento, usa una capa oculta de 1 a 16 neuronas tanh y una salida lineal. Actualiza pesos por descenso de gradiente durante 1 a 500 épocas. Admite hasta 4096 pares de entrenamiento. Al editar los predictores se vuelve a ajustar el modelo. La curva cubre el rango observado y los puntos muestran hasta 150 pares.

Esta práctica ilustra predicción de una respuesta numérica con una sola entrada. Evita usar como predictor una columna derivada del objetivo. Si eliges ajustes tras comparar repetidamente la validación, reserva datos nuevos para estimar el rendimiento final.

## Laboratorio con varias entradas

Abre [prediccion.csv](../ejemplos/prediccion.csv). Las 160 filas son sintéticas. Para cada ensayo selecciona de nuevo la tabla de origen, abre Operaciones y busca el nombre del modelo. También se puede elegir el operador en Calcular columna. Selecciona horas como X, el objetivo indicado y marca practicas en Otras entradas. Usa solo esas dos entradas. El ejemplo contiene resultados relacionados entre sí que podrían revelar el objetivo.

| Modelo | Objetivo | Qué comprobar |
|---|---|---|
| Regresión lineal | nota | Constante 15, coeficiente de horas 4 y de practicas 3. Con las demás variables fijas, una hora más añade cuatro puntos. |
| Regresión logística | aprobado | Umbral 50 %. La matriz de validación tiene 16 negativos correctos, 3 falsos positivos, 1 falso negativo y 12 positivos correctos. |
| Red de dos capas | curva | Con 8 y 4 neuronas, 150 épocas, RMSE de validación cercano a 0,338. El predictor constante obtiene 10,303. |

En logística, la columna contiene probabilidades. Cambiar el umbral modifica la decisión de clase de la matriz. Para seleccionar las filas clasificadas como positivas, añade un filtro sobre probabilidad con el mismo límite en escala 0 a 1. La precisión mide qué proporción de las predicciones positivas acertó. La sensibilidad indica cuántos positivos reales identificó el modelo.

El gráfico de varias entradas compara predicción y valor real en hasta 150 filas completas, incluidas las de entrenamiento. La diagonal es la referencia de predicción perfecta. Las métricas se calculan sobre las 32 filas de validación del ejemplo. Un R² negativo indica peor ajuste que predecir la media de esas filas. Con objetivo constante en validación el R² queda indefinido.

La regresión múltiple usa QR con rotaciones de Givens sobre columnas estandarizadas. Requiere predictores independientes y hasta un millón de filas de entrenamiento. La logística optimiza la entropía cruzada por descenso estocástico durante 150 épocas. La red admite una o dos capas de 1 a 16 neuronas tanh cada una. Logística y redes admiten 4096 filas de entrenamiento. Se usa una inicialización determinista. La gráfica de aprendizaje muestra el RMSE de entrenamiento en las épocas muestreadas. El último ajuste se reutiliza al paginar y en pasos posteriores mientras coincidan los datos y la cadena de operaciones.

## Preparar y compartir resultados

En Datos, antes de importar, puedes abrir tres ejemplos. Una vez cargada la tabla, el buscador de columnas acepta fragmentos con o sin tildes. Las operaciones de preparación se encuentran al principio del panel Operaciones y en el selector de Calcular columna.

- **Estandarizar** calcula la diferencia respecto a la media dividida por la desviación típica muestral de los valores válidos del paso. Requiere variación. Para ajustar modelos usa las entradas originales si necesitas que la normalización se calcule exclusivamente sobre el entrenamiento.
- **Asignar rangos** utiliza posiciones desde 1, con posición media en empates. Los valores ausentes conservan su celda vacía.
- **Media móvil** usa entre 2 y 365 filas consecutivas, incluida la actual. Solo produce un valor con una ventana completa. El orden es el de la tabla después de aplicar los filtros.

En el inspector usa **Copiar resultado** y elige Excel o Word. En la tabla usa **Copiar página** para llevarte los encabezados y las filas de la página actual, hasta 100. Pega con Ctrl+V y conserva el formato de origen. Excel recibe los valores sin el redondeo de pantalla. Word usa los decimales configurados y divide las tablas de más de cinco columnas en bloques con la posición de cada fila en la página. Los gráficos se representan mediante sus resultados numéricos. Si el destino solo acepta texto, se ofrece una versión tabulada.
