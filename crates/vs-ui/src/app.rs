//! Aplicación: estado de edición, paneles, atajos y diálogos.

use crate::documento::{Dataset, Disposicion, Documento, Historial, Operacion, PasoId};
use crate::errores::{self, Accion};
use crate::formato::Formato;
use crate::iconos::{self, Icono};
use crate::sesion::{EstadoMotor, EstadoPaso, Importacion, Sesion};
use crate::textos::{t, tf};
use crate::{biblioteca, catalogo, datos, ficha, inspector, lienzo, tabla, tema};
use eframe::egui::{self, Id, Key, KeyboardShortcut, Modifiers, Rect, RichText, Ui};
use std::collections::HashMap;
use std::path::PathBuf;
use std::time::{Duration, Instant};
use vs_contract as c;

pub type SelectorExportacion = Box<dyn FnMut(&str) -> Option<PathBuf>>;

/// Opciones de arranque que puede aportar el binario.
#[derive(Default)]
pub struct Opciones {
    /// Selector de archivos nativo (vs-desktop). Sin él se escribe la ruta.
    pub exportar_csv: Option<SelectorExportacion>,
    pub guardar_como: Option<Box<dyn FnMut() -> Option<PathBuf>>>,
    pub selector_varios: Option<Box<dyn FnMut() -> Vec<PathBuf>>>,
    pub selector_archivo: Option<Box<dyn FnMut() -> Option<PathBuf>>>,
    /// CSV que se abre al iniciar.
    pub abrir_al_inicio: Option<PathBuf>,
    /// Pregunta inicial del proyecto.
    pub pregunta: Option<String>,
}

/// Vista central en pantallas estrechas (zoom alto o ventana pequeña).
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum VistaEstrecha {
    Lienzo,
    Inspector,
    Datos,
    Operaciones,
}

/// Contenido del panel lateral izquierdo.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum Lateral {
    Datos,
    Operaciones,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum ModoLienzo {
    Lienzo,
    Lista,
}

/// Dónde se insertará el paso elegido en la paleta.
#[derive(Debug, Clone, PartialEq)]
pub enum Destino {
    /// Nuevo consumidor de este paso (rama si ya tiene otros).
    Despues(PasoId),
    /// Entre este paso y su entrada.
    Antes(PasoId),
}

pub use crate::biblioteca::Paleta;

#[derive(Default)]
pub(crate) struct Analisis {
    pub doc: Documento,
    disp: Disposicion,
    hist: Historial,
    sel: Option<String>,
    archivo: crate::proyecto::Archivo,
    pub pendiente: bool,
}

pub struct App {
    pub studio: crate::studio::Studio,
    pub(crate) prep: crate::preparar::Panel,
    pub(crate) selector_varios: Option<Box<dyn FnMut() -> Vec<PathBuf>>>,
    pub(crate) generated: Option<tempfile::TempDir>,
    pub(crate) excel: Option<crate::excel::Excel>,
    agregar_excel: bool,
    acerca: bool,
    marca: Option<egui::TextureHandle>,
    pub(crate) otros: Vec<Analisis>,
    pub doc: Documento,
    pub disp: Disposicion,
    pub hist: Historial,
    pub sesion: Sesion,
    pub formato: Formato,
    pub sel: Option<PasoId>,
    pub modo: ModoLienzo,
    pub escena: Rect,
    pub tamano_lienzo: egui::Vec2,
    pub encuadrar: bool,
    pub pagina: u64,
    pub ruta: String,
    pub buscar_columna: String,
    pub enfocar_busqueda: bool,
    pub ordenar_ausentes: bool,
    pub solo_ausentes: bool,
    pub comparar: bool,
    pub grafico: crate::grafico::Grafico,
    pub paleta: Option<Paleta>,
    pub borrar: Option<PasoId>,
    pub ayuda: bool,
    /// Edición en curso que se agrupa en una sola entrada de deshacer.
    editando: Option<Id>,
    /// Textos de campos numéricos mientras se escriben.
    copia_nodo: Option<(String, crate::documento::Paso)>,
    pub ver_datos_del_nodo: bool,
    pub renombrar: Option<(String, String, String)>,
    pub borradores: HashMap<String, String>,
    /// Pedir foco al primer control del inspector.
    pub enfocar_inspector: bool,
    pub enfocar_ruta: bool,
    pub ejemplo_media: bool,
    pub columna_resaltada: Option<String>,
    pub clipboard: Option<arboard::Clipboard>,
    pub aviso: Option<(String, Instant)>,
    /// Transformación escena → pantalla del último fotograma del lienzo.
    pub transformacion_lienzo: egui::emath::TSTransform,
    /// Altura del panel de vista previa.
    pub alto_vista: f32,
    /// En ventanas bajas la tabla se pliega para dejar sitio al flujo.
    pub tabla_desplegada: bool,
    /// Preferencia explícita de mostrar el panel de datos en modo compacto.
    pub ver_datos: Option<bool>,
    pub vista_estrecha: VistaEstrecha,
    pub lateral: Lateral,
    pub biblioteca: biblioteca::Panel,
    /// Ficha «¿Qué hace?» abierta explícitamente.
    pub ficha: Option<ficha::Ficha>,
    /// Paso del ejemplo cuando la ficha se muestra por contexto.
    pub paso_ejemplo: usize,
    pub pestana: inspector::Pestana,
    /// Vista previa de la entrada («Antes») en lugar de la salida.
    pub ver_antes: bool,
    /// Diálogo de cierre con trabajo sin guardar.
    pub confirmar_cierre: bool,
    cierre_aceptado: bool,
    /// Un selector del inspector tuvo el foco en el último fotograma: las
    /// flechas son suyas y no mueven la selección del lienzo.
    pub selector_con_foco: bool,
    /// La persona cambió el zoom del lienzo: no se reencuadra solo.
    pub zoom_manual: bool,
    pub(crate) archivo: crate::proyecto::Archivo,
    pub(crate) exportar_csv: Option<SelectorExportacion>,
    pub(crate) selector: Option<Box<dyn FnMut() -> Option<PathBuf>>>,
    /// Reloj inyectable para pruebas.
    pub ahora: fn() -> Instant,
}

impl App {
    pub fn nueva(motor: Box<dyn c::Engine>, opciones: Opciones) -> Self {
        let mut doc = Documento::default();
        doc.pregunta = opciones.pregunta.unwrap_or_default();
        let mut app = Self {
            studio: Default::default(),
            prep: Default::default(),
            selector_varios: opciones.selector_varios,
            generated: None,
            excel: None,
            agregar_excel: false,
            acerca: false,
            marca: None,
            doc,
            disp: Disposicion::default(),
            hist: Historial::default(),
            sesion: Sesion::nueva(motor),
            formato: Formato::default(),
            sel: None,
            modo: ModoLienzo::Lienzo,
            escena: Rect::ZERO,
            tamano_lienzo: egui::Vec2::ZERO,
            encuadrar: true,
            pagina: 0,
            ruta: String::new(),
            buscar_columna: String::new(),
            enfocar_busqueda: false,
            ordenar_ausentes: false,
            solo_ausentes: false,
            comparar: false,
            grafico: Default::default(),
            paleta: None,
            borrar: None,
            ayuda: false,
            editando: None,
            copia_nodo: None,
            ver_datos_del_nodo: false,
            renombrar: None,
            borradores: HashMap::new(),
            enfocar_inspector: false,
            enfocar_ruta: false,
            ejemplo_media: false,
            columna_resaltada: None,
            clipboard: None,
            aviso: None,
            transformacion_lienzo: egui::emath::TSTransform::IDENTITY,
            alto_vista: 280.0,
            tabla_desplegada: false,
            ver_datos: None,
            vista_estrecha: VistaEstrecha::Lienzo,
            lateral: Lateral::Datos,
            biblioteca: biblioteca::Panel::default(),
            ficha: None,
            paso_ejemplo: 0,
            pestana: inspector::Pestana::Parametros,
            ver_antes: false,
            confirmar_cierre: false,
            cierre_aceptado: false,
            selector_con_foco: false,
            zoom_manual: false,
            otros: Vec::new(),
            exportar_csv: opciones.exportar_csv,
            archivo: Default::default(),
            selector: opciones.selector_archivo,
            ahora: Instant::now,
        };
        app.archivo.selector = opciones.guardar_como;
        if let Some(ruta) = opciones.abrir_al_inicio {
            app.abrir_archivo(ruta);
        }
        app
    }

    pub fn tiene_selector(&self) -> bool {
        self.selector_varios.is_some() || self.selector.is_some()
    }

    // ── Edición ─────────────────────────────────────────────────────────

    /// Aplica una operación completa al documento con deshacer y recálculo.
    pub fn editar(&mut self, f: impl FnOnce(&mut Documento)) {
        self.editar_agrupado(None, f);
    }

    /// Como `editar`, pero las ediciones seguidas del mismo control se
    /// agrupan en una sola entrada de deshacer.
    pub fn editar_agrupado(&mut self, control: Option<Id>, f: impl FnOnce(&mut Documento)) {
        let antes = self.doc.clone();
        f(&mut self.doc);
        self.doc.actualizar_enlaces();
        if self.doc == antes {
            return;
        }
        if control.is_none() || control != self.editando {
            self.hist.registrar(antes);
        }
        self.editando = control;
        self.tras_cambio();
    }

    /// Termina la agrupación de un control (al perder el foco).
    pub fn fin_edicion(&mut self, control: Id) {
        if self.editando == Some(control) {
            self.editando = None;
        }
    }

