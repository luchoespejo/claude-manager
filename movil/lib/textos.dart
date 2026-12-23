/// Todos los textos de la interfaz, en un solo lugar. Las pantallas no escriben frases a mano:
/// así, si algún día hace falta otro idioma, se cambia este archivo y no las pantallas.
/// Los botones son de una sola palabra a propósito: en 390 px de ancho las frases se parten.
class T {
  static const appNombre = 'Claude Manager';

  // Pestañas
  static const tabAtencion = 'Atención';
  static const necesitanAtencion = 'Necesitan atención';
  static const enCurso = 'En curso';
  static const enCursoAyuda =
      'Trabajando ahora o con movimiento en las últimas 6 horas. Las demás están en Código.';
  static String haceDesde(Duration d) => d.inMinutes < 1
      ? 'hace un momento'
      : d.inMinutes < 60
      ? 'hace ${d.inMinutes} min'
      : 'hace ${d.inHours} h';
  static const tabCodigo = 'Código';
  static const tabOrquestadores = 'Orquestadores';
  static const tabConsumo = 'Consumo';
  static const tabTarjetas = 'Tarjetas';
  static const tabPrs = 'PRs';
  static const prsTitulo = 'Pull requests';

  // Jira (solo lectura)
  static const novedadesJira = 'Novedades de Jira';
  static const marcarVistas = 'Vistas';
  static const jiraVacio = 'Sin cuentas de Jira';
  static const jiraVacioDetalle =
      'Las cuentas de Jira se conectan desde la PC (Ajustes › Cuentas de Jira). Acá se ven las tarjetas, sin escribir.';
  static const jiraSinTarjetas = 'Sin tarjetas';
  static const jiraAbrir = 'Abrir';
  static const jiraDescripcion = 'Descripción';
  static const jiraSinDescripcion = 'La tarjeta no tiene descripción.';
  static const jiraAsignada = 'Asignada a';
  static const jiraDetalleFallo =
      'No se pudo traer el contenido de la tarjeta.';
  // ---- Panel de sprint (pestaña Tarjetas › Sprint)
  static const tarjetasFoco = 'Mi foco';
  static const tarjetasSprint = 'Sprint';
  static const sprintPanorama = 'Panorama';
  static const sprintRitmo = 'Ritmo';
  static const sprintEquipo = 'Equipo';
  static const sprintSubtareas = 'Contar subtareas';
  static const sprintSubtareasNota =
      'Jira las cuenta como actividades; así coinciden los números.';
  static const sprintFallo = 'No se pudo leer el sprint desde la PC.';
  static const sprintSinActivo =
      'No hay un sprint activo en esta cuenta. Cuando se inicie uno en Jira, aparece acá.';
  static const sprintSinFechas =
      'Sin fechas de inicio y fin no se puede dibujar el ritmo.';
  static const sprintHecho = 'Hecho';
  static const sprintEnCurso = 'En curso';
  static const sprintPorHacer = 'Por hacer';
  static const sprintTiempoTrabajo = 'Tiempo contra trabajo';
  static const sprintTiempoPasado = 'Tiempo transcurrido';
  static const sprintTrabajoCerrado = 'Trabajo cerrado';
  static const sprintPlazoCumplido = 'Plazo cumplido';
  static const sprintCerradasSemana = 'Cerradas esta semana';
  static const sprintIgualQue = 'Igual que la semana anterior';
  static const sprintSinAsignar = 'Sin asignar';
  static const sprintNadieTomo = 'Nadie las tomó todavía';
  static const sprintTodasDueno = 'Todas tienen dueño';
  static const sprintPuntos = 'Puntos';
  static const sprintObjetivo = 'Objetivo del sprint';
  static const sprintParaMirar = 'Para mirar';
  static const sprintNadaParado = 'Nada parado ni sin dueño.';
  static const sprintSinAsignarMin = 'Sin asignar';
  static const sprintTerminaHoy = 'Termina hoy';
  static const sprintSinCerrar = 'Sin cerrar';
  static const sprintRitmoHoy = 'Ritmo hasta hoy';
  static const sprintRitmoNecesario = 'Ritmo necesario';
  static const sprintPlazoPaso = 'El plazo ya pasó';
  static const sprintQuedanTitulo = 'Quedan';
  static const sprintPasadoPlazo = 'pasado el plazo';
  static const sprintAEsteRitmo = 'A este ritmo';
  static const sprintSinCerrarMin = 'sin cerrar';
  static const porDia = 'por día';
  static const sprintBurndown = 'Tarjetas sin cerrar, día por día';
  static const sprintReal = 'Real';
  static const sprintIdeal = 'Ideal';
  static const sprintProyeccion = 'Proyección al ritmo actual';
  static const sprintBurndownNota =
      'Se arma con la fecha en que se cerró cada tarjeta. No ve las que se sumaron o se sacaron a mitad del sprint.';
  static const sprintCerradasPorDia = 'Cerradas por día';
  static const sprintLineaTiempo = 'Línea de tiempo';
  static const sprintPorPersona = 'Por persona';
  static const sprintPorModulo = 'Por módulo';
  static const sprintModuloNota =
      'El módulo sale del prefijo del título (CLI, CIR, INV…), igual que en «Mi foco».';
  static String sprintQuedan(String d) => 'Quedan $d';
  static String sprintVencio(String d) => 'Venció hace $d';
  static String sprintActividades(int n) => '$n actividades (con subtareas)';
  static String sprintTarjetas(int n) => '$n tarjetas (sin subtareas)';
  static String sprintDeDias(int t, int d, int p) => '$t de $d días · $p %';
  static String sprintEstadoDe(int n) => 'Estado de las $n tarjetas';
  static String sprintPctHecho(String p) => '$p hecho';
  static String sprintPctEnCurso(String p) => '$p en curso';
  static String sprintPctSinEmpezar(String p) => '$p sin empezar';
  static String sprintCanceladas(int n) =>
      '$n ${n == 1 ? 'cancelada' : 'canceladas'} (no cuentan)';
  static String sprintMasQue(int n) => '$n más que la semana anterior';
  static String sprintMenosQue(int n) => '$n menos que la semana anterior';
  static String sprintConEstimacion(int n, int t) =>
      '$n de $t tarjetas tienen estimación';
  static String sprintQuietaHace(String estado, int d) =>
      '$estado hace $d días';
  static String sprintCerradasEn(int n, int d) =>
      '$n cerradas en $d ${d == 1 ? 'día' : 'días'}';
  static String sprintEnDias(int n, int d) =>
      '$n en $d ${d == 1 ? 'día' : 'días'}';
  static String sprintAlCierre(String f) => 'el $f, si nada cambia';
  static String sprintPromedio(String n) => 'Promedio $n por día';
  static String sprintHoy(String f) => 'hoy · $f';

