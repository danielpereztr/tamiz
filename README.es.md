# Tamiz

[English](README.md) · **Español** · [Descargar 0.0.7](https://github.com/danielpereztr/tamiz/releases/tag/0.0.7)

Tamiz es una aplicación de escritorio para hacer estadística conectando datos, variables y modelos. Puedes seguir una fila a través de un filtro, comparar dos ramas o conectar varias predictoras a una regresión y consultar los coeficientes. El motor de Rust ejecuta los cálculos en tu equipo.

![Dos ramas comparan la media antes y después de filtrar. El panel derecho explica los descartes.](docs/screenshots/ejemplo-editable.png)

## Supervivencia

Abre `ejemplos/supervivencia.csv` y entra en **Modelos → Supervivencia**. Conecta `meses` y `evento` (1 para evento y 0 para censura). Para comparar curvas añade `grupo` en Log-rank. Para ajustar el riesgo incluye `grupo` y `edad` en Cox. [Ejemplo completo](GUIA.md#supervivencia).

## Código e IA opcional

En **Chat**, pregunta «¿Qué es una regresión?» o pide «Calcula la media de horas». Con un asistente puedes crear nodos directamente y deshacerlos juntos. Pide «calcula y explica» para interpretar resultados. Pulsa un resultado para abrir el nodo. [Guía del chat](docs/assistants.md).

Abre `ejemplos/prediccion.csv`, selecciona la tabla y entra en **Chat → Código sin IA**. Prueba estas cuatro líneas sin instalar R ni conectar una cuenta.

```r
filter(horas > 0)
lx <- log(horas)
mean(lx)
lm(nota ~ lx + practicas)
```

El filtro excluye los dos ceros antes del logaritmo. La media y la regresión parten de la misma tabla transformada. Pulsa **Ejecutar pasos** para crear los nodos y **Deshacer** para retirarlos juntos. Selecciona la regresión y vuelve a Parámetros para copiar el gráfico. Las estrellas de la tabla indican los umbrales de significación.

[Configurar ChatGPT, Claude y OpenCode Go](docs/assistants.md) · [Ver el panel](docs/screenshots/studio.png)

## Descargar y abrir

| Sistema | Paquete portátil | Después de extraer todo el contenido |
| --- | --- | --- |
| Windows x64 | [Descargar ZIP](https://github.com/danielpereztr/tamiz/releases/download/0.0.7/Tamiz-0.0.7-windows-x86_64.zip) | Abre `Tamiz.exe`. |
| Linux x86-64 | [Descargar tar.gz](https://github.com/danielpereztr/tamiz/releases/download/0.0.7/Tamiz-0.0.7-linux-x86_64.tar.gz) | Abre un terminal en la carpeta extraída y ejecuta `./Tamiz`. |

Conserva la carpeta **ejemplos** junto al ejecutable. Puedes cambiar el idioma en la pantalla inicial o en **Más**. Ambas versiones necesitan OpenGL. La de Linux está pensada para sistemas recientes con glibc 2.39 o posterior. Hemos probado la de Windows con Wine. Falta validarla en Windows nativo.

## Conexiones y redes neuronales

Activa **Modo oscuro** en el inicio o en **Más**. Para conectar una variable transformada y una original, arrastra cada salida a X o Y. Si las dos ramas conservan las mismas filas de origen, Tamiz puede alinearlas sin una clave adicional. Si filtras por separado, utiliza una clave común que identifique cada observación de forma única.

![Regresión de log(nota) sobre horas en modo oscuro](docs/screenshots/ramas-dark.png)

En **Parámetros**, pulsa la **×** de una entrada para quitar solo esa conexión. Para cambiar el tipo de modelo, añade otro nodo. En **Red neuronal → Pesos y sesgos**, selecciona una capa para explorar sus neuronas y abre **Estandarización** para consultar las escalas. La pestaña **Explicación** describe cómo leer los pesos.

![Pesos y sesgos de la segunda capa oculta](docs/screenshots/red-pesos.png)

## Tu primer análisis en un minuto

1. Abre **Ejemplos** y pulsa **¿Cómo cambia la media al filtrar?** Cada acierto vale dos puntos. Las cinco filas contienen 2, 4, un dato ausente, 6 y 8 puntos.
2. Selecciona el filtro. Con el umbral en 4, la rama inferior calcula la media de 4, 6 y 8. Da **6**. La rama superior conserva las cuatro puntuaciones conocidas y su media es **5**.
3. Sube el umbral a 6. La media inferior pasa a **7**. Pulsa **Ver por qué se excluyeron** para distinguir una puntuación ausente de otra que queda por debajo del umbral.
4. Prueba con 10. Ninguna fila cumple la condición y la media queda sin definir. Recupera el umbral anterior con **Ctrl+Z**.

## Cruzar y limpiar tablas

1. Selecciona juntos `participantes.csv` y `seguimiento.csv` de la carpeta de ejemplos. Para incorporar más archivos usa **Datos → Añadir tablas…**. En Excel elige una hoja y un rango por archivo.
2. Con participantes como tabla activa, elige **Cruzar tablas** y empareja `id` con `id`. Obtendrás cuatro filas. A 001 le corresponden dos visitas y 004 queda sin visitas registradas (`match_id = 0`). **Solo filas con coincidencia** devuelve tres filas. Los ID vacíos nunca coinciden. Si hay varias coincidencias por ID, debes permitir explícitamente que se repitan filas.
3. En **Convertir a número**, selecciona `peso`. Corrige `7O` por `70` o márcalo como ausente. La corrección afecta a todas las apariciones del mismo texto. Usa `peso_num` en los cálculos y conserva `peso` para comprobar los cambios.

Cada operación crea una copia independiente de los datos de partida. Guarda cada tabla que quieras conservar por separado con Ctrl+S.

## Importar una hoja de cálculo

Abre **ejemplos/encuesta.xlsx** con **Ctrl+O** o arrastra el archivo a Tamiz. Elige la hoja y arrastra sobre la cuadrícula o escribe `B2:Q55`. Pulsa una celda para ver su valor completo encima de la tabla sin cambiar el rango.

![Selección de B2 a Q55 con encabezados y punto decimal en la vista previa de Excel](docs/screenshots/excel55.png)

- Con **Primera fila como nombres de columna** obtienes 53 filas de datos y 16 columnas. Si la desmarcas, tendrás 54 filas y las columnas se llamarán de B a Q.
- Elige coma o punto decimal. Los números de Excel mantienen su precisión. Si hay fórmulas, recalcula y guarda el libro antes de importarlo. Tamiz lee los resultados guardados y no ejecuta macros.
- Para CSV utiliza UTF-8, encabezados únicos, campos separados por comas y punto decimal. Deja vacías las celdas sin datos.

## Ajustar un modelo y conservar las predicciones

Abre **ejemplos/regresion.tamiz**, pulsa **Abrir proyecto** y selecciona el nodo de regresión lineal.

![Dos predictoras conectadas a X, la variable predicha a Y y los coeficientes debajo del esquema](docs/screenshots/nodo.png)

1. Sigue las conexiones de `horas` y `practicas` hasta la misma entrada **X**. La variable que queremos predecir, `curva`, entra por **Y**. Para reproducirlo, añade **Elegir variables** y arrastra las salidas hasta el modelo.
2. Consulta los coeficientes, errores típicos y valores p debajo del esquema. **Resumen de regresión** muestra el ajuste sobre las 128 filas de entrenamiento. Revisa por separado los errores de predicción de las 32 filas de validación.
3. Pulsa **Nueva tabla vacía** y conecta la predicción y las variables originales que quieras conservar. Selecciona esa tabla y expórtala. En **ejemplos/construir-tabla.tamiz** tienes el ejemplo terminado.

Para combinar dos ramas filtradas, empareja las observaciones mediante una clave numérica común y única, como el año. Comprueba que cada rama tenga una observación por año y que las unidades coincidan. Tener el mismo número de filas no garantiza que estén emparejadas.

## Contrastes de hipótesis

Pulsa **Ejemplos → Contraste de hipótesis** en la pantalla inicial o abre [contrastes.tamiz](ejemplos/contrastes.tamiz). Prueba Welch con dos grupos independientes, la t pareada con dos mediciones de cada persona y Fisher con dos variables categóricas. Selecciona un nodo y abre **Explicación** para consultar sus supuestos.

[Guía de los 17 contrastes con ejemplos](docs/contrastes.md).

![Prueba de Welch con las observaciones, la diferencia de medias, su intervalo de confianza y el valor p](docs/screenshots/contrastes.png)

## Guardar y compartir

**Ctrl+S** guarda los datos importados, las conexiones, los parámetros y la posición de los nodos en un archivo `.tamiz`. Los resultados se recalculan al abrirlo. **El proyecto contiene los datos originales sin cifrar, incluidas las filas y columnas descartadas.** Si quieres compartir solo una selección, exporta la tabla final.

| Tarea | Requisitos |
| --- | --- |
| Importar Excel o CSV, calcular, copiar a Word o Excel y exportar CSV | Incluido |
| Exportar a R (`.rds`) | R con `Rscript` en el PATH |
| Exportar a Excel (`.xlsx`) | R y `writexl` |
| Exportar a Stata (`.dta`) o SPSS (`.sav`) | R y `haven` |

## Compilar desde el código fuente

Instala Rust con rustup. La versión está fijada en [rust-toolchain.toml](rust-toolchain.toml). Ejecuta estos comandos desde la raíz del repositorio.

```sh
cargo run --release --locked -p vs-desktop
cargo test --workspace --locked
cargo clippy --workspace --all-targets --locked -- -D warnings
```

En Linux, `scripts/instalar-linux` instala Tamiz en tu cuenta. [Guía de prácticas](GUIA.md) · [Modelos](docs/modelos.md) · [Contrato del motor](contract/README.md) · [Comunicar un problema](https://github.com/danielpereztr/tamiz/issues)

Desarrollada por [Daniel Pérez-Troncoso](https://danielpereztr.github.io).