    fn tras_cambio(&mut self) {
        self.disp.automaticos.clear();
        if self.doc.dataset.is_none() {
            self.lateral = Lateral::Datos;
            self.ver_datos = None;
        }
        self.disp.completar(&self.doc);
        if self
            .sel
            .as_ref()
            .is_some_and(|s| self.doc.paso(s).is_none())
        {
            self.sel = self.doc.hojas().into_iter().next();
        }
        self.pagina = 0;
        self.grafico = Default::default();
        self.sesion.documento_cambiado((self.ahora)());
    }

    pub fn deshacer(&mut self) {
        self.editando = None;
        if self.hist.deshacer(&mut self.doc) {
            self.borradores.clear();
            self.tras_cambio();
        }
    }

    pub fn rehacer(&mut self) {
        self.editando = None;
        if self.hist.rehacer(&mut self.doc) {
            self.borradores.clear();
            self.tras_cambio();
            if self.sel.is_none() {
                self.seleccionar(self.doc.fuente().map(|p| p.id.clone()));
                self.encuadrar = true;
            }
        }
    }

    pub fn seleccionar(&mut self, id: Option<PasoId>) {
        if self.sel != id {
            self.ver_datos_del_nodo = false;
            self.grafico = Default::default();
            self.sel = id;
            self.pagina = 0;
            self.columna_resaltada = None;
            self.ver_antes = false;
        }
    }

    // ── Ficha «¿Qué hace?» ──────────────────────────────────────────────

    /// Abre la ficha de `id` sin tocar el análisis. `volver_foco` es el
    /// control al que se devuelve el foco al cerrarla.
    pub fn abrir_ficha(&mut self, id: &'static str, volver_foco: Option<Id>) {
        let fijada = self.ficha.as_ref().is_some_and(|f| f.fijada);
        let volver_foco = self
            .ficha
            .as_ref()
            .and_then(|f| f.volver_foco)
            .or(volver_foco);
        self.ficha = Some(ficha::Ficha {
            id,
            paso: 0,
            fijada,
            volver_foco,
            enfocar: true,
        });
        if !fijada {
            self.pestana = inspector::Pestana::Explicacion;
        }
        // En ventanas estrechas la ficha vive en la superficie «Inspector».
        self.vista_estrecha = VistaEstrecha::Inspector;
    }

    /// Cierra la ficha y devuelve el foco a donde estaba.
    pub fn cerrar_ficha(&mut self, ctx: &egui::Context) {
        if let Some(f) = self.ficha.take() {
            if let Some(foco) = f.volver_foco {
                ctx.memory_mut(|m| m.request_focus(foco));
            }
            if !f.fijada {
                self.pestana = inspector::Pestana::Parametros;
            }
        }
    }

    /// Añade el paso de la operación `id` del catálogo y lo selecciona.
    pub fn crear_paso(&mut self, destino: &Destino, id: &str) {
        self.crear_configurado(destino, id, None);
    }
    pub fn crear_configurado(
        &mut self,
        destino: &Destino,
        id: &str,
        contraste: Option<vs_contract::TestKind>,
    ) {
        let mut nuevo = None;
        if let Some((_, operador, _)) = catalogo::MODELOS.iter().find(|m| m.0 == id) {
            let referencia = match destino {
                Destino::Despues(r) | Destino::Antes(r) => r,
            };
            let pos = self.disp.posiciones.get(referencia).copied();
            self.editar(|d| nuevo = Some(d.modelo_vacio(*operador)));
            if let (Some(n), Some([x, y])) = (&nuevo, pos) {
                self.disp
                    .colocar(&self.doc, n.clone(), [x + Disposicion::SEPARACION_X, y]);
            }
            self.encuadrar = true;
        } else {
            match destino {
                Destino::Despues(desde) => {
                    let Some(mut op) = self.doc.operacion_sugerida(desde, id) else {
                        return;
                    };
                    if let (Some(k), Operacion::Contraste(q)) = (contraste, &mut op) {
                        let previo = q.kind;
                        q.kind = k;
                        crate::contrastes::configurar(&self.doc, desde, q, previo);
                    }
                    self.editar(|d| {
                        let parent = if matches!(op, Operacion::Supervivencia(_))
                            && !matches!(
                                d.paso(desde).map(|p| &p.op),
                                Some(
                                    Operacion::Tabla {
                                        modo: c::Shape::Select | c::Shape::Assemble,
                                        ..
                                    } | Operacion::Calcular { .. }
                                )
                            ) {
                            let Ok(s) = d.agregar(
                                desde,
                                Operacion::Tabla {
                                    modo: c::Shape::Select,
                                    columnas: d.columnas_salida(desde),
                                },
                            ) else {
                                return;
                            };
                            s
                        } else {
                            desde.to_owned()
                        };
                        nuevo = d.agregar(&parent, op).ok();
                        d.solo_calculo(nuevo.as_ref())
                    });
                }
                Destino::Antes(consumidor) => {
                    let Some(entrada) = self.doc.paso(consumidor).and_then(|p| p.entrada.clone())
                    else {
                        return;
                    };
                    let Some(op) = self.doc.operacion_sugerida(&entrada, id) else {
                        return;
                    };
                    self.editar(|d| nuevo = d.insertar_antes(consumidor, op).ok());
                    if let Some(n) = &nuevo {
                        // Hacer sitio a la derecha antes de colocarlo.
                        let base = self.disp.posiciones.get(&entrada).copied();
                        self.disp.abrir_hueco(&self.doc, n);
                        if let Some([x, y]) = base {
                            self.disp
                                .posiciones
                                .insert(n.clone(), [x + Disposicion::SEPARACION_X, y]);
                        }
                    }
                }
            }
        }
        if let Some(n) = nuevo {
            self.disp.completar(&self.doc);
            self.asegurar_visible(&n);
            self.seleccionar(Some(n));
            self.enfocar_inspector = true;
            self.pestana = inspector::Pestana::Parametros;
            if self.ficha.as_ref().is_some_and(|f| !f.fijada) {
                self.ficha = None;
            }
        }
    }

    /// Si la tarjeta queda fuera del lienzo visible, desplaza la vista sin
    /// cambiar el zoom para que se vea entera.
    pub fn asegurar_visible(&mut self, id: &str) {
        let Some([x, y]) = self.disp.posiciones.get(id).copied() else {
            return;
        };
        if !self.escena.is_positive() || !self.zoom_manual {
            // Sin zoom manual, reencuadrar: todo el análisis a la vista.
            self.encuadrar = true;
            return;
        }
        let alto = self.doc.paso(id).map_or(130.0, lienzo::alto);
        let tarjeta = Rect::from_min_size(egui::pos2(x, y), egui::vec2(Disposicion::ANCHO, alto))
            .expand(30.0);
        // Si todo el análisis cabe con el zoom actual, centrarlo entero.
        if let Some(todo) = lienzo::encuadre(self)
            && todo.width() <= self.escena.width()
            && todo.height() <= self.escena.height()
        {
            self.escena = Rect::from_center_size(todo.center(), self.escena.size());
            return;
        }
        let mut d = egui::Vec2::ZERO;
        if tarjeta.right() > self.escena.right() {
            d.x = tarjeta.right() - self.escena.right();
        }
        if tarjeta.left() < self.escena.left() + d.x {
            d.x = tarjeta.left() - self.escena.left();
        }
        if tarjeta.bottom() > self.escena.bottom() {
            d.y = tarjeta.bottom() - self.escena.bottom();
        }
        if tarjeta.top() < self.escena.top() + d.y {
            d.y = tarjeta.top() - self.escena.top();
        }
        self.escena = self.escena.translate(d);
    }

    /// Añade «Calcular columna» sobre `columna` desde el paso adecuado.
    pub fn calcular_desde_columna(&mut self, columna: &str) {
        let origen = self
            .sel
            .clone()
            .filter(|s| self.doc.columnas_salida(s).iter().any(|c| c == columna))
            .or_else(|| self.doc.fuente().map(|f| f.id.clone()));
        let Some(origen) = origen else { return };
        let nombre = self.doc.nombre_libre(&origen, &format!("{columna}_calc"));
        let op = if self.doc.etiquetas_en(&origen, columna).is_some() {
            self.doc.filtro(&origen, columna.into())
        } else {
            Operacion::calcular(columna, 1., &nombre)
        };
        let mut nuevo = None;
        self.editar(|d| {
            nuevo = d.agregar(&origen, op).ok();
            d.solo_calculo(nuevo.as_ref());
        });
        if let Some(n) = nuevo {
            self.disp.completar(&self.doc);
            self.asegurar_visible(&n);
            self.seleccionar(Some(n));
            self.enfocar_inspector = true;
        }
    }

    pub fn pedir_borrado(&mut self, id: &str) {
        if self.doc.impacto_borrado(id).is_empty()
            && self.doc.paso(id).is_some_and(|p| p.op != Operacion::Fuente)
        {
            let id = id.to_owned();
            self.editar(|d| {
                d.eliminar(&id, false);
            });
            self.notificar(t("aviso.borrado"));
        } else {
            self.borrar = Some(id.to_owned());
        }
    }

    pub fn duplicar(&mut self, id: &str) {
        if let Some(paso) = self.doc.paso(id).cloned() {
            self.pegar_nodo(paso)
        }
    }

    fn pegar_nodo(&mut self, paso: crate::documento::Paso) {
        let pos = self.disp.posiciones.get(&paso.id).copied();
        let mut nuevo = None;
        self.editar(|d| nuevo = d.pegar(paso).ok());
        if let (Some(n), Some([x, y])) = (&nuevo, pos) {
            self.disp
                .colocar(&self.doc, n.clone(), [x, y + Disposicion::SEPARACION_Y]);
        }
        if nuevo.is_none() {
            self.notificar(crate::textos::tr(
                "La entrada del nodo copiado ya no está disponible.",
            ));
        }
        if let Some(n) = nuevo {
            self.disp.completar(&self.doc);
            self.asegurar_visible(&n);
            self.seleccionar(Some(n));
        }
    }

