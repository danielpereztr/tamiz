# Tamiz

**English** · [Español](README.es.md) · [Download 0.0.7](https://github.com/danielpereztr/tamiz/releases/tag/0.0.7)

Tamiz is a desktop app for building statistical analyses by connecting data, variables and models. Follow a row through a filter, compare two branches, or connect several predictors to a regression and inspect the coefficients. Calculations run locally in Rust.

![Two branches compare the mean before and after filtering. The inspector explains which rows were excluded.](docs/screenshots/mean.png)

## Survival analysis

Open `ejemplos/supervivencia.csv` and choose **Models → Survival**. Connect `meses` (time) and `evento` (1 for event and 0 for censoring). Compare the two groups with log-rank or fit an adjusted Cox model with `grupo` and `edad`. Run `Rscript contract/survival.R` for reference results.

## Code and optional AI

In **Chat**, ask “What is regression?” or “Calculate the mean of horas”. One assistant can add nodes directly and you can undo the batch. Ask for a calculation and an explanation, then click a result to inspect its node. [Chat guide](docs/assistants.md#english).

Open `ejemplos/prediccion.csv`, select the table and open **Chat → Code without AI**. Try these commands offline without R or an account.

```r
filter(horas > 0)
lx <- log(horas)
mean(lx)
lm(nota ~ lx + practicas)
```

The filter excludes two zeros before taking the logarithm. Both analyses use the transformed table. Choose **Run steps** to create the nodes, then **Undo** to remove them together. Select the regression and return to Parameters to copy the chart. The coefficient table shows significance stars.

[Connect ChatGPT, Claude and OpenCode Go](docs/assistants.md#english) · [Panel preview in Spanish](docs/screenshots/studio.png)

## Download and run

| Platform | Portable package | After extracting the entire archive |
| --- | --- | --- |
| Windows x64 | [Download ZIP](https://github.com/danielpereztr/tamiz/releases/download/0.0.7/Tamiz-0.0.7-windows-x86_64.zip) | Open `Tamiz.exe`. |
| Linux x86-64 | [Download tar.gz](https://github.com/danielpereztr/tamiz/releases/download/0.0.7/Tamiz-0.0.7-linux-x86_64.tar.gz) | Open a terminal in the extracted folder and run `./Tamiz`. |

Keep the **ejemplos** folder next to the executable. Choose **English** on the welcome screen to switch from Spanish. Both builds require OpenGL. The Linux build targets recent systems with glibc 2.39 or later. We tested the Windows build under Wine. Native Windows testing is still pending.

## Connections and neural networks

Select **Dark mode** on the welcome screen or under **More**. Drag an original variable and a transformed variable to X and Y in either order. Branches that preserve the same source rows can be aligned without a key. Independently filtered branches need a common key that uniquely identifies each observation.

![Regression using a transformed outcome in dark mode](docs/screenshots/ramas-dark.png)

Click **×** beside an input in the model inspector to disconnect it. Add a separate node to try a different model. Under **Neural network → Weights and biases**, select a layer to explore its neurons. Expand **Standardization** to see the scales. **Explanation** describes how to interpret the weights.

![Weights and biases for the second hidden layer](docs/screenshots/red-pesos.png)

## Try it in one minute

1. Expand **Examples** and select **How does filtering change the mean?** Each correct answer earns two points. The five rows give 2, 4, missing, 6 and 8 points.
2. Select the filter. With a threshold of 4, the lower branch averages 4, 6 and 8. The result is **6**. The upper branch still averages all four observed scores, giving **5**.
3. Set the threshold to 6. The lower mean becomes **7**. Click **See why they were excluded** to distinguish a missing score from one below the threshold.
4. Try 10. No rows qualify, so the mean is undefined. Restore the threshold or press **Ctrl+Z**.

## Join and clean tables

1. Open `participantes.csv` and `seguimiento.csv` together from the examples folder. Use **Data → Add tables…** for more files. For Excel, select a sheet and range per file.
2. With participantes active, choose **Join tables** and match `id` to `id`. You get four rows. ID 001 has two visits and 004 has no matching record (`match_id = 0`). **Matching rows only** returns three rows. Empty IDs never match. Multiple matches require explicit permission to repeat rows.
3. Choose **Convert to number** and select `peso`. Correct `7O` to `70` or mark it missing. Each correction applies to every occurrence of the same text. Use `peso_num` for calculations and keep `peso` for comparison.

Each operation creates an independent snapshot of the source data. Save each table separately with Ctrl+S.

## Import a spreadsheet

Open **ejemplos/encuesta.xlsx** with **Ctrl+O** or drag the workbook into Tamiz. Choose a sheet, then drag across the grid or type `B2:Q55`. Click a cell to read its full value above the grid without changing the range.

![Excel preview with sheet, cell range, header and decimal controls](docs/screenshots/excel-en.png)

- **Use first row as column names** gives 53 data rows and 16 columns. Turn it off for 54 rows with column names B through Q.
- Choose comma or point for decimals. Native Excel numbers keep their precision. Recalculate and save formulas in Excel before importing. Tamiz reads saved results and does not run macros.
- For CSV, use UTF-8, unique headers, comma-separated fields and a decimal point. Leave missing values empty.

## Fit a model and keep the predictions

Open **ejemplos/regresion.tamiz** and click **Open Project**. Select the linear regression node.

![Two predictors enter X, the target enters Y and coefficient estimates appear below the graph](docs/screenshots/reg-en.png)

1. Follow `horas` and `practicas` to the same **X** input. The outcome `curva` enters **Y**. To build this yourself, add **Select variables** and drag the desired outputs onto the model.
2. Read the coefficients, standard errors and p-values below the graph. **Regression summary** reports fit on 128 training rows. Check the prediction errors on the 32 held-out rows separately.
3. Choose **New empty table** and connect the prediction and the original variables you want. Select that table and export it. See **ejemplos/construir-tabla.tamiz** for a finished example.

For two filtered branches, match observations using a shared unique numeric key, such as a year. Check that each branch has one observation per year in the same units. Equal row counts alone do not establish a match.

## Hypothesis tests

On the welcome screen, choose **Examples → Hypothesis test** or load [contrastes.tamiz](ejemplos/contrastes.tamiz). Compare two independent groups with Welch’s t-test, two measurements per person with a paired t-test, or binary outcomes with Fisher’s exact test. Select a node and choose **Explanation** to review its assumptions.

The same node supports 17 tests for means, proportions, categorical variables, ranks, correlations and variances. Pick the direction and significance level before inspecting results. Intervals are two-sided. The p-values are unadjusted for multiple testing. [Worked example and method details in Spanish](docs/contrastes.md).

![Welch’s test showing individual observations, the mean difference and its confidence interval, and the p-value](docs/screenshots/contrastes.png)

## Save or share

**Ctrl+S** saves the imported data, connections, settings and layout in a `.tamiz` project. Results are recomputed when it opens. **The project contains the original imported data in plain text, including rows and columns you filtered out.** To share a subset, export the final table instead.

| Task | Requirements |
| --- | --- |
| Import Excel or CSV, calculate, copy to Word or Excel, export CSV | Included |
| Export R data (`.rds`) | R with `Rscript` on PATH |
| Export Excel (`.xlsx`) | R and `writexl` |
| Export Stata (`.dta`) or SPSS (`.sav`) | R and `haven` |

## Build from source

Install Rust through rustup. The repository pins the toolchain in [rust-toolchain.toml](rust-toolchain.toml). Run these commands from the repository root.

```sh
cargo run --release --locked -p vs-desktop
cargo test --workspace --locked
cargo clippy --workspace --all-targets --locked -- -D warnings
```

On Linux, `scripts/instalar-linux` installs Tamiz for the current user. [Packaging script](scripts/releases) · [Engine contract](contract/README.md) · [Model notes in Spanish](docs/modelos.md) · [Report an issue](https://github.com/danielpereztr/tamiz/issues)

Developed by [Daniel Pérez-Troncoso](https://danielpereztr.github.io).
