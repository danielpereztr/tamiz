# Tamiz · Piloto Linux

Extrae el paquete completo en una carpeta y ejecuta **Tamiz**. Conserva la carpeta `ejemplos` junto al programa. El programa empaquetado incluye el motor. Para exportar a RDS necesitas Rscript. Para Excel requiere además writexl y para Stata o SPSS requiere haven. Necesitas un escritorio Linux compatible con la arquitectura del paquete, OpenGL, bibliotecas del sistema y un selector de archivos del escritorio.

1. Abre **¿Cómo cambia la media al filtrar?**. Comprueba las medias de 5 y 6. Cambia el umbral a 6 y comprueba que la segunda media pasa a 7.
2. Pulsa **Ver por qué se excluyeron**. Distingue la fila sin puntuación de las que quedan por debajo del umbral. **Gráfico** representa solo la página visible. Selecciona una observación y pulsa **Ver en tabla**.
3. Pulsa **Ctrl+S** y elige una ubicación y un nombre terminado en `.tamiz`. Este archivo contiene una copia de todas las columnas y filas originales en texto sin cifrar, incluidas las descartadas. Usa datos sintéticos o autorizados y comprueba el contenido antes de compartir. Para comunicar solo el resultado usa las acciones de copia.
4. Cierra y abre el archivo con **Ctrl+O**. Revisa la tabla y pulsa **Abrir proyecto**. Comprueba los parámetros y resultados. El historial de deshacer no se guarda.

El paquete incluye `ejemplos/medias.tamiz` con las dos medias después de subir el umbral a 6.

Para el equipo de soporte, ejecutar `./Tamiz --demo` desde la carpeta descomprimida debe devolver una media de 6 sobre 3 observaciones. Antes de distribuir, verificar el paquete en los equipos reales, el selector de archivos, permisos, accesibilidad y la política local de datos. El paquete no está firmado.

## Conectar variables

1. En **Filtrar filas**, usa **+ Añadir condición** para exigir que se cumplan todas las condiciones. Por ejemplo, selecciona un país y una unidad de medida.
2. En **Elegir variables**, conserva el año si vas a comparar dos países. Crea una **Regresión lineal** y arrastra las variables a X e Y en cualquier orden. Si proceden de ramas distintas, revisa la clave de emparejamiento.
3. Haz doble clic en una entrada de la regresión o en una columna de la tabla para darle un nombre local. En **Nombres de las conexiones** puedes elegir cada predictora por separado. **Restaurar original** recupera su nombre inicial.

## Modelos y resultados

1. En **Operaciones → Modelos**, elige una tarjeta y conecta las variables. **Red neuronal** permite activar una segunda capa oculta en Parámetros.
2. Selecciona un nodo de análisis, pulsa **Ctrl+C** y luego **Ctrl+V**. La copia conserva sus entradas en la misma tabla. **Ctrl+Z** deshace el pegado. Dentro de un cuadro de texto los atajos editan texto.
3. Al seleccionar una regresión lineal, **Coeficientes** muestra la estimación, el error típico, la prueba t bilateral, el valor p y el intervalo de confianza del 95 %. La tabla se puede copiar a Word o Excel. **Datos y predicciones** recupera las filas.
4. Abre `ejemplos/iris.tamiz` para clasificar tres especies con cuatro medidas. Los 150 registros proceden del conjunto `datasets::iris` de R. La matriz cruza especies observadas por filas y predichas por columnas.

Cada quinta observación completa se reserva para validación. Para reproducir los coeficientes en R o Stata utiliza las mismas filas de entrenamiento y el mismo orden. Esta partición no simula un pronóstico temporal.