    pub fn notificar(&mut self, texto: &str) {
        self.aviso = Some((texto.to_owned(), (self.ahora)()));
    }

    pub fn abrir_archivo(&mut self, ruta: PathBuf) {
        self.ejemplo_media = false;
        if self.doc.dataset.is_none() {
            self.lateral = Lateral::Datos;
        }
        self.ruta = ruta.display().to_string();
        if crate::excel::admite(&ruta) {
            self.sesion.descartar_importacion();
            self.excel = Some(crate::excel::Excel::abrir(ruta, self.doc.dataset.is_some()));
        } else {
            self.excel = None;
            self.sesion.importar(ruta);
        }
    }

    pub fn examinar(&mut self) {
        if let Some(pick) = self.selector_varios.as_mut() {
            let paths = pick();
            self.abrir_varios(paths, false)
        } else if let Some(selector) = self.selector.as_mut() {
            if let Some(ruta) = selector() {
                self.abrir_archivo(ruta);
            }
        } else {
            self.lateral = Lateral::Datos;
            self.vista_estrecha = VistaEstrecha::Datos;
            if self.doc.dataset.is_some() {
                self.ver_datos = Some(true);
            }
            self.enfocar_ruta = true;
        }
    }

    pub fn ejecutar_accion(&mut self, accion: &Accion) {
        match accion {
            Accion::EditarPaso(id) => {
                self.seleccionar(Some(id.clone()));
                self.enfocar_inspector = true;
                self.vista_estrecha = VistaEstrecha::Inspector;
            }
            Accion::ElegirArchivo => self.examinar(),
            Accion::Reintentar => self.sesion.reintentar((self.ahora)()),
        }
    }

    pub fn activar_tabla(&mut self, indice: usize) {
        if self.guardando() || indice >= self.otros.len() {
            return;
        }
        self.studio.reset_chat();
        let mut otra = self.otros.remove(indice);
        otra.pendiente = self.doc.dataset.is_some() && !self.sin_cambios();
        use std::mem::swap;
        swap(&mut self.doc, &mut otra.doc);
        swap(&mut self.disp, &mut otra.disp);
        swap(&mut self.hist, &mut otra.hist);
        swap(&mut self.sel, &mut otra.sel);
        swap(&mut self.archivo, &mut otra.archivo);
        swap(&mut self.archivo.selector, &mut otra.archivo.selector);
        if otra.doc.dataset.is_some() {
            self.otros.insert(indice, otra);
        }
        self.borradores.clear();
        self.editando = None;
        self.ficha = None;
        self.ver_antes = false;
        self.columna_resaltada = None;
        self.buscar_columna.clear();
        self.ordenar_ausentes = false;
        self.solo_ausentes = false;
        self.pestana = inspector::Pestana::Parametros;
        self.encuadrar = true;
        self.vista_estrecha = VistaEstrecha::Lienzo;
        self.tras_cambio();
    }

    fn agregar_tabla(&mut self) {
        if let Some((ruta, datos)) = self.sesion.confirmar_importacion() {
            let nombre = ruta
                .file_name()
                .unwrap_or_default()
                .to_string_lossy()
                .into_owned();
            let mut otra = Analisis::default();
            otra.sel = Some(
                otra.doc
                    .usar_dataset(Dataset::desde_importado(&datos, nombre)),
            );
            self.otros.push(otra);
            self.lateral = Lateral::Datos;
            self.vista_estrecha = VistaEstrecha::Datos;
            self.ver_datos = Some(true);
            self.notificar(crate::textos::tr(
                "Tabla añadida. Arrástrala al lienzo o pulsa Abrir.",
            ));
        }
    }

    fn confirmar_importacion(&mut self) {
        let Some((ruta, importado)) = self.sesion.confirmar_importacion() else {
            return;
        };
        let nombre = ruta
            .file_name()
            .map(|n| n.to_string_lossy().into_owned())
            .unwrap_or_else(|| importado.dataset.clone());
        self.buscar_columna.clear();
        self.ordenar_ausentes = false;
        self.solo_ausentes = false;
        let dataset = Dataset::desde_importado(&importado, nombre);
        if let Some(header) = &importado.project {
            self.restaurar(header, dataset);
            return;
        }
        self.nuevo_csv();
        let ejemplo = std::mem::take(&mut self.ejemplo_media) && self.doc.pasos.is_empty();
        let mut seleccion = None;
        self.editar(|d| {
            let fuente = d.usar_dataset(dataset);
            seleccion = Some(if ejemplo {
                d.pregunta = crate::textos::tr(
                    "¿Cómo cambia la media al filtrar? Cambia el umbral y compara las dos ramas.",
                )
                .into();
                let puntos = d
                    .agregar(&fuente, Operacion::calcular("aciertos", 2., "puntos"))
                    .expect("fuente");
                d.agregar(&puntos, Operacion::media("puntos"))
                    .expect("tabla");
                let filtro = d
                    .agregar(&puntos, Operacion::filtrar("puntos", 4.))
                    .expect("tabla");
                d.agregar(&filtro, Operacion::media("puntos"))
                    .expect("filtro");
                filtro
            } else {
                fuente
            });
        });
        if ejemplo {
            self.ver_datos = Some(false);
        }
        if self.sel.is_none() || ejemplo {
            self.seleccionar(seleccion);
        }
        self.vista_estrecha = VistaEstrecha::Lienzo;
        self.encuadrar = true;
        // Con datos, lo siguiente es elegir una operación.
        self.lateral = Lateral::Operaciones;
    }

    /// Tabla que debe mostrarse en la vista previa para la selección.
    pub fn objetivo_vista(&self) -> Option<PasoId> {
        let sel = self.sel.as_ref()?;
        let paso = self.doc.paso(sel)?;
        if paso.op.tipo().produce_tabla() && !(self.ver_antes && paso.entrada.is_some()) {
            Some(sel.clone())
        } else {
            paso.entrada.clone()
        }
    }

    pub fn estado(&self, id: &str) -> EstadoPaso {
        self.sesion.estado(&self.doc, id)
    }

    /// Resumen de parámetros de un paso para tarjetas y lista.
    pub fn resumen(&self, id: &str) -> String {
        let Some(paso) = self.doc.paso(id) else {
            return String::new();
        };
        match &paso.op {
            Operacion::Fuente => self
                .doc
                .dataset
                .as_ref()
                .map(|d| d.nombre.clone())
                .unwrap_or_default(),
            _ => std::iter::once(&paso.visible())
                .chain(&paso.y)
                .map(|op| catalogo::expresion(op, &self.formato))
                .collect::<Vec<_>>()
                .join(" Y "),
        }
    }

    /// Dato clave del resultado («3 de 5 filas», «6»).
    pub fn dato_clave(&self, id: &str, estado: &EstadoPaso) -> Option<String> {
        let step = match estado {
            EstadoPaso::Vigente(s) | EstadoPaso::Obsoleto(s) => s,
            EstadoPaso::Ejecutando { anterior: Some(s) } => s,
            _ => return None,
        };
        let f = &self.formato;
        Some(match step {
            c::Step::Shaped { rows, width, .. } => {
                if crate::textos::ingles() {
                    format!("{rows} rows · {width} variables")
                } else {
                    format!("{rows} filas · {width} variables")
                }
            }
            c::Step::Survival { survival: r, .. } => crate::supervivencia::stat(r),
            c::Step::Test { report, .. } => {
                format!("{} · n = {}", crate::contrastes::p(report.p), report.n)
            }
            c::Step::Pair { value, n, .. } => format!("{} · n = {n}", f.numero(*value)),
            c::Step::Source { rows, .. }
            | c::Step::Derive { rows, .. }
            | c::Step::Model { rows, .. } => tf("dato.filas", &[("n", &f.numero(*rows as f64))]),
            c::Step::Filter {
                rows,
                excluded_false,
                excluded_missing,
                ..
            } => tf(
                "dato.filas_de",
                &[
                    ("n", &f.numero(*rows as f64)),
                    (
                        "total",
                        &f.numero((rows + excluded_false + excluded_missing) as f64),
                    ),
                ],
            ),
            c::Step::Summary { output, n, .. } => {
                let valor = match output {
                    c::SummaryOutput::Count { value } => f.numero(*value as f64),
                    c::SummaryOutput::Scalar { value } => f.numero(*value),
                    c::SummaryOutput::Quartiles { q1, median, q3 } => {
                        [q1, median, q3].map(|value| f.numero(*value)).join(" · ")
                    }
                };
                tf(
                    "dato.media",
                    &[("valor", &valor), ("n", &f.numero(*n as f64))],
                )
            }
            c::Step::Mean { value, n, .. } => {
                let _ = id;
                tf(
                    "dato.media",
                    &[("valor", &f.numero(*value)), ("n", &f.numero(*n as f64))],
                )
            }
        })
    }

    // ── Bucle ───────────────────────────────────────────────────────────

