//! Catálogo de elementos desactivables: qué hace cada uno, qué se pierde y cómo se lee su estado.
//!
//! Solo entra aquí lo que se puede desactivar. Los servicios esenciales y los de terceros quedan fuera.

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Categoria {
    Servicios,
    Telemetria,
    Ia,
}

impl Categoria {
    pub const TODAS: [Self; 3] = [Self::Servicios, Self::Telemetria, Self::Ia];

    pub fn clave(self) -> &'static str {
        match self {
            Self::Servicios => "servicios",
            Self::Telemetria => "telemetria",
            Self::Ia => "ia",
        }
    }

    pub fn titulo(self) -> &'static str {
        match self {
            Self::Servicios => "Servicios",
            Self::Telemetria => "Telemetría",
            Self::Ia => "Funciones de IA",
        }
    }

    pub fn descripcion(self) -> &'static str {
        match self {
            Self::Servicios => "Programas que Windows ejecuta en segundo plano y puedes desactivar.",
            Self::Telemetria => "Datos de uso y diagnóstico que Windows recopila o envía.",
            Self::Ia => "Funciones de inteligencia artificial de Windows y sus aplicaciones.",
        }
    }
}

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Riesgo {
    /// Poca gente lo echará en falta. Es lo único que muestra el modo sencillo.
    Bajo,
    /// Puede afectar a funciones que mucha gente usa. Solo en el modo avanzado.
    Medio,
}

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Raiz {
    Equipo,
    Usuario,
}

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Dato {
    Numero(u32),
    Texto(&'static str),
}

/// Un valor del registro y el dato que significa «desactivado».
#[derive(Clone, Copy, Debug)]
pub struct Regla {
    pub raiz: Raiz,
    pub clave: &'static str,
    pub valor: &'static str,
    pub desactivado: Dato,
}

#[derive(Clone, Copy, Debug)]
pub enum Mecanismo {
    Servicio(&'static str),
    /// Rutas completas de tareas programadas. Se ignoran las que no existan en este equipo.
    Tareas(&'static [&'static str]),
    /// Cada grupo es un ajuste; basta con que se cumpla una de sus reglas para darlo por bloqueado.
    Ajustes {
        grupos: &'static [&'static [Regla]],
        /// Windows lo trae desactivado cuando el valor no existe.
        ausente_es_desactivado: bool,
    },
}

#[derive(Clone, Copy, Debug)]
pub struct Elemento {
    pub id: &'static str,
    pub categoria: Categoria,
    pub nombre: &'static str,
    pub que_hace: &'static str,
    pub pierdes: &'static str,
    pub riesgo: Riesgo,
    pub mecanismo: Mecanismo,
}

use Categoria::{Ia, Servicios, Telemetria};
use Dato::{Numero, Texto};
use Raiz::{Equipo, Usuario};
use Riesgo::{Bajo, Medio};

/// Elemento del catálogo con ese identificador.
pub fn buscar(id: &str) -> Option<&'static Elemento> {
    CATALOGO.iter().find(|e| e.id == id)
}

const fn servicio(
    id: &'static str,
    categoria: Categoria,
    riesgo: Riesgo,
    nombre: &'static str,
    que_hace: &'static str,
    pierdes: &'static str,
) -> Elemento {
    Elemento { id, categoria, nombre, que_hace, pierdes, riesgo, mecanismo: Mecanismo::Servicio(id) }
}

const fn tareas(
    id: &'static str,
    riesgo: Riesgo,
    nombre: &'static str,
    que_hace: &'static str,
    pierdes: &'static str,
    rutas: &'static [&'static str],
) -> Elemento {
    Elemento { id, categoria: Telemetria, nombre, que_hace, pierdes, riesgo, mecanismo: Mecanismo::Tareas(rutas) }
}

const fn ajuste(
    id: &'static str,
    categoria: Categoria,
    nombre: &'static str,
    que_hace: &'static str,
    pierdes: &'static str,
    grupos: &'static [&'static [Regla]],
) -> Elemento {
    Elemento {
        id,
        categoria,
        nombre,
        que_hace,
        pierdes,
        riesgo: Bajo,
        mecanismo: Mecanismo::Ajustes { grupos, ausente_es_desactivado: false },
    }
}