  static const jiraAbrirSesion = 'Abrir sesión con esta tarjeta';
  static const sesionConTarjeta = 'Sesión con la tarjeta';
  static const sesionConTarjetaNota =
      'Claude arranca con el título y la descripción de la tarjeta, y la sesión queda vinculada a ella. La rama la elegís después, en la PC.';
  static const jiraSoloLectura =
      'Desde el celular se leen y se abren sesiones con ellas. Cambiar estado o reasignar se hace en la PC.';
  static const jiraPorHacer = 'Por hacer';
  static const apariencia = 'Apariencia';
  static const tamanoLetra = 'Letra del chat';
  static const tamanoLetraDetalle =
      'Solo cambia los mensajes del chat. Se suma al tamaño que ya tenga el teléfono.';
  static const tamanoLetraEjemplo = 'Así se van a leer los mensajes del chat.';
  static const jiraTrabajando = 'Trabajando ahora';
  static const jiraPrioridad = 'Prioridad máxima y alta';
  static const jiraProbar = 'Para probar';
  static String jiraVerMas(int n) => 'Ver $n más';
  static const jiraEnCurso = 'En curso';
  static const jiraHecho = 'Hecho';

  // Estados vacíos y avisos de pantallas que todavía no están
  static const enDesarrollo = 'En desarrollo';
  static const orquestadoresPendiente =
      'El manejo de orquestadores desde el celular se está diseñando. Por ahora se usan desde la PC.';
  static const pronto = 'Todavía no está hecha';

  // Conexión con la PC
  static const conectarTitulo = 'Conectar con tu PC';
  static const conectarExplicacion =
      'El celular se comunica con Claude Manager por Tailscale. Nada pasa por internet abierto.';
  static const enlace = 'Enlace de la PC';
  static const enlaceAyuda = 'https://pc.tu-red.ts.net/login?k=…';
  static const conectar = 'Conectar';
  static const conectando = 'Conectando…';
  static const dondeClave =
      'El QR y el enlace están en la PC: Ajustes → Acceso remoto. Trae la dirección y la clave juntas.';
  static const faltaDireccion = 'Pegá el enlace de la PC';
  static const faltaClave =
      'Ese enlace no trae la clave: usá el completo, el del QR (termina en ?k=…)';
  static const sinConexion =
      'No se pudo llegar a la PC. Revisá que Tailscale esté activo en los dos.';

  // Atención
  static const pcConectada = 'PC conectada';
  static const sinConexionPc = 'Sin conexión';
  static const actualizando = 'Actualizando…';
  static const permisosPendientes = 'Permisos pendientes';
  static const esperanRespuesta = 'Esperan tu respuesta';
  static const codigoTrabajando = 'Código trabajando';
  static const permitir = 'Permitir';
  static const rechazar = 'Rechazar';
  static const pregunta = 'Pregunta';
  static const responderEnPc = 'Respondela desde la PC';
  static String trabajandoConAgentes(int n) =>
      n == 1 ? 'Trabajando · 1 agente' : 'Trabajando · $n agentes';
  static const sinActividad = 'Sin actividad';
  static const enSegundoPlano = 'Corriendo en segundo plano';

  static String agentesEnMarcha(int n) =>
      n == 1 ? '1 agente en marcha' : '$n agentes en marcha';
  static const todoTranquilo = 'Nada necesita tu atención';
  static const todoTranquiloDetalle =
      'Cuando una sesión pida un permiso o te espere, aparece acá.';
  static const sesionSinNombre = 'sesión';
  static const noSePudoDecidir =
      'No se pudo enviar la decisión. Probá de nuevo.';

  // Código
  static const todos = 'Todos';
  static const esperaRespuesta = 'Espera tu respuesta';
  static const trabajando = 'Trabajando';
  static const detenida = 'Detenida';
  static const pidePermiso = 'Pide permiso';
  static const sinSesiones = 'No hay sesiones de código';
  static const sinSesionesDetalle =
      'Las sesiones que abras en la PC aparecen acá.';
  static String pidenPermiso(int n) =>
      n == 1 ? '1 pide permiso' : '$n piden permiso';

  // Chat
  static const escribiAlgo = 'Escribí un mensaje';
  static const enviar = 'Enviar';
  static const detener = 'Detener';
  static const volver = 'Volver';
  static const confianzaTitulo = 'Claude pregunta si confiás en esta carpeta';
  static const confianzaDetalle =
      'Antes de empezar, Claude Code pide permiso para leer y ejecutar lo que haya en la carpeta. Confiá solo si es tuya.';
  static const confiar = 'Confiar en la carpeta';
  static const noConfiar = 'No confiar';
  static const arranquePideTitulo = 'Claude espera una respuesta';
  static const arranquePideDetalle =
      'La app no reconoce esta pregunta: contestala desde la terminal en la PC. Esto es lo que se ve:';
  static const bloqueoConfianza = 'Claude espera que confíes en la carpeta: contestalo en la tarjeta de arriba.';
  static const bloqueoOtro = 'Claude espera una respuesta en la terminal de la PC antes de recibir mensajes.';

  /// Por qué el servidor frenó un mensaje (`trust`, `other`) dicho para una persona.
  static String motivoBloqueo(String r) => switch (r) {
    'trust' => bloqueoConfianza,
    'other' => bloqueoOtro,
    _ => r,
  };

  static const esperandoConversacion = 'Claude está listo. Escribí tu primer mensaje para empezar.';
  static const sinConversacion = 'Todavía no hay mensajes';
  static const reconectando = 'Reconectando con la PC…';
  static const noSeEnvio = 'No hay conexión: el mensaje no se envió';
  static const tabChat = 'Chat';
  static const tabArchivos = 'Archivos';
  static const tabEnlaces = 'Enlaces';
  static const tabGit = 'Git';
  static const tabHistorial = 'Historial';
  static const tabTareas = 'Tareas';
  static const tareaHint = 'Agregá una tarea… (#etiqueta)';
  static const tareaAgregar = 'Agregar tarea';
  static const tareaEditar = 'Editar tarea';
  static const tareaBorrar = 'Borrar la tarea';
  static const tareasPendientes = 'Pendientes';
  static const tareasHechas = 'Hechas';
  static const tareasTodas = 'Todas';
  static const tareasVacias = 'No hay nada en tu lista';
  static const tareasSinFiltro = 'Nada con este filtro';
  static String tareasPendientesN(int n) =>
      n == 1 ? '1 pendiente' : '$n pendientes';
  static const tareaNoSePudo = 'No se pudo guardar el cambio';

