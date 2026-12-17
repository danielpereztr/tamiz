# Código · IA

El editor usa una sintaxis inspirada en R. Tamiz admite las funciones de **Sintaxis** y hasta 24 pasos por ejecución. Usa punto decimal, una operación por línea y `#` al inicio de los comentarios. El motor local calcula los resultados una vez que revisas y ejecutas los pasos. El proyecto guarda los nodos, sin las claves ni la conversación.

1. Abre una tabla. Marca uno o varios asistentes. Cada uno recibe una petición independiente al pulsar **Enviar consulta**. Prueba «Predice nota a partir de horas y practicas».
2. **ChatGPT** usa [Codex CLI](https://developers.openai.com/codex/auth/). Instálalo en el PATH del equipo, ejecuta `codex login` con ChatGPT y vuelve a abrir Tamiz. Se necesita un plan con acceso a Codex. La sesión efímera tiene un límite de dos minutos.
3. **Claude Desktop** utiliza la cuenta de la aplicación oficial. Pulsa **Copiar configuración MCP**. En [Claude Desktop](https://modelcontextprotocol.io/docs/develop/connect-local-servers), abre Ajustes → Desarrollador → Editar configuración. Integra la entrada `tamiz` en `mcpServers` conservando otros servidores. Reinicia Claude Desktop. Actualiza la ruta si mueves el ejecutable. Tras enviar en Tamiz pide en Claude «Usa tamiz_read y responde a mi consulta con tamiz_reply usando su id». Autoriza las herramientas. La petición local caduca en cuatro minutos. Los clientes MCP configurados con este servidor pueden leer las peticiones pendientes. Para respuesta directa dentro de Tamiz, elige API.
4. **API** admite claves en memoria o las variables `OPENAI_API_KEY`, `ANTHROPIC_API_KEY` y `OPENCODE_GO_API_KEY`. Para [OpenCode Go](https://opencode.ai/docs/console/harnesses/) escribe el identificador de un modelo habilitado para Chat Completions. Las APIs pueden tener coste adicional.
5. Pulsa **Editar propuesta** y revisa las variables y los supuestos antes de ejecutar. Cambiar la entrada puede descartar las propuestas. Cancelar descarta la respuesta, pero una petición ya enviada puede facturarse.

Cada proveedor recibe las instrucciones de sintaxis, tu pregunta, hasta 80 nombres y tipos de columnas y, si existe, el intercambio anterior con ese proveedor abreviado. Tamiz no adjunta filas. Evita introducir información confidencial en nombres o consultas. Codex y Claude Desktop aplican además sus propias instrucciones y límites.

## English

The editor supports the R-like functions listed under **Syntax**, up to 24 steps per run. Use decimal points, one command per line and `#` for comment lines. Review proposals with **Edit proposal** and run locally. Projects store nodes, excluding keys and conversations.

1. Select one or more assistants and send a question. Each selected provider receives a separate request. Try “Predict nota from horas and practicas”.
2. **ChatGPT** requires [Codex CLI](https://developers.openai.com/codex/auth/) on PATH. Use `codex login` with an eligible ChatGPT account and restart Tamiz. Ephemeral requests expire after two minutes.
3. **Claude Desktop** uses the official desktop account. Copy the MCP configuration. Under [Developer settings](https://modelcontextprotocol.io/docs/develop/connect-local-servers), edit the configuration and merge the tamiz entry into mcpServers. Restart Claude Desktop. Update the path if you move Tamiz. After sending in Tamiz, ask Claude to “Use tamiz_read and respond to my request via tamiz_reply with its id”. Approve the tools. Configured MCP clients can access pending requests for four minutes. Direct in-app calls require the API.
4. **API** accepts in-memory keys or the environment variables listed above. Enter an enabled Chat Completions model ID for OpenCode Go. Usage may incur charges even after cancellation.

Tamiz sends syntax instructions, your prompt, up to 80 column names and types and one abbreviated prior exchange per provider. It omits data rows. Keep confidential information out of names and prompts. Codex and Claude Desktop have their own context and usage limits.

Provider icons from @lobehub/icons-static-png 2.13.0 under the [MIT license](../crates/vs-ui/assets/providers/LICENSE).
