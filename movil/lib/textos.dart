import 'idioma.dart';

/// Todos los textos de la interfaz, en un solo lugar. Las pantallas no escriben frases a mano:
/// cada una lleva al lado su inglés, y cuál se ve lo decide [Idioma]. Por eso son getters y no constantes: quien use uno
/// no puede ir dentro de un `const`.
/// Los botones son de una sola palabra a propósito: en 390 px de ancho las frases se parten.
class T {
  static String get appNombre => 'Claude Manager';

  // Pestañas
  static String get tabAtencion => tr('Atención', 'Attention');
  static String get necesitanAtencion =>
      tr('Necesitan atención', 'Need attention');
  static String get enCurso => tr('En curso', 'In progress');
  static String get enCursoAyuda => tr(
    'Trabajando ahora o con movimiento en las últimas 6 horas. Las demás están en Código.',
    'Working now or active in the last 6 hours. The rest are in Code.',
  );
  static String haceDesde(Duration d) => Idioma.ingles
      ? (d.inMinutes < 1
            ? 'just now'
            : d.inMinutes < 60
            ? '${d.inMinutes} min ago'
            : '${d.inHours} h ago')
      : (d.inMinutes < 1
            ? 'hace un momento'
            : d.inMinutes < 60
            ? 'hace ${d.inMinutes} min'
            : 'hace ${d.inHours} h');
  static String get tabCodigo => tr('Código', 'Code');
  static String get tabOrquestadores => tr('Orquestadores', 'Orchestrators');
  static String get tabConsumo => tr('Consumo', 'Usage');
  static String get tabTarjetas => tr('Tarjetas', 'Issues');
  static String get tabPrs => 'PRs';
  static String get prsTitulo => 'Pull requests';

  // Jira (solo lectura)
  static String get novedadesJira => tr('Novedades de Jira', 'Jira updates');
  static String get marcarVistas => tr('Vistas', 'Mark as seen');
  static String get jiraVacio => tr('Sin cuentas de Jira', 'No Jira accounts');
  static String get jiraVacioDetalle => tr(
    'Las cuentas de Jira se conectan desde la PC (Ajustes › Cuentas de Jira). Acá se ven las tarjetas, sin escribir.',
    'Jira accounts are connected from the PC (Settings › Jira accounts). Here you can see the issues, read-only.',
  );
  static String get jiraSinTarjetas => tr('Sin tarjetas', 'No issues');
  static String get jiraAbrir => tr('Abrir', 'Open');
  static String get jiraDescripcion => tr('Descripción', 'Description');
  static String get jiraSinDescripcion =>
      tr('La tarjeta no tiene descripción.', 'The issue has no description.');
  static String get jiraAsignada => tr('Asignada a', 'Assigned to');
  static String get jiraDetalleFallo => tr(
    'No se pudo traer el contenido de la tarjeta.',
    'Couldn\'t load the issue\'s content.',
  );
  // ---- Panel de sprint (pestaña Tarjetas › Sprint)
  static String get tarjetasFoco => tr('Mi foco', 'My focus');
  static String get tarjetasSprint => 'Sprint';
  static String get sprintPanorama => tr('Panorama', 'Overview');
  static String get sprintRitmo => tr('Ritmo', 'Pace');
  static String get sprintEquipo => tr('Equipo', 'Team');
  static String get sprintSubtareas => tr('Contar subtareas', 'Count subtasks');
  static String get sprintSubtareasNota => tr(
    'Jira las cuenta como actividades; así coinciden los números.',
    'Jira counts them as work items; this way the numbers match.',
  );
  static String get sprintFallo => tr(
    'No se pudo leer el sprint desde la PC.',
    'Couldn\'t read the sprint from the PC.',
  );
  static String get sprintSinActivo => tr(
    'No hay un sprint activo en esta cuenta. Cuando se inicie uno en Jira, aparece acá.',
    'There\'s no active sprint in this account. When one starts in Jira, it shows up here.',
  );
  static String get sprintSinFechas => tr(
    'Sin fechas de inicio y fin no se puede dibujar el ritmo.',
    'The pace can\'t be drawn without start and end dates.',
  );
  static String get sprintHecho => tr('Hecho', 'Done');
  static String get sprintEnCurso => tr('En curso', 'In progress');
  static String get sprintPorHacer => tr('Por hacer', 'To do');
  static String get sprintTiempoTrabajo =>
      tr('Tiempo contra trabajo', 'Time versus work');
  static String get sprintTiempoPasado =>
      tr('Tiempo transcurrido', 'Time elapsed');
  static String get sprintTrabajoCerrado =>
      tr('Trabajo cerrado', 'Work closed');
  static String get sprintPlazoCumplido => tr('Plazo cumplido', 'Time is up');
  static String get sprintCerradasSemana =>
      tr('Cerradas esta semana', 'Closed this week');
  static String get sprintIgualQue =>
      tr('Igual que la semana anterior', 'Same as the previous week');
  static String get sprintSinAsignar => tr('Sin asignar', 'Unassigned');
  static String get sprintNadieTomo =>
      tr('Nadie las tomó todavía', 'Nobody has taken them yet');
  static String get sprintTodasDueno =>
      tr('Todas tienen dueño', 'They all have an owner');
  static String get sprintPuntos => tr('Puntos', 'Points');
  static String get sprintObjetivo => tr('Objetivo del sprint', 'Sprint goal');
  static String get sprintParaMirar => tr('Para mirar', 'Needs attention');
  static String get sprintNadaParado =>
      tr('Nada parado ni sin dueño.', 'Nothing stalled or without an owner.');
  static String get sprintSinAsignarMin => tr('Sin asignar', 'Unassigned');
  static String get sprintTerminaHoy => tr('Termina hoy', 'Ends today');
  static String get sprintSinCerrar => tr('Sin cerrar', 'Open');
  static String get sprintRitmoHoy => tr('Ritmo hasta hoy', 'Pace so far');
  static String get sprintRitmoNecesario =>
      tr('Ritmo necesario', 'Required pace');
  static String get sprintPlazoPaso =>
      tr('El plazo ya pasó', 'The deadline has passed');
  static String get sprintQuedanTitulo => tr('Quedan', 'Left');
  static String get sprintPasadoPlazo =>
      tr('pasado el plazo', 'past the deadline');
  static String get sprintAEsteRitmo => tr('A este ritmo', 'At this pace');
  static String get sprintSinCerrarMin => tr('sin cerrar', 'open');
  static String get porDia => tr('por día', 'per day');
  static String get sprintBurndown =>
      tr('Tarjetas sin cerrar, día por día', 'Open issues, day by day');
  static String get sprintReal => tr('Real', 'Actual');
  static String get sprintIdeal => 'Ideal';
  static String get sprintProyeccion =>
      tr('Proyección al ritmo actual', 'Projection at the current pace');
  static String get sprintBurndownNota => tr(
    'Se arma con la fecha en que se cerró cada tarjeta. No ve las que se sumaron o se sacaron a mitad del sprint.',
    'Built from the date each issue was closed. It doesn\'t see issues added or removed mid-sprint.',
  );
  static String get sprintCerradasPorDia =>
      tr('Cerradas por día', 'Closed per day');
  static String get sprintLineaTiempo => tr('Línea de tiempo', 'Timeline');
  static String get sprintPorPersona => tr('Por persona', 'By person');
  static String get sprintPorModulo => tr('Por módulo', 'By module');
  static String get sprintModuloNota => tr(
    'El módulo sale del prefijo del título (CLI, CIR, INV…), igual que en «Mi foco».',
    'The module comes from the title\'s prefix (CLI, CIR, INV…), same as in “My focus”.',
  );
  static String sprintQuedan(String d) =>
      Idioma.ingles ? ('$d left') : ('Quedan $d');
  static String sprintVencio(String d) =>
      Idioma.ingles ? ('Ended $d ago') : ('Venció hace $d');
  static String sprintActividades(int n) => Idioma.ingles
      ? ('$n work items (with subtasks)')
      : ('$n actividades (con subtareas)');
  static String sprintTarjetas(int n) => Idioma.ingles
      ? ('$n issues (without subtasks)')
      : ('$n tarjetas (sin subtareas)');
  static String sprintDeDias(int t, int d, int p) =>
      Idioma.ingles ? ('$t of $d days · $p%') : ('$t de $d días · $p %');
  static String sprintEstadoDe(int n) => Idioma.ingles
      ? ('Status of the $n issues')
      : ('Estado de las $n tarjetas');
  static String sprintPctHecho(String p) =>
      Idioma.ingles ? ('$p done') : ('$p hecho');
  static String sprintPctEnCurso(String p) =>
      Idioma.ingles ? ('$p in progress') : ('$p en curso');
  static String sprintPctSinEmpezar(String p) =>
      Idioma.ingles ? ('$p not started') : ('$p sin empezar');
  static String sprintCanceladas(int n) => Idioma.ingles ? ('$n canceled (not counted)') : ('$n ${n == 1 ? 'cancelada' : 'canceladas'} (no cuentan)');
  static String sprintMasQue(int n) => Idioma.ingles
      ? ('$n more than the previous week')
      : ('$n más que la semana anterior');
  static String sprintMenosQue(int n) => Idioma.ingles
      ? ('$n fewer than the previous week')
      : ('$n menos que la semana anterior');
  static String sprintConEstimacion(int n, int t) => Idioma.ingles ? ('$n of $t issues have an estimate') : ('$n de $t tarjetas tienen estimación');
  static String sprintQuietaHace(String estado, int d) => Idioma.ingles ? ('$estado for $d days') : ('$estado hace $d días');
  static String sprintCerradasEn(int n, int d) => Idioma.ingles ? ('$n closed in $d ${d == 1 ? 'day' : 'days'}') : ('$n cerradas en $d ${d == 1 ? 'día' : 'días'}');
  static String sprintEnDias(int n, int d) => Idioma.ingles ? ('$n in $d ${d == 1 ? 'day' : 'days'}') : ('$n en $d ${d == 1 ? 'día' : 'días'}');
  static String sprintAlCierre(String f) =>
      Idioma.ingles ? ('on $f, if nothing changes') : ('el $f, si nada cambia');
  static String sprintPromedio(String n) =>
      Idioma.ingles ? ('Average $n per day') : ('Promedio $n por día');
  static String sprintHoy(String f) =>
      Idioma.ingles ? ('today · $f') : ('hoy · $f');