  // Solo lectura
  static const soloLectura = 'solo lectura';
  static const avisoSoloLectura =
      'Se ve lo que hay en la PC. Para cambiar algo, pedíselo a Claude en el chat.';
  static const subirNivel = 'Subir un nivel';
  static const carpetaVacia = 'La carpeta está vacía';
  static const reintentar = 'Reintentar';
  static String comandosNada(String q) => 'Nada coincide con «$q»';
  static const comandosError = 'No se pudo traer la lista de skills y comandos';
  static const vistaFormateada = 'Vista';
  static const vistaCodigo = 'Código';
  static const noSePuedeMostrar = 'Este archivo no se puede mostrar acá';
  static const archivoSensible =
      'Es un archivo sensible: solo se ve desde la PC';
  static const sinRepo = 'Esta carpeta no es un repositorio de git';
  static const cambiosSinCommit = 'Cambios sin commitear';
  static const ultimosCommits = 'Últimos commits';
  static const sinCambios = 'No hay cambios';
  static const avisoGit = 'Stage y commit se piden en el chat.';
  static const sinDiff = 'No hay diferencias para mostrar';
  static const conversaciones = 'Conversaciones de esta carpeta';
  static const sinConversaciones = 'Todavía no hay conversaciones guardadas';
  static const actual = 'actual';
  static const avisoHistorial =
      'Para retomar una conversación anterior, pedíselo a Claude en el chat.';
  static String porSubirBajar(int subir, int bajar) =>
      '↑ $subir por subir · ↓ $bajar por bajar';
  static String haceTiempo(String t) => 'hace $t';

  // Menú de la sesión
  static const menuRenombrar = 'Renombrar';
  static const menuReiniciar = 'Reiniciar';
  static const menuReiniciarDetalle = 'Retoma la conversación';
  static const menuBifurcar = 'Bifurcar la conversación';
  static const menuBifurcarDetalle = 'La original sigue donde está';
  static const menuMover = 'Mover a workspace';
  static const menuCerrar = 'Cerrar sesión';
  static const menuCerrarDetalle = 'Corta el proceso en la PC';
  static const cancelar = 'Cancelar';
  static const guardar = 'Guardar';
  static const nombreSesion = 'Nombre de la sesión';
  static const mas = 'Más opciones';
  static const confirmarCerrar = '¿Cerrar la sesión?';
  static const confirmarCerrarDetalle =
      'Se corta el proceso en la PC. La conversación queda guardada.';
  static const cerrar = 'Cerrar';
  static const noSePudo = 'No se pudo hacer. Probá de nuevo.';

  // Sesión detenida
  static const sesionDetenida = 'La sesión está detenida';
  static const sesionDetenidaDetalle =
      'El proceso se cortó (por ejemplo, al reiniciar el servicio). La conversación se conserva y se retoma al reabrir.';
  static const reabrir = 'Reabrir';
  static const reabrirParaEscribir = 'Reabrí la sesión para escribir';

  // Hoja de permiso y preguntas
  static const pidePermisoTitulo = 'pide permiso';
  static const teHacePregunta = 'Te hace una pregunta';
  static const aprobar = 'Aprobar';
  static const despues = 'Después';
  static const responder = 'Responder';
  static const otraRespuesta = 'Otra respuesta…';
  static const escribiRespuesta = 'Escribí tu respuesta';
  static const verPedido = 'Ver';
  static const claudeEspera = 'Claude espera tu decisión';
  static const claudePregunta = 'Claude te hizo una pregunta';
  static const contestarTodas = 'Contestá todas las preguntas';

  // Dictado e imágenes
  static const dictar = 'Dictar';
  static String imagenesN(int n, int max) => '$n de $max adjuntos';
  static const agregarMasImagenes = 'Agregar más';
  static const quitarImagen = 'Quitar imagen';
  static const dictarEnLaCaja = 'Dictar y sumar al texto';
  static const pararDictado = 'Parar';
  static const adjuntar = 'Adjuntar';
  static const grabando = 'Grabando…';
  static const transcribiendo = 'Pasando a texto…';
  static const textoDictado = 'Texto (podés corregirlo antes de enviar)';
  static const descartar = 'Descartar';
  static const repetir = 'Repetir';
  static const parar = 'Parar';
  static const grabar = 'Grabar';
  static const toqueParaHablar = 'Tocá para hablar';
  static const archivo = 'Archivo';
  static const archivoNota = 'PDF, texto, CSV, Word, Excel… hasta 15 MB';
  static const camara = 'Cámara';
  static const galeria = 'Galería';
  static const sePuebaALaPc = 'se sube a la PC';
  static const acompanar = 'Agregá un texto o dictalo con el micrófono…';
  static const subiendo = 'Subiendo…';
  static const noSeSubio = 'No se pudo subir lo adjunto';
  static const pcSinArchivos =
      'La PC todavía no acepta archivos: hay que actualizar su servidor.';

  // Consumo
  static const consumoTitulo = 'Consumo';
  static const ventana5h = 'Ventana de 5 h';
  static const semana = 'Semana';
  static const sinDatosConsumo =
      'Todavía no hay datos: aparecen cuando la cuenta responde en una sesión';
  static const quienConsume = 'Sesiones trabajando';
  static const contexto = 'contexto';
  static const costoTokens = 'Costo de tokens';
  static const costoTokensDetalle =
      'Hoy, semana y mes · por cuenta y por sesión';
  static const costoTokensPendiente =
      'La PC todavía no guarda cuántos tokens gasta cada sesión, así que no hay de dónde sacar esta cuenta. Se agrega cuando el servidor lo registre.';
  static const ajustes = 'Ajustes';
  static String seRenueva(String cuando) => 'Se renueva $cuando';
  static String actualizado(String cuando) => 'actualizado $cuando';

  // Ajustes y conexión
  static const conexion = 'Conexión';
  static const conectadaPorTailscale = 'Conectada por Tailscale';
  static const sinConexionTailscale = 'Sin conexión con la PC';
  static const desvincular = 'Desvincular esta PC';
  static const desvincularDetalle = 'Borra la clave de esta PC guardada acá';
  static const confirmarDesvincular = '¿Desvincular esta PC?';
  static const confirmarDesvincularDetalle =
      'Para volver a usarla hay que conectarla de nuevo con su clave. Las otras PC vinculadas siguen como están.';
  static const agregarPc = 'Agregar otra PC';
  static const agregarPcDetalle = 'Escaneá su QR o pegá su enlace';
  static const tocaParaCambiar = 'Tocá para cambiar a esta PC';
  static const version = 'Claude Manager móvil · versión de prueba';