    fn logo(&mut self, ui: &mut Ui, size: f32) {
        let marca = self.marca.get_or_insert_with(|| {
            let icon = eframe::icon_data::from_png_bytes(include_bytes!("../assets/ventana.png"))
                .expect("Icono de la barra");
            let imagen = egui::ColorImage::from_rgba_unmultiplied(
                [icon.width as usize, icon.height as usize],
                &icon.rgba,
            );
            ui.ctx()
                .load_texture("Niebla", imagen, egui::TextureOptions::LINEAR)
        });
        ui.image((marca.id(), egui::Vec2::splat(size)));
    }
    fn preferencias(&mut self, ui: &mut Ui) {
        if ui
            .button(if crate::textos::ingles() {
                "Español"
            } else {
                "English"
            })
            .clicked()
        {
            crate::textos::alternar();
            self.formato.coma = !crate::textos::ingles();
        }
        let theme = match (tema::oscuro(), crate::textos::ingles()) {
            (true, true) => "Light mode",
            (false, true) => "Dark mode",
            (true, false) => "Modo claro",
            (false, false) => "Modo oscuro",
        };
        if ui.button(theme).clicked() {
            tema::alternar(ui.ctx());
        }
        if ui.button(crate::textos::tr("Acerca de Tamiz")).clicked() {
            self.acerca = true;
        }
    }
    pub fn bienvenida(&mut self, ui: &mut Ui) {
        ui.horizontal(|ui| {
            self.logo(ui, 54.);
            ui.vertical(|ui| {
                ui.label(egui::RichText::new("Tamiz").size(30.).strong());
                ui.label(tema::meta(env!("CARGO_PKG_VERSION")));
            });
        });
        ui.add_space(14.);
    }
    pub fn pie(&mut self, ui: &mut Ui) {
        ui.add_space(14.);
        ui.separator();
        ui.horizontal_wrapped(|ui| self.preferencias(ui));
    }
    pub fn mostrar(&mut self, ui: &mut Ui) {
        crate::studio::tick(self, ui.ctx());
        if self.acerca {
            let r = egui::Modal::new(egui::Id::unique("about")).show(ui.ctx(), |ui| {
                ui.set_width(ui.ctx().content_rect().width().min(370.) - 36.);
                self.bienvenida(ui);
                ui.label(crate::textos::tr("Desarrollada por Daniel Pérez-Troncoso"));
                ui.hyperlink_to("danielpereztr.github.io", "https://danielpereztr.github.io");
                ui.add_space(10.);
                ui.collapsing(crate::textos::tr("Historial de versiones"), |ui| {
                    ui.strong(env!("CARGO_PKG_VERSION"));
                    ui.label(crate::preparar::tr("Carga múltiple, cruces por ID y limpieza numérica.","Multiple files, joins by ID and numeric cleanup."));
                    ui.strong("0.0.6");
                    ui.label(if crate::textos::ingles(){"Survival models, linked results, Markdown, synthetic data and Codex usage."}else{"Supervivencia, resultados enlazados, Markdown, datos simulados y consumo de Codex."});
                    ui.strong("0.0.5");
                    ui.label(if crate::textos::ingles(){"Dedicated chat, access checks and animated proposals."}else{"Chat independiente, comprobación de acceso y propuestas animadas."});
                    ui.strong("0.0.4");
                    ui.label(if crate::textos::ingles(){"Code, AI, regression plots and significance."}else{"Código, IA, gráficos de regresión y significación."});
                    ui.strong("0.0.3");
                    ui.label(if crate::textos::ingles(){"Dark mode, connections and neural weights."}else{"Modo oscuro, conexiones y pesos neuronales."});
                    ui.strong("0.0.2");
                    ui.label(crate::catalogo::nombre("hypothesis"));
                    ui.strong("0.0.1");
                    ui.label(crate::textos::tr("Primera versión de Tamiz. Proyectos .tamiz, modelos y exportación de tablas."));
                });
                if ui.button(t("accion.cerrar")).clicked() {
                    self.acerca = false;
                }
            });
            if r.should_close() {
                self.acerca = false;
            }
        }

        let ctx = ui.ctx().clone();
        let ahora = (self.ahora)();
        self.sesion.recibir(&self.doc);
        self.fin_guardado();
        if let Importacion::Revisar { ruta, .. } = &self.sesion.importacion {
            if self.prep.pending.as_ref() == Some(ruta) {
                self.prep.pending = None;
                if self.doc.dataset.is_some() {
                    self.agregar_tabla();
                    if self.prep.dialog.take().is_some() {
                        self.activar_tabla(self.otros.len() - 1);
                        self.notificar(crate::preparar::tr(
                            "Tabla creada. Las originales siguen en Datos.",
                            "Table created. Originals are still in Data.",
                        ));
                    }
                } else {
                    self.confirmar_importacion();
                }
            } else if self
                .generated
                .as_ref()
                .is_some_and(|d| ruta.starts_with(d.path()))
            {
                if self.doc.dataset.is_some() {
                    self.agregar_tabla();
                } else {
                    self.confirmar_importacion();
                    self.pestana = inspector::Pestana::Studio;
                    self.studio.start = false;
                }
                self.generated = None;
            } else if crate::excel::admite(ruta) && self.agregar_excel {
                self.agregar_tabla();
            } else if self.ejemplo_media || crate::excel::admite(ruta) {
                self.confirmar_importacion();
            }
        }
        let objetivo = self
            .objetivo_vista()
            .map(|o| (o, self.pagina * u64::from(crate::sesion::FILAS_POR_PAGINA)));
        self.sesion.mostrar(objetivo);
        self.sesion.tick(ahora, &self.doc);
        if matches!(
            self.sesion.importacion,
            Importacion::Error { .. } | Importacion::Cancelada { .. } | Importacion::Inactiva
        ) {
            self.generated = None;
        }
        if matches!(
            self.sesion.importacion,
            Importacion::Error { .. } | Importacion::Cancelada { .. }
        ) {
            self.prep.pending = None;
        }
        if self.excel.is_none()
            && matches!(
                self.sesion.importacion,
                Importacion::Inactiva | Importacion::Cancelada { .. }
            )
            && let Some(path) = self.prep.queue.pop_front()
        {
            if !crate::excel::admite(&path) {
                self.prep.pending = Some(path.clone());
            }
            self.abrir_archivo(path);
        }
        self.archivos_soltados(&ctx);
        self.cierre(&ctx);
        if self.excel.is_none() {
            self.atajos(&ctx);
        }

        if self.doc.dataset.is_none() {
            egui::CentralPanel::default()
                .frame(egui::Frame::new().fill(tema::fondo()).inner_margin(14))
                .show(ui, |ui| {
                    ui.vertical_centered(|ui| {
                        ui.set_max_width(ui.available_width().min(500.0));
                        ui.add_space(((ui.available_height() - 470.) * 0.35).max(0.));
                        ui.vertical(|ui| {
                            if !self.otros.is_empty() {
                                datos::otras_tablas(self, ui);
                            }
                            if self.hist.puede_rehacer() && ui.button(t("barra.rehacer")).clicked()
                            {
                                self.rehacer();
                            }
                            if self.ficha.is_some() {
                                inspector::panel(self, ui);
                            } else if self.lateral == Lateral::Datos {
                                egui::ScrollArea::vertical().show(ui, |ui| {
                                    if self.tiene_selector() {
                                        egui::Frame::new()
                                            .fill(tema::panel())
                                            .inner_margin(22)
                                            .corner_radius(16)
                                            .stroke(egui::Stroke::new(1., tema::borde()))
                                            .show(ui, |ui| {
                                                ui.set_width(ui.available_width());
                                                datos::panel(self, ui);
                                                self.pie(ui);
                                            });
                                    } else {
                                        self.panel_lateral(ui);
                                    }
                                });
                            } else {
                                self.panel_lateral(ui);
                            }
                        });
                    });
                });
        } else {
            self.editor(ui);
        }
        if self.studio.start && self.doc.dataset.is_none() {
            let modal = egui::Modal::new(egui::Id::unique("start_ai")).show(&ctx, |ui| {
                ui.set_width(440f32.min(ui.ctx().content_rect().width() - 48.));
                ui.set_height(590f32.min(ui.ctx().content_rect().height() - 60.));
                if ui.button(crate::textos::tr("Cerrar")).clicked() {
                    self.studio.start = false;
                }
                crate::studio::panel(self, ui);
            });
            if modal.should_close() {
                self.studio.start = false;
            }
        }
        biblioteca::mostrar_paleta(self, &ctx);
        crate::preparar::mostrar(self, &ctx);
        if let Some(excel) = &mut self.excel {
            match excel.mostrar(&ctx) {
                crate::excel::Accion::Esperar => {}
                crate::excel::Accion::Cerrar => self.excel = None,
                crate::excel::Accion::Importar(path, csv, agregar) => {
                    self.agregar_excel = agregar;
                    self.excel = None;
                    self.sesion.importar_rango(path, csv);
                }
            }
        } else {
            self.dialogo_importacion(&ctx);
        }
        self.dialogo_borrado(&ctx);
        self.dialogo_ayuda(&ctx);
        inspector::nombre_conexion(self, &ctx);
        if self.comparar {
            crate::copiar::comparador(self, &ctx);
        }
        self.dialogo_cierre(&ctx);
        if self.excel.is_none() && !matches!(self.sesion.importacion, Importacion::Revisar { .. }) {
            self.aviso_flotante(&ctx);
        }

        if self.sesion.ocupada() || matches!(self.sesion.importacion, Importacion::EnCurso { .. }) {
            ctx.request_repaint_after(Duration::from_millis(60));
        }
        if let Some((_, desde)) = &self.aviso {
            if ahora.duration_since(*desde) > Duration::from_secs(4) {
                self.aviso = None;
            } else {
                ctx.request_repaint_after(Duration::from_millis(250));
            }
        }
    }