  static String get jiraAbrirSesion =>
      tr('Abrir sesión con esta tarjeta', 'Open a session with this issue');
  static String get sesionConTarjeta =>
      tr('Sesión con la tarjeta', 'Session with the issue');
  static String get sesionConTarjetaNota => tr(
    'Claude arranca con el título y la descripción de la tarjeta, y la sesión queda vinculada a ella. La rama la elegís después, en la PC.',
    'Claude starts with the issue\'s title and description, and the session stays linked to it. You choose the branch later, on the PC.',
  );
  static String get jiraSoloLectura => tr(
    'Desde el celular se leen y se abren sesiones con ellas. Cambiar estado o reasignar se hace en la PC.',
    'From the phone you can read them and open sessions with them. Changing the status or reassigning is done on the PC.',
  );
  static String get jiraPorHacer => tr('Por hacer', 'To do');
  static String get apariencia => tr('Apariencia', 'Appearance');
  static String get idioma => tr('Idioma', 'Language');
  static String get idiomaTelefono => tr('El del teléfono', 'Same as the phone');
  static String get tamanoLetra => tr('Letra del chat', 'Chat text size');
  static String get tamanoLetraDetalle => tr(
    'Solo cambia los mensajes del chat. Se suma al tamaño que ya tenga el teléfono.',
    'Only changes chat messages. It adds to the size your phone already uses.',
  );
  static String get tamanoLetraEjemplo => tr(
    'Así se van a leer los mensajes del chat.',
    'This is how chat messages will look.',
  );
  static String get jiraTrabajando => tr('Trabajando ahora', 'Working now');
  static String get jiraPrioridad =>
      tr('Prioridad máxima y alta', 'Highest and high priority');
  static String get jiraProbar => tr('Para probar', 'To test');
  static String jiraVerMas(int n) =>
      Idioma.ingles ? ('Show $n more') : ('Ver $n más');
  static String get jiraEnCurso => tr('En curso', 'In progress');
  static String get jiraHecho => tr('Hecho', 'Done');

  // Estados vacíos y avisos de pantallas que todavía no están
  static String get enDesarrollo => tr('En desarrollo', 'In development');
  static String get orquestadoresPendiente => tr(
    'El manejo de orquestadores desde el celular se está diseñando. Por ahora se usan desde la PC.',
    'Managing orchestrators from the phone is being designed. For now they\'re used from the PC.',
  );
  static String get pronto => tr('Todavía no está hecha', 'Not built yet');

  // Conexión con la PC
  static String get conectarTitulo =>
      tr('Conectar con tu PC', 'Connect to your PC');
  static String get conectarExplicacion => tr(
    'El celular se comunica con Claude Manager por Tailscale. Nada pasa por internet abierto.',
    'The phone talks to Claude Manager over Tailscale. Nothing goes through the open internet.',
  );
  static String get enlace => tr('Enlace de la PC', 'PC link');
  static String get enlaceAyuda => tr(
    'https://pc.tu-red.ts.net/login?k=…',
    'https://pc.your-tailnet.ts.net/login?k=…',
  );
  static String get conectar => tr('Conectar', 'Connect');
  static String get conectando => tr('Conectando…', 'Connecting…');
  static String get dondeClave => tr(
    'El QR y el enlace están en la PC: Ajustes → Acceso remoto. Trae la dirección y la clave juntas.',
    'The QR code and the link are on the PC: Settings → Phone and remote. It carries the address and the key together.',
  );
  static String get faltaDireccion =>
      tr('Pegá el enlace de la PC', 'Paste the PC link');
  static String get faltaClave => tr(
    'Ese enlace no trae la clave: usá el completo, el del QR (termina en ?k=…)',
    'That link has no key: use the full one, from the QR code (it ends in ?k=…)',
  );
  static String get sinConexion => tr(
    'No se pudo llegar a la PC. Revisá que Tailscale esté activo en los dos.',
    'Couldn\'t reach the PC. Check that Tailscale is on in both.',
  );

  // Atención
  static String get pcConectada => tr('PC conectada', 'PC connected');
  static String get sinConexionPc => tr('Sin conexión', 'Offline');
  static String get actualizando => tr('Actualizando…', 'Updating…');
  static String get permisosPendientes =>
      tr('Permisos pendientes', 'Pending permissions');
  static String get esperanRespuesta =>
      tr('Esperan tu respuesta', 'Waiting for your answer');
  static String get codigoTrabajando => tr('Código trabajando', 'Code working');
  static String get permitir => tr('Permitir', 'Allow');
  static String get rechazar => tr('Rechazar', 'Deny');
  static String get pregunta => tr('Pregunta', 'Question');
  static String get responderEnPc =>
      tr('Respondela desde la PC', 'Answer it from the PC');
  static String trabajandoConAgentes(int n) => Idioma.ingles ? (n == 1 ? 'Working · 1 agent' : 'Working · $n agents') : (n == 1 ? 'Trabajando · 1 agente' : 'Trabajando · $n agentes');
  static String get sinActividad => tr('Sin actividad', 'Idle');
  static String get enSegundoPlano =>
      tr('Corriendo en segundo plano', 'Running in the background');

  static String agentesEnMarcha(int n) => Idioma.ingles ? (n == 1 ? '1 agent running' : '$n agents running') : (n == 1 ? '1 agente en marcha' : '$n agentes en marcha');
  static String get todoTranquilo =>
      tr('Nada necesita tu atención', 'Nothing needs your attention');
  static String get todoTranquiloDetalle => tr(
    'Cuando una sesión pida un permiso o te espere, aparece acá.',
    'When a session needs a permission or is waiting for you, it shows up here.',
  );
  static String get sesionSinNombre => tr('sesión', 'session');
  static String get noSePudoDecidir => tr(
    'No se pudo enviar la decisión. Probá de nuevo.',
    'Couldn\'t send the decision. Try again.',
  );

  // Código
  static String get todos => tr('Todos', 'All');
  static String get esperaRespuesta =>
      tr('Espera tu respuesta', 'Waiting for your answer');
  static String get trabajando => tr('Trabajando', 'Working');
  static String get detenida => tr('Detenida', 'Stopped');
  static String get pidePermiso => tr('Pide permiso', 'Needs permission');
  static String get sinSesiones =>
      tr('No hay sesiones de código', 'No code sessions');
  static String get sinSesionesDetalle => tr(
    'Las sesiones que abras en la PC aparecen acá.',
    'Sessions you open on the PC show up here.',
  );
  static String pidenPermiso(int n) => Idioma.ingles ? (n == 1 ? '1 needs permission' : '$n need permission') : (n == 1 ? '1 pide permiso' : '$n piden permiso');

  // Chat
  static String get escribiAlgo => tr('Escribí un mensaje', 'Write a message');
  static String get enviar => tr('Enviar', 'Send');
  static String get detener => tr('Detener', 'Stop');
  static String get volver => tr('Volver', 'Back');
  static String get confianzaTitulo => tr(
    'Claude pregunta si confiás en esta carpeta',
    'Claude is asking whether you trust this folder',
  );
  static String get confianzaDetalle => tr(
    'Antes de empezar, Claude Code pide permiso para leer y ejecutar lo que haya en la carpeta. Confiá solo si es tuya.',
    'Before starting, Claude Code asks for permission to read and run what\'s in the folder. Trust it only if it\'s yours.',
  );
  static String get confiar => tr('Confiar en la carpeta', 'Trust the folder');
  static String get noConfiar => tr('No confiar', 'Don\'t trust');
  static String get arranquePideTitulo =>
      tr('Claude espera una respuesta', 'Claude is waiting for an answer');
  static String get arranquePideDetalle => tr(
    'La app no reconoce esta pregunta: contestala desde la terminal en la PC. Esto es lo que se ve:',
    'The app doesn\'t recognize this question: answer it from the terminal on the PC. This is what it shows:',
  );
  static String get bloqueoConfianza => tr(
    'Claude espera que confíes en la carpeta: contestalo en la tarjeta de arriba.',
    'Claude is waiting for you to trust the folder: answer it in the card above.',
  );
  static String get bloqueoOtro => tr(
    'Claude espera una respuesta en la terminal de la PC antes de recibir mensajes.',
    'Claude is waiting for an answer in the PC\'s terminal before it can receive messages.',
  );

  /// Por qué el servidor frenó un mensaje (`trust`, `other`) dicho para una persona.
  static String motivoBloqueo(String r) => switch (r) {
    'trust' => bloqueoConfianza,
    'other' => bloqueoOtro,
    _ => r,
  };

  static String get esperandoConversacion => tr(
    'Claude está listo. Escribí tu primer mensaje para empezar.',
    'Claude is ready. Write your first message to start.',
  );
  static String get sinConversacion =>
      tr('Todavía no hay mensajes', 'No messages yet');
  static String get reconectando =>
      tr('Reconectando con la PC…', 'Reconnecting to the PC…');
  static String get noSeEnvio => tr(
    'No hay conexión: el mensaje no se envió',
    'You\'re offline: the message wasn\'t sent',
  );
  static String get tabChat => 'Chat';
  static String get tabArchivos => tr('Archivos', 'Files');
  static String get tabEnlaces => tr('Enlaces', 'Links');
  static String get tabGit => 'Git';
  static String get tabHistorial => tr('Historial', 'History');
  static String get tabTareas => tr('Tareas', 'Tasks');
  static String get tareaHint =>
      tr('Agregá una tarea… (#etiqueta)', 'Add a task… (#tag)');
  static String get tareaAgregar => tr('Agregar tarea', 'Add task');
  static String get tareaEditar => tr('Editar tarea', 'Edit task');
  static String get tareaBorrar => tr('Borrar la tarea', 'Delete the task');
  static String get tareasPendientes => tr('Pendientes', 'Pending');
  static String get tareasHechas => tr('Hechas', 'Done');
  static String get tareasTodas => tr('Todas', 'All');
  static String get tareasVacias =>
      tr('No hay nada en tu lista', 'Your list is empty');
  static String get tareasSinFiltro =>
      tr('Nada con este filtro', 'Nothing with this filter');
  static String tareasPendientesN(int n) => Idioma.ingles ? ('$n pending') : (n == 1 ? '1 pendiente' : '$n pendientes');
  static String get tareaNoSePudo =>
      tr('No se pudo guardar el cambio', 'Couldn\'t save the change');