  // Nueva sesión
  static const nuevaSesion = 'Nueva sesión';
  static const retomarChat = 'Retomar un chat anterior';
  static const retomarChatDetalle =
      'Elegí una conversación de cualquier cuenta y carpeta: se abre una sola sesión que la sigue.';
  static String retomarChatDe(String carpeta) => 'Retomar un chat de $carpeta';
  static String carpetaConChats(int n) => n == 1
      ? 'Esta carpeta ya tiene una conversación de Claude.'
      : 'Esta carpeta ya tiene $n conversaciones de Claude.';
  static const retomarEsta = 'Retomar…';
  static const todasLasCuentas = 'Todas las cuentas';
  static const chatSinTexto = '(sin texto)';
  static const sinChats = 'No hay conversaciones.';
  static const sinChatsDeCuenta = 'No hay conversaciones de esa cuenta.';
  static const verMas = 'Ver más';
  static const noSePudoCargarChats = 'No se pudieron cargar las conversaciones.';
  static const tipo = 'Tipo';
  static const tipoClaude = 'Claude';
  static const tipoShell = 'Shell';
  static const cuenta = 'Cuenta';
  static const carpeta = 'Carpeta';
  static const cambiar = 'Cambiar';
  static const recientes = 'Recientes';
  static const modelo = 'Modelo';
  static const modeloPredeterminado = 'Predeterminado';
  static const pantallaCompleta = 'Pantalla completa';
  static const pantallaCompletaDetalle = 'Mejor mouse en la terminal';
  static const abrirSesion = 'Abrir sesión';
  static const abriendo = 'Abriendo…';
  static const elegirCarpeta = 'Elegir carpeta';
  static const usarEstaCarpeta = 'Usar esta';
  static const sinSubcarpetas = 'No hay subcarpetas';
  static const nuevaCarpeta = 'Nueva carpeta';
  static const nombreCarpeta = 'Nombre de la carpeta';
  static const crearCarpeta = 'Crear';
  static const noSePudoAbrir = 'No se pudo abrir la sesión';
  static const elegiCarpeta = 'Elegí una carpeta';
  static const porDefecto = 'por defecto';
  static String modeloPorDefecto(String hoy) =>
      hoy.isEmpty ? 'Por defecto' : 'Por defecto (hoy: $hoy)';
  static const masModelos = 'Más modelos';
  static const cargandoModelos = 'Cargando modelos de la cuenta…';
  static const sinModelos = 'No se pudieron cargar los modelos de la cuenta.';
  static String contextoDe(String n) => 'contexto $n';
  static String salidaMax(String n) => 'salida máx. $n';
  static const modoRapido = 'modo rápido';
  static const pensamiento = 'Pensamiento';
  static String pensamientoPorDefecto(String nivel) =>
      nivel.isEmpty ? 'por defecto' : 'por defecto ($nivel)';
  static const defecto = 'defecto';
  static const arranque = 'Arranque';
  static const arranqueCompleto = 'Completo';
  static const arranqueLiviano = 'Liviano';
  static const arranqueDiagnostico = 'Diagnóstico';
  static const arranqueCompletoNota =
      'Claude arranca como siempre, con todo lo que tenga tu cuenta: MCP, plugins, skills y hooks.';
  static const arranqueLivianoNota =
      'Menos herramientas en paralelo y los servidores MCP se conectan de a uno. Para cuando hay muchos MCP o plugins y el arranque se pone pesado.';
  static const arranqueDiagnosticoNota =
      'Arranca sin plugins, skills, CLAUDE.md, hooks ni MCP, para saber si un fallo viene de la configuración. La app no recibe el estado ni los permisos de esa sesión: se contestan en la terminal de la PC.';
  static const comoSeMuestra = 'Cómo se muestra';
  static const workspace = 'Workspace';
  static const nombre = 'Nombre';
  static const nombreAyuda = 'Por defecto, el nombre de la carpeta';
  static const nombreAyudaWorktree = 'Obligatorio: nombre de la sesión y del worktree';

  // Worktrees
  static const worktreeCrear = 'Crear un worktree nuevo';
  static const worktreeCrearDetalle =
      'Una carpeta y una rama propias de esta sesión, para trabajar en dos cosas a la vez del mismo repo. Sale del HEAD actual.';
  static const worktreeNombreObligatorio =
      'Con un worktree el nombre es obligatorio: de ahí salen la carpeta y la rama';
  static const worktreeTitulo = 'Worktree de la sesión';
  static const worktreeDejar = 'Dejarlo';
  static const worktreeBorrar = 'Borrar';
  static const worktreeBorrarIgual = 'Borrar igual';
  static const worktreeLimpio = 'No tiene cambios sin commitear ni commits sin subir.';
  static String worktreePendiente(int sinCommitear, int sinSubir) =>
      'Tiene $sinCommitear archivo(s) con cambios sin commitear y $sinSubir commit(s) sin subir: borrarlo los pierde.';
  static String worktreeQuedo(String motivo) =>
      'Se cerró la sesión, pero el worktree quedó: $motivo';
  static const worktreeBorrado = 'Sesión cerrada y worktree borrado';
  static const elegir = 'Elegir';

  // Avisos
  static String avisoPermiso(String sesion) => '$sesion pide permiso';
  static String avisoPregunta(String sesion) => '$sesion te pregunta algo';
  static String avisoEspera(String sesion) => '$sesion te necesita';
  static String avisoTermino(String sesion) => '$sesion terminó';
  static const avisosTitulo = 'Avisos';
  static const avisoPermisosAjuste = 'Permisos pendientes';
  static const avisoPermisosDetalle = 'Con botones para aprobar o rechazar';
  static const avisoTerminoAjuste = 'Sesión terminó o espera respuesta';
  static const avisoNoMolestar = 'No molestar de noche';
  static const avisoNoMolestarDetalle =
      '23:00 a 07:00 · los permisos igual avisan';
  static const avisoPermisosSinBotones = 'Abrí la app para aprobar o rechazar';
  static const seguridad = 'Seguridad';
  static const huellaPermisos = 'Huella para aprobar permisos';
  static const huellaPermisosDetalle =
      'Los avisos no traen botones: se decide dentro de la app';
  static const bloquearAlAbrir = 'Bloquear al abrir la app';
  static const huellaNoDisponible =
      'Este celular no tiene huella ni bloqueo de pantalla configurado';
  static const confirmaHuella = 'Confirmá que sos vos';
  static const desbloquear = 'Desbloquear';
  static const bloqueada = 'App bloqueada';
  static const siguiendo = 'Siguiendo tus sesiones';
  static const avisoConectado = 'Claude Manager · Conectado';
  static const avisoSinConexion = 'Claude Manager · Sin conexión';
  static const avisoReintentando =
      'Reintentando. Hasta que vuelva la conexión no llegan avisos.';

