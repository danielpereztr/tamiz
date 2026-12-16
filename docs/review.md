# Tamiz · Initial review, 12 December 2026

Historical baseline. The [current pilot](piloto.md) adds portable projects, a linked page chart, row-level exclusions and a Linux package. Questions 3 and 10 below describe the earlier build.

“Que las transformaciones, fórmulas y procesos se programen de forma visual.” My interpretation is that a student should change one decision and explain which people now count and why the answer moved. An experienced analyst should be able to inspect and reuse the exact same calculation.

## What to question, ranked

1. **Can someone explain the result?** Five rows give four valid scores. Show both groups before asking a beginner to assemble a graph.
2. **Can we trust the denominator?** A mean of 6 can hide lost rows. Reconcile included, excluded and missing counts on every import test.
3. **Can someone resume a lesson?** No. A copied table is useful for reporting but cannot reproduce a decision. [jamovi](https://www.jamovi.org/getting-started.html) bundles data, analysis and results. Decide whether students may share raw data before copying that approach.
4. **Does the first view need the editor?** Only after there is data. The old view offered toolbar, side panel and canvas routes to opening a file.
5. **How will we know a class can use it?** Count independent completions and explanations of the denominator. There are no student observations here. A potential population of 50,000 is not a load test.
6. **Are the alternatives comparable?** Side-by-side model scores need the same response and validation cases. The comparator does not enforce that. Do not rank models on the scores alone.
7. **Does a graph help everyone?** Keep the keyboard list. At 480 × 300 logical points the whole graph and inspector cannot both stay readable.
8. **Does one example cover university data?** No. Numeric, comma-separated files exclude many spreadsheets with categories, semicolons or decimal commas. Ask for anonymized course files before expanding the parser.
9. **Which complexity earns its place?** Keep cancellation and revision checks. Tests cover late results. Share immutable column metadata across history and borrow nodes while drawing. Deleting the queue without a latency test would trade evidence for fewer lines.
10. **Can this be installed independently?** The launcher runs Cargo and bundled examples refer to the source tree. A release build here does not demonstrate a relocatable installation.

## Ten directions, from small changes to a different product

1. Edit toolbar labels. Cheap, leaves the empty editor.
2. Show only import and examples at launch. Implemented.
3. Open an editable example in the existing editor. Implemented without a second calculation engine.
4. Compare a filtered and an unfiltered answer. Implemented as two ordinary branches.
5. Select rows in one view and highlight them throughout, as in [CODAP](https://codap.concord.org/how-to/select-data-in-a-graph/). Useful for tracing exclusions.
6. Make excluded rows a separate output like [Orange](https://orangedatamining.com/widget-catalog/transform/selectrows/). Adds a branching decision to each filter.
7. Start from a spreadsheet selection and generate the graph. Faster for familiar tasks, harder to explain order.
8. Package reusable subgraphs like [KNIME components](https://docs.knime.com/ap/latest/analytics_platform_components_guide/index.html). Wait for repeated real workflows.
9. Make a replayable assignment the main document. Best next candidate if coursework is the priority.
10. Replace the editor with a tutoring environment that asks for a prediction first. Test this with a teacher on paper before adding another mode.

I chose 2–4 because the same five rows show how a filter changes the group being described without new statistical operations. [GAISE](https://www.amstat.org/docs/default-source/amstat-documents/2005gaisecollege_full.pdf) motivates active exploration. [Progressive disclosure](https://www.nngroup.com/articles/progressive-disclosure/) supports delaying secondary controls. Neither proves students prefer this implementation.

## Evidence and limits

- [Earlier view](../crates/vs-ui/capturas/revision/antes.png), [current desktop view](../crates/vs-ui/capturas/revision/inicio.png), [compact view](../crates/vs-ui/capturas/revision/compacta.png), [editable example](../crates/vs-ui/capturas/revision/ejemplo-editable.png). The earlier capture uses the path-entry harness. The new one supplies a test file picker. This was not a blinded study.
- The example uses the real Rust engine. Scores 2, 4, missing, 6, 8 give 20 / 4 = 5. At cutoff 4, 18 / 3 = 6. At cutoff 6, 14 / 2 = 7. At 10 the selected group is empty. The independent reference is [reference.R](../contract/reference.R).
- An exploratory R run with seed 20261212 generated 100 one-column CSVs of 150 rows each. Each used a sample with replacement from NA and quarter units from −20 to 25, with another 1–50 positions set to NA. The first file originally lost all three blank records. After correction all 100 agreed with R for included, missing and rejected counts, sum and mean within 1e-12. The experiment used a temporary integration harness. The permanent regression test covers blank records, quoted fields, fragmented reads and irregular widths.
- Seven alternating release runs per reader on 500,000 identical four-field rows in memory gave median parsing times of 18.626 ms before and 24.265 ms after. This is a parser cost, not application startup or whole-file import time.
- The canvas file fell from 956 to 862 lines. All UI Rust files including tests grew from 12,843 to 12,922 lines. The interface got simpler. The repository did not shrink by half.
- The screenshot harness covers five scenes at two pixel sizes and two zoom levels. It constructs the workflow at normal zoom before changing scale. A simulated picker cannot verify the native file chooser. Clipboard HTML passed in an isolated display. Microsoft Office, other operating systems, assistive technology and classroom use remain unverified.

## First pilot

Give someone the five-row file and ask them to predict what happens at cutoffs 6 and 10. Ask which row was missing and which was rejected at 4. Record the first point they need help. Repeat with their own course data. If they cannot explain why 5 and 6 are both correct, investigate that before adding models.