const fn r(raiz: Raiz, clave: &'static str, valor: &'static str, desactivado: Dato) -> Regla {
    Regla { raiz, clave, valor, desactivado }
}

const IA_WINDOWS: &str = r"SOFTWARE\Policies\Microsoft\Windows\WindowsAI";
const COPILOT: &str = r"SOFTWARE\Policies\Microsoft\Windows\WindowsCopilot";
const PRIVACIDAD_APPS: &str = r"SOFTWARE\Policies\Microsoft\Windows\AppPrivacy";
const PAINT: &str = r"SOFTWARE\Microsoft\Windows\CurrentVersion\Policies\Paint";
const EDGE: &str = r"SOFTWARE\Policies\Microsoft\Edge";
const ESCRITURA: &str = r"SOFTWARE\Microsoft\InputPersonalization";

#[rustfmt::skip]
pub static CATALOGO: &[Elemento] = &[
    // ---- Servicios -------------------------------------------------------------------------
    servicio("StiSvc", Servicios, Bajo, "Escáneres y cámaras antiguas",
        "Permite importar imágenes desde escáneres y algunas cámaras.",
        "No podrás escanear desde Windows ni con muchas impresoras multifunción."),
    servicio("TrkWks", Servicios, Bajo, "Seguimiento de accesos directos",
        "Encuentra archivos enlazados cuando cambian de carpeta o de disco.",
        "Algunos accesos directos dejarán de repararse solos."),
    servicio("MapsBroker", Servicios, Bajo, "Mapas sin conexión",
        "Da a las aplicaciones acceso a los mapas descargados.",
        "Los mapas descargados no estarán disponibles ni se actualizarán."),
    servicio("RetailDemo", Servicios, Bajo, "Modo de demostración en tiendas",
        "Controla el equipo cuando está expuesto en una tienda.",
        "Nada en un equipo personal."),
    servicio("WalletService", Servicios, Bajo, "Cartera de Windows",
        "Guarda objetos para las aplicaciones de cartera.",
        "Las aplicaciones que usen la cartera de Windows pueden fallar."),
    servicio("SEMgrSvc", Servicios, Bajo, "Pagos por proximidad (NFC)",
        "Gestiona los pagos y los elementos seguros con NFC.",
        "No podrás pagar por proximidad desde este equipo."),
    servicio("WpcMonSvc", Servicios, Bajo, "Control parental",
        "Aplica los límites de Microsoft Family en las cuentas infantiles.",
        "El control parental dejará de aplicarse. No lo desactives si lo usas."),
    servicio("SmsRouter", Servicios, Bajo, "Mensajes SMS",
        "Reparte los mensajes SMS entre las aplicaciones.",
        "Las aplicaciones no recibirán SMS a través del módem del equipo."),
    servicio("WwanSvc", Servicios, Bajo, "Datos móviles",
        "Gestiona las conexiones con tarjeta SIM o eSIM.",
        "No podrás conectarte con datos móviles. El Wi-Fi y el cable siguen igual."),
    servicio("autotimesvc", Servicios, Bajo, "Hora de la red móvil",
        "Ajusta la hora con los datos de la red móvil.",
        "La hora no se ajustará por red móvil. Internet seguirá haciéndolo."),
    servicio("RemoteRegistry", Servicios, Bajo, "Registro remoto",
        "Permite que otros equipos modifiquen el registro de este.",
        "No se podrá administrar el registro desde otro equipo."),
    servicio("SNMPTrap", Servicios, Bajo, "Avisos de red SNMP",
        "Recibe avisos de equipos de red gestionados con SNMP.",
        "Las herramientas de supervisión SNMP no recibirán avisos."),
    servicio("PeerDistSvc", Servicios, Bajo, "BranchCache",
        "Comparte contenido descargado entre equipos de una empresa.",
        "Este equipo no compartirá contenido con BranchCache."),
    servicio("workfolderssvc", Servicios, Bajo, "Carpetas de trabajo",
        "Sincroniza archivos con un servidor de empresa.",
        "Las carpetas de trabajo dejarán de sincronizarse."),
    servicio("wisvc", Servicios, Bajo, "Programa Windows Insider",
        "Gestiona las versiones preliminares de Windows.",
        "No podrás recibir versiones Insider."),
    servicio("AssignedAccessManagerSvc", Servicios, Bajo, "Modo quiosco",
        "Limita el equipo a una sola aplicación.",
        "El modo quiosco no funcionará."),
    servicio("PushToInstall", Servicios, Bajo, "Instalación remota de aplicaciones",
        "Instala aplicaciones elegidas en la web de Microsoft Store.",
        "No podrás instalar aplicaciones en este equipo desde la web."),
    servicio("PhoneSvc", Servicios, Medio, "Enlace con el teléfono",
        "Gestiona el estado de las llamadas en el equipo.",
        "Las llamadas de Enlace Móvil pueden dejar de funcionar."),
    servicio("Spooler", Servicios, Medio, "Cola de impresión",
        "Envía los documentos a la impresora.",
        "No podrás imprimir, tampoco a PDF."),
    servicio("lfsvc", Servicios, Medio, "Ubicación",
        "Da la posición del equipo a las aplicaciones que tienen permiso.",
        "El tiempo, los mapas y Encontrar mi dispositivo no sabrán dónde estás."),
    servicio("WbioSrvc", Servicios, Medio, "Huella y reconocimiento facial",
        "Permite iniciar sesión con datos biométricos.",
        "No podrás entrar con la cara ni con la huella."),
    servicio("SCardSvr", Servicios, Medio, "Tarjetas inteligentes",
        "Lee tarjetas de identificación y certificados.",
        "No podrás usar el DNI electrónico ni otras tarjetas."),
    servicio("icssvc", Servicios, Medio, "Zona con cobertura inalámbrica móvil",
        "Comparte la conexión del equipo por Wi-Fi.",
        "No podrás usar el equipo como punto de acceso."),
    servicio("TermService", Servicios, Medio, "Escritorio remoto",
        "Permite controlar este equipo desde otro.",
        "No podrás entrar por Escritorio remoto. Otras funciones, como Hyper-V, pueden verse afectadas."),
    servicio("WinRM", Servicios, Medio, "Administración remota",
        "Permite administrar el equipo con PowerShell remoto.",
        "No se podrá administrar este equipo con PowerShell remoto."),
    servicio("CscService", Servicios, Medio, "Archivos sin conexión",
        "Guarda copias locales de carpetas de red.",
        "No podrás abrir archivos de red sin conexión."),
    servicio("XblAuthManager", Servicios, Medio, "Inicio de sesión de Xbox",
        "Inicia sesión en los servicios de Xbox.",
        "Los juegos que usan Xbox Live pueden no funcionar."),
    servicio("XblGameSave", Servicios, Medio, "Partidas guardadas de Xbox",
        "Sincroniza las partidas con la nube de Xbox.",
        "Las partidas de Xbox no se sincronizarán y podrías perder progreso."),
    servicio("XboxNetApiSvc", Servicios, Medio, "Red de Xbox",
        "Facilita las conexiones multijugador de Xbox.",
        "El modo multijugador de algunos juegos puede fallar."),

    // ---- Telemetría ------------------------------------------------------------------------
    servicio("DiagTrack", Telemetria, Bajo, "Experiencias del usuario y telemetría",
        "Recopila y envía a Microsoft los datos de diagnóstico. Es el canal principal.",
        "Microsoft no recibirá datos de diagnóstico por este servicio."),
    servicio("wuqisvc", Telemetria, Bajo, "Información de uso y calidad",
        "Resume el uso del equipo, también para mostrar ofertas personalizadas.",
        "No habrá ofertas basadas en esos datos ni algunas reparaciones automáticas."),
    servicio("WerSvc", Telemetria, Bajo, "Informes de errores",
        "Prepara y envía información cuando una aplicación falla.",
        "Los fallos no se comunicarán y será más difícil diagnosticarlos."),
    servicio("whesvc", Telemetria, Medio, "Estado y experiencia de Windows",
        "Supervisa el equipo para, según Microsoft, mejorar la experiencia.",
        "Microsoft no detalla qué depende de él. Puede haber efectos no previstos."),
    servicio("InventorySvc", Telemetria, Medio, "Inventario y compatibilidad",
        "Registra las aplicaciones y evalúa si son compatibles con nuevas versiones.",
        "Windows puede detectar peor los problemas antes de una actualización grande."),
    servicio("dmwappushservice", Telemetria, Medio, "Mensajes de administración (WAP)",
        "Recibe mensajes para administrar el equipo a distancia.",
        "Un equipo de empresa puede dejar de administrarse bien. Consúltalo antes."),
    tareas("tareas-ceip", Bajo, "Programa de mejora de la experiencia",
        "Reúne datos de uso de Windows y de los dispositivos USB.",
        "Microsoft no recibirá esos datos de uso.",
        &[r"\Microsoft\Windows\Customer Experience Improvement Program\Consolidator",
          r"\Microsoft\Windows\Customer Experience Improvement Program\UsbCeip"]),
    tareas("tareas-comentarios", Bajo, "Comentarios y diagnóstico",
        "Prepara encuestas y descarga instrucciones de diagnóstico.",
        "Windows te pedirá menos comentarios.",
        &[r"\Microsoft\Windows\Feedback\Siuf\DmClient",
          r"\Microsoft\Windows\Feedback\Siuf\DmClientOnScenarioDownload"]),
    tareas("tareas-errores", Bajo, "Envío de errores pendientes",
        "Sube los informes de errores que no se enviaron en su momento.",
        "Los informes pendientes se quedarán en el equipo.",
        &[r"\Microsoft\Windows\Windows Error Reporting\QueueReporting"]),
    tareas("tareas-energia", Bajo, "Telemetría de energía",
        "Recoge datos sobre el consumo del equipo.",
        "Microsoft no recibirá esos datos de consumo.",
        &[r"\Microsoft\Windows\Sustainability\SustainabilityTelemetry"]),
    tareas("tareas-censo", Medio, "Censo del equipo",
        "Registra el hardware y la configuración.",
        "Windows Update puede ofrecer peor las versiones adecuadas para tu equipo.",
        &[r"\Microsoft\Windows\Device Information\Device",
          r"\Microsoft\Windows\Device Information\Device User"]),
    tareas("tareas-compatibilidad", Medio, "Evaluación de compatibilidad",
        "Analiza programas y controladores antes de las actualizaciones.",
        "Windows puede no avisar de un programa incompatible antes de actualizar.",
        &[r"\Microsoft\Windows\Application Experience\Microsoft Compatibility Appraiser",
          r"\Microsoft\Windows\Application Experience\Microsoft Compatibility Appraiser Exp",
          r"\Microsoft\Windows\Application Experience\MareBackup"]),
    tareas("tareas-uso", Medio, "Uso de las funciones de Windows",
        "Registra qué funciones nuevas o en prueba se usan.",
        "Puede cambiar la forma en que llegan las funciones nuevas.",
        &[r"\Microsoft\Windows\Flighting\FeatureConfig\UsageDataReporting",
          r"\Microsoft\Windows\Flighting\FeatureConfig\UsageDataFlushing",
          r"\Microsoft\Windows\Flighting\FeatureConfig\UsageDataReceiver"]),
    ajuste("nivel-diagnostico", Telemetria, "Datos de diagnóstico opcionales",
        "Fija cuántos datos puede enviar Windows.",
        "Windows limita el envío al mínimo que permite tu edición. En Home y Pro no llega a cero.",
        &[&[r(Equipo, r"SOFTWARE\Policies\Microsoft\Windows\DataCollection", "AllowTelemetry", Numero(0)),
            r(Equipo, r"SOFTWARE\Policies\Microsoft\Windows\DataCollection", "AllowTelemetry", Numero(1)),
            r(Equipo, r"SOFTWARE\Microsoft\Windows\CurrentVersion\Policies\DataCollection", "AllowTelemetry", Numero(0)),
            r(Equipo, r"SOFTWARE\Microsoft\Windows\CurrentVersion\Policies\DataCollection", "AllowTelemetry", Numero(1))]]),
    ajuste("id-publicidad", Telemetria, "Identificador de publicidad",
        "Permite a las aplicaciones mostrarte anuncios según tu actividad.",
        "Verás los mismos anuncios, pero menos personalizados.",
        &[&[r(Usuario, r"SOFTWARE\Microsoft\Windows\CurrentVersion\AdvertisingInfo", "Enabled", Numero(0)),
            r(Equipo, r"SOFTWARE\Policies\Microsoft\Windows\AdvertisingInfo", "DisabledByGroupPolicy", Numero(1))]]),
    ajuste("experiencias-personalizadas", Telemetria, "Experiencias personalizadas",
        "Usa tus datos de diagnóstico para darte consejos y anuncios.",
        "Los consejos de Windows serán genéricos.",
        &[&[r(Usuario, r"SOFTWARE\Microsoft\Windows\CurrentVersion\Privacy", "TailoredExperiencesWithDiagnosticDataEnabled", Numero(0))]]),
    ajuste("datos-escritura", Telemetria, "Datos de escritura",
        "Envía muestras de lo que escribes para mejorar el reconocimiento.",
        "Las sugerencias de escritura no mejorarán con tus datos.",
        &[&[r(Usuario, r"SOFTWARE\Microsoft\Input\TIPC", "Enabled", Numero(0))]]),
    ajuste("diccionario-personal", Telemetria, "Diccionario personal",
        "Aprende de tu forma de escribir a mano y con el teclado.",
        "El teclado y la escritura a mano no se adaptarán a ti.",
        &[&[r(Usuario, ESCRITURA, "RestrictImplicitInkCollection", Numero(1))],
          &[r(Usuario, ESCRITURA, "RestrictImplicitTextCollection", Numero(1))]]),
    Elemento {
        id: "voz-en-linea",
        categoria: Telemetria,
        nombre: "Reconocimiento de voz en línea",
        que_hace: "Envía tu voz a Microsoft para convertirla en texto.",
        pierdes: "El dictado y las aplicaciones que usan la voz en la nube no funcionarán.",
        riesgo: Bajo,
        mecanismo: Mecanismo::Ajustes {
            grupos: &[&[r(Usuario, r"SOFTWARE\Microsoft\Speech_OneCore\Settings\OnlineSpeechPrivacy", "HasAccepted", Numero(0))]],
            ausente_es_desactivado: true,
        },
    },
    ajuste("apps-abiertas", Telemetria, "Seguimiento de aplicaciones abiertas",
        "Recuerda qué aplicaciones abres para mejorar Inicio y la búsqueda.",
        "Inicio no mostrará las aplicaciones que más usas.",
        &[&[r(Usuario, r"SOFTWARE\Microsoft\Windows\CurrentVersion\Explorer\Advanced", "Start_TrackProgs", Numero(0))]]),
    ajuste("comentarios", Telemetria, "Solicitudes de comentarios",
        "Te pregunta tu opinión sobre Windows.",
        "Windows dejará de pedirte opinión.",
        &[&[r(Usuario, r"SOFTWARE\Microsoft\Siuf\Rules", "NumberOfSIUFInPeriod", Numero(0)),
            r(Equipo, r"SOFTWARE\Policies\Microsoft\Windows\DataCollection", "DoNotShowFeedbackNotifications", Numero(1))]]),
    ajuste("historial-actividad", Telemetria, "Historial de actividad",
        "Guarda qué aplicaciones y archivos usas.",
        "No podrás retomar actividades recientes en las aplicaciones que lo usan.",
        &[&[r(Equipo, r"SOFTWARE\Policies\Microsoft\Windows\System", "PublishUserActivities", Numero(0))]]),
    ajuste("busqueda-web", Telemetria, "Sugerencias web en la búsqueda",
        "Envía a internet lo que buscas en el menú Inicio.",
        "La búsqueda de Inicio solo encontrará lo que hay en tu equipo.",
        &[&[r(Usuario, r"SOFTWARE\Policies\Microsoft\Windows\Explorer", "DisableSearchBoxSuggestions", Numero(1))]]),
    ajuste("diagnostico-apps", Telemetria, "Diagnóstico entre aplicaciones",
        "Permite a unas aplicaciones ver datos de otras que están abiertas.",
        "Algunas herramientas de supervisión mostrarán menos información.",
        &[&[r(Equipo, r"SOFTWARE\Microsoft\Windows\CurrentVersion\CapabilityAccessManager\ConsentStore\appDiagnostics", "Value", Texto("Deny")),
            r(Usuario, r"SOFTWARE\Microsoft\Windows\CurrentVersion\CapabilityAccessManager\ConsentStore\appDiagnostics", "Value", Texto("Deny"))]]),

    // ---- Funciones de IA -------------------------------------------------------------------
    servicio("WSAIFabricSvc", Ia, Bajo, "Servicio de IA de Windows",
        "Ofrece modelos de IA locales a Windows y a las aplicaciones.",
        "Las funciones que usan IA local no estarán disponibles."),
    ajuste("copilot", Ia, "Copilot de Windows",
        "Es el asistente de IA integrado en Windows.",
        "El Copilot integrado no se abrirá. Si tienes la aplicación, se desinstala aparte.",
        &[&[r(Usuario, COPILOT, "TurnOffWindowsCopilot", Numero(1)), r(Equipo, COPILOT, "TurnOffWindowsCopilot", Numero(1))]]),
    ajuste("recall", Ia, "Recall",
        "Guarda capturas de pantalla para buscar en tu actividad. Solo en equipos Copilot+.",
        "No podrás buscar en lo que viste antes.",
        &[&[r(Equipo, IA_WINDOWS, "AllowRecallEnablement", Numero(0)),
            r(Equipo, IA_WINDOWS, "DisableAIDataAnalysis", Numero(1)),
            r(Usuario, IA_WINDOWS, "DisableAIDataAnalysis", Numero(1))]]),
    ajuste("click-to-do", Ia, "Click to Do",
        "Propone acciones sobre el texto y las imágenes de la pantalla.",
        "No aparecerán esas acciones.",
        &[&[r(Equipo, IA_WINDOWS, "DisableClickToDo", Numero(1)), r(Usuario, IA_WINDOWS, "DisableClickToDo", Numero(1))]]),
    ajuste("agente-configuracion", Ia, "Agente de Configuración",
        "Busca y cambia ajustes con lenguaje natural.",
        "La búsqueda de Configuración volverá a ser la normal.",
        &[&[r(Equipo, IA_WINDOWS, "DisableSettingsAgent", Numero(1)), r(Usuario, IA_WINDOWS, "DisableSettingsAgent", Numero(1))]]),
    ajuste("agentes", Ia, "Agentes de IA",
        "Permite que agentes de IA actúen y se conecten a tus aplicaciones.",
        "Los agentes no podrán trabajar en este equipo.",
        &[&[r(Equipo, IA_WINDOWS, "DisableAgentConnectors", Numero(1)), r(Usuario, IA_WINDOWS, "DisableAgentConnectors", Numero(1))],
          &[r(Equipo, IA_WINDOWS, "DisableAgentWorkspaces", Numero(1)), r(Usuario, IA_WINDOWS, "DisableAgentWorkspaces", Numero(1))],
          &[r(Equipo, IA_WINDOWS, "DisableRemoteAgentConnectors", Numero(1)), r(Usuario, IA_WINDOWS, "DisableRemoteAgentConnectors", Numero(1))]]),
    ajuste("ia-apps", Ia, "Acceso de las aplicaciones a la IA",
        "Permite a las aplicaciones usar los modelos de IA de Windows.",
        "Las aplicaciones no podrán usar esos modelos.",
        &[&[r(Equipo, PRIVACIDAD_APPS, "LetAppsAccessGenerativeAI", Numero(2))],
          &[r(Equipo, PRIVACIDAD_APPS, "LetAppsAccessSystemAIModels", Numero(2))]]),
    ajuste("ia-paint", Ia, "IA de Paint",
        "Genera imágenes y rellena, borra o recorta con IA.",
        "Paint conservará solo las herramientas clásicas.",
        &[&[r(Equipo, PAINT, "DisableCocreator", Numero(1))],
          &[r(Equipo, PAINT, "DisableImageCreator", Numero(1))],
          &[r(Equipo, PAINT, "DisableGenerativeFill", Numero(1))],
          &[r(Equipo, PAINT, "DisableGenerativeErase", Numero(1))],
          &[r(Equipo, PAINT, "DisableRemoveBackground", Numero(1))]]),
    ajuste("ia-bloc", Ia, "IA del Bloc de notas",
        "Escribe, reescribe y resume textos.",
        "El Bloc de notas no ofrecerá esas opciones.",
        &[&[r(Equipo, r"SOFTWARE\Policies\WindowsNotepad", "DisableAIFeatures", Numero(1))]]),
    ajuste("ia-edge", Ia, "IA de Microsoft Edge",
        "Incluye Copilot, la redacción asistida y la búsqueda con IA en el historial.",
        "Edge no ofrecerá esas funciones. Mostrará que algunos ajustes están administrados.",
        &[&[r(Equipo, EDGE, "CopilotPageContext", Numero(0))],
          &[r(Equipo, EDGE, "ComposeInlineEnabled", Numero(0))],
          &[r(Equipo, EDGE, "EdgeHistoryAISearchEnabled", Numero(0))],
          &[r(Equipo, EDGE, "NewTabPageBingChatEnabled", Numero(0))],
          &[r(Equipo, EDGE, "BuiltInAIAPIsEnabled", Numero(0))],
          &[r(Equipo, EDGE, "GenAILocalFoundationalModelSettings", Numero(1))]]),
];