  // Cola sin conexión
  static const seEnviaAlReconectar = 'Sin conexión: sale cuando vuelva';

  // QR de vinculación
  static const escanearQr = 'Escanear QR';
  static const escanearTitulo = 'Escanear el QR de la PC';
  static const escanearAyuda = 'En la PC: Ajustes → Acceso remoto';
  static const qrNoEsDeLaPc = 'Ese QR no es de Claude Manager';
  static const oEscribi = 'o pegá el enlace';
  static const pcNoContesta =
      'La PC no contestó a tiempo. Revisá que Tailscale esté activo y la puerta HTTPS creada (tailscale serve --bg 8790).';
  static String noSePudoVincular(String motivo) =>
      'No se pudo vincular ($motivo). Probá de nuevo o pegá el enlace completo.';
  static String noSeGuardoVinculo(String motivo) =>
      'Vinculado, pero el celular no pudo guardarlo ($motivo). Al reabrir habrá que vincular de nuevo.';
  static const diagnostico =
      'Diagnóstico: el celular no pudo guardar el vínculo';

  // Registro
  static const registro = 'Registro';
  static const registroVacio = 'Todavía no hay nada anotado.';
  static const registroCopiado = 'Registro copiado: pegalo en un mensaje';
  static const copiar = 'Copiar';
  static const borrar = 'Borrar';

  // Envío de mensajes
  static const enviando = 'Enviando…';
  static const menuInterrumpir = 'Interrumpir';
  static const menuInterrumpirDetalle =
      'Como el botón rojo: frena lo que está haciendo (Esc)';
  static const menuCancelarCtrlC = 'Cancelar (Ctrl+C)';
  static const menuCancelarCtrlCDetalle =
      'Corta la acción en curso. Se manda una sola vez';
  static const enviarYa = 'Enviar ya';
  static const dejarEnCola =
      'Dejar en cola (Claude lo lee al terminar el paso)';
  static const irAlFinal = 'Ir al último mensaje';
  static const enCola = 'En cola: Claude lo lee al terminar el paso actual.';
  static const sinConfirmar = 'No se confirmó. Revisá la sesión en la PC.';
  static const editar = 'Editar';
  static const contextoSesion = 'Contexto de la sesión';
  static const idSesion = 'ID de la sesión';
  static const cacheTitulo = 'Caché';
  static const cacheVencida =
      'Venció: el próximo mensaje recarga todo el contexto a precio completo.';
  static String cacheViva(String falta, String tokens) =>
      'Vence en $falta · $tokens tokens cargados';
  static const cacheAyuda =
      'Con la caché viva, el próximo mensaje cuesta una fracción.';
  static const verUso = 'Ver consumo y contexto';
  static const ocultarUso = 'Ocultar consumo y contexto';
  static const usoSinDatos = 'Todavía no hay datos de consumo de esta cuenta.';
  static String usoActualizado(String t) => 'Dato de hace $t';

  // Enlaces
  static const abrir = 'Abrir';
  static const enlaceCopiado = 'Enlace copiado';
  static const copiarArchivo = 'Copiar el contenido del archivo';
  static const enlacesVacio = 'Todavía no hay enlaces';
  static const enlacesVacioDetalle =
      'Acá aparecen las direcciones y los archivos que se mencionen en la conversación. Tocá uno para abrirlo; mantené apretado para copiarlo.';
  static const copiarRuta = 'Copiar la ruta';
  static const rutaCopiada = 'Ruta copiada';
  static const menuCopiarRepo = 'Copiar la ruta del repo';
  static const copiarRutaCompleta = 'Copiar la ruta completa';
  static const copiarRutaEnRepo = 'Copiar la ruta dentro del repo';
  static const enlaceFueraDeCarpeta =
      'Está fuera de la carpeta de la sesión: el celular no puede abrirlo. Podés copiar la ruta o pedirle a Claude una copia en .docs.tmp/.';
  static const guardarEnDocs = 'Pedirle a Claude una copia en .docs.tmp/';
  static const copiaPedida =
      'Se lo pedí a Claude. Cuando termine, la copia aparece en esta lista y se puede abrir.';
  static const archivoCopiado = 'Contenido copiado';
  static const copiarDescripcion = 'Copiar la descripción';
  static const copiarCodigo = 'Copiar';
  static const codigoCopiado = 'Copiado';

  // Dictado con Groq
  static const dictadoTitulo = 'Dictado';
  static const groqConfigurada =
      'Dictado directo con Groq activado. Si falla, se usa la PC.';
  static const groqSinClave =
      'Sin clave de Groq: el dictado pasa por la PC (más lento).';
  static const groqConectado = 'Groq conectado';
  static const groqConectadoApagado = 'Groq conectado, pero apagado';
  static const groqDictarCon = 'Dictar con Groq';
  static const groqDictarConOn = 'Rápido: el audio va directo del teléfono';
  static const groqDictarConOff = 'Apagado: todo el dictado pasa por la PC';
  static const groqCambiarClave = 'Cambiar clave';
  static const groqCancelar = 'Cancelar';
  static const groqCupoTitulo = 'Pedidos disponibles';
  static const groqCupoRepone =
      'El cupo se repone de a poco: 1 pedido cada 43 s. Con uso normal casi no baja.';
  static String groqCupo(int restantes, int limite) => '$restantes de $limite';
  static const groqCupoSinDato =
      'Se muestra después del primer dictado con Groq.';
  static const groqClaveEtiqueta = 'Clave de Groq';
  static const groqClaveAyuda = 'Pegala acá; queda cifrada en este teléfono';
  static const guardarYProbar = 'Guardar y probar';
  static const quitarClave = 'Quitar clave';
  static const claveGuardadaOk = 'Clave guardada y verificada';
  static String claveGuardadaSinVerificar(String motivo) =>
      'Clave guardada, pero no se pudo verificar: $motivo';
  static const claveRechazada = 'Groq rechazó esa clave. No se guardó.';
  static const claveQuitada = 'Clave quitada';
  static String transcriptoPor(String motor) =>
      motor == 'Groq' ? 'Transcripto con Groq' : 'Transcripto por la PC';

