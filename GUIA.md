# Tamiz

Construye un análisis en Rust y sigue las filas desde el CSV hasta el resultado. La aplicación de escritorio funciona en local. Guarda con **Ctrl+S** y vuelve a abrir con **Ctrl+O**. Puedes copiar resultados a Excel y Word desde el inspector y desde **Más → Comparar resultados**.

## Instalación y preferencias

En Linux ejecuta `scripts/instalar-linux` para instalar el programa en tu cuenta y asociarlo con los archivos `.tamiz`. Comprueba la versión con `~/.local/bin/tamiz --version`. Puedes cambiar el idioma desde la pantalla inicial o el menú **Más**. **Acerca de Tamiz** muestra la versión, el historial y la web de [Daniel Pérez-Troncoso](https://danielpereztr.github.io).

## Primera práctica

Ejecuta `scripts/tamiz` desde este repositorio con Rust y Cargo instalados. Abre **Ejemplos** y pulsa **¿Cómo cambia la media al filtrar?**. Cada acierto vale dos puntos. Cambia el umbral de 4 a 6 y comprueba por qué una media pasa de 6 a 7 y la otra se queda en 5. Con 10 no queda ningún caso. [Ver las dos ramas](crates/vs-ui/capturas/revision/ejemplo-editable.png).

Para tus propios datos, abre o arrastra un CSV UTF-8 con números y texto con cabeceras únicas, separador coma y punto decimal. Deja vacías las celdas ausentes. Revisa la importación antes de aceptarla. Las columnas con texto se conservan como categorías, incluidas las fechas escritas como texto. En **Filtrar filas** elige la columna y su etiqueta. En datos de Eurostat, selecciona una sola unidad antes de resumir los valores.

## Cruzar y limpiar tablas

1. Selecciona juntos `participantes.csv` y `seguimiento.csv` de la carpeta de ejemplos. Para incorporar más archivos usa **Datos → Añadir tablas…**. En Excel elige una hoja y un rango por archivo.
2. Con participantes como tabla activa, elige **Cruzar tablas** y empareja `id` con `id`. Obtendrás cuatro filas. A 001 le corresponden dos visitas y 004 queda sin visitas registradas (`match_id = 0`). **Solo filas con coincidencia** devuelve tres filas. Los ID vacíos nunca coinciden. Si hay varias coincidencias por ID, debes permitir explícitamente que se repitan filas.
3. En **Convertir a número**, selecciona `peso`. Corrige `7O` por `70` o márcalo como ausente. La corrección afecta a todas las apariciones del mismo texto. Usa `peso_num` en los cálculos y conserva `peso` para comprobar los cambios.

Cada operación crea una copia independiente de los datos de partida. Guarda cada tabla que quieras conservar por separado con Ctrl+S.

## Abrir Excel

Pulsa **Abrir Excel, CSV o proyecto** o arrastra un libro a la ventana. Selecciona la hoja, arrastra sobre las celdas o escribe un rango como `B2:Q55`. Cambia **Primera fila como nombres de columna** según tu tabla. Con esta opción activada, ese rango contiene 16 columnas y 53 filas de datos. Desactivada, contiene 54 filas y los nombres van de B a Q. Puedes probarlo con [la encuesta de ejemplo](crates/vs-ui/tests/encuesta.xlsx).

Tamiz lee los valores guardados en el libro. Para actualizar los resultados de fórmulas, recalcula y guarda el libro antes de abrirlo. Las macros no se ejecutan. El proyecto `.tamiz` guarda la selección importada y se puede reabrir sin el libro original.

## Conectar variables

Abre [variables.tamiz](ejemplos/variables.tamiz). En las 81 filas, `curva` es el cuadrado de `entrada`. Su covarianza es cero porque las dos mitades de la parábola se compensan. Arrastra **recta** desde **Elegir variables** hasta **Y** de la covarianza. El resultado pasa a 16,605. La otra rama sigue ajustando la recta Y = 2 + 3X. [Ver el lienzo](crates/vs-ui/capturas/revision/ejemplo-variables.png).

1. Desde una tabla añade **Elegir variables** y marca las que quieras conservar. Usa **Transformar** para crear una columna y añade el análisis después de esa transformación.
2. Conecta las salidas a las entradas del análisis. Si hay más de ocho variables, pulsa **Ver las … variables** al pie de la tarjeta para desplegar todos los conectores. También puedes arrastrar variables desde Parámetros. En una regresión lineal arrastra las predictoras al mismo punto **X** y la variable predicha a **Y**.
3. Para apilar medidas repetidas usa **De ancho a largo**. Marca las medidas y deja sin marcar el identificador. Se conserva una fila por medida, incluso cuando falta su valor. El inspector indica a qué medida corresponde cada código.
4. Si necesitas otro CSV, en la revisión pulsa **Añadir como otra tabla**. Desde **Datos** arrástralo al lienzo para cambiar de análisis. Cada tabla tiene su propio historial y se guarda por separado. En un mismo análisis puedes cruzar ramas por una clave numérica común que identifique cada fila, como el año. Si hay varias unidades, filtra ambas ramas por la misma unidad.

## Regresión con varias predictoras

Abre [regresion.tamiz](ejemplos/regresion.tamiz). Las variables `horas` y `practicas` comparten la entrada azul. La variable que se quiere predecir, `curva`, entra por el punto rosa. La tabla de origen la determina la conexión anterior.

- **Resumen de regresión** muestra el ajuste y la incertidumbre de los coeficientes sobre las 128 filas de entrenamiento. Las 32 restantes se usan para evaluar la predicción. [Ver resumen](crates/vs-ui/capturas/revision/resumen-regresion.png).

## Construir y exportar una tabla

Abre [construir-tabla.tamiz](ejemplos/construir-tabla.tamiz) para ver cómo se combinan dos variables originales y una predicción. [Ver las conexiones](crates/vs-ui/capturas/revision/construir-tabla.png).

1. En un modelo pulsa **Nueva tabla vacía**. También puedes añadir **Construir tabla** desde Operaciones o soltar una variable en el fondo del lienzo para empezar con ella.
2. Arrastra las salidas de **Elegir variables** y la predicción a **Conectar variable**. Desde **Datos** puedes recuperar columnas del CSV omitidas antes de ajustar el modelo. Si cambiaste de ancho a largo, solo están disponibles las variables que conserva la nueva tabla.
3. En Parámetros puedes cambiar el orden y desconectar columnas. Pulsa **Mostrar menos** para plegar la tarjeta sin perder columnas ni conexiones.
4. Selecciona un nodo y pulsa **Exportar**. Elige CSV, Excel (.xlsx), R (.rds), Stata (.dta) o SPSS (.sav). Los nodos de tabla exportan todas sus filas y columnas de salida, incluidos los valores calculados. Un modelo exporta sus columnas de entrada y sus predicciones. Para compartir solo ciertas variables, exporta el nodo **Construir tabla**. Los nodos estadísticos exportan el resultado, el número de casos y los ausentes.

El [CSV de ejemplo](ejemplos/tabla-exportada.csv) contiene 160 filas con horas, predicción y curva. El formato usa coma como separador, punto decimal y campos vacíos para ausentes.

En **Calcular columna** se genera solo la variable nueva. Arrastra otra variable de entrada a la tarjeta o marca **Incluir otras variables** para conservarla. Los proyectos antiguos mantienen su selección original.

Para Excel se necesita R con `writexl`, para Stata y SPSS se necesita R con `haven` y para RDS basta con `Rscript`. La exportación CSV y los cálculos se ejecutan directamente en Rust. Los formatos con restricciones en los nombres de las columnas conservan el nombre original como etiqueta cuando es posible.

## Proyectos y gráficos

Abre [medias.tamiz](ejemplos/medias.tamiz) y pulsa **Abrir proyecto**. Al seleccionar el filtro, **Ver por qué se excluyeron** recupera su entrada con el motivo por fila. **Gráfico** enlaza los puntos de la página visible con sus filas originales. Para ver el umbral usa la variable filtrada en Y. [Ver captura](crates/vs-ui/capturas/revision/grafico.png).

**Cada proyecto contiene todos los datos originales sin cifrar**, incluso si una rama descarta filas o columnas. El archivo guarda los parámetros aplicados y las posiciones del lienzo. Los resultados se recalculan al abrir. Para compartir solo una tabla usa **Copiar resultado**.

## Piloto Linux

Ejecuta `scripts/paquete-linux` en la máquina de compilación. El paquete permite [probar en otro equipo](docs/piloto.md) sin instalar Cargo. No se ha certificado su compatibilidad con el parque universitario.

## Desarrollo

Ejecuta `cargo test --workspace --locked` y `cargo clippy --workspace --all-targets --locked -- -D warnings`. Compara `cargo run --locked -p vs-desktop -- --demo` con `Rscript --vanilla contract/reference.R`. R solo se usa como referencia.

El [contrato](contract/README.md) define los datos que intercambian la interfaz y el motor. La [revisión de producto](docs/review.md) distingue lo probado de lo pendiente. Los planes de entrega y los partes de los equipos son históricos. El [despliegue universitario](docs/validacion.md) sigue pendiente de validación.

## Supervivencia

Abre `ejemplos/supervivencia.csv`. Son datos simulados de 160 personas. Cada fila contiene meses de seguimiento, evento (1 si ocurrió, 0 si acabó el seguimiento sin observarlo), grupo y edad.

En **Operaciones → Modelos → Supervivencia**, conecta las columnas desde **Elegir variables** o usa los selectores de parámetros. También puedes ejecutar los tres análisis en Código.

```
select(meses, evento, grupo, edad)
km(meses, evento)
logrank(meses, evento, grupo)
cox(meses, evento, grupo, edad)
```

- **Kaplan–Meier** estima la probabilidad de continuar sin evento. Pasa el puntero por la curva para consultar el intervalo de confianza.
- **Log-rank** compara dos grupos. Las medianas del ejemplo son 9 y 21 meses. Hasta el mes 36, el tiempo medio sin evento (RMST) es 12,21 y 19,56 meses, respectivamente. Fíjate en las personas en riesgo antes de interpretar el final de las curvas.
- **Cox** admite de 1 a 12 covariables numéricas. Codifica categorías con indicadores y deja una categoría de referencia. El HR de grupo es 0,486 al ajustar por edad. La C de Harrell mide la concordancia en la misma muestra. Para evaluar generalización hacen falta datos independientes.

Los tres métodos excluyen filas incompletas para sus variables. Se asume una observación por persona y censura por la derecha. Comprueba el supuesto de riesgos proporcionales por separado. Tamiz no lo verifica automáticamente.

Prueba en el chat «Analiza el tiempo hasta el evento. Evento 1 significa que ocurrió y 0 indica censura. Compara los grupos y ajusta por edad. Explica los resultados y sus limitaciones».