  // Solo lectura
  static String get soloLectura => tr('solo lectura', 'read-only');
  static String get avisoSoloLectura => tr(
    'Se ve lo que hay en la PC. Para cambiar algo, pedíselo a Claude en el chat.',
    'This shows what\'s on the PC. To change something, ask Claude in the chat.',
  );
  static String get subirNivel => tr('Subir un nivel', 'Up one level');
  static String get carpetaVacia =>
      tr('La carpeta está vacía', 'The folder is empty');
  static String get reintentar => tr('Reintentar', 'Retry');
  static String comandosNada(String q) =>
      Idioma.ingles ? ('Nothing matches “$q”') : ('Nada coincide con «$q»');
  static String get comandosError => tr(
    'No se pudo traer la lista de skills y comandos',
    'Couldn\'t load the list of skills and commands',
  );
  static String get vistaFormateada => tr('Vista', 'Preview');
  static String get vistaCodigo => tr('Código', 'Code');
  static String get noSePuedeMostrar => tr(
    'Este archivo no se puede mostrar acá',
    'This file can\'t be shown here',
  );
  static String get archivoSensible => tr(
    'Es un archivo sensible: solo se ve desde la PC',
    'It\'s a sensitive file: it can only be seen on the PC',
  );
  static String get sinRepo => tr(
    'Esta carpeta no es un repositorio de git',
    'This folder isn\'t a git repository',
  );
  static String get cambiosSinCommit =>
      tr('Cambios sin commitear', 'Uncommitted changes');
  static String get ultimosCommits => tr('Últimos commits', 'Latest commits');
  static String get sinCambios => tr('No hay cambios', 'No changes');
  static String get avisoGit => tr(
    'Stage y commit se piden en el chat.',
    'Ask for stage and commit in the chat.',
  );
  static String get sinDiff =>
      tr('No hay diferencias para mostrar', 'No differences to show');
  static String get conversaciones =>
      tr('Conversaciones de esta carpeta', 'Conversations in this folder');
  static String get sinConversaciones => tr(
    'Todavía no hay conversaciones guardadas',
    'No saved conversations yet',
  );
  static String get actual => tr('actual', 'current');
  static String get avisoHistorial => tr(
    'Para retomar una conversación anterior, pedíselo a Claude en el chat.',
    'To resume an earlier conversation, ask Claude in the chat.',
  );
  static String porSubirBajar(int subir, int bajar) => Idioma.ingles ? ('↑ $subir to push · ↓ $bajar to pull') : ('↑ $subir por subir · ↓ $bajar por bajar');
  static String haceTiempo(String t) =>
      Idioma.ingles ? ('$t ago') : ('hace $t');

  // Menú de la sesión
  static String get menuRenombrar => tr('Renombrar', 'Rename');
  static String get menuReiniciar => tr('Reiniciar', 'Restart');
  static String get menuReiniciarDetalle =>
      tr('Retoma la conversación', 'Resumes the conversation');
  static String get menuBifurcar =>
      tr('Bifurcar la conversación', 'Fork the conversation');
  static String get menuBifurcarDetalle =>
      tr('La original sigue donde está', 'The original stays where it is');
  static String get menuMover => tr('Mover a workspace', 'Move to workspace');
  static String get menuCerrar => tr('Cerrar sesión', 'Close session');
  static String get menuCerrarDetalle =>
      tr('Corta el proceso en la PC', 'Stops the process on the PC');
  static String get cancelar => tr('Cancelar', 'Cancel');
  static String get guardar => tr('Guardar', 'Save');
  static String get nombreSesion => tr('Nombre de la sesión', 'Session name');
  static String get mas => tr('Más opciones', 'More options');
  static String get confirmarCerrar =>
      tr('¿Cerrar la sesión?', 'Close the session?');
  static String get confirmarCerrarDetalle => tr(
    'Se corta el proceso en la PC. La conversación queda guardada.',
    'The process on the PC stops. The conversation is kept.',
  );
  static String get cerrar => tr('Cerrar', 'Close');
  static String get noSePudo =>
      tr('No se pudo hacer. Probá de nuevo.', 'That didn\'t work. Try again.');

  // Sesión detenida
  static String get sesionDetenida =>
      tr('La sesión está detenida', 'The session is stopped');
  static String get sesionDetenidaDetalle => tr(
    'El proceso se cortó (por ejemplo, al reiniciar el servicio). La conversación se conserva y se retoma al reabrir.',
    'The process stopped (for example, when the service restarted). The conversation is kept and resumes when you reopen it.',
  );
  static String get reabrir => tr('Reabrir', 'Reopen');
  static String get reabrirParaEscribir =>
      tr('Reabrí la sesión para escribir', 'Reopen the session to write');

  // Hoja de permiso y preguntas
  static String get pidePermisoTitulo => tr('pide permiso', 'needs permission');
  static String get teHacePregunta =>
      tr('Te hace una pregunta', 'Has a question for you');
  static String get aprobar => tr('Aprobar', 'Approve');
  static String get despues => tr('Después', 'Later');
  static String get responder => tr('Responder', 'Answer');
  static String get otraRespuesta => tr('Otra respuesta…', 'Another answer…');
  static String get escribiRespuesta =>
      tr('Escribí tu respuesta', 'Write your answer');
  static String get verPedido => tr('Ver', 'View');
  static String get claudeEspera =>
      tr('Claude espera tu decisión', 'Claude is waiting for your decision');
  static String get claudePregunta =>
      tr('Claude te hizo una pregunta', 'Claude asked you a question');
  static String get contestarTodas =>
      tr('Contestá todas las preguntas', 'Answer all the questions');

  // Dictado e imágenes
  static String get dictar => tr('Dictar', 'Dictate');
  static String imagenesN(int n, int max) =>
      Idioma.ingles ? ('$n of $max attachments') : ('$n de $max adjuntos');
  static String get agregarMasImagenes => tr('Agregar más', 'Add more');
  static String get quitarImagen => tr('Quitar imagen', 'Remove image');
  static String get dictarEnLaCaja =>
      tr('Dictar y sumar al texto', 'Dictate and add to the text');
  static String get pararDictado => tr('Parar', 'Stop');
  static String get adjuntar => tr('Adjuntar', 'Attach');
  static String get grabando => tr('Grabando…', 'Recording…');
  static String get transcribiendo =>
      tr('Pasando a texto…', 'Turning it into text…');
  static String get textoDictado => tr(
    'Texto (podés corregirlo antes de enviar)',
    'Text (you can fix it before sending)',
  );
  static String get descartar => tr('Descartar', 'Discard');
  static String get repetir => tr('Repetir', 'Redo');
  static String get parar => tr('Parar', 'Stop');
  static String get grabar => tr('Grabar', 'Record');
  static String get toqueParaHablar => tr('Tocá para hablar', 'Tap to speak');
  static String get archivo => tr('Archivo', 'File');
  static String get archivoNota => tr(
    'PDF, texto, CSV, Word, Excel… hasta 15 MB',
    'PDF, text, CSV, Word, Excel… up to 15 MB',
  );
  static String get camara => tr('Cámara', 'Camera');
  static String get galeria => tr('Galería', 'Gallery');
  static String get sePuebaALaPc => tr('se sube a la PC', 'uploads to the PC');
  static String get acompanar => tr(
    'Agregá un texto o dictalo con el micrófono…',
    'Add some text or dictate it with the microphone…',
  );
  static String get subiendo => tr('Subiendo…', 'Uploading…');
  static String get noSeSubio =>
      tr('No se pudo subir lo adjunto', 'Couldn\'t upload the attachment');
  static String get pcSinArchivos => tr(
    'La PC todavía no acepta archivos: hay que actualizar su servidor.',
    'The PC doesn\'t accept files yet: its server needs an update.',
  );

  // Consumo
  static String get consumoTitulo => tr('Consumo', 'Usage');
  static String get ventana5h => tr('Ventana de 5 h', '5-hour window');
  static String get semana => tr('Semana', 'Week');
  static String get sinDatosConsumo => tr(
    'Todavía no hay datos: aparecen cuando la cuenta responde en una sesión',
    'No data yet: it shows up when the account answers in a session',
  );
  static String get quienConsume =>
      tr('Sesiones trabajando', 'Sessions working');
  static String get contexto => tr('contexto', 'context');
  static String get costoTokens => tr('Costo de tokens', 'Token cost');
  static String get costoTokensDetalle => tr(
    'Hoy, semana y mes · por cuenta y por sesión',
    'Today, week and month · by account and by session',
  );
  static String get costoTokensPendiente => tr(
    'La PC todavía no guarda cuántos tokens gasta cada sesión, así que no hay de dónde sacar esta cuenta. Se agrega cuando el servidor lo registre.',
    'The PC doesn\'t record how many tokens each session uses yet, so there\'s nothing to add up. It will come once the server records it.',
  );
  static String get ajustes => tr('Ajustes', 'Settings');
  static String seRenueva(String cuando) =>
      Idioma.ingles ? ('Renewal: $cuando') : ('Se renueva $cuando');
  static String actualizado(String cuando) =>
      Idioma.ingles ? ('updated $cuando') : ('actualizado $cuando');

  // Ajustes y conexión
  static String get conexion => tr('Conexión', 'Connection');
  static String get conectadaPorTailscale =>
      tr('Conectada por Tailscale', 'Connected over Tailscale');
  static String get sinConexionTailscale =>
      tr('Sin conexión con la PC', 'Not connected to the PC');
  static String get desvincular => tr('Desvincular esta PC', 'Unlink this PC');
  static String get desvincularDetalle => tr(
    'Borra la clave de esta PC guardada acá',
    'Deletes this PC\'s key stored here',
  );
  static String get confirmarDesvincular =>
      tr('¿Desvincular esta PC?', 'Unlink this PC?');
  static String get confirmarDesvincularDetalle => tr(
    'Para volver a usarla hay que conectarla de nuevo con su clave. Las otras PC vinculadas siguen como están.',
    'To use it again you\'ll have to connect it with its key. The other linked PCs stay as they are.',
  );
  static String get agregarPc => tr('Agregar otra PC', 'Add another PC');
  static String get agregarPcDetalle => tr(
    'Escaneá su QR o pegá su enlace',
    'Scan its QR code or paste its link',
  );
  static String get tocaParaCambiar =>
      tr('Tocá para cambiar a esta PC', 'Tap to switch to this PC');
  /// La pone scripts/empaquetar.sh; vacía es una compilación a mano.
  static const numeroVersion = String.fromEnvironment('CM_VERSION');
  static String versionNueva(String v) =>
      tr('Hay una versión nueva: $v', 'There\'s a new version: $v');
  static String versionNuevaDetalle(String tuya) => tr(
    'Tenés la $tuya. Tocá para ver qué trae y bajarla.',
    'You have $tuya. Tap to see what it brings and download it.',
  );
  static String get version => numeroVersion.isEmpty
      ? tr(
          'Claude Manager móvil · versión de desarrollo',
          'Claude Manager mobile · development version',
        )
      : tr(
          'Claude Manager móvil · $numeroVersion',
          'Claude Manager mobile · $numeroVersion',
        );