  // Baúl
  static const baul = 'Baúl';
  static const baulExplicacion =
      'Dejá acá lo que quieras pasarle a Claude cuando no estás en la PC. Queda guardado en una carpeta de la PC que no va a git. Desde el teléfono no se puede volver a leer.';
  static const baulTitulo = 'Título';
  static const baulTexto = 'Texto';
  static const baulSecreto = 'Es un secreto';
  static const baulSecretoDetalle =
      'Clave o token: Claude lo usa sin leerlo ni mostrarlo.';
  static const baulSinCuenta = 'Sin cuenta';
  static const baulGuardando = 'Guardando…';
  static const baulGuardado = 'Guardado en el baúl de la PC';
  static const baulNoSeGuardo = 'No se pudo guardar: revisá la conexión';
  static const baulNoCargo = 'No se pudo ver el baúl';
  static const baulGuardados = 'En el baúl';
  static const baulVacio = 'No hay nada guardado';
  static const baulBorrar = 'Borrar del baúl';
  static const baulEntrada = 'Baúl';
  static const baulEntradaDetalle = 'Pasarle datos a Claude sin estar en la PC';

  // Orquestadores
  static const orqTitulo = 'Orquestadores';
  static const orqMenu = 'Más opciones';
  static const orqNuevo = 'Nuevo orquestador';
  static const orqTodos = 'Todos';
  static const orqFiltroTrabajando = 'Trabajando';
  static const orqFiltroEsperan = 'Esperan tu OK';
  static const orqEspera = 'Espera tu OK';
  static const orqTrabajando = 'Trabajando';
  static const orqQuieto = 'Quieto';
  static const orqDetenido = 'Detenido';
  static const orqVacio =
      'No hay orquestadores. Creá uno con el botón de arriba.';
  static const orqVacioFiltro = 'Ningún orquestador cumple ese filtro.';
  static String orqResumen(int activos, int detenidos) =>
      '$activos ${activos == 1 ? 'activo' : 'activos'} · $detenidos ${detenidos == 1 ? 'detenido' : 'detenidos'}';
  static String orqWorkers(int usados, int maximo) =>
      '$usados / $maximo workers';
  static String orqPasos(int n) => '$n ${n == 1 ? 'paso' : 'pasos'}';
  static String orqAprobaciones(int n) =>
      '$n ${n == 1 ? 'aprobación pendiente' : 'aprobaciones pendientes'}';
  static String orqVentana(int pct) => 'ventana $pct %';
  static const orqHablar = 'Hablar con el orquestador';
  static const orqLimites = 'Ajustar límites';
  static const orqBorrar = 'Borrar orquestador';
  static const orqPorArea = 'Por área';
  static const orqSinAsignar = 'Sin asignar';
  static const orqWorkersTitulo = 'Workers';
  static const orqSinWorkers =
      'Todavía no lanzó ningún worker. Escribile en el chat qué querés que haga.';
  static const orqRuns = 'Runs listos';
  static const orqRunsNota =
      'Dejar como rama no toca tu repo. Aplicar une el trabajo a la rama que tenés abierta en la PC.';
  static String orqArchivos(int n) => '$n ${n == 1 ? 'archivo' : 'archivos'}';
  static const orqAplicar = 'Aplicar';
  static const orqDescartar = 'Descartar';
  static const orqEtiqueta = 'Orquestador';
  static const orqPreguntaTitulo = 'Te hizo una pregunta';
  static const orqPreguntaDetalle = 'Respondele en el chat del orquestador.';
  static const sigueTitulo = 'Qué sigue';
  static const sigueDetenidoTitulo = 'Detenido';
  static const sigueDetenidoDetalle =
      'No hace nada hasta que lo reanudes desde su chat.';
  static const sigueGestionTitulo = 'Te espera un permiso';
  static String sigueGestionDetalle(String worker) =>
      'El worker «$worker» pide permiso para seguir. Contestá abajo: hasta entonces está parado.';
  static const sigueFondoTitulo = 'Corriendo en segundo plano';
  static String sigueFondoDetalle(String que, int mas, Duration hace) =>
      '«$que»${mas > 0 ? ' y $mas más' : ''} corre${mas > 0 ? 'n' : ''} en la sesión del orquestador, no en un worker (${haceDesde(hace)}). '
      'No hace falta que hagas nada: sigue cuando termine.';
  static const sigueTrabajandoTitulo = 'Trabajando';
  static String sigueTrabajandoDetalle(String worker, int mas) =>
      '«$worker»${mas > 0 ? ' y $mas más' : ''} está${mas > 0 ? 'n' : ''} trabajando. No hace falta que hagas nada: el servidor junta solo lo que termina cada uno.';
  static const sigueRevisarTitulo = 'Listo para revisar';
  static String sigueRevisarDetalle(int archivos) =>
      'Los workers terminaron y sus cambios ya están juntos ($archivos ${archivos == 1 ? 'archivo' : 'archivos'}). '
      'Mirá el diff y usá «Dejar como rama». Si falta algo, pedíselo al orquestador en el chat: él se lo devuelve al worker.';
  static const sigueSueltosTitulo = 'Hay cambios sueltos';
  static const sigueSueltosDetalle =
      'Un worker terminó con cambios que no entraron a ningún run. Mirá su trabajo en la lista de workers.';
  static const sigueInicioTitulo = 'Sin empezar';
  static const sigueInicioDetalle =
      'Escribile al orquestador en el chat qué querés que haga. Él reparte el trabajo en workers.';
  static const sigueNadaTitulo = 'Sin pendientes';
  static const sigueNadaDetalle =
      'No queda nada por revisar. Hablale en el chat si querés pedirle otra tarea.';
  static const orqRolesEtiqueta = 'Roles';
  static const orqSinRolesElegidos = 'ninguno, tocá para elegir';
  static const orqSoloLeeMin = 'solo lee';
  static const orqEntregar = 'Dejar como rama';
  static const orqEntregarTitulo = 'Dejar como rama';
  static const orqEntregarDetalle =
      'El trabajo queda en una rama de tu repo en la PC. Tu rama actual no se toca y no se hace push. '
      'Si dejás el nombre vacío queda el automático; después se puede renombrar.';
  static const orqEntregarHint = 'feat/WEB-123-descripcion-corta';
  static String orqRamaLista(String rama) => 'Rama lista: $rama';
  static const orqAplicarAMiRama = 'Aplicar a mi rama';
  static const orqVerDiff = 'Ver diff';
  static const orqPararTodo = 'Parar todo';
  static String orqParados(int n) =>
      n == 0 ? 'No había workers en marcha' : 'Se cortó $n';
  static String orqPidePermiso(String worker) =>
      'Pide permiso · worker «$worker»';
  static const orqEjecutarComando = 'Ejecutar comando';
  static const orqDenegar = 'Denegar';
  static const orqSiempre = 'Permitir siempre este comando';
  static const orqSiempreNota = 'Vale solo para este orquestador.';
  static String orqMasEnEspera(int n) => '$n más en espera.';
  static const orqSinConfirmar = 'No se pudo confirmar tu identidad';
  static const orqConfirmarAplicar = '¿Aplicar este run?';
  static const orqConfirmarAplicarDetalle =
      'Une la rama del run a tu repo local. Podés revisar antes el diff.';
  static const orqConfirmarDescartarRun = '¿Descartar este run?';
  static const orqConfirmarDescartarRunDetalle =
      'Se borra la rama con lo que hicieron los workers. No se puede deshacer.';
  static const orqCancelarWorker = 'Cancelar worker';
  static const orqDescartarWorker = 'Descartar su trabajo';
  static const orqResultado = 'Resultado';
  static const orqSinResultado = 'Todavía no devolvió nada.';
  static String orqUsando(String herramienta) => 'Usando $herramienta';
  static String orqPasosDe(int n, int max) =>
      max > 0 ? '$n / $max pasos' : orqPasos(n);
  static String orqEstadoWorker(String estado, {bool espera = false}) => espera
      ? 'Espera tu OK'
      : switch (estado) {
          'queued' => 'En cola',
          'running' => 'Trabajando',
          'waiting' => 'Espera tu OK',
          'done' => 'Terminó',
          'failed' => 'Falló',
          'cancelled' => 'Cancelado',
          'timeout' => 'Se pasó de tiempo',
          'interrupted' => 'Interrumpido',
          _ => estado,
        };