    fn editor(&mut self, ui: &mut Ui) {
        // Disposición adaptable: con zoom alto o ventana pequeña se pliegan
        // paneles; en ventanas estrechas hay una sola superficie a la vez.
        let ancho = ui.available_width();
        let compacto = ancho < 1100.0;
        let estrecho = ancho < 760.0;
        let marco = |m: egui::Margin, fondo| {
            egui::Frame::new()
                .fill(fondo)
                .inner_margin(m)
                .stroke(egui::Stroke::new(1.0, tema::separador()))
        };
        egui::Panel::top("barra")
            .frame(marco(egui::Margin::symmetric(14, 8), tema::panel()))
            .show(ui, |ui| self.barra_superior(ui, compacto, estrecho));
        egui::Panel::bottom("estado")
            .frame(marco(egui::Margin::symmetric(14, 4), tema::fondo()))
            .show(ui, |ui| self.barra_estado(ui, estrecho));
        let ver_lateral = !estrecho && self.ver_datos.unwrap_or(!compacto);
        if ver_lateral {
            egui::Panel::left("lateral")
                .resizable(true)
                .default_size(if compacto { 260.0 } else { 290.0 })
                .size_range(220.0..=440.0)
                .frame(marco(egui::Margin::same(14), tema::panel()))
                .show(ui, |ui| self.panel_lateral(ui));
        }
        if !estrecho {
            egui::Panel::right("inspector")
                .resizable(true)
                .default_size(if compacto { 310.0 } else { 360.0 })
                .size_range(270.0..=580.0)
                .frame(marco(egui::Margin::same(14), tema::panel()))
                .show(ui, |ui| inspector::panel(self, ui));
        }
        let central = if estrecho {
            self.vista_estrecha
        } else {
            VistaEstrecha::Lienzo
        };
        match central {
            VistaEstrecha::Lienzo => {
                let proporcion = if compacto { 0.42 } else { 0.55 };
                // Sin datos la tabla no aporta nada; en ventanas bajas se
                // pliega en una barra para que el flujo siga a la vista.
                let bajo = ui.available_height() < 420.0;
                let plegada = bajo && !self.tabla_desplegada;
                let alto_vista = if plegada {
                    40.0
                } else if bajo {
                    ui.available_height() * 0.6
                } else {
                    self.alto_vista
                        .min(ui.available_height() * proporcion)
                        .max(110.0)
                };
                egui::Panel::bottom("vista")
                    .resizable(false)
                    .exact_size(alto_vista)
                    .frame(marco(
                        egui::Margin {
                            left: 14,
                            right: 14,
                            top: 0,
                            bottom: 8,
                        },
                        tema::panel(),
                    ))
                    .show(ui, |ui| {
                        if bajo {
                            self.barra_tabla(ui, plegada);
                        }
                        if !plegada {
                            tabla::panel(self, ui);
                        }
                    });
                egui::CentralPanel::default()
                    .frame(egui::Frame::new().fill(tema::lienzo()))
                    .show(ui, |ui| lienzo::panel(self, ui));
            }
            VistaEstrecha::Inspector => {
                egui::CentralPanel::default()
                    .frame(marco(egui::Margin::same(14), tema::panel()))
                    .show(ui, |ui| inspector::panel(self, ui));
            }
            VistaEstrecha::Datos => {
                egui::CentralPanel::default()
                    .frame(marco(egui::Margin::same(14), tema::panel()))
                    .show(ui, |ui| datos::panel(self, ui));
            }
            VistaEstrecha::Operaciones => {
                egui::CentralPanel::default()
                    .frame(marco(egui::Margin::same(14), tema::panel()))
                    .show(ui, |ui| biblioteca::panel(self, ui));
            }
        }
    }

    /// Panel izquierdo: alterna «Datos» y «Operaciones».
    fn panel_lateral(&mut self, ui: &mut Ui) {
        ui.columns(2, |cols| {
            for (col, (lateral, clave)) in cols.iter_mut().zip([
                (Lateral::Datos, "lateral.datos"),
                (Lateral::Operaciones, "lateral.operaciones"),
            ]) {
                let activo = self.lateral == lateral;
                let label = RichText::new(t(clave)).color(if activo {
                    tema::acento_hover()
                } else {
                    tema::texto_suave()
                });
                let r = col.add_sized(
                    [col.available_width(), 32.],
                    egui::Button::new(label).frame(false),
                );
                col.painter().hline(
                    r.rect.x_range(),
                    r.rect.bottom(),
                    if activo {
                        (2., tema::acento())
                    } else {
                        (1., tema::borde())
                    },
                );
                if r.clicked() {
                    self.lateral = lateral;
                }
            }
        });
        ui.add_space(10.0);
        match self.lateral {
            Lateral::Datos => datos::panel(self, ui),
            Lateral::Operaciones => biblioteca::panel(self, ui),
        }
    }

    /// Cierre de la ventana con trabajo temporal: se pide confirmación.
    fn cierre(&mut self, ctx: &egui::Context) {
        let pide = ctx.input(|i| i.viewport().close_requested());
        if pide && self.guardando() {
            ctx.send_viewport_cmd(egui::ViewportCommand::CancelClose);
            self.notificar(crate::textos::tr("Espera a que termine el guardado."));
            return;
        }
        if pide
            && !self.cierre_aceptado
            && ((!self.doc.pasos.is_empty() && !self.sin_cambios())
                || self.otros.iter().any(|a| a.pendiente))
        {
            ctx.send_viewport_cmd(egui::ViewportCommand::CancelClose);
            self.confirmar_cierre = true;
        }
    }

    fn archivos_soltados(&mut self, ctx: &egui::Context) {
        let soltados: Vec<PathBuf> = ctx.input(|i| {
            i.raw
                .dropped_files
                .iter()
                .map(|f| f.path().to_path_buf())
                .collect()
        });
        self.abrir_varios(soltados, false);
        let encima = ctx.input(|i| !i.raw.hovered_files.is_empty());
        if encima {
            let pantalla = ctx.content_rect();
            let painter = ctx.layer_painter(egui::LayerId::new(
                egui::Order::Foreground,
                Id::unique("soltar"),
            ));
            painter.rect_filled(pantalla, 0.0, egui::Color32::from_black_alpha(120));
            painter.text(
                pantalla.center(),
                egui::Align2::CENTER_CENTER,
                t("datos.soltar"),
                egui::FontId::proportional(24.0),
                egui::Color32::WHITE,
            );
        }
    }

    fn atajos(&mut self, ctx: &egui::Context) {
        let selector = std::mem::take(&mut self.selector_con_foco);
        let ctrl = |k| KeyboardShortcut::new(Modifiers::COMMAND, k);
        let ctrl_mayus = |k| KeyboardShortcut::new(Modifiers::COMMAND | Modifiers::SHIFT, k);
        let escribiendo = ctx.text_edit_focused();
        let modal = self.prep.dialog.is_some()
            || self.renombrar.is_some()
            || self.grafico.abierto
            || self.comparar
            || self.borrar.is_some()
            || self.confirmar_cierre
            || matches!(self.sesion.importacion, Importacion::Revisar { .. });
        if modal {
            // Los diálogos gestionan su propio Esc.
            return;
        }
        if ctx.input_mut(|i| i.consume_shortcut(&ctrl(Key::S))) {
            self.guardar();
            return;
        }
        if ctx.input_mut(|i| i.consume_shortcut(&ctrl_mayus(Key::R))) {
            self.comparar = true;
            return;
        }
        if ctx.input_mut(|i| i.consume_shortcut(&ctrl(Key::O))) {
            self.examinar();
        }
        // Mayús+F1: atajos de teclado (también en «Más»).
        if ctx.input_mut(|i| i.consume_key(Modifiers::SHIFT, Key::F1)) {
            self.ayuda = !self.ayuda;
        }
        if self.ayuda {
            if ctx.input_mut(|i| i.consume_key(Modifiers::NONE, Key::F1)) {
                self.ayuda = false;
            }
            return;
        }
        if self.doc.dataset.is_some()
            && self.paleta.is_none()
            && self.ficha.is_none()
            && ctx.input_mut(|i| i.consume_shortcut(&ctrl(Key::F)))
        {
            self.lateral = Lateral::Datos;
            self.vista_estrecha = VistaEstrecha::Datos;
            self.ver_datos = Some(true);
            self.enfocar_busqueda = true;
            return;
        }
        // Esc: primero la ficha (devuelve el foco), luego la paleta (la cierra
        // ella misma), y por último cancela cálculos.
        if self.ficha.is_some() && ctx.input_mut(|i| i.consume_key(Modifiers::NONE, Key::Escape)) {
            self.cerrar_ficha(ctx);
            return;
        }
        // F1: ficha de la operación enfocada. En la paleta lo gestiona ella.
        if self.paleta.is_none() && ctx.input_mut(|i| i.consume_key(Modifiers::NONE, Key::F1)) {
            let foco = ctx.memory(|m| m.focused());
            let id = self.biblioteca.enfocada.or_else(|| {
                self.sel
                    .as_deref()
                    .and_then(|s| self.doc.paso(s))
                    .map(|p| p.op.id_catalogo())
            });
            match id {
                Some(id) if self.ficha.as_ref().is_some_and(|f| f.id == id) => {
                    self.cerrar_ficha(ctx);
                }
                Some(id) => self.abrir_ficha(id, foco),
                None => self.ayuda = true,
            }
        }
        if self.paleta.is_some() {
            return;
        }
        if !escribiendo {
            if ctx.input_mut(|i| {
                i.consume_shortcut(&ctrl_mayus(Key::Z)) || i.consume_shortcut(&ctrl(Key::Y))
            }) {
                self.rehacer();
            }
            if ctx.input_mut(|i| i.consume_shortcut(&ctrl(Key::Z))) {
                self.deshacer();
            }
        }
        if self.sesion.calculando()
            && ctx.input_mut(|i| i.consume_key(Modifiers::NONE, Key::Escape))
        {
            self.sesion.cancelar_calculos(&self.doc);
        }
        if escribiendo {
            return;
        }
        let copiar = ctx.input_mut(|i| {
            i.consume_shortcut(&ctrl(Key::C)) || i.events.contains(&egui::Event::Copy)
        });
        if copiar
            && let Some(ds) = &self.doc.dataset
            && let Some(p) = self.sel.as_ref().and_then(|id| self.doc.paso(id))
        {
            if p.op == Operacion::Fuente {
                self.notificar(crate::textos::tr(
                    "La tabla de origen se comparte. Copia un paso de análisis.",
                ));
                return;
            }
            self.copia_nodo = Some((ds.id.clone(), p.clone()));
            ctx.copy_text(format!("Tamiz · {}", p.id));
            self.notificar(crate::textos::tr("Nodo copiado"));
            return;
        }
        if let Some((dataset, p)) = &self.copia_nodo
            && self.doc.dataset.as_ref().is_some_and(|d| d.id == *dataset)
        {
            let marca = format!("Tamiz · {}", p.id);
            let pegar = ctx.input_mut(|i| {
                i.consume_shortcut(&ctrl(Key::V))
                    || i.events
                        .iter()
                        .any(|e| matches!(e,egui::Event::Paste(text) if text==&marca))
            });
            if pegar {
                self.pegar_nodo(p.clone());
                return;
            }
        }
        if ctx.input_mut(|i| i.consume_key(Modifiers::NONE, Key::L)) {
            self.modo = match self.modo {
                ModoLienzo::Lienzo => ModoLienzo::Lista,
                ModoLienzo::Lista => ModoLienzo::Lienzo,
            };
        }
        if ctx.input_mut(|i| i.consume_key(Modifiers::NONE, Key::F)) {
            self.encuadrar = true;
            self.zoom_manual = false;
        }
        let Some(sel) = self.sel.clone() else {
            if ctx.input_mut(|i| i.key_pressed(Key::ArrowRight) || i.key_pressed(Key::ArrowDown)) {
                self.seleccionar(self.doc.orden().first().map(|(id, _)| id.clone()));
            }
            return;
        };
        let mover = |app: &App, k: Key| -> Option<PasoId> {
            let paso = app.doc.paso(&sel)?;
            match k {
                Key::ArrowLeft => paso.entrada.clone(),
                Key::ArrowRight => app.doc.consumidores(&sel).into_iter().next(),
                Key::ArrowUp | Key::ArrowDown => {
                    let orden: Vec<PasoId> =
                        app.doc.orden().into_iter().map(|(id, _)| id).collect();
                    let i = orden.iter().position(|x| *x == sel)?;
                    if k == Key::ArrowUp {
                        i.checked_sub(1).map(|j| orden[j].clone())
                    } else {
                        orden.get(i + 1).cloned()
                    }
                }
                _ => None,
            }
        };
        let flechas: &[Key] = if selector {
            &[]
        } else {
            &[
                Key::ArrowLeft,
                Key::ArrowRight,
                Key::ArrowUp,
                Key::ArrowDown,
            ]
        };
        for &k in flechas {
            if ctx.input_mut(|i| i.consume_key(Modifiers::NONE, k))
                && let Some(otro) = mover(self, k)
            {
                self.seleccionar(Some(otro));
                self.encuadrar_si_fuera();
            }
        }
        if ctx.input_mut(|i| i.consume_key(Modifiers::NONE, Key::Enter)) {
            self.enfocar_inspector = true;
        }
        let produce_tabla = self
            .doc
            .paso(&sel)
            .is_some_and(|p| p.op.tipo().produce_tabla());
        if produce_tabla
            && ctx.input_mut(|i| {
                i.consume_key(Modifiers::NONE, Key::A)
                    || i.consume_key(Modifiers::NONE, Key::Insert)
                    || i.consume_key(Modifiers::SHIFT, Key::Plus)
                    || i.consume_key(Modifiers::NONE, Key::Plus)
            })
        {
            self.paleta = Some(Paleta::nueva(Destino::Despues(sel.clone()), None));
        }
        if ctx.input_mut(|i| i.consume_key(Modifiers::NONE, Key::I))
            && self.doc.paso(&sel).is_some_and(|p| p.entrada.is_some())
        {
            self.paleta = Some(Paleta::nueva(Destino::Antes(sel.clone()), None));
        }
        if ctx.input_mut(|i| {
            i.consume_key(Modifiers::NONE, Key::Delete)
                || i.consume_key(Modifiers::NONE, Key::Backspace)
        }) {
            self.pedir_borrado(&sel);
        }
        if ctx.input_mut(|i| i.consume_shortcut(&ctrl(Key::D))) {
            self.duplicar(&sel);
        }
    }