  // Nueva sesión
  static String get nuevaSesion => tr('Nueva sesión', 'New session');
  static String get retomarChat =>
      tr('Retomar un chat anterior', 'Resume an earlier chat');
  static String get retomarChatDetalle => tr(
    'Elegí una conversación de cualquier cuenta y carpeta: se abre una sola sesión que la sigue.',
    'Choose a conversation from any account and folder: a single session opens and continues it.',
  );
  static String retomarChatDe(String carpeta) => Idioma.ingles
      ? ('Resume a chat from $carpeta')
      : ('Retomar un chat de $carpeta');
  static String carpetaConChats(int n) => Idioma.ingles
      ? (n == 1
            ? 'This folder already has a Claude conversation.'
            : 'This folder already has $n Claude conversations.')
      : (n == 1
            ? 'Esta carpeta ya tiene una conversación de Claude.'
            : 'Esta carpeta ya tiene $n conversaciones de Claude.');
  static String get retomarEsta => tr('Retomar…', 'Resume…');
  static String get todasLasCuentas => tr('Todas las cuentas', 'All accounts');
  static String get chatSinTexto => tr('(sin texto)', '(no text)');
  static String get sinChats =>
      tr('No hay conversaciones.', 'No conversations.');
  static String get sinChatsDeCuenta => tr(
    'No hay conversaciones de esa cuenta.',
    'No conversations from that account.',
  );
  static String get verMas => tr('Ver más', 'Show more');
  static String get noSePudoCargarChats => tr(
    'No se pudieron cargar las conversaciones.',
    'Couldn\'t load the conversations.',
  );
  static String get tipo => tr('Tipo', 'Type');
  static String get tipoClaude => 'Claude';
  static String get tipoShell => 'Shell';
  static String get cuenta => tr('Cuenta', 'Account');
  static String get carpeta => tr('Carpeta', 'Folder');
  static String get cambiar => tr('Cambiar', 'Change');
  static String get recientes => tr('Recientes', 'Recent');
  static String get modelo => tr('Modelo', 'Model');
  static String get modeloPredeterminado => tr('Predeterminado', 'Default');
  static String get pantallaCompleta => tr('Pantalla completa', 'Full screen');
  static String get pantallaCompletaDetalle =>
      tr('Mejor mouse en la terminal', 'Better mouse support in the terminal');
  static String get abrirSesion => tr('Abrir sesión', 'Open session');
  static String get abriendo => tr('Abriendo…', 'Opening…');
  static String get elegirCarpeta => tr('Elegir carpeta', 'Choose folder');
  static String get usarEstaCarpeta => tr('Usar esta', 'Use this one');
  static String get sinSubcarpetas => tr('No hay subcarpetas', 'No subfolders');
  static String get nuevaCarpeta => tr('Nueva carpeta', 'New folder');
  static String get nombreCarpeta => tr('Nombre de la carpeta', 'Folder name');
  static String get crearCarpeta => tr('Crear', 'Create');
  static String get noSePudoAbrir =>
      tr('No se pudo abrir la sesión', 'Couldn\'t open the session');
  static String get elegiCarpeta => tr('Elegí una carpeta', 'Choose a folder');
  static String get porDefecto => tr('por defecto', 'default');
  static String modeloPorDefecto(String hoy) => Idioma.ingles ? (hoy.isEmpty ? 'Default' : 'Default (today: $hoy)') : (hoy.isEmpty ? 'Por defecto' : 'Por defecto (hoy: $hoy)');
  static String get masModelos => tr('Más modelos', 'More models');
  static String get cargandoModelos =>
      tr('Cargando modelos de la cuenta…', 'Loading the account\'s models…');
  static String get sinModelos => tr(
    'No se pudieron cargar los modelos de la cuenta.',
    'Couldn\'t load the account\'s models.',
  );
  static String contextoDe(String n) =>
      Idioma.ingles ? ('context $n') : ('contexto $n');
  static String salidaMax(String n) =>
      Idioma.ingles ? ('max. output $n') : ('salida máx. $n');
  static String get modoRapido => tr('modo rápido', 'fast mode');
  static String get pensamiento => tr('Pensamiento', 'Thinking');
  static String pensamientoPorDefecto(String nivel) => Idioma.ingles ? (nivel.isEmpty ? 'default' : 'default ($nivel)') : (nivel.isEmpty ? 'por defecto' : 'por defecto ($nivel)');
  static String get defecto => tr('defecto', 'default');
  static String get arranque => tr('Arranque', 'Startup');
  static String get arranqueCompleto => tr('Completo', 'Full');
  static String get arranqueLiviano => tr('Liviano', 'Light');
  static String get arranqueDiagnostico => tr('Diagnóstico', 'Diagnostic');
  static String get arranqueCompletoNota => tr(
    'Claude arranca como siempre, con todo lo que tenga tu cuenta: MCP, plugins, skills y hooks.',
    'Claude starts as usual, with everything your account has: MCP, plugins, skills and hooks.',
  );
  static String get arranqueLivianoNota => tr(
    'Menos herramientas en paralelo y los servidores MCP se conectan de a uno. Para cuando hay muchos MCP o plugins y el arranque se pone pesado.',
    'Fewer tools in parallel, and MCP servers connect one at a time. For when many MCPs or plugins make startup heavy.',
  );
  static String get arranqueDiagnosticoNota => tr(
    'Arranca sin plugins, skills, CLAUDE.md, hooks ni MCP, para saber si un fallo viene de la configuración. La app no recibe el estado ni los permisos de esa sesión: se contestan en la terminal de la PC.',
    'Starts without plugins, skills, CLAUDE.md, hooks or MCP, to find out whether a failure comes from the configuration. The app doesn\'t get that session\'s status or permissions: answer them in the PC\'s terminal.',
  );
  static String get comoSeMuestra => tr('Cómo se muestra', 'How it\'s shown');
  static String get workspace => 'Workspace';
  static String get nombre => tr('Nombre', 'Name');
  static String get nombreAyuda => tr(
    'Por defecto, el nombre de la carpeta',
    'Defaults to the folder\'s name',
  );
  static String get nombreAyudaWorktree => tr(
    'Obligatorio: nombre de la sesión y del worktree',
    'Required: names the session and the worktree',
  );

  // Worktrees
  static String get worktreeCrear =>
      tr('Crear un worktree nuevo', 'Create a new worktree');
  static String get worktreeCrearDetalle => tr(
    'Una carpeta y una rama propias de esta sesión, para trabajar en dos cosas a la vez del mismo repo. Sale del HEAD actual.',
    'A folder and a branch just for this session, to work on two things at once in the same repo. It starts from the current HEAD.',
  );
  static String get worktreeNombreObligatorio => tr(
    'Con un worktree el nombre es obligatorio: de ahí salen la carpeta y la rama',
    'With a worktree the name is required: the folder and the branch come from it',
  );
  static String get worktreeTitulo =>
      tr('Worktree de la sesión', 'The session\'s worktree');
  static String get worktreeDejar => tr('Dejarlo', 'Keep it');
  static String get worktreeBorrar => tr('Borrar', 'Delete');
  static String get worktreeBorrarIgual => tr('Borrar igual', 'Delete anyway');
  static String get worktreeLimpio => tr(
    'No tiene cambios sin commitear ni commits sin subir.',
    'It has no uncommitted changes or unpushed commits.',
  );
  static String worktreePendiente(int sinCommitear, int sinSubir) => Idioma.ingles ? ('It has $sinCommitear file(s) with uncommitted changes and $sinSubir unpushed commit(s): deleting it loses them.') : ('Tiene $sinCommitear archivo(s) con cambios sin commitear y $sinSubir commit(s) sin subir: borrarlo los pierde.');
  static String worktreeQuedo(String motivo) => Idioma.ingles ? ('The session closed, but the worktree is still there: $motivo') : ('Se cerró la sesión, pero el worktree quedó: $motivo');
  static String get worktreeBorrado => tr(
    'Sesión cerrada y worktree borrado',
    'Session closed and worktree deleted',
  );
  static String get elegir => tr('Elegir', 'Choose');

  // Avisos
  static String avisoPermiso(String sesion) =>
      Idioma.ingles ? ('$sesion needs permission') : ('$sesion pide permiso');
  static String avisoPregunta(String sesion) => Idioma.ingles
      ? ('$sesion has a question for you')
      : ('$sesion te pregunta algo');
  static String avisoEspera(String sesion) =>
      Idioma.ingles ? ('$sesion needs you') : ('$sesion te necesita');
  static String avisoTermino(String sesion) =>
      Idioma.ingles ? ('$sesion finished') : ('$sesion terminó');
  static String get avisosTitulo => tr('Avisos', 'Alerts');
  static String get avisoPermisosAjuste =>
      tr('Permisos pendientes', 'Pending permissions');
  static String get avisoPermisosDetalle => tr(
    'Con botones para aprobar o rechazar',
    'With buttons to approve or deny',
  );
  static String get avisoTerminoAjuste => tr(
    'Sesión terminó o espera respuesta',
    'Session finished or waiting for an answer',
  );
  static String get avisoNoMolestar =>
      tr('No molestar de noche', 'Do not disturb at night');
  static String get avisoNoMolestarDetalle => tr(
    '23:00 a 07:00 · los permisos igual avisan',
    '11 PM to 7 AM · permissions still alert you',
  );
  static String get avisoPermisosSinBotones => tr(
    'Abrí la app para aprobar o rechazar',
    'Open the app to approve or deny',
  );
  static String get seguridad => tr('Seguridad', 'Security');
  static String get huellaPermisos =>
      tr('Huella para aprobar permisos', 'Fingerprint to approve permissions');
  static String get huellaPermisosDetalle => tr(
    'Los avisos no traen botones: se decide dentro de la app',
    'Alerts have no buttons: you decide inside the app',
  );
  static String get bloquearAlAbrir =>
      tr('Bloquear al abrir la app', 'Lock when opening the app');
  static String get huellaNoDisponible => tr(
    'Este celular no tiene huella ni bloqueo de pantalla configurado',
    'This phone has no fingerprint or screen lock set up',
  );
  static String get confirmaHuella =>
      tr('Confirmá que sos vos', 'Confirm it\'s you');
  static String get desbloquear => tr('Desbloquear', 'Unlock');
  static String get bloqueada => tr('App bloqueada', 'App locked');
  static String get siguiendo =>
      tr('Siguiendo tus sesiones', 'Following your sessions');
  static String get avisoConectado =>
      tr('Claude Manager · Conectado', 'Claude Manager · Connected');
  static String get avisoSinConexion =>
      tr('Claude Manager · Sin conexión', 'Claude Manager · Offline');
  static String get avisoReintentando => tr(
    'Reintentando. Hasta que vuelva la conexión no llegan avisos.',
    'Retrying. No alerts arrive until the connection is back.',
  );

