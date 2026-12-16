# Arquitectura propuesta

## Límites del espacio de trabajo Cargo

| Paquete en crates/ | Responsabilidad | Dependencias internas |
|---|---|---|
| vs-contract | Tipos, eventos, comandos, errores, trait Engine, serialización serde | Ninguna |
| vs-engine | Importación, validación, planificación, ejecución, caché y trabajadores | vs-contract |
| vs-project | Documento, versiones, migraciones y guardado desde P1 | vs-contract |
| vs-ui | Lienzo, inspector, tablas, ayuda, estado de edición y motor simulado solo para pruebas | vs-contract |
| vs-desktop | Binario, configuración, selector de archivos e inyección del motor | vs-engine, vs-ui, vs-contract y desde P1 vs-project |

Un proceso, comunicación tipada por canales acotados. El hilo gráfico solo edita el documento y presenta resultados. El motor nunca toca widgets. El binario conecta las implementaciones. No duplicar tipos ni hacer cálculos estadísticos en la interfaz. Mantener posición de tarjetas, zoom, selección y formato decimal fuera del grafo computacional.

## Decisiones que requieren medición

1. Probar eframe/egui 0.38 con navegación por teclado, escalado, lector de pantalla, lienzo de 100 nodos y equipos sin aceleración dedicada. Usar widgets estándar cuando sea posible y alternativa de lista accesible para el lienzo. Si falla un requisito esencial, comparar otro toolkit Rust antes de expandir la UI.
2. En P0 usar csv y columnas contiguas con máscara de validez, compartidas por referencia mediante Arc. Procesar por bloques, proyectar columnas y representar filtros por índices o máscaras. Evitar copias por tarjeta, serialización masiva y materialización por fila. Comparar con Polars lazy antes de P1 en filtro, agrupación y memoria pico. Adoptarlo solo si demuestra una ventaja que justifique dependencias, compilación y distribución. Registrar mediciones y elección.
3. Planificar el grafo acíclico en orden topológico. Invalidar solo descendientes afectados. Clave de caché por identidad de datos, operación, parámetros normalizados, versión de método y claves de entradas. Nunca por posición visual. Caché LRU con presupuesto en bytes. Al exceder memoria estimada liberar derivados, procesar por bloques cuando sea viable o devolver RESOURCE_LIMIT antes de agotar el equipo.
4. Limitar trabajadores y colas. Comprobar cancelación entre bloques, agrupar cambios rápidos, priorizar el último trabajo y evitar paralelismo anidado. Fusionar operaciones cuando conserve los recuentos intermedios. Usar orden estable de reducción, comparar resultados con distintos números de hilos. Toda aproximación futura requiere aviso, método y error estimado. Las vistas previas nunca alimentan estimaciones.
5. Tablas virtualizadas, dibujo limitado a nodos visibles, gráficos agregados para pantalla. No recalcular en cada fotograma. Medir importación, cálculo, espera y renderizado por separado en release.

## Documento reproducible P1

Archivo JSON .tamiz versionado con grafo, parámetros, disposición, referencias relativas a datos, huella SHA-256, opciones de lectura, versiones de aplicación y métodos, semillas cuando proceda. Sin datos incrustados ni resultados persistentes por defecto. Guardar con temporal en el mismo directorio y reemplazo seguro. Conservar original al migrar. Rechazar versiones futuras con explicación. Probar cierres inesperados y rutas con tildes.

Al abrir un proyecto externo validar tamaño, profundidad, nodos y referencias antes de reservar recursos. Solicitar vinculación explícita de fuentes externas, bloquear acceso automático a red y rutas fuera de la carpeta. Si la huella cambia, mostrar diferencia y pedir decisión antes de recalcular. Nunca ejecutar scripts de proyectos. No registrar filas ni rutas personales. Revisar exportación de campos interpretables como fórmulas por hojas de cálculo. Incluir procedencia, método, exclusiones y precisión en informes.