    fn encuadrar_si_fuera(&mut self) {
        let Some(sel) = &self.sel else { return };
        if let Some([x, y]) = self.disp.posiciones.get(sel) {
            let alto = self.doc.paso(sel).map_or(130.0, lienzo::alto);
            let tarjeta =
                Rect::from_min_size(egui::pos2(*x, *y), egui::vec2(Disposicion::ANCHO, alto));
            if !self.escena.contains_rect(tarjeta) {
                let id = sel.clone();
                self.asegurar_visible(&id);
            }
        }
    }

    /// Barra para desplegar o plegar la tabla en ventanas bajas.
    fn barra_tabla(&mut self, ui: &mut Ui, plegada: bool) {
        ui.add_space(6.0);
        let (icono, clave) = if plegada {
            (Icono::Tabla, "vista.mostrar")
        } else {
            (Icono::Lienzo, "vista.ocultar")
        };
        if iconos::boton(ui, icono, t(clave)).clicked() {
            self.tabla_desplegada = plegada;
        }
    }

    // ── Barras ──────────────────────────────────────────────────────────

    fn barra_superior(&mut self, ui: &mut Ui, compacto: bool, estrecho: bool) {
        // En modo compacto los botones muestran solo el icono; su nombre
        // accesible y la ayuda emergente conservan el texto.
        let boton = |ui: &mut Ui, icono: Icono, texto: &str, activo: bool| {
            if compacto {
                ui.add_enabled_ui(activo, |ui| iconos::boton_icono(ui, icono, texto))
                    .inner
            } else {
                iconos::boton_con(ui, icono, texto, activo, false)
            }
        };
        ui.horizontal(|ui| {
            if !estrecho {
                self.logo(ui, 24.);
                ui.label(RichText::new("Tamiz").size(15.5).color(tema::texto()));
            }
            let texto = if self.guardando() {
                crate::textos::tr("Guardando…")
            } else if self.sin_cambios() {
                crate::textos::tr("Guardado")
            } else {
                crate::textos::tr("Guardar")
            };
            if ui
                .add_enabled(!self.guardando(), egui::Button::new(texto))
                .on_hover_text(crate::textos::tr(
                    "Ctrl+S · Guarda una copia con los datos originales incluidos",
                ))
                .clicked()
            {
                self.guardar();
            }
            ui.add_space(6.0);
            if boton(
                ui,
                Icono::Deshacer,
                t("barra.deshacer"),
                self.hist.puede_deshacer(),
            )
            .on_hover_text(t("barra.deshacer.ayuda"))
            .clicked()
            {
                self.deshacer();
            }
            if boton(
                ui,
                Icono::Rehacer,
                t("barra.rehacer"),
                self.hist.puede_rehacer(),
            )
            .on_hover_text(t("barra.rehacer.ayuda"))
            .clicked()
            {
                self.rehacer();
            }
            if !estrecho
                && boton(ui, Icono::Abrir, t("barra.abrir"), true)
                    .on_hover_text(t("barra.abrir.ayuda"))
                    .clicked()
            {
                self.examinar();
            }
            if estrecho {
                // Una sola superficie principal a la vez.
                ui.separator();
                for (vista, icono, clave) in [
                    (VistaEstrecha::Lienzo, Icono::Lienzo, "barra.vista.lienzo"),
                    (VistaEstrecha::Datos, Icono::Tabla, "barra.vista.datos"),
                    (
                        VistaEstrecha::Operaciones,
                        Icono::Biblioteca,
                        "barra.vista.operaciones",
                    ),
                    (
                        VistaEstrecha::Inspector,
                        Icono::Info,
                        "barra.vista.inspector",
                    ),
                ] {
                    let activo = self.vista_estrecha == vista;
                    // Solo icono si no cabe; el nombre accesible se conserva.
                    let r = if ui.available_width() < 430.0 {
                        iconos::boton_icono_sel(ui, icono, t(clave), activo)
                    } else {
                        iconos::boton_con(ui, icono, t(clave), true, activo)
                    };
                    if r.clicked() {
                        self.vista_estrecha = vista;
                    }
                }
            } else {
                let visible = self.ver_datos.unwrap_or(!compacto);
                if iconos::boton_con(ui, Icono::Biblioteca, t("barra.lateral"), true, visible)
                    .on_hover_text(t("barra.lateral.ayuda"))
                    .clicked()
                {
                    self.ver_datos = Some(!visible);
                }
            }
            ui.with_layout(egui::Layout::right_to_left(egui::Align::Center), |ui| {
                self.menu_mas(ui, estrecho);
                if !estrecho {
                    lienzo::cabecera(self, ui);
                }
            });
        });
    }

    /// «Más»: acciones secundarias, incluidas las que no caben en ventanas
    /// estrechas.
    fn menu_mas(&mut self, ui: &mut Ui, estrecho: bool) {
        let boton = iconos::boton_con(ui, Icono::Menu, t("barra.mas"), true, false)
            .on_hover_text(t("barra.mas.nombre"));
        egui::Popup::menu(&boton).show(|ui| {
            ui.set_min_width(250.0);
            self.preferencias(ui);
            ui.separator();
            if ui
                .button(crate::textos::tr("Comparar resultados"))
                .on_hover_text(crate::textos::tr("Ctrl+Mayús+R"))
                .clicked()
            {
                self.comparar = true;
                ui.close();
            }
            if estrecho && iconos::boton(ui, Icono::Abrir, t("barra.abrir")).clicked() {
                self.examinar();
                ui.close();
            }
            if iconos::boton_con(
                ui,
                Icono::Guardar,
                t("barra.guardar"),
                !self.guardando(),
                false,
            )
            .clicked()
            {
                ui.close();
                self.guardar();
            }
            ui.label(tema::meta(crate::textos::tr(
                "Ctrl+S · El proyecto incluye los datos originales.",
            )));
            ui.separator();
            if iconos::boton(ui, Icono::Teclado, t("barra.atajos"))
                .on_hover_text(t("barra.atajos.ayuda"))
                .clicked()
            {
                self.ayuda = true;
                ui.close();
            }
            let lista = self.modo == ModoLienzo::Lista;
            let (icono, clave) = if lista {
                (Icono::Lienzo, "lienzo.modo.lienzo")
            } else {
                (Icono::Lista, "lienzo.modo.lista")
            };
            if iconos::boton(ui, icono, t(clave)).clicked() {
                self.modo = if lista {
                    ModoLienzo::Lienzo
                } else {
                    ModoLienzo::Lista
                };
                ui.close();
            }
        });
    }