  // Cola sin conexión
  static String get seEnviaAlReconectar => tr(
    'Sin conexión: sale cuando vuelva',
    'Offline: it\'s sent when the connection is back',
  );

  // QR de vinculación
  static String get escanearQr => tr('Escanear QR', 'Scan QR code');
  static String get escanearTitulo =>
      tr('Escanear el QR de la PC', 'Scan the PC\'s QR code');
  static String get escanearAyuda => tr(
    'En la PC: Ajustes → Acceso remoto',
    'On the PC: Settings → Phone and remote',
  );
  static String get qrNoEsDeLaPc => tr(
    'Ese QR no es de Claude Manager',
    'That QR code isn\'t from Claude Manager',
  );
  static String get oEscribi => tr('o pegá el enlace', 'or paste the link');
  static String get pcNoContesta => tr(
    'La PC no contestó a tiempo. Revisá que Tailscale esté activo y la puerta HTTPS creada (tailscale serve --bg 8790).',
    'The PC didn\'t answer in time. Check that Tailscale is on and the HTTPS door exists (tailscale serve --bg 8790).',
  );
  static String noSePudoVincular(String motivo) => Idioma.ingles ? ('Couldn\'t link ($motivo). Try again or paste the full link.') : ('No se pudo vincular ($motivo). Probá de nuevo o pegá el enlace completo.');
  static String noSeGuardoVinculo(String motivo) => Idioma.ingles ? ('Linked, but the phone couldn\'t save it ($motivo). When you reopen the app you\'ll have to link again.') : ('Vinculado, pero el celular no pudo guardarlo ($motivo). Al reabrir habrá que vincular de nuevo.');
  static String get diagnostico => tr(
    'Diagnóstico: el celular no pudo guardar el vínculo',
    'Diagnostic: the phone couldn\'t save the link',
  );

  // Registro
  static String get registro => tr('Registro', 'Log');
  static String get registroVacio =>
      tr('Todavía no hay nada anotado.', 'Nothing logged yet.');
  static String get registroCopiado => tr(
    'Registro copiado: pegalo en un mensaje',
    'Log copied: paste it in a message',
  );
  static String get copiar => tr('Copiar', 'Copy');
  static String get borrar => tr('Borrar', 'Delete');

  // Envío de mensajes
  static String get enviando => tr('Enviando…', 'Sending…');
  static String get menuInterrumpir => tr('Interrumpir', 'Interrupt');
  static String get menuInterrumpirDetalle => tr(
    'Como el botón rojo: frena lo que está haciendo (Esc)',
    'Like the red button: stops what it\'s doing (Esc)',
  );
  static String get menuCancelarCtrlC =>
      tr('Cancelar (Ctrl+C)', 'Cancel (Ctrl+C)');
  static String get menuCancelarCtrlCDetalle => tr(
    'Corta la acción en curso. Se manda una sola vez',
    'Stops the current action. It\'s sent only once',
  );
  static String get enviarYa => tr('Enviar ya', 'Send now');
  static String get dejarEnCola => tr(
    'Dejar en cola (Claude lo lee al terminar el paso)',
    'Queue it (Claude reads it when the step ends)',
  );
  static String get irAlFinal =>
      tr('Ir al último mensaje', 'Go to the latest message');
  static String get enCola => tr(
    'En cola: Claude lo lee al terminar el paso actual.',
    'Queued: Claude reads it when the current step ends.',
  );
  static String get sinConfirmar => tr(
    'No se confirmó. Revisá la sesión en la PC.',
    'Not confirmed. Check the session on the PC.',
  );
  static String get editar => tr('Editar', 'Edit');
  static String get contextoSesion =>
      tr('Contexto de la sesión', 'Session context');
  static String get idSesion => tr('ID de la sesión', 'Session ID');
  static String get cacheTitulo => tr('Caché', 'Cache');
  static String get cacheVencida => tr(
    'Venció: el próximo mensaje recarga todo el contexto a precio completo.',
    'Expired: the next message reloads the whole context at full price.',
  );
  static String cacheViva(String falta, String tokens) => Idioma.ingles ? ('Expires in $falta · $tokens tokens loaded') : ('Vence en $falta · $tokens tokens cargados');
  static String get cacheAyuda => tr(
    'Con la caché viva, el próximo mensaje cuesta una fracción.',
    'While the cache is alive, the next message costs a fraction.',
  );
  static String get verUso =>
      tr('Ver consumo y contexto', 'Show usage and context');
  static String get ocultarUso =>
      tr('Ocultar consumo y contexto', 'Hide usage and context');
  static String get usoSinDatos => tr(
    'Todavía no hay datos de consumo de esta cuenta.',
    'No usage data for this account yet.',
  );
  static String usoActualizado(String t) =>
      Idioma.ingles ? ('Data from $t ago') : ('Dato de hace $t');

  // Enlaces
  static String get abrir => tr('Abrir', 'Open');
  static String get enlaceCopiado => tr('Enlace copiado', 'Link copied');
  static String get copiarArchivo =>
      tr('Copiar el contenido del archivo', 'Copy the file\'s content');
  static String get enlacesVacio =>
      tr('Todavía no hay enlaces', 'No links yet');
  static String get enlacesVacioDetalle => tr(
    'Acá aparecen las direcciones y los archivos que se mencionen en la conversación. Tocá uno para abrirlo; mantené apretado para copiarlo.',
    'Addresses and files mentioned in the conversation show up here. Tap one to open it; press and hold to copy it.',
  );
  static String get copiarRuta => tr('Copiar la ruta', 'Copy path');
  static String get rutaCopiada => tr('Ruta copiada', 'Path copied');
  static String get menuCopiarRepo =>
      tr('Copiar la ruta del repo', 'Copy the repo\'s path');
  static String get copiarRutaCompleta =>
      tr('Copiar la ruta completa', 'Copy the full path');
  static String get copiarRutaEnRepo =>
      tr('Copiar la ruta dentro del repo', 'Copy the path inside the repo');
  static String get enlaceFueraDeCarpeta => tr(
    'Está fuera de la carpeta de la sesión: el celular no puede abrirlo. Podés copiar la ruta o pedirle a Claude una copia en .docs.tmp/.',
    'It\'s outside the session\'s folder: the phone can\'t open it. You can copy the path or ask Claude for a copy in .docs.tmp/.',
  );
  static String get guardarEnDocs => tr(
    'Pedirle a Claude una copia en .docs.tmp/',
    'Ask Claude for a copy in .docs.tmp/',
  );
  static String get copiaPedida => tr(
    'Se lo pedí a Claude. Cuando termine, la copia aparece en esta lista y se puede abrir.',
    'Claude has been asked. When it\'s done, the copy shows up in this list and can be opened.',
  );
  static String get archivoCopiado => tr('Contenido copiado', 'Content copied');
  static String get copiarDescripcion =>
      tr('Copiar la descripción', 'Copy the description');
  static String get copiarCodigo => tr('Copiar', 'Copy');
  static String get codigoCopiado => tr('Copiado', 'Copied');

  // Dictado con Groq
  static String get dictadoTitulo => tr('Dictado', 'Dictation');
  static String get groqConfigurada => tr(
    'Dictado directo con Groq activado. Si falla, se usa la PC.',
    'Direct dictation with Groq is on. If it fails, the PC is used.',
  );
  static String get groqSinClave => tr(
    'Sin clave de Groq: el dictado pasa por la PC (más lento).',
    'No Groq key: dictation goes through the PC (slower).',
  );
  static String get groqConectado => tr('Groq conectado', 'Groq connected');
  static String get groqConectadoApagado =>
      tr('Groq conectado, pero apagado', 'Groq connected, but off');
  static String get groqDictarCon => tr('Dictar con Groq', 'Dictate with Groq');
  static String get groqDictarConOn => tr(
    'Rápido: el audio va directo del teléfono',
    'Fast: the audio goes straight from the phone',
  );
  static String get groqDictarConOff => tr(
    'Apagado: todo el dictado pasa por la PC',
    'Off: all dictation goes through the PC',
  );
  static String get groqCambiarClave => tr('Cambiar clave', 'Change key');
  static String get groqCancelar => tr('Cancelar', 'Cancel');
  static String get groqCupoTitulo =>
      tr('Pedidos disponibles', 'Requests available');
  static String get groqCupoRepone => tr(
    'El cupo se repone de a poco: 1 pedido cada 43 s. Con uso normal casi no baja.',
    'The quota refills gradually: 1 request every 43 s. With normal use it barely drops.',
  );
  static String groqCupo(int restantes, int limite) =>
      Idioma.ingles ? ('$restantes of $limite') : ('$restantes de $limite');
  static String get groqCupoSinDato => tr(
    'Se muestra después del primer dictado con Groq.',
    'Shown after the first dictation with Groq.',
  );
  static String get groqClaveEtiqueta => tr('Clave de Groq', 'Groq key');
  static String get groqClaveAyuda => tr(
    'Pegala acá; queda cifrada en este teléfono',
    'Paste it here; it\'s stored encrypted on this phone',
  );
  static String get guardarYProbar => tr('Guardar y probar', 'Save and test');
  static String get quitarClave => tr('Quitar clave', 'Remove key');
  static String get claveGuardadaOk =>
      tr('Clave guardada y verificada', 'Key saved and verified');
  static String claveGuardadaSinVerificar(String motivo) => Idioma.ingles ? ('Key saved, but it couldn\'t be verified: $motivo') : ('Clave guardada, pero no se pudo verificar: $motivo');
  static String get claveRechazada => tr(
    'Groq rechazó esa clave. No se guardó.',
    'Groq rejected that key. It wasn\'t saved.',
  );
  static String get claveQuitada => tr('Clave quitada', 'Key removed');
  static String transcriptoPor(String motor) => Idioma.ingles ? (motor == 'Groq' ? 'Transcribed with Groq' : 'Transcribed by the PC') : (motor == 'Groq' ? 'Transcripto con Groq' : 'Transcripto por la PC');