#[cfg(test)]
mod pruebas {
    use super::*;
    use std::collections::HashSet;

    #[test]
    fn los_identificadores_no_se_repiten() {
        let mut vistos = HashSet::new();
        for e in CATALOGO {
            assert!(vistos.insert(e.id), "repetido: {}", e.id);
        }
    }

    #[test]
    fn todo_elemento_esta_explicado_y_tiene_mecanismo() {
        for e in CATALOGO {
            assert!(e.que_hace.ends_with('.') && e.pierdes.ends_with('.'), "{}", e.id);
            match e.mecanismo {
                Mecanismo::Servicio(n) => assert!(!n.is_empty()),
                Mecanismo::Tareas(t) => assert!(!t.is_empty() && t.iter().all(|t| t.starts_with('\\'))),
                Mecanismo::Ajustes { grupos, .. } => {
                    assert!(!grupos.is_empty() && grupos.iter().all(|g| !g.is_empty()), "{}", e.id);
                }
            }
        }
    }

    #[test]
    fn no_incluye_servicios_esenciales() {
        const ESENCIALES: &[&str] = &[
            "RpcSs", "DcomLaunch", "RpcEptMapper", "SamSs", "LSM", "ProfSvc", "Power", "PlugPlay", "EventLog",
            "Schedule", "Winmgmt", "CryptSvc", "Dhcp", "Dnscache", "nsi", "BFE", "mpssvc", "WinDefend", "wscsvc",
            "wuauserv", "UsoSvc", "AppXSvc", "StateRepository", "UserManager", "BrokerInfrastructure",
        ];
        for e in CATALOGO {
            if let Mecanismo::Servicio(n) = e.mecanismo {
                assert!(!ESENCIALES.iter().any(|x| x.eq_ignore_ascii_case(n)), "esencial: {n}");
            }
        }
    }
}