    /// Estado global discreto: un punto de color y una frase. Los avisos
    /// concretos viven junto al paso que los causa.
    fn estado_global(&self) -> (egui::Color32, String) {
        if self.sesion.estado_motor == EstadoMotor::Desconectado {
            return (tema::error(), t("motor.desconectado.detalle").to_owned());
        }
        if self.sesion.estado_motor == EstadoMotor::Saturado {
            return (tema::aviso(), t("motor.saturado").to_owned());
        }
        if self.sesion.calculando() {
            return (
                tema::acento(),
                match self.sesion.progreso() {
                    Some(p) => tf(
                        "estado.calculando_pct",
                        &[("pct", &format!("{:.0}", p * 100.0))],
                    ),
                    None => t("motor.calculando").to_owned(),
                },
            );
        }
        let con_error = self
            .doc
            .pasos
            .iter()
            .filter(|p| matches!(self.estado(&p.id), EstadoPaso::Error(_)))
            .count();
        if con_error > 0 {
            return (
                tema::error(),
                tf("estado.con_error", &[("n", &con_error.to_string())]),
            );
        }
        if self
            .doc
            .hojas()
            .iter()
            .any(|h| self.estado(h) == EstadoPaso::Cancelado)
        {
            return (
                tema::texto_suave(),
                t("estado.cancelado.detalle").to_owned(),
            );
        }
        (tema::ok(), t("estado.al_dia").to_owned())
    }

    fn barra_estado(&mut self, ui: &mut Ui, estrecho: bool) {
        ui.horizontal(|ui| {
            let (color, texto) = self.estado_global();
            if self.sesion.calculando() {
                ui.add(egui::Spinner::new().size(12.0).color(color));
            } else {
                let (r, _) = ui.allocate_exact_size(egui::vec2(10.0, 10.0), egui::Sense::hover());
                ui.painter().circle_filled(r.center(), 4.0, color);
            }
            let color_texto = if color == tema::error() {
                tema::error()
            } else {
                tema::texto_suave()
            };
            ui.label(tema::meta(texto).color(color_texto));
            if self.sesion.calculando()
                && iconos::boton(ui, Icono::Cancelar, t("accion.cancelar"))
                    .on_hover_text(t("accion.cancelar.ayuda"))
                    .clicked()
            {
                self.sesion.cancelar_calculos(&self.doc);
            }
            if !self.sesion.calculando()
                && self
                    .doc
                    .hojas()
                    .iter()
                    .any(|h| self.estado(h) == EstadoPaso::Cancelado)
                && iconos::boton(ui, Icono::Reintentar, t("accion.reintentar")).clicked()
            {
                self.sesion.reintentar((self.ahora)());
            }
            for fallo in self.sesion.errores_globales() {
                let m = errores::traducir(&fallo.error, &self.doc);
                ui.separator();
                ui.label(tema::meta(format!("{} · {}", m.titulo, m.codigo)).color(tema::error()));
            }
            if estrecho {
                return;
            }
            ui.with_layout(egui::Layout::right_to_left(egui::Align::Center), |ui| {
                ui.label(tema::meta(tf(
                    "estado.zoom",
                    &[("pct", &format!("{:.0}", ui.ctx().zoom_factor() * 100.0))],
                )))
                .on_hover_text(t("estado.zoom.ayuda"));
                ui.label(tema::meta(tf(
                    "estado.revision",
                    &[("n", &self.sesion.revision().to_string())],
                )))
                .on_hover_text(t("estado.revision.ayuda"));
            });
        });
    }

    fn dialogo_cierre(&mut self, ctx: &egui::Context) {
        if !self.confirmar_cierre {
            return;
        }
        let mut decision = None;
        let respuesta = egui::Modal::new(Id::unique("confirmar_cierre")).show(ctx, |ui| {
            ui.set_width(420.0);
            ui.horizontal(|ui| {
                iconos::en_linea(ui, Icono::Aviso, tema::aviso());
                ui.label(tema::titulo(t("cierre.titulo")));
            });
            ui.add_space(4.0);
            ui.label(t("cierre.detalle"));
            for a in &self.otros {
                if a.pendiente
                    && let Some(d) = &a.doc.dataset
                {
                    ui.label(if crate::textos::ingles() {
                        format!("Unsaved · {}", d.nombre)
                    } else {
                        format!("Sin guardar · {}", d.nombre)
                    });
                }
            }
            ui.add_space(10.0);
            ui.horizontal(|ui| {
                let seguir = iconos::boton_primario(ui, Icono::Flecha, t("cierre.seguir"), true);
                if !ui.memory(|m| m.focused().is_some()) {
                    seguir.request_focus();
                }
                if seguir.clicked() {
                    decision = Some(false);
                }
                if ui.button(t("cierre.salir")).clicked() {
                    decision = Some(true);
                }
            });
        });
        if respuesta.should_close() && decision.is_none() {
            decision = Some(false);
        }
        match decision {
            Some(true) => {
                self.confirmar_cierre = false;
                self.cierre_aceptado = true;
                ctx.send_viewport_cmd(egui::ViewportCommand::Close);
            }
            Some(false) => self.confirmar_cierre = false,
            None => {}
        }
    }

    // ── Diálogos ────────────────────────────────────────────────────────

    fn dialogo_importacion(&mut self, ctx: &egui::Context) {
        let Importacion::Revisar {
            ruta,
            importado,
            ejemplos,
        } = &self.sesion.importacion
        else {
            return;
        };
        let (ruta, importado, ejemplos) = (ruta.clone(), importado.clone(), ejemplos.clone());
        let mut confirmar = false;
        let mut agregar = false;
        let mut cancelar = false;
        let respuesta = egui::Modal::new(Id::unique("revisar_importacion")).show(ctx, |ui| {
            ui.set_width((ctx.content_rect().width()-60.).min(560.));
            ui.heading(t("importar.titulo"));
            ui.label(RichText::new(t("importar.subtitulo")).color(tema::texto_suave()));
            ui.add_space(6.0);
            egui::Grid::new("dialecto")
                .num_columns(2)
                .spacing([16.0, 4.0])
                .show(ui, |ui| {
                    let nombre = ruta
                        .file_name()
                        .map(|n| n.to_string_lossy().into_owned())
                        .unwrap_or_default();
                    let campos=[
                        (t("importar.archivo"), nombre),
                        (
                            t("importar.filas"),
                            self.formato.numero(importado.rows as f64),
                        ),
                        (t("importar.codificacion"), "UTF-8".to_owned()),
                        (
                            t("importar.separador"),
                            t("importar.separador.coma").to_owned(),
                        ),
                        (
                            t("importar.decimal"),
                            t("importar.decimal.punto").to_owned(),
                        ),
                        (
                            t("importar.ausentes"),
                            t("importar.ausentes.vacio").to_owned(),
                        ),
                    ];
                    let n=if importado.project.is_some() || ctx.content_rect().height()<570.{2}else{campos.len()};
                    for (k,v) in campos.into_iter().take(n){
                        ui.label(RichText::new(k).color(tema::texto_suave()));
                        ui.label(v);
                        ui.end_row();
                    }
                });
            ui.add_space(8.0);
            egui::Frame::new()
                .stroke(egui::Stroke::new(1.0, tema::borde()))
                .corner_radius(6)
                .inner_margin(8)
                .show(ui, |ui| {
                    egui::ScrollArea::both().max_height((ctx.content_rect().height()-if importado.project.is_some()||ctx.content_rect().height()<570.{310.}else{440.}).max(48.)).show(ui,|ui|{egui::Grid::new("columnas_importadas")
                        .striped(true)
                        .num_columns(4)
                        .spacing([18.0, 6.0])
                        .show(ui, |ui| {
                            for h in [
                                "importar.col.nombre",
                                "importar.col.tipo",
                                "importar.col.ausentes",
                                "importar.col.ejemplos",
                            ] {
                                ui.label(RichText::new(t(h)).strong());
                            }
                            ui.end_row();
                            for (i, col) in importado.columns.iter().enumerate() {
                                ui.label(RichText::new(&col.name).strong());
                                ui.label(match col.kind {
                                    _ if col.missing==importado.rows =>"vacía",
                                    c::ColumnType::F64 => t("tipo.numerica"), c::ColumnType::Category(_)=>"categoría",
                                });
                                let aus = self.formato.numero(col.missing as f64);
                                if col.missing > 0 {
                                    ui.horizontal(|ui| {
                                        iconos::en_linea(ui, Icono::Aviso, tema::aviso());
                                        ui.label(RichText::new(aus).color(tema::aviso()));
                                    });
                                } else {
                                    ui.label(aus);
                                }
                                let muestra = match &ejemplos {
                                    Some(p) => {
                                        let idx = p
                                            .columns
                                            .iter()
                                            .position(|n| *n == col.name)
                                            .unwrap_or(i);
                                        p.rows
                                            .iter()
                                            .map(|r| {
                                                p.label(r,idx).map(str::to_owned).unwrap_or_else(||self.formato.celda(r.cells.get(idx).copied().flatten()))
                                            })
                                            .collect::<Vec<_>>()
                                            .join(" · ")
                                    }
                                    None => t("importar.cargando_ejemplos").to_owned(),
                                };
                                ui.add_sized([210.,20.],egui::Label::new(RichText::new(&muestra).color(tema::texto_suave())).truncate()).on_hover_text(muestra);
                                ui.end_row();
                            }
                        });});
                });
            if self.doc.dataset.is_some() {
                ui.add_space(6.0);
                ui.horizontal(|ui| {
                    iconos::en_linea(ui, Icono::Info, tema::acento());
                    ui.label(if importado.project.is_some() {crate::textos::tr("Se abrirá el proyecto completo. Puedes deshacer para volver al análisis anterior.")} else {t("importar.sustituye")});
                });
            }
            ui.add_space(10.0);
            ui.horizontal(|ui| {
                let usar = ui.add(
                    egui::Button::new(
                        RichText::new(if importado.project.is_some() {crate::textos::tr("Abrir proyecto")} else {t("importar.usar")}).color(crate::tema::panel()),
                    )
                    .fill(tema::acento()),
                );
                if ejemplos.is_some() && !usar.has_focus() && !ui.memory(|m| m.focused().is_some())
                {
                    usar.request_focus();
                }
                if self.doc.dataset.is_some() && importado.project.is_none() && ui.button(crate::textos::tr("Añadir como otra tabla")).clicked(){agregar=true;}
                if usar.clicked() {
                    confirmar = true;
                }
                if ui.button(t("accion.cancelar")).clicked() {
                    cancelar = true;
                }
            });
        });
        if respuesta.should_close() {
            cancelar = true;
        }
        if agregar {
            self.agregar_tabla();
        } else if confirmar {
            self.confirmar_importacion();
        } else if cancelar {
            self.sesion.descartar_importacion();
        }
    }