  // Baúl
  static String get baul => tr('Baúl', 'Drop box');
  static String get baulExplicacion => tr(
    'Dejá acá lo que quieras pasarle a Claude cuando no estás en la PC. Queda guardado en una carpeta de la PC que no va a git. Desde el teléfono no se puede volver a leer.',
    'Leave here what you want to hand to Claude when you\'re away from the PC. It\'s saved in a folder on the PC that doesn\'t go to git. It can\'t be read back from the phone.',
  );
  static String get baulTitulo => tr('Título', 'Title');
  static String get baulTexto => tr('Texto', 'Text');
  static String get baulSecreto => tr('Es un secreto', 'It\'s a secret');
  static String get baulSecretoDetalle => tr(
    'Clave o token: Claude lo usa sin leerlo ni mostrarlo.',
    'Key or token: Claude uses it without reading or showing it.',
  );
  static String get baulSinCuenta => tr('Sin cuenta', 'No account');
  static String get baulGuardando => tr('Guardando…', 'Saving…');
  static String get baulGuardado =>
      tr('Guardado en el baúl de la PC', 'Saved in the PC\'s drop box');
  static String get baulNoSeGuardo => tr(
    'No se pudo guardar: revisá la conexión',
    'Couldn\'t save: check the connection',
  );
  static String get baulNoCargo =>
      tr('No se pudo ver el baúl', 'Couldn\'t load the drop box');
  static String get baulGuardados => tr('En el baúl', 'In the drop box');
  static String get baulVacio => tr('No hay nada guardado', 'Nothing saved');
  static String get baulBorrar =>
      tr('Borrar del baúl', 'Delete from the drop box');
  static String get baulEntrada => tr('Baúl', 'Drop box');
  static String get baulEntradaDetalle => tr(
    'Pasarle datos a Claude sin estar en la PC',
    'Hand things to Claude while away from the PC',
  );