  // Borrar un orquestador
  static String orqBorrarTitulo(String nombre) => '¿Borrar «$nombre»?';
  static const orqBorrarAviso =
      'Se hace todo junto y no se puede deshacer. Lo que no apliques se pierde.';
  static const orqBorrarMarcha = 'Workers en marcha que se cortan';
  static const orqBorrarWorktrees = 'Worktrees que se borran';
  static const orqBorrarRamas = 'Ramas que se borran';
  static const orqBorrarRuns = 'Runs sin aplicar que se pierden';
  static const orqBorrarSesion = 'La sesión del orquestador';
  static const orqBorrarSeCierra = 'se cierra';
  static const orqBorrarEscribi = 'Escribí el nombre para confirmar';
  static const orqBorrarTodo = 'Borrar todo';
  static const orqBorrado = 'Orquestador borrado';

  // Alta de un orquestador (3 pasos)
  static String orqPaso(int n, String que) => 'Paso $n de 3 · $que';
  static const orqPaso1 = 'Nombre, cuenta y modelo';
  static const orqPaso2 = 'Carpetas y roles';
  static const orqPaso3 = 'Límites y resumen';
  static String orqCuentasDisponibles(int n) =>
      '$n ${n == 1 ? 'cuenta disponible' : 'cuentas disponibles'}';
  static const orqCuentaNota =
      'Se elige de la lista de cuentas que tengas. Los modelos salen de la cuenta elegida.';
  static const orqModeloOrq = 'Modelo del orquestador';
  static const orqEsfuerzoNota =
      'Los niveles dependen del modelo: se muestran solo los que ese modelo admite.';
  static const orqBase = 'Base del orquestador';
  static const orqBaseNota =
      'Acá viven su memoria y sus reglas. No es un proyecto: así no se mezcla con el back ni el front.';
  static const orqSiguiente = 'Siguiente';
  static const orqAtras = 'Atrás';
  static const orqCrear = 'Crear orquestador';
  static const orqCreando = 'Creando…';
  static const orqNoSePudoCrear = 'No se pudo crear el orquestador';
  static const orqCarpetas = 'Carpetas donde pueden trabajar';
  static const orqRolesQueEntran = 'Marcá los roles que trabajan en esta carpeta';
  static const orqCarpetasAyuda =
      'Cada carpeta dice qué roles trabajan ahí. El interruptor de cada rol marca si puede modificar archivos o solo mirar.';
  static const orqAjustesRol = 'Ajustes por rol (opcional)';
  static const orqAjustesRolAyuda = 'Modelo, pensamiento y pasos, solo en esta corrida';
  static const orqNoEntra = 'No entra';
  static const orqEdita = 'Edita';
  static const orqSoloLee = 'Solo lee';
  static const orqEditaDetalle =
      'Trabaja en su propia copia de la carpeta y puede cambiar archivos.';
  static const orqSoloLeeDetalle =
      'Analiza y responde; no cambia nada en esa carpeta.';
  static const orqEligiRoles =
      'Elegí primero los roles de esta corrida, más abajo.';
  static const orqSinRolesNota =
      'Una carpeta sin ningún rol que entre no lleva regla: cualquier rol puede trabajar ahí.';
  static const orqAgregarCarpeta = '+ Agregar carpeta';
  static const orqQuitarCarpeta = 'Quitar carpeta';
  static const orqRolesCorrida = 'Roles de esta corrida';
  static const orqRolesNota =
      'Los roles se crean y editan en la PC. Acá solo los elegís; tocá uno para ajustarlo en esta corrida.';
  static const orqRolesVacio = 'La PC todavía no tiene roles.';
  static String orqRolLinea(String modelo, String esfuerzo, int pasos) => [
    if (modelo.isNotEmpty) modelo,
    if (esfuerzo.isNotEmpty) esfuerzo,
    if (pasos > 0) 'hasta $pasos pasos',
  ].join(' · ');
  static const orqAjustarRol = 'Ajustar rol en esta corrida';
  static const orqRolHereda = 'El del orquestador';
  static const orqPlan = 'Tu plan';
  static const orqFrenarVentana = 'Frenar al llegar a la ventana de 5 h';
  static String orqHoyEnCuenta(String cuenta, int pct) =>
      'Hoy en la cuenta $cuenta: $pct %';
  static const orqFrenarNota =
      'Pasado el umbral, los workers nuevos van a la otra cuenta o se rechazan. Los que ya corren terminan.';
  static const orqPorWorker = 'Por worker';
  static const orqTiempoMax = 'Tiempo máximo';
  static const orqPasosMax = 'Pasos máximos';
  static const orqPasosNota =
      'Un paso es una vuelta del worker: leer, editar o correr algo. Cada rol puede tener el suyo; este es el valor por defecto.';
  static const orqCorrida = 'De toda la corrida';
  static const orqEnParalelo = 'Workers a la vez';
  static const orqMaxWorkers = 'Máximo de workers';
  static const orqRondas = 'Rondas de revisión';
  static const orqResumenTitulo = 'Resumen';
  static const orqResCuentaModelo = 'Cuenta · modelo';
  static const orqResCarpetas = 'Carpetas';
  static const orqResRoles = 'Roles activos';
  static const orqResFrena = 'Frena en';
  static String orqResCarpetasVal(int n, int lectura) =>
      lectura > 0 ? '$n ($lectura roles solo leen)' : '$n';
  static String orqResFrenaVal(int pct) => '$pct % de la ventana';
  static String orqMin(int m) => '$m min';
  static const orqGuardar = 'Guardar límites';
  static const orqLimitesGuardados = 'Límites guardados';
  static const orqLimitesAviso =
      'Valen para los workers que lance de ahora en más.';

