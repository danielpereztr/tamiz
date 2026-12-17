# Contrastes de hipótesis

Abre **Ejemplos → Contraste de hipótesis** en la pantalla inicial y pulsa **Abrir proyecto**. También puedes abrir [contrastes.tamiz](../ejemplos/contrastes.tamiz) o empezar desde [los 13 registros originales](../ejemplos/contrastes.csv). Los datos son ficticios.

![Tres contrastes sobre la misma tabla. Welch compara las medias de A y B.](screenshots/contrastes.png)

## Comparar grupos

En Student, Welch, ANOVA, Mann–Whitney y Kruskal–Wallis, todas las filas comparten la escala horizontal. La marca negra indica la media en las tres primeras pruebas y la mediana en las dos últimas. La mediana es un resumen descriptivo. Las pruebas de rangos no contrastan en general la igualdad de medianas.

Con hasta 128 observaciones válidas en total, cada punto representa un dato. Los puntos cercanos se apilan y pueden superponerse si se agota el espacio. Pasa el ratón por un punto para ver su valor y cuántas veces se repite en su grupo. Con más observaciones, cada grupo tiene un histograma de 24 intervalos comunes. La altura representa la proporción dentro del grupo y todas las filas comparten la misma escala de frecuencias.

En las pruebas t, **Efecto** muestra la estimación y su intervalo de confianza bilateral en morado. La referencia de H₀ aparece en naranja. Con una alternativa unilateral, usa el valor p de esa dirección para decidir. En ventanas amplias puedes ver el efecto y la campana a la vez.

## Cómo leer la campana

En las pruebas t, la curva muestra qué valores del estadístico esperarías si H₀ fuera cierta. El punto negro marca el valor observado. El área azul representa el valor p. En una prueba bilateral se suman las dos colas. Las líneas naranjas marcan los límites de rechazo para el α elegido.

Por ejemplo, con 38 grados de libertad y α del 5 %, los límites bilaterales son −2,024 y 2,024. Si observas t = 0,086, el punto cae cerca del centro y p ≈ 0,932. Los datos no bastan para rechazar H₀. Eso tampoco demuestra que las medias sean iguales.

En Pearson y Spearman se muestra el estadístico t transformado. Dos proporciones, Mann–Whitney y Wilcoxon usan una aproximación normal y muestran z. El gráfico contiguo resume los datos observados.

## ¿Son las mismas personas?

- **Dos grupos distintos**. En Welch, conecta `antes` a X y `grupo` a Grupo. A tiene 6 personas y una media de 4,33. B tiene 7 y una media de 8,43. La diferencia A − B es −4,10. El intervalo bilateral del 95 % va de −6,77 a −1,42. La línea negra marca el valor nulo y el punto azul la estimación.
- **Las mismas personas en dos momentos**. La t pareada compara `antes` y `despues` dentro de cada fila. Invertir X e Y cambia el signo. Una fila sin alguna de las dos mediciones queda fuera.
- **Una respuesta sí o no por grupo**. Fisher cruza `exito` con `grupo`. Con estos datos da p = 0,1026. La aproximación de dos proporciones da p = 0,0483. Los recuentos son pequeños. Elige el método por el diseño del estudio y sus supuestos, antes de consultar los valores p.

## Elegir una prueba

| Pregunta | Método | Entradas |
| --- | --- | --- |
| ¿Difiere la media de un valor? | t de una muestra | X y media de referencia |
| ¿Cambia la medición por persona? | t pareada o Wilcoxon de rangos con signo | X e Y por persona |
| ¿Difieren dos medias independientes? | Welch, o Student si se justifican varianzas iguales | X y grupo |
| ¿Difieren varias medias? | ANOVA de un factor | X y grupo |
| ¿Difieren las distribuciones entre grupos? | Mann–Whitney para dos o Kruskal–Wallis para varios | X y grupo |
| ¿Difiere una proporción de una referencia? | Binomial exacta | X de 0 y 1, probabilidad entre 0 y 1 |
| ¿Difieren dos proporciones independientes? | Prueba z agrupada | X de 0 y 1, grupo |
| ¿Se asocian dos categorías? | χ² de independencia o Fisher exacta 2 × 2 | X e Y, una fila por observación |
| ¿Cambia una respuesta binaria por persona? | McNemar | X e Y de 0 y 1 |
| ¿Hay asociación lineal o monótona? | Pearson o Spearman | X e Y numéricas |
| ¿Difiere una varianza de la referencia? | χ² de una varianza | X y varianza positiva |
| ¿Difieren dos varianzas? | F de razón de varianzas | X, grupo y razón positiva |

Selecciona la tabla y abre **Operaciones → Contrastes**. Despliega **Ejemplo** para ver cuándo usar cada prueba. Elige una y conecta las variables.

En la t de una muestra, escribe la media de referencia en **H₀**. Puedes usar coma o punto decimal. Confirma con **Intro**, **Tab** o **Aplicar**. **Esc** descarta la edición. Alterna entre **Resultado** y **Datos de entrada** para comprobar qué observaciones estás analizando.

 Las comparaciones siguen el orden mostrado en el panel. Las categorías de los dos grupos se ordenan por nombre y los números de menor a mayor. En Fisher, la razón de momios es ad/bc para las cuatro celdas leídas por filas. Para recuentos agregados se necesitan los registros individuales.

## Leer el resultado

Fija α y la alternativa antes del análisis. Usa ≠ para detectar diferencias en cualquier dirección, o < y > para una dirección prevista. Tamiz compara p con α sin redondear. No rechazar la hipótesis nula no prueba igualdad. Los contrastes globales no determinan qué pares de grupos difieren. Cada nodo calcula una prueba individual sin ajuste por comparaciones múltiples.

Los intervalos mostrados son bilaterales, incluso con una hipótesis unilateral. Se ofrecen para las pruebas t, la binomial exacta, Pearson con al menos cuatro pares y las varianzas. Wilcoxon y Mann–Whitney usan aproximación normal ajustada por empates sin corrección de continuidad. Wilcoxon excluye las diferencias nulas respecto a la referencia. Spearman usa una aproximación t. Kruskal–Wallis usa χ² con ajuste por empates. Las pruebas z, χ² de independencia y McNemar no aplican corrección de continuidad. ANOVA, Kruskal–Wallis y χ² admiten hasta 128 niveles por factor.

## Comprobar los cálculos

Desde la raíz, ejecuta las comparaciones de [R](../contract/hypotheses.R) y el motor de Rust.

```sh
Rscript --vanilla contract/hypotheses.R | diff - contract/hypotheses.tsv
cargo test --locked -p vs-engine hypothesis_against_r
cargo test --locked -p vs-ui contraste
```

El primer comando compara el texto completo. La prueba de Rust admite una diferencia absoluta de hasta 1e-10 en los 43 valores p y comprueba cuatro intervalos de confianza.
