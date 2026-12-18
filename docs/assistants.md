# Chat y código

Desde el inicio pulsa **Generar datos con IA** o abre una tabla y selecciona **Chat**. En **Ajustes** elige el proveedor y el modelo. **Intro** envía y **Mayús+Intro** inserta una línea. Las preguntas cerradas admiten respuestas rápidas. Puedes copiar el Markdown original para conservar tablas y fórmulas.

1. Prueba «Genera 300 estudiantes simulados con horas de estudio y una nota que aumente con las horas». Tamiz genera hasta 10 000 filas y 30 columnas localmente a partir de una receta con semilla. Si ya hay datos, la nueva tabla queda en **Datos → Otras tablas**. Cada tabla se guarda por separado.
2. Con la tabla abierta, pide «Calcula los cuartiles de la nota y explícame qué indican». Pulsa un resultado para abrir su nodo. Un asistente puede añadir varios pasos juntos. Usa **Deshacer** para retirarlos. Con varios asistentes se revisan las propuestas.
3. Para trabajar sin enviar información abre **Código sin IA** con una tabla cargada. El editor admite hasta 24 comandos de Tamiz inspirados en R. No ejecuta scripts de R ni del sistema.

## Conexiones y consumo

- **ChatGPT** usa Codex CLI. Inicia sesión en el navegador cuando Codex lo solicite. Tamiz muestra los niveles de esfuerzo compatibles del catálogo de Codex y la cuota restante por ventana si está disponible. Automático deja la decisión al cliente. El porcentaje de cuota es independiente del contador de tokens.
- **Claude** admite la clave API y el puente MCP. Con Claude Desktop usa **Copiar configuración MCP** y añade la entrada a tu configuración. En Linux con Claude Code instalado, ejecuta `tamiz-claude` o `./tamiz-claude` desde la carpeta extraída. En Windows ejecuta `claude --plugin-dir ./claude` desde la carpeta de Tamiz. Inicia sesión en Claude y usa `/tamiz:responder` para atender la petición pendiente. El puente requiere interacción en Claude.
- **API** acepta claves en memoria o las variables OPENAI_API_KEY, ANTHROPIC_API_KEY y OPENCODE_GO_API_KEY. OpenCode Go consulta los modelos compatibles al conectarse. El contador de sesión suma los tokens comunicados por el proveedor. No calcula costes ni saldos de terceros.

Los proveedores seleccionados pueden recibir tu pregunta, contexto reciente, nombres y tipos de hasta 80 variables, estadísticas agregadas de la vista previa, operación seleccionada, código y resultados. Los nombres, etiquetas y filtros pueden contener información sensible. Revisa los permisos antes de usar datos reales. **Nuevo chat** borra el historial local del chat y conserva los nodos.

## English

Choose **Generate data with AI** at launch or open **Chat** with a dataset. Enter sends and Shift+Enter inserts a newline. Click an answer or write your own. Copy Markdown preserves tables and equations.

1. Ask “Simulate 300 students with study hours and a grade positively related to hours.” Tamiz generates up to 10,000 rows and 30 columns locally from a seeded recipe. Additional tables appear in **Data → Other tables**. Save each table separately.
2. Open that table and ask “Compute grade quartiles and explain them.” Click a result to inspect its node. One assistant can add steps directly. Undo removes the batch. Multiple assistants propose changes for review.
3. **Code without AI** accepts up to 24 R-style Tamiz commands offline. It does not execute arbitrary scripts.

ChatGPT uses Codex CLI login. Supported reasoning levels and remaining quota come from Codex. Auto uses the client default. Session tokens count reported usage, not monetary balances. OpenCode Go loads compatible models when connected. Enter API keys in memory or use OPENAI_API_KEY, ANTHROPIC_API_KEY or OPENCODE_GO_API_KEY.

For Claude Desktop merge the copied MCP settings into your configuration. With Claude Code installed, run `./tamiz-claude` on Linux or `claude --plugin-dir ./claude` on Windows from the extracted folder. Sign in through Claude and run `/tamiz:responder` to handle the pending request.

Selected providers may receive prompts, recent context, up to 80 column names and types, aggregate preview statistics, selected operation, code and computed results. Labels and filters may contain sensitive information. Check permissions before using real datasets. New chat clears local chat history and preserves nodes.
