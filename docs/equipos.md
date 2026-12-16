# Coordinación entre Sol y Opus

Usar la misma carpeta raíz en Codex y Claude Code. Este plan presupone un árbol de trabajo compartido. Revisar git status antes de empezar. No restablecer cambios ajenos ni usar git add global. Si se usan clones distintos, compartir el mismo commit del contrato antes de empezar la UI.

## 1 · Primer mensaje para GPT-6.2 Sol ligero en Codex

> Lee README.md, docs/ y contract/. Encárgate del backend Rust y del arranque de integración. Primero crea el workspace Cargo, los paquetes P0 con stubs compilables, vs-contract completo, un ejemplo de uso del trait y pruebas de ida y vuelta para los tres JSON. Fija dependencias y toolchain probados. Define la firma de entrada pública de vs-ui y conecta un stub en vs-desktop. Ejecuta las pruebas y publica docs/estado-sol.md con firmas, comandos, limitaciones y la línea CONTRATO P0 LISTO solo si compila. Avísame en ese momento. Continúa con vs-engine, el cableado real, pruebas de aceptación y benchmarks de P0. Respeta docs/equipos.md y no implementes la interfaz visual. Informa de los resultados medidos y pendientes.

Sol mantiene Cargo.toml y Cargo.lock raíz, toolchain, CI, contract/, vs-contract, vs-engine, vs-project y vs-desktop. Prepara dependencias gráficas comunes con Opus. Tras el aviso deja de editar vs-ui. Ofrece un comando de arranque real y otro de demostración con datos sintéticos. No incluir el simulador en el binario de distribución.

## 2 · Mensaje para Opus 5.5 en Claude Code

> Trabaja en la raíz de Tamiz. Lee README.md, docs/, contract/ y docs/estado-sol.md. Eres responsable de crates/vs-ui y docs/estado-opus.md. Si falta CONTRATO P0 LISTO, documenta el flujo y espera para editar Rust. Con el contrato listo, usa la firma publicada y crea la UI nativa Rust de P0 según docs/producto.md. Implementa un Engine simulado de pruebas que consuma los ejemplos compartidos, sin replicar cálculos. Implementa apertura de CSV, creación de pasos con ratón y teclado, conexiones, inspector de bloques, tabla paginada, resultado explicado, errores y cancelación. Prueba revisiones obsoletas, escalado y teclado. Integra con el binario real de Sol. Documenta comandos, capturas con datos sintéticos, resultados, dependencias solicitadas y bloqueos. No edites motor, contrato, lockfile ni raíz.

Opus usa cargo con --locked tras la preparación inicial. Si necesita dependencias nuevas, registrar petición para que Sol actualice los manifiestos coordinadamente. Cada modelo formatea únicamente sus paquetes mientras haya ediciones simultáneas.

## 3 · Integración

Ambos estados deben indicar fecha, revisión del contrato, cambios, pruebas ejecutadas con resultados, pendientes y próxima acción. Si una firma no encaja, Opus registra ejemplo de entrada, salida requerida y motivo en su estado. Sol actualiza contrato, ejemplos, pruebas y aviso antes de que Opus consuma el cambio. El usuario comunica el aviso entre herramientas si una sesión se ha detenido. Ninguno debe presumir que el otro puede leer su conversación.

Cuando ambos terminen, enviar a Sol lo siguiente.

> Lee ambos estados. Verifica el workspace integrado con cargo fmt --all -- --check, cargo clippy --workspace --all-targets --locked -- -D warnings, cargo test --workspace --locked y cargo build --release --locked. Ejecuta la referencia R y el recorrido P0 con el motor real. Corrige lo que corresponda a tu ámbito, documenta fallos de UI para Opus y repite tras las correcciones. Entrega un informe de aceptación con evidencia y pendientes. No avances a P1 hasta cerrar P0.

El responsable de producto valida en persona el recorrido y acuerda con docentes e informática los criterios de P1. Mantener un registro de decisiones con fecha, alternativas probadas, mediciones, decisión y condición para revisarla.