  // Confirmaciones del detalle de un orquestador
  static const orqConfirmarParar = '¿Parar todos los workers?';
  static String orqConfirmarPararDetalle(int n) =>
      'Se cortan los $n que están en marcha. Lo que hicieron hasta ahora queda en sus ramas.';
  static String orqConfirmarCancelarWorker(String n) => '¿Cancelar «$n»?';
  static const orqConfirmarCancelarWorkerDetalle =
      'Se corta ahora. No se puede retomar.';
  static String orqConfirmarDescartarWorker(String n) =>
      '¿Descartar el trabajo de «$n»?';
  static const orqConfirmarDescartarWorkerDetalle =
      'Se borra su copia de trabajo y su rama. No se puede deshacer.';

  // Confirmaciones del menú de la sesión
  static const confirmarReiniciar = '¿Reiniciar la sesión?';
  static const confirmarReiniciarDetalle =
      'Se corta el proceso y se vuelve a abrir retomando la conversación. Lo que Claude esté haciendo se pierde.';
  static const confirmarCtrlC = '¿Mandar Ctrl+C?';
  static const confirmarCtrlCDetalle =
      'Cancela lo que Claude está haciendo ahora mismo.';

  // Registro de la app
  static const borrarRegistro = 'Borrar registro';
  static const confirmarBorrarRegistro = '¿Borrar el registro?';
  static const confirmarBorrarRegistroDetalle =
      'Se pierde lo anotado hasta ahora. Si lo ibas a mandar para revisar un problema, copialo antes.';

  // Sesión nueva: nada precargado
  static const elegiCuenta = 'Elegí una cuenta';
  static const elegiWorkspace = 'Elegí un workspace';
  static const descartarSesionNueva = '¿Descartar lo cargado?';
  static const descartarOrqDetalle =
      'Todavía no se creó el orquestador: lo que cargaste se pierde.';
  static const descartarSesionNuevaDetalle =
      'Todavía no se abrió la sesión: lo que elegiste se pierde.';

  static const sinConexionDetalle =
      'No se pudo hablar con la PC. Revisá que esté prendida y con Tailscale, y probá de nuevo.';

  static const tareaBorrada = 'Tarea borrada';
  static const deshacer = 'Deshacer';

  // Estado de un cambio de git
  static const cambioNuevo = 'Archivo nuevo, sin seguimiento';
  static const cambioAgregado = 'Agregado';
  static const cambioBorrado = 'Borrado';
  static const cambioRenombrado = 'Renombrado';
  static const cambioConflicto = 'En conflicto';
  static const cambioModificado = 'Modificado';

  static const sprintSinActivoTitulo = 'Sin sprint activo';

  // Pull requests
  static const prsRevisar = 'Revisar';
  static const prsAsignados = 'Asignados';
  static const prsMios = 'Míos';
  static const prsTodos = 'Todos';
  static const prsVacio = 'Nada por acá';
  static const prsVacioRevisar =
      'Nadie te pidió revisión en los repos que se ven.';
  static const prsVacioOtro = 'No hay PRs abiertos en esta pestaña.';
  static const prsReposTitulo = 'Repos en el celular';
  static const prsReposEntrada = 'Repos de PRs';
  static const prsReposEntradaDetalle =
      'Qué repos se ven en la pestaña PRs de este celular';
  static const prsReposAyuda =
      'Destildá los que no te interesan en el celular. La PC sigue viendo todo; un repo nuevo aparece hasta que lo destildes.';
  static const prsReposVacio =
      'Todavía no hay PRs guardados: abrí la pestaña PRs una vez y volvé.';
  static const prsReposTodos = 'Tildar todos';
  static const prsReposNinguno = 'Destildar todos';
  static const prsReposElegir = 'Elegir repos';
  static const prsOcultosTodo =
      'Los repos con PRs en esta pestaña están ocultos en este celular.';
  static const prsTruncada =
      'Hay más PRs de los que entran: se muestran los 50 más recientes.';
  static const prsActualizada = 'Actualizado';
  static const prsBorrador = 'borrador';
  static const prsConflictos = 'conflictos';
  static const prsSinDescripcion = 'Sin descripción.';
  static const prsDiff = 'Cambios';
  static const prsDiffCortado =
      'El diff es muy largo: se muestra el principio. El resto está en GitHub.';
  static const prsSinDiff = 'Sin diferencias de texto.';
  static const prsAprobar = 'Aprobar';
  static const prsCambios = 'Cambios';
  static const prsComentar = 'Comentar';
  static const prsMergear = 'Mergear';
  static const prsAbrirGithub = 'Abrir en GitHub';
  static const prsMas = 'Más';
  static const prsTuyo =
      'Es tu PR: GitHub no deja aprobarlo ni pedirle cambios.';
  static const prsAprobarTitulo = 'Aprobar el PR';
  static const prsCambiosTitulo = 'Pedir cambios';
  static const prsComentarTitulo = 'Comentar el PR';
  static const prsTextoOpcional = 'Comentario (opcional)';
  static const prsTextoObligatorio = 'Qué hay que cambiar';
  static const prsComentario = 'Comentario';
  static const prsPublicar = 'Publicar';
  static const prsListo = 'Listo en GitHub';
  static const prsMergeTitulo = 'Mergear el PR';
  static const prsMetodo = 'Método';
  static const prsBorrarRama = 'Borrar la rama después';
  static String prsMergeado(int n, String base) => '#$n mergeado en $base';
  static const prsRevisarCon = 'Revisar con…';
  static const prsSesionNueva = 'Sesión nueva';
  static const prsSesionNuevaDetalle =
      'Abre un Claude en la PC que revisa el PR con este revisor.';
  static const prsMandarAbierta = 'Mandar a una sesión abierta';
  static const prsSinSesiones = 'No hay sesiones de Claude abiertas.';
  static const prsMandar = 'Mandar';
  static String prsMandarDetalle(String revisor, String sesion) =>
      'Le llega a «$sesion» el pedido de revisión con el revisor «$revisor», como si lo escribieras.';
  static String prsMandado(String sesion) => 'Pedido mandado a $sesion';
  static const prsSesionConPr = 'Revisar un PR';
  static const prsSesionConPrNota =
      'La PC arma el primer mensaje con el revisor elegido. No publica nada en GitHub sin mostrarte antes el texto.';
}