  // Orquestadores
  static String get orqTitulo => tr('Orquestadores', 'Orchestrators');
  static String get orqMenu => tr('Más opciones', 'More options');
  static String get orqNuevo => tr('Nuevo orquestador', 'New orchestrator');
  static String get orqTodos => tr('Todos', 'All');
  static String get orqFiltroTrabajando => tr('Trabajando', 'Working');
  static String get orqFiltroEsperan =>
      tr('Esperan tu OK', 'Waiting for your OK');
  static String get orqEspera => tr('Espera tu OK', 'Waiting for your OK');
  static String get orqTrabajando => tr('Trabajando', 'Working');
  static String get orqQuieto => tr('Quieto', 'Idle');
  static String get orqDetenido => tr('Detenido', 'Stopped');
  static String get orqVacio => tr(
    'No hay orquestadores. Creá uno con el botón de arriba.',
    'No orchestrators. Create one with the button above.',
  );
  static String get orqVacioFiltro => tr(
    'Ningún orquestador cumple ese filtro.',
    'No orchestrator matches that filter.',
  );
  static String orqResumen(int activos, int detenidos) => Idioma.ingles ? ('$activos active · $detenidos stopped') : ('$activos ${activos == 1 ? 'activo' : 'activos'} · $detenidos ${detenidos == 1 ? 'detenido' : 'detenidos'}');
  static String orqWorkers(int usados, int maximo) => Idioma.ingles ? ('$usados / $maximo workers') : ('$usados / $maximo workers');
  static String orqPasos(int n) => Idioma.ingles
      ? ('$n ${n == 1 ? 'step' : 'steps'}')
      : ('$n ${n == 1 ? 'paso' : 'pasos'}');
  static String orqAprobaciones(int n) => Idioma.ingles ? ('$n ${n == 1 ? 'pending approval' : 'pending approvals'}') : ('$n ${n == 1 ? 'aprobación pendiente' : 'aprobaciones pendientes'}');
  static String orqVentana(int pct) =>
      Idioma.ingles ? ('window $pct%') : ('ventana $pct %');
  static String get orqHablar =>
      tr('Hablar con el orquestador', 'Talk to the orchestrator');
  static String get orqLimites => tr('Ajustar límites', 'Adjust limits');
  static String get orqBorrar =>
      tr('Borrar orquestador', 'Delete orchestrator');
  static String get orqPorArea => tr('Por área', 'By area');
  static String get orqSinAsignar => tr('Sin asignar', 'Unassigned');
  static String get orqWorkersTitulo => 'Workers';
  static String get orqSinWorkers => tr(
    'Todavía no lanzó ningún worker. Escribile en el chat qué querés que haga.',
    'It hasn\'t launched any worker yet. Tell it in the chat what you want done.',
  );
  static String get orqRuns => tr('Runs listos', 'Runs ready');
  static String get orqRunsNota => tr(
    'Dejar como rama no toca tu repo. Aplicar une el trabajo a la rama que tenés abierta en la PC.',
    'Keeping it as a branch doesn\'t touch your repo. Applying merges the work into the branch you have checked out on the PC.',
  );
  static String orqArchivos(int n) => Idioma.ingles
      ? ('$n ${n == 1 ? 'file' : 'files'}')
      : ('$n ${n == 1 ? 'archivo' : 'archivos'}');
  static String get orqAplicar => tr('Aplicar', 'Apply');
  static String get orqDescartar => tr('Descartar', 'Discard');
  static String get orqEtiqueta => tr('Orquestador', 'Orchestrator');
  static String get orqPreguntaTitulo =>
      tr('Te hizo una pregunta', 'It asked you a question');
  static String get orqPreguntaDetalle => tr(
    'Respondele en el chat del orquestador.',
    'Answer it in the orchestrator\'s chat.',
  );
  static String get sigueTitulo => tr('Qué sigue', 'What\'s next');
  static String get sigueDetenidoTitulo => tr('Detenido', 'Stopped');
  static String get sigueDetenidoDetalle => tr(
    'No hace nada hasta que lo reanudes desde su chat.',
    'It does nothing until you resume it from its chat.',
  );
  static String get sigueGestionTitulo =>
      tr('Te espera un permiso', 'A permission is waiting for you');
  static String sigueGestionDetalle(String worker) => Idioma.ingles ? ('Worker “$worker” needs permission to continue. Answer below: until then it\'s stopped.') : ('El worker «$worker» pide permiso para seguir. Contestá abajo: hasta entonces está parado.');
  static String get sigueFondoTitulo =>
      tr('Corriendo en segundo plano', 'Running in the background');
  static String sigueFondoDetalle(String que, int mas, Duration hace) => Idioma.ingles ? ('“$que”${mas > 0 ? ' and $mas more' : ''} ${mas > 0 ? 'are' : 'is'} running in the orchestrator\'s session, not in a worker (${haceDesde(hace)}). You don\'t need to do anything: it continues when it\'s done.') : ('«$que»${mas > 0 ? ' y $mas más' : ''} corre${mas > 0 ? 'n' : ''} en la sesión del orquestador, no en un worker (${haceDesde(hace)}). '
      'No hace falta que hagas nada: sigue cuando termine.');
  static String get sigueTrabajandoTitulo => tr('Trabajando', 'Working');
  static String sigueTrabajandoDetalle(String worker, int mas) => Idioma.ingles ? ('“$worker”${mas > 0 ? ' and $mas more' : ''} ${mas > 0 ? 'are' : 'is'} working. You don\'t need to do anything: the server gathers what each one finishes.') : ('«$worker»${mas > 0 ? ' y $mas más' : ''} está${mas > 0 ? 'n' : ''} trabajando. No hace falta que hagas nada: el servidor junta solo lo que termina cada uno.');
  static String get sigueRevisarTitulo =>
      tr('Listo para revisar', 'Ready to review');
  static String sigueRevisarDetalle(int archivos) => Idioma.ingles ? ('The workers finished and their changes are already together ($archivos ${archivos == 1 ? 'file' : 'files'}). Look at the diff and use “Keep as a branch”. If something is missing, ask the orchestrator in the chat: it sends it back to the worker.') : ('Los workers terminaron y sus cambios ya están juntos ($archivos ${archivos == 1 ? 'archivo' : 'archivos'}). '
      'Mirá el diff y usá «Dejar como rama». Si falta algo, pedíselo al orquestador en el chat: él se lo devuelve al worker.');
  static String get sigueSueltosTitulo =>
      tr('Hay cambios sueltos', 'There are loose changes');
  static String get sigueSueltosDetalle => tr(
    'Un worker terminó con cambios que no entraron a ningún run. Mirá su trabajo en la lista de workers.',
    'A worker finished with changes that didn\'t make it into any run. Look at its work in the list of workers.',
  );
  static String get sigueInicioTitulo => tr('Sin empezar', 'Not started');
  static String get sigueInicioDetalle => tr(
    'Escribile al orquestador en el chat qué querés que haga. Él reparte el trabajo en workers.',
    'Tell the orchestrator in the chat what you want done. It splits the work among workers.',
  );
  static String get sigueNadaTitulo => tr('Sin pendientes', 'Nothing pending');
  static String get sigueNadaDetalle => tr(
    'No queda nada por revisar. Hablale en el chat si querés pedirle otra tarea.',
    'There\'s nothing left to review. Talk to it in the chat if you want another task done.',
  );
  static String get orqRolesEtiqueta => 'Roles';
  static String get orqSinRolesElegidos =>
      tr('ninguno, tocá para elegir', 'none, tap to choose');
  static String get orqSoloLeeMin => tr('solo lee', 'read-only');
  static String get orqEntregar => tr('Dejar como rama', 'Keep as a branch');
  static String get orqEntregarTitulo =>
      tr('Dejar como rama', 'Keep as a branch');
  static String get orqEntregarDetalle => tr(
    'El trabajo queda en una rama de tu repo en la PC. Tu rama actual no se toca y no se hace push. '
        'Si dejás el nombre vacío queda el automático; después se puede renombrar.',
    'The work stays in a branch of your repo on the PC. Your current branch isn\'t touched and nothing is pushed. If you leave the name empty, the automatic one is used; you can rename it later.',
  );
  static String get orqEntregarHint =>
      tr('feat/WEB-123-descripcion-corta', 'feat/WEB-123-short-description');
  static String orqRamaLista(String rama) =>
      Idioma.ingles ? ('Branch ready: $rama') : ('Rama lista: $rama');
  static String get orqAplicarAMiRama =>
      tr('Aplicar a mi rama', 'Apply to my branch');
  static String get orqVerDiff => tr('Ver diff', 'View diff');
  static String get orqPararTodo => tr('Parar todo', 'Stop all');
  static String orqParados(int n) => Idioma.ingles ? (n == 0 ? 'No workers were running' : 'Stopped $n') : (n == 0 ? 'No había workers en marcha' : 'Se cortó $n');
  static String orqPidePermiso(String worker) => Idioma.ingles ? ('Needs permission · worker “$worker”') : ('Pide permiso · worker «$worker»');
  static String get orqEjecutarComando => tr('Ejecutar comando', 'Run command');
  static String get orqDenegar => tr('Denegar', 'Deny');
  static String get orqSiempre =>
      tr('Permitir siempre este comando', 'Always allow this command');
  static String get orqSiempreNota =>
      tr('Vale solo para este orquestador.', 'Only for this orchestrator.');
  static String orqMasEnEspera(int n) =>
      Idioma.ingles ? ('$n more waiting.') : ('$n más en espera.');
  static String get orqSinConfirmar => tr(
    'No se pudo confirmar tu identidad',
    'Couldn\'t confirm your identity',
  );
  static String get orqConfirmarAplicar =>
      tr('¿Aplicar este run?', 'Apply this run?');
  static String get orqConfirmarAplicarDetalle => tr(
    'Une la rama del run a tu repo local. Podés revisar antes el diff.',
    'Merges the run\'s branch into your local repo. You can review the diff first.',
  );
  static String get orqConfirmarDescartarRun =>
      tr('¿Descartar este run?', 'Discard this run?');
  static String get orqConfirmarDescartarRunDetalle => tr(
    'Se borra la rama con lo que hicieron los workers. No se puede deshacer.',
    'The branch with the workers\' work is deleted. This can\'t be undone.',
  );
  static String get orqCancelarWorker => tr('Cancelar worker', 'Cancel worker');
  static String get orqDescartarWorker =>
      tr('Descartar su trabajo', 'Discard its work');
  static String get orqResultado => tr('Resultado', 'Result');
  static String get orqSinResultado =>
      tr('Todavía no devolvió nada.', 'It hasn\'t returned anything yet.');
  static String orqUsando(String herramienta) =>
      Idioma.ingles ? ('Using $herramienta') : ('Usando $herramienta');
  static String orqPasosDe(int n, int max) => Idioma.ingles ? (max > 0 ? '$n / $max steps' : orqPasos(n)) : (max > 0 ? '$n / $max pasos' : orqPasos(n));
  static String orqEstadoWorker(String estado, {bool espera = false}) =>
      Idioma.ingles
      ? (espera
            ? 'Waiting for your OK'
            : switch (estado) {
                'queued' => 'Queued',
                'running' => 'Working',
                'waiting' => 'Waiting for your OK',
                'done' => 'Finished',
                'failed' => 'Failed',
                'cancelled' => 'Canceled',
                'timeout' => 'Timed out',
                'interrupted' => 'Interrupted',
                _ => estado,
              })
      : (espera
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
              });

  // Borrar un orquestador
  static String orqBorrarTitulo(String nombre) =>
      Idioma.ingles ? ('Delete “$nombre”?') : ('¿Borrar «$nombre»?');
  static String get orqBorrarAviso => tr(
    'Se hace todo junto y no se puede deshacer. Lo que no apliques se pierde.',
    'It all happens at once and can\'t be undone. Whatever you don\'t apply is lost.',
  );
  static String get orqBorrarMarcha => tr(
    'Workers en marcha que se cortan',
    'Running workers that will be stopped',
  );
  static String get orqBorrarWorktrees =>
      tr('Worktrees que se borran', 'Worktrees that will be deleted');
  static String get orqBorrarRamas =>
      tr('Ramas que se borran', 'Branches that will be deleted');
  static String get orqBorrarRuns =>
      tr('Runs sin aplicar que se pierden', 'Unapplied runs that will be lost');
  static String get orqBorrarSesion =>
      tr('La sesión del orquestador', 'The orchestrator\'s session');
  static String get orqBorrarSeCierra => tr('se cierra', 'will close');
  static String get orqBorrarEscribi =>
      tr('Escribí el nombre para confirmar', 'Type the name to confirm');
  static String get orqBorrarTodo => tr('Borrar todo', 'Delete everything');
  static String get orqBorrado =>
      tr('Orquestador borrado', 'Orchestrator deleted');

  // Alta de un orquestador (3 pasos)
  static String orqPaso(int n, String que) =>
      Idioma.ingles ? ('Step $n of 3 · $que') : ('Paso $n de 3 · $que');
  static String get orqPaso1 =>
      tr('Nombre, cuenta y modelo', 'Name, account and model');
  static String get orqPaso2 => tr('Carpetas y roles', 'Folders and roles');
  static String get orqPaso3 => tr('Límites y resumen', 'Limits and summary');
  static String orqCuentasDisponibles(int n) => Idioma.ingles ? ('$n ${n == 1 ? 'account available' : 'accounts available'}') : ('$n ${n == 1 ? 'cuenta disponible' : 'cuentas disponibles'}');
  static String get orqCuentaNota => tr(
    'Se elige de la lista de cuentas que tengas. Los modelos salen de la cuenta elegida.',
    'Choose from your list of accounts. The models come from the chosen account.',
  );
  static String get orqModeloOrq =>
      tr('Modelo del orquestador', 'Orchestrator\'s model');
  static String get orqEsfuerzoNota => tr(
    'Los niveles dependen del modelo: se muestran solo los que ese modelo admite.',
    'Levels depend on the model: only the ones it supports are shown.',
  );
  static String get orqBase =>
      tr('Base del orquestador', 'Orchestrator\'s base');
  static String get orqBaseNota => tr(
    'Acá viven su memoria y sus reglas. No es un proyecto: así no se mezcla con el back ni el front.',
    'Its memory and rules live here. It isn\'t a project, so it doesn\'t get mixed up with the back end or the front end.',
  );
  static String get orqSiguiente => tr('Siguiente', 'Next');
  static String get orqAtras => tr('Atrás', 'Back');
  static String get orqCrear => tr('Crear orquestador', 'Create orchestrator');
  static String get orqCreando => tr('Creando…', 'Creating…');
  static String get orqNoSePudoCrear => tr(
    'No se pudo crear el orquestador',
    'Couldn\'t create the orchestrator',
  );
  static String get orqCarpetas =>
      tr('Carpetas donde pueden trabajar', 'Folders where they can work');
  static String get orqRolesQueEntran => tr(
    'Marcá los roles que trabajan en esta carpeta',
    'Check the roles that work in this folder',
  );
  static String get orqCarpetasAyuda => tr(
    'Cada carpeta dice qué roles trabajan ahí. El interruptor de cada rol marca si puede modificar archivos o solo mirar.',
    'Each folder says which roles work there. Each role\'s switch sets whether it can change files or only look.',
  );
  static String get orqAjustesRol =>
      tr('Ajustes por rol (opcional)', 'Settings per role (optional)');
  static String get orqAjustesRolAyuda => tr(
    'Modelo, pensamiento y pasos, solo en esta corrida',
    'Model, thinking and steps, only for this run',
  );
  static String get orqNoEntra => tr('No entra', 'Not in');
  static String get orqEdita => tr('Edita', 'Edits');
  static String get orqSoloLee => tr('Solo lee', 'Read-only');
  static String get orqEditaDetalle => tr(
    'Trabaja en su propia copia de la carpeta y puede cambiar archivos.',
    'Works in its own copy of the folder and can change files.',
  );
  static String get orqSoloLeeDetalle => tr(
    'Analiza y responde; no cambia nada en esa carpeta.',
    'Analyzes and answers; changes nothing in that folder.',
  );
  static String get orqEligiRoles => tr(
    'Elegí primero los roles de esta corrida, más abajo.',
    'First choose this run\'s roles, below.',
  );
  static String get orqSinRolesNota => tr(
    'Una carpeta sin ningún rol que entre no lleva regla: cualquier rol puede trabajar ahí.',
    'A folder with no roles has no rule: any role can work there.',
  );
  static String get orqAgregarCarpeta =>
      tr('+ Agregar carpeta', '+ Add folder');
  static String get orqQuitarCarpeta => tr('Quitar carpeta', 'Remove folder');
  static String get orqRolesCorrida =>
      tr('Roles de esta corrida', 'Roles in this run');
  static String get orqRolesNota => tr(
    'Los roles se crean y editan en la PC. Acá solo los elegís; tocá uno para ajustarlo en esta corrida.',
    'Roles are created and edited on the PC. Here you only choose them; tap one to adjust it for this run.',
  );
  static String get orqRolesVacio =>
      tr('La PC todavía no tiene roles.', 'The PC has no roles yet.');
  static String orqRolLinea(String modelo, String esfuerzo, int pasos) =>
      Idioma.ingles
      ? ([
          if (modelo.isNotEmpty) modelo,
          if (esfuerzo.isNotEmpty) esfuerzo,
          if (pasos > 0) 'up to $pasos steps',
        ].join(' · '))
      : ([
          if (modelo.isNotEmpty) modelo,
          if (esfuerzo.isNotEmpty) esfuerzo,
          if (pasos > 0) 'hasta $pasos pasos',
        ].join(' · '));
  static String get orqAjustarRol =>
      tr('Ajustar rol en esta corrida', 'Adjust role for this run');
  static String get orqRolHereda =>
      tr('El del orquestador', 'The orchestrator\'s');
  static String get orqPlan => tr('Tu plan', 'Your plan');
  static String get orqFrenarVentana => tr(
    'Frenar al llegar a la ventana de 5 h',
    'Stop when the 5-hour window reaches',
  );
  static String orqHoyEnCuenta(String cuenta, int pct) => Idioma.ingles ? ('Today in account $cuenta: $pct%') : ('Hoy en la cuenta $cuenta: $pct %');
  static String get orqFrenarNota => tr(
    'Pasado el umbral, los workers nuevos van a la otra cuenta o se rechazan. Los que ya corren terminan.',
    'Past the threshold, new workers go to the other account or are rejected. The ones already running finish.',
  );
  static String get orqPorWorker => tr('Por worker', 'Per worker');
  static String get orqTiempoMax => tr('Tiempo máximo', 'Maximum time');
  static String get orqPasosMax => tr('Pasos máximos', 'Maximum steps');
  static String get orqPasosNota => tr(
    'Un paso es una vuelta del worker: leer, editar o correr algo. Cada rol puede tener el suyo; este es el valor por defecto.',
    'A step is one turn of the worker: reading, editing or running something. Each role can have its own; this is the default.',
  );
  static String get orqCorrida => tr('De toda la corrida', 'For the whole run');
  static String get orqEnParalelo => tr('Workers a la vez', 'Workers at once');
  static String get orqMaxWorkers => tr('Máximo de workers', 'Maximum workers');
  static String get orqRondas => tr('Rondas de revisión', 'Review rounds');
  static String get orqResumenTitulo => tr('Resumen', 'Summary');
  static String get orqResCuentaModelo =>
      tr('Cuenta · modelo', 'Account · model');
  static String get orqResCarpetas => tr('Carpetas', 'Folders');
  static String get orqResRoles => tr('Roles activos', 'Active roles');
  static String get orqResFrena => tr('Frena en', 'Stops at');
  static String orqResCarpetasVal(int n, int lectura) => Idioma.ingles ? (lectura > 0 ? '$n ($lectura roles are read-only)' : '$n') : (lectura > 0 ? '$n ($lectura roles solo leen)' : '$n');
  static String orqResFrenaVal(int pct) =>
      Idioma.ingles ? ('$pct% of the window') : ('$pct % de la ventana');
  static String orqMin(int m) => '$m min';
  static String get orqGuardar => tr('Guardar límites', 'Save limits');
  static String get orqLimitesGuardados =>
      tr('Límites guardados', 'Limits saved');
  static String get orqLimitesAviso => tr(
    'Valen para los workers que lance de ahora en más.',
    'They apply to workers launched from now on.',
  );

  // Confirmaciones del detalle de un orquestador
  static String get orqConfirmarParar =>
      tr('¿Parar todos los workers?', 'Stop all workers?');
  static String orqConfirmarPararDetalle(int n) => Idioma.ingles ? ('The $n that are running stop. What they\'ve done so far stays in their branches.') : ('Se cortan los $n que están en marcha. Lo que hicieron hasta ahora queda en sus ramas.');
  static String orqConfirmarCancelarWorker(String n) =>
      Idioma.ingles ? ('Cancel “$n”?') : ('¿Cancelar «$n»?');
  static String get orqConfirmarCancelarWorkerDetalle => tr(
    'Se corta ahora. No se puede retomar.',
    'It stops now. It can\'t be resumed.',
  );
  static String orqConfirmarDescartarWorker(String n) => Idioma.ingles ? ('Discard the work of “$n”?') : ('¿Descartar el trabajo de «$n»?');
  static String get orqConfirmarDescartarWorkerDetalle => tr(
    'Se borra su copia de trabajo y su rama. No se puede deshacer.',
    'Its working copy and its branch are deleted. This can\'t be undone.',
  );

  // Confirmaciones del menú de la sesión
  static String get confirmarReiniciar =>
      tr('¿Reiniciar la sesión?', 'Restart the session?');
  static String get confirmarReiniciarDetalle => tr(
    'Se corta el proceso y se vuelve a abrir retomando la conversación. Lo que Claude esté haciendo se pierde.',
    'The process stops and opens again, resuming the conversation. Whatever Claude is doing is lost.',
  );
  static String get confirmarCtrlC => tr('¿Mandar Ctrl+C?', 'Send Ctrl+C?');
  static String get confirmarCtrlCDetalle => tr(
    'Cancela lo que Claude está haciendo ahora mismo.',
    'Cancels what Claude is doing right now.',
  );

  // Registro de la app
  static String get borrarRegistro => tr('Borrar registro', 'Delete log');
  static String get confirmarBorrarRegistro =>
      tr('¿Borrar el registro?', 'Delete the log?');
  static String get confirmarBorrarRegistroDetalle => tr(
    'Se pierde lo anotado hasta ahora. Si lo ibas a mandar para revisar un problema, copialo antes.',
    'Everything logged so far is lost. If you were going to send it to look into a problem, copy it first.',
  );

  // Sesión nueva: nada precargado
  static String get elegiCuenta => tr('Elegí una cuenta', 'Choose an account');
  static String get elegiWorkspace =>
      tr('Elegí un workspace', 'Choose a workspace');
  static String get descartarSesionNueva =>
      tr('¿Descartar lo cargado?', 'Discard what you entered?');
  static String get descartarOrqDetalle => tr(
    'Todavía no se creó el orquestador: lo que cargaste se pierde.',
    'The orchestrator hasn\'t been created yet: what you entered is lost.',
  );
  static String get descartarSesionNuevaDetalle => tr(
    'Todavía no se abrió la sesión: lo que elegiste se pierde.',
    'The session hasn\'t been opened yet: what you chose is lost.',
  );

  static String get sinConexionDetalle => tr(
    'No se pudo hablar con la PC. Revisá que esté prendida y con Tailscale, y probá de nuevo.',
    'Couldn\'t talk to the PC. Check that it\'s on and running Tailscale, and try again.',
  );

  static String get tareaBorrada => tr('Tarea borrada', 'Task deleted');
  static String get deshacer => tr('Deshacer', 'Undo');

  // Estado de un cambio de git
  static String get cambioNuevo =>
      tr('Archivo nuevo, sin seguimiento', 'New file, untracked');
  static String get cambioAgregado => tr('Agregado', 'Added');
  static String get cambioBorrado => tr('Borrado', 'Deleted');
  static String get cambioRenombrado => tr('Renombrado', 'Renamed');
  static String get cambioConflicto => tr('En conflicto', 'In conflict');
  static String get cambioModificado => tr('Modificado', 'Modified');

  static String get sprintSinActivoTitulo =>
      tr('Sin sprint activo', 'No active sprint');

  // Pull requests
  static String get prsRevisar => tr('Revisar', 'To review');
  static String get prsAsignados => tr('Asignados', 'Assigned');
  static String get prsMios => tr('Míos', 'Mine');
  static String get prsTodos => tr('Todos', 'All');
  static String get prsVacio => tr('Nada por acá', 'Nothing here');
  static String get prsVacioRevisar => tr(
    'Nadie te pidió revisión en los repos que se ven.',
    'Nobody asked for your review in the repos shown.',
  );
  static String get prsVacioOtro =>
      tr('No hay PRs abiertos en esta pestaña.', 'No open PRs in this tab.');
  static String get prsReposTitulo =>
      tr('Repos en el celular', 'Repos on the phone');
  static String get prsReposEntrada => tr('Repos de PRs', 'PR repos');
  static String get prsReposEntradaDetalle => tr(
    'Qué repos se ven en la pestaña PRs de este celular',
    'Which repos show in this phone\'s PRs tab',
  );
  static String get prsReposAyuda => tr(
    'Destildá los que no te interesan en el celular. La PC sigue viendo todo; un repo nuevo aparece hasta que lo destildes.',
    'Uncheck the ones you don\'t care about on the phone. The PC still sees everything; a new repo shows up until you uncheck it.',
  );
  static String get prsReposVacio => tr(
    'Todavía no hay PRs guardados: abrí la pestaña PRs una vez y volvé.',
    'No saved PRs yet: open the PRs tab once and come back.',
  );
  static String get prsReposTodos => tr('Tildar todos', 'Check all');
  static String get prsReposNinguno => tr('Destildar todos', 'Uncheck all');
  static String get prsReposElegir => tr('Elegir repos', 'Choose repos');
  static String get prsOcultosTodo => tr(
    'Los repos con PRs en esta pestaña están ocultos en este celular.',
    'The repos with PRs in this tab are hidden on this phone.',
  );
  static String get prsTruncada => tr(
    'Hay más PRs de los que entran: se muestran los 50 más recientes.',
    'There are more PRs than fit: showing the 50 most recent.',
  );
  static String get prsActualizada => tr('Actualizado', 'Updated');
  static String get prsBorrador => tr('borrador', 'draft');
  static String get prsConflictos => tr('conflictos', 'conflicts');
  static String get prsSinDescripcion =>
      tr('Sin descripción.', 'No description.');
  static String get prsDiff => tr('Cambios', 'Changes');
  static String get prsDiffCortado => tr(
    'El diff es muy largo: se muestra el principio. El resto está en GitHub.',
    'The diff is very long: only the beginning is shown. The rest is on GitHub.',
  );
  static String get prsSinDiff =>
      tr('Sin diferencias de texto.', 'No text differences.');
  static String get prsAprobar => tr('Aprobar', 'Approve');
  static String get prsCambios => tr('Cambios', 'Changes');
  static String get prsComentar => tr('Comentar', 'Comment');
  static String get prsMergear => tr('Mergear', 'Merge');
  static String get prsAbrirGithub => tr('Abrir en GitHub', 'Open on GitHub');
  static String get prsMas => tr('Más', 'More');
  static String get prsTuyo => tr(
    'Es tu PR: GitHub no deja aprobarlo ni pedirle cambios.',
    'It\'s your PR: GitHub doesn\'t let you approve it or request changes.',
  );
  static String get prsAprobarTitulo => tr('Aprobar el PR', 'Approve the PR');
  static String get prsCambiosTitulo => tr('Pedir cambios', 'Request changes');
  static String get prsComentarTitulo =>
      tr('Comentar el PR', 'Comment on the PR');
  static String get prsTextoOpcional =>
      tr('Comentario (opcional)', 'Comment (optional)');
  static String get prsTextoObligatorio =>
      tr('Qué hay que cambiar', 'What needs to change');
  static String get prsComentario => tr('Comentario', 'Comment');
  static String get prsPublicar => tr('Publicar', 'Publish');
  static String get prsListo => tr('Listo en GitHub', 'Done on GitHub');
  static String get prsMergeTitulo => tr('Mergear el PR', 'Merge the PR');
  static String get prsMetodo => tr('Método', 'Method');
  static String get prsBorrarRama =>
      tr('Borrar la rama después', 'Delete the branch afterwards');
  static String prsMergeado(int n, String base) =>
      Idioma.ingles ? ('#$n merged into $base') : ('#$n mergeado en $base');
  static String get prsRevisarCon => tr('Revisar con…', 'Review with…');
  static String get prsSesionNueva => tr('Sesión nueva', 'New session');
  static String get prsSesionNuevaDetalle => tr(
    'Abre un Claude en la PC que revisa el PR con este revisor.',
    'Opens a Claude on the PC that reviews the PR with this reviewer.',
  );
  static String get prsMandarAbierta =>
      tr('Mandar a una sesión abierta', 'Send to an open session');
  static String get prsSinSesiones =>
      tr('No hay sesiones de Claude abiertas.', 'No open Claude sessions.');
  static String get prsMandar => tr('Mandar', 'Send');
  static String prsMandarDetalle(String revisor, String sesion) => Idioma.ingles ? ('“$sesion” gets the review request with the reviewer “$revisor”, as if you had typed it.') : ('Le llega a «$sesion» el pedido de revisión con el revisor «$revisor», como si lo escribieras.');
  static String prsMandado(String sesion) => Idioma.ingles
      ? ('Request sent to $sesion')
      : ('Pedido mandado a $sesion');
  static String get prsSesionConPr => tr('Revisar un PR', 'Review a PR');
  static String get prsSesionConPrNota => tr(
    'La PC arma el primer mensaje con el revisor elegido. No publica nada en GitHub sin mostrarte antes el texto.',
    'The PC writes the first message with the chosen reviewer. It publishes nothing on GitHub without showing you the text first.',
  );
}