    fn dialogo_borrado(&mut self, ctx: &egui::Context) {
        let Some(id) = self.borrar.clone() else {
            return;
        };
        let Some(paso) = self.doc.paso(&id).cloned() else {
            self.borrar = None;
            return;
        };
        let impacto = self.doc.impacto_borrado(&id);
        let nombre = catalogo::titulo_paso(&paso.op, &self.formato);
        let mut decision: Option<Option<bool>> = None;
        let saltaria_selector = paso
            .entrada
            .as_deref()
            .and_then(|id| self.doc.paso(id))
            .is_some_and(|p| p.op == Operacion::Fuente)
            && self.doc.pasos.iter().any(|p| {
                matches!(p.op,Operacion::Calcular{operador,..} if operador.is_model())
                    && (p.entrada.as_ref() == Some(&id)
                        || p.enlaces
                            .values()
                            .chain(p.op.enlace())
                            .any(|e| e.origen == id))
            });
        let puede_reconectar = paso.entrada.is_some() && !impacto.is_empty() && !saltaria_selector;
        let respuesta = egui::Modal::new(Id::unique("confirmar_borrado")).show(ctx, |ui| {
            ui.set_width(440.0);
            ui.horizontal(|ui| {
                iconos::en_linea(ui, Icono::Aviso, tema::aviso());
                ui.heading(tf("borrar.titulo", &[("paso", &nombre)]));
            });
            if impacto.is_empty() {
                ui.label(t("borrar.fuente"));
            } else {
                ui.label(tf("borrar.impacto", &[("n", &impacto.len().to_string())]));
                for d in &impacto {
                    if let Some(p) = self.doc.paso(d) {
                        ui.label(format!(
                            "  •  {} — {}",
                            t(p.op.tipo().clave()),
                            self.resumen(d)
                        ));
                    }
                }
            }
            ui.add_space(8.0);
            ui.horizontal_wrapped(|ui| {
                if puede_reconectar {
                    let b = ui
                        .button(t("borrar.reconectar"))
                        .on_hover_text(t("borrar.reconectar.ayuda"));
                    if !ui.memory(|m| m.focused().is_some()) {
                        b.request_focus();
                    }
                    if b.clicked() {
                        decision = Some(Some(true));
                    }
                }
                let todo = ui.add(
                    egui::Button::new(RichText::new(t("borrar.todo")).color(crate::tema::panel()))
                        .fill(tema::error()),
                );
                if !puede_reconectar && !ui.memory(|m| m.focused().is_some()) {
                    todo.request_focus();
                }
                if todo.clicked() {
                    decision = Some(Some(false));
                }
                if ui.button(t("accion.cancelar")).clicked() {
                    decision = Some(None);
                }
            });
        });
        if respuesta.should_close() && decision.is_none() {
            decision = Some(None);
        }
        if let Some(d) = decision {
            self.borrar = None;
            if let Some(reconectar) = d {
                self.editar(|doc| {
                    doc.eliminar(&id, reconectar);
                });
                self.notificar(t("aviso.borrado"));
            }
        }
    }

    fn dialogo_ayuda(&mut self, ctx: &egui::Context) {
        if !self.ayuda {
            return;
        }
        let respuesta = egui::Modal::new(Id::unique("ayuda_teclado")).show(ctx, |ui| {
            ui.set_width(460.0);
            ui.heading(t("atajos.titulo"));
            ui.add_space(4.0);
            egui::Grid::new("atajos")
                .num_columns(2)
                .spacing([20.0, 5.0])
                .striped(true)
                .show(ui, |ui| {
                    for (tecla, clave) in [
                        (crate::textos::tr("Ctrl+Mayús+R"), "atajos.comparar"),
                        (crate::textos::tr("Ctrl+F"), "atajos.columnas"),
                        (crate::textos::tr("Ctrl+S"), "atajos.guardar"),
                        (crate::textos::tr("Ctrl+O"), "atajos.abrir"),
                        ("A / Insert", "atajos.anadir"),
                        ("I", "atajos.insertar"),
                        (crate::textos::tr("Flechas"), "atajos.navegar"),
                        ("Intro", "atajos.inspector"),
                        (crate::textos::tr("Tab / Mayús+Tab"), "atajos.tab"),
                        ("Supr", "atajos.borrar"),
                        (crate::textos::tr("Ctrl+C / Ctrl+V"), "atajos.duplicar"),
                        (crate::textos::tr("Ctrl+D"), "atajos.duplicar"),
                        (
                            crate::textos::tr("Ctrl+Z / Ctrl+Mayús+Z"),
                            "atajos.deshacer",
                        ),
                        ("L", "atajos.lista"),
                        ("F", "atajos.encuadrar"),
                        (crate::textos::tr("Ctrl + rueda"), "atajos.zoom_lienzo"),
                        ("Ctrl + / Ctrl −", "atajos.zoom"),
                        ("Esc", "atajos.cancelar"),
                        ("F1", "atajos.ficha"),
                        (crate::textos::tr("Mayús+F1"), "atajos.ayuda"),
                    ] {
                        ui.label(RichText::new(tecla).monospace().strong());
                        ui.label(t(clave));
                        ui.end_row();
                    }
                });
            ui.add_space(8.0);
            if ui.button(t("accion.cerrar")).clicked() {
                self.ayuda = false;
            }
        });
        if respuesta.should_close() {
            self.ayuda = false;
        }
    }

    fn aviso_flotante(&mut self, ctx: &egui::Context) {
        let Some((texto, _)) = &self.aviso else {
            return;
        };
        let texto = texto.clone();
        egui::Area::new(Id::unique("aviso"))
            .anchor(egui::Align2::CENTER_BOTTOM, egui::vec2(0.0, -40.0))
            .order(egui::Order::Tooltip)
            .interactable(true)
            .show(ctx, |ui| {
                egui::Frame::new()
                    .fill(tema::texto())
                    .corner_radius(6)
                    .inner_margin(egui::Margin::symmetric(14, 8))
                    .show(ui, |ui| {
                        ui.horizontal(|ui| {
                            ui.label(RichText::new(&texto).color(crate::tema::panel()));
                            if texto == t("aviso.borrado")
                                && self.hist.puede_deshacer()
                                && ui
                                    .add(
                                        egui::Button::new(
                                            RichText::new(t("barra.deshacer"))
                                                .color(crate::tema::panel())
                                                .underline(),
                                        )
                                        .frame(false),
                                    )
                                    .clicked()
                            {
                                self.deshacer();
                                self.aviso = None;
                            }
                        });
                    });
            });
    }
}

impl eframe::App for App {
    fn ui(&mut self, ui: &mut Ui, _frame: &mut eframe::Frame) {
        self.mostrar(ui);
    }
}

/// Texto y acción de un fallo para mostrarlo en cualquier panel.
pub fn caja_error(app: &mut App, ui: &mut Ui, fallo: &c::Failed) {
    let m = errores::traducir(&fallo.error, &app.doc);
    let mut accion = None;
    egui::Frame::new()
        .fill(tema::error_fondo())
        .stroke(egui::Stroke::new(1.0, tema::error()))
        .corner_radius(6)
        .inner_margin(10)
        .show(ui, |ui| {
            ui.set_width(ui.available_width());
            ui.horizontal(|ui| {
                iconos::en_linea(ui, Icono::Cruz, tema::error());
                ui.label(RichText::new(&m.titulo).strong().color(tema::error()));
            });
            ui.label(&m.detalle);
            ui.horizontal_wrapped(|ui| {
                if let Some((texto, a)) = &m.accion
                    && ui.button(texto).clicked()
                {
                    accion = Some(a.clone());
                }
                ui.label(
                    RichText::new(tf("error.codigo", &[("codigo", &m.codigo)]))
                        .small()
                        .monospace()
                        .color(tema::texto_suave()),
                );
            });
        });
    if let Some(a) = accion {
        app.ejecutar_accion(&a);
    }
}
