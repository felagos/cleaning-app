//! Catalog of items that can be disabled: what each one does, what is lost and how its status is read.
//!
//! Only what can be disabled belongs here. Essential and third-party services are left out.
//!
//! The identifiers are stored in the history of each machine: they cannot be renamed.

use super::{CatalogItem, Category, Data, Mechanism, Risk, Rule};
use crate::change::Root;
use Category::{Ai, Services, Telemetry};
use Data::{Number, Text};
use Risk::{Low, Medium};
use Root::{Machine, User};

const fn service(
    id: &'static str,
    category: Category,
    risk: Risk,
    name: &'static str,
    what_it_does: &'static str,
    what_you_lose: &'static str,
) -> CatalogItem {
    CatalogItem { id, category, name, what_it_does, what_you_lose, risk, mechanism: Mechanism::Service(id) }
}

const fn tasks(
    id: &'static str,
    risk: Risk,
    name: &'static str,
    what_it_does: &'static str,
    what_you_lose: &'static str,
    paths: &'static [&'static str],
) -> CatalogItem {
    CatalogItem { id, category: Telemetry, name, what_it_does, what_you_lose, risk, mechanism: Mechanism::Tasks(paths) }
}

const fn setting(
    id: &'static str,
    category: Category,
    name: &'static str,
    what_it_does: &'static str,
    what_you_lose: &'static str,
    groups: &'static [&'static [Rule]],
) -> CatalogItem {
    CatalogItem {
        id,
        category,
        name,
        what_it_does,
        what_you_lose,
        risk: Low,
        mechanism: Mechanism::Settings { groups, absent_means_disabled: false },
    }
}

const fn r(root: Root, key: &'static str, value: &'static str, disabled: Data) -> Rule {
    Rule { root, key, value, disabled }
}

const WINDOWS_AI: &str = r"SOFTWARE\Policies\Microsoft\Windows\WindowsAI";
const COPILOT: &str = r"SOFTWARE\Policies\Microsoft\Windows\WindowsCopilot";
const APP_PRIVACY: &str = r"SOFTWARE\Policies\Microsoft\Windows\AppPrivacy";
const PAINT: &str = r"SOFTWARE\Microsoft\Windows\CurrentVersion\Policies\Paint";
const EDGE: &str = r"SOFTWARE\Policies\Microsoft\Edge";
const TYPING: &str = r"SOFTWARE\Microsoft\InputPersonalization";

#[rustfmt::skip]
pub static CATALOG: &[CatalogItem] = &[
    // ---- Services --------------------------------------------------------------------------
    service("StiSvc", Services, Low, "Escáneres y cámaras antiguas",
        "Permite importar imágenes desde escáneres y algunas cámaras.",
        "No podrás escanear desde Windows ni con muchas impresoras multifunción."),
    service("TrkWks", Services, Low, "Seguimiento de accesos directos",
        "Encuentra archivos enlazados cuando cambian de carpeta o de disco.",
        "Algunos accesos directos dejarán de repararse solos."),
    service("MapsBroker", Services, Low, "Mapas sin conexión",
        "Da a las aplicaciones acceso a los mapas descargados.",
        "Los mapas descargados no estarán disponibles ni se actualizarán."),
    service("RetailDemo", Services, Low, "Modo de demostración en tiendas",
        "Controla el equipo cuando está expuesto en una tienda.",
        "Nada en un equipo personal."),
    service("WalletService", Services, Low, "Cartera de Windows",
        "Guarda objetos para las aplicaciones de cartera.",
        "Las aplicaciones que usen la cartera de Windows pueden fallar."),
    service("SEMgrSvc", Services, Low, "Pagos por proximidad (NFC)",
        "Gestiona los pagos y los elementos seguros con NFC.",
        "No podrás pagar por proximidad desde este equipo."),
    service("WpcMonSvc", Services, Low, "Control parental",
        "Aplica los límites de Microsoft Family en las cuentas infantiles.",
        "El control parental dejará de aplicarse. No lo desactives si lo usas."),
    service("SmsRouter", Services, Low, "Mensajes SMS",
        "Reparte los mensajes SMS entre las aplicaciones.",
        "Las aplicaciones no recibirán SMS a través del módem del equipo."),
    service("WwanSvc", Services, Low, "Datos móviles",
        "Gestiona las conexiones con tarjeta SIM o eSIM.",
        "No podrás conectarte con datos móviles. El Wi-Fi y el cable siguen igual."),
    service("autotimesvc", Services, Low, "Hora de la red móvil",
        "Ajusta la hora con los datos de la red móvil.",
        "La hora no se ajustará por red móvil. Internet seguirá haciéndolo."),
    service("RemoteRegistry", Services, Low, "Registro remoto",
        "Permite que otros equipos modifiquen el registro de este.",
        "No se podrá administrar el registro desde otro equipo."),
    service("SNMPTrap", Services, Low, "Avisos de red SNMP",
        "Recibe avisos de equipos de red gestionados con SNMP.",
        "Las herramientas de supervisión SNMP no recibirán avisos."),
    service("PeerDistSvc", Services, Low, "BranchCache",
        "Comparte contenido descargado entre equipos de una empresa.",
        "Este equipo no compartirá contenido con BranchCache."),
    service("workfolderssvc", Services, Low, "Carpetas de trabajo",
        "Sincroniza archivos con un servidor de empresa.",
        "Las carpetas de trabajo dejarán de sincronizarse."),
    service("wisvc", Services, Low, "Programa Windows Insider",
        "Gestiona las versiones preliminares de Windows.",
        "No podrás recibir versiones Insider."),
    service("AssignedAccessManagerSvc", Services, Low, "Modo quiosco",
        "Limita el equipo a una sola aplicación.",
        "El modo quiosco no funcionará."),
    service("PushToInstall", Services, Low, "Instalación remota de aplicaciones",
        "Instala aplicaciones elegidas en la web de Microsoft Store.",
        "No podrás instalar aplicaciones en este equipo desde la web."),
    service("PhoneSvc", Services, Medium, "Enlace con el teléfono",
        "Gestiona el estado de las llamadas en el equipo.",
        "Las llamadas de Enlace Móvil pueden dejar de funcionar."),
    service("Spooler", Services, Medium, "Cola de impresión",
        "Envía los documentos a la impresora.",
        "No podrás imprimir, tampoco a PDF."),
    service("lfsvc", Services, Medium, "Ubicación",
        "Da la posición del equipo a las aplicaciones que tienen permiso.",
        "El tiempo, los mapas y Encontrar mi dispositivo no sabrán dónde estás."),
    service("WbioSrvc", Services, Medium, "Huella y reconocimiento facial",
        "Permite iniciar sesión con datos biométricos.",
        "No podrás entrar con la cara ni con la huella."),
    service("SCardSvr", Services, Medium, "Tarjetas inteligentes",
        "Lee tarjetas de identificación y certificados.",
        "No podrás usar el DNI electrónico ni otras tarjetas."),
    service("icssvc", Services, Medium, "Zona con cobertura inalámbrica móvil",
        "Comparte la conexión del equipo por Wi-Fi.",
        "No podrás usar el equipo como punto de acceso."),
    service("TermService", Services, Medium, "Escritorio remoto",
        "Permite controlar este equipo desde otro.",
        "No podrás entrar por Escritorio remoto. Otras funciones, como Hyper-V, pueden verse afectadas."),
    service("WinRM", Services, Medium, "Administración remota",
        "Permite administrar el equipo con PowerShell remoto.",
        "No se podrá administrar este equipo con PowerShell remoto."),
    service("CscService", Services, Medium, "Archivos sin conexión",
        "Guarda copias locales de carpetas de red.",
        "No podrás abrir archivos de red sin conexión."),
    service("XblAuthManager", Services, Medium, "Inicio de sesión de Xbox",
        "Inicia sesión en los servicios de Xbox.",
        "Los juegos que usan Xbox Live pueden no funcionar."),
    service("XblGameSave", Services, Medium, "Partidas guardadas de Xbox",
        "Sincroniza las partidas con la nube de Xbox.",
        "Las partidas de Xbox no se sincronizarán y podrías perder progreso."),
    service("XboxNetApiSvc", Services, Medium, "Red de Xbox",
        "Facilita las conexiones multijugador de Xbox.",
        "El modo multijugador de algunos juegos puede fallar."),

    // ---- Telemetry -------------------------------------------------------------------------
    service("DiagTrack", Telemetry, Low, "Experiencias del usuario y telemetría",
        "Recopila y envía a Microsoft los datos de diagnóstico. Es el canal principal.",
        "Microsoft no recibirá datos de diagnóstico por este servicio."),
    service("wuqisvc", Telemetry, Low, "Información de uso y calidad",
        "Resume el uso del equipo, también para mostrar ofertas personalizadas.",
        "No habrá ofertas basadas en esos datos ni algunas reparaciones automáticas."),
    service("WerSvc", Telemetry, Low, "Informes de errores",
        "Prepara y envía información cuando una aplicación falla.",
        "Los fallos no se comunicarán y será más difícil diagnosticarlos."),
    service("whesvc", Telemetry, Medium, "Estado y experiencia de Windows",
        "Supervisa el equipo para, según Microsoft, mejorar la experiencia.",
        "Microsoft no detalla qué depende de él. Puede haber efectos no previstos."),
    service("InventorySvc", Telemetry, Medium, "Inventario y compatibilidad",
        "Registra las aplicaciones y evalúa si son compatibles con nuevas versiones.",
        "Windows puede detectar peor los problemas antes de una actualización grande."),
    service("dmwappushservice", Telemetry, Medium, "Mensajes de administración (WAP)",
        "Recibe mensajes para administrar el equipo a distancia.",
        "Un equipo de empresa puede dejar de administrarse bien. Consúltalo antes."),
    tasks("tareas-ceip", Low, "Programa de mejora de la experiencia",
        "Reúne datos de uso de Windows y de los dispositivos USB.",
        "Microsoft no recibirá esos datos de uso.",
        &[r"\Microsoft\Windows\Customer Experience Improvement Program\Consolidator",
          r"\Microsoft\Windows\Customer Experience Improvement Program\UsbCeip"]),
    tasks("tareas-comentarios", Low, "Comentarios y diagnóstico",
        "Prepara encuestas y descarga instrucciones de diagnóstico.",
        "Windows te pedirá menos comentarios.",
        &[r"\Microsoft\Windows\Feedback\Siuf\DmClient",
          r"\Microsoft\Windows\Feedback\Siuf\DmClientOnScenarioDownload"]),
    tasks("tareas-errores", Low, "Envío de errores pendientes",
        "Sube los informes de errores que no se enviaron en su momento.",
        "Los informes pendientes se quedarán en el equipo.",
        &[r"\Microsoft\Windows\Windows Error Reporting\QueueReporting"]),
    tasks("tareas-energia", Low, "Telemetría de energía",
        "Recoge datos sobre el consumo del equipo.",
        "Microsoft no recibirá esos datos de consumo.",
        &[r"\Microsoft\Windows\Sustainability\SustainabilityTelemetry"]),
    tasks("tareas-censo", Medium, "Censo del equipo",
        "Registra el hardware y la configuración.",
        "Windows Update puede ofrecer peor las versiones adecuadas para tu equipo.",
        &[r"\Microsoft\Windows\Device Information\Device",
          r"\Microsoft\Windows\Device Information\Device User"]),
    tasks("tareas-compatibilidad", Medium, "Evaluación de compatibilidad",
        "Analiza programas y controladores antes de las actualizaciones.",
        "Windows puede no avisar de un programa incompatible antes de actualizar.",
        &[r"\Microsoft\Windows\Application Experience\Microsoft Compatibility Appraiser",
          r"\Microsoft\Windows\Application Experience\Microsoft Compatibility Appraiser Exp",
          r"\Microsoft\Windows\Application Experience\MareBackup"]),
    tasks("tareas-uso", Medium, "Uso de las funciones de Windows",
        "Registra qué funciones nuevas o en prueba se usan.",
        "Puede cambiar la forma en que llegan las funciones nuevas.",
        &[r"\Microsoft\Windows\Flighting\FeatureConfig\UsageDataReporting",
          r"\Microsoft\Windows\Flighting\FeatureConfig\UsageDataFlushing",
          r"\Microsoft\Windows\Flighting\FeatureConfig\UsageDataReceiver"]),
    setting("nivel-diagnostico", Telemetry, "Datos de diagnóstico opcionales",
        "Fija cuántos datos puede enviar Windows.",
        "Windows limita el envío al mínimo que permite tu edición. En Home y Pro no llega a cero.",
        &[&[r(Machine, r"SOFTWARE\Policies\Microsoft\Windows\DataCollection", "AllowTelemetry", Number(0)),
            r(Machine, r"SOFTWARE\Policies\Microsoft\Windows\DataCollection", "AllowTelemetry", Number(1)),
            r(Machine, r"SOFTWARE\Microsoft\Windows\CurrentVersion\Policies\DataCollection", "AllowTelemetry", Number(0)),
            r(Machine, r"SOFTWARE\Microsoft\Windows\CurrentVersion\Policies\DataCollection", "AllowTelemetry", Number(1))]]),
    setting("id-publicidad", Telemetry, "Identificador de publicidad",
        "Permite a las aplicaciones mostrarte anuncios según tu actividad.",
        "Verás los mismos anuncios, pero menos personalizados.",
        &[&[r(User, r"SOFTWARE\Microsoft\Windows\CurrentVersion\AdvertisingInfo", "Enabled", Number(0)),
            r(Machine, r"SOFTWARE\Policies\Microsoft\Windows\AdvertisingInfo", "DisabledByGroupPolicy", Number(1))]]),
    setting("experiencias-personalizadas", Telemetry, "Experiencias personalizadas",
        "Usa tus datos de diagnóstico para darte consejos y anuncios.",
        "Los consejos de Windows serán genéricos.",
        &[&[r(User, r"SOFTWARE\Microsoft\Windows\CurrentVersion\Privacy", "TailoredExperiencesWithDiagnosticDataEnabled", Number(0))]]),
    setting("datos-escritura", Telemetry, "Datos de escritura",
        "Envía muestras de lo que escribes para mejorar el reconocimiento.",
        "Las sugerencias de escritura no mejorarán con tus datos.",
        &[&[r(User, r"SOFTWARE\Microsoft\Input\TIPC", "Enabled", Number(0))]]),
    setting("diccionario-personal", Telemetry, "Diccionario personal",
        "Aprende de tu forma de escribir a mano y con el teclado.",
        "El teclado y la escritura a mano no se adaptarán a ti.",
        &[&[r(User, TYPING, "RestrictImplicitInkCollection", Number(1))],
          &[r(User, TYPING, "RestrictImplicitTextCollection", Number(1))]]),
    CatalogItem {
        id: "voz-en-linea",
        category: Telemetry,
        name: "Reconocimiento de voz en línea",
        what_it_does: "Envía tu voz a Microsoft para convertirla en texto.",
        what_you_lose: "El dictado y las aplicaciones que usan la voz en la nube no funcionarán.",
        risk: Low,
        mechanism: Mechanism::Settings {
            groups: &[&[r(User, r"SOFTWARE\Microsoft\Speech_OneCore\Settings\OnlineSpeechPrivacy", "HasAccepted", Number(0))]],
            absent_means_disabled: true,
        },
    },
    setting("apps-abiertas", Telemetry, "Seguimiento de aplicaciones abiertas",
        "Recuerda qué aplicaciones abres para mejorar Inicio y la búsqueda.",
        "Inicio no mostrará las aplicaciones que más usas.",
        &[&[r(User, r"SOFTWARE\Microsoft\Windows\CurrentVersion\Explorer\Advanced", "Start_TrackProgs", Number(0))]]),
    setting("comentarios", Telemetry, "Solicitudes de comentarios",
        "Te pregunta tu opinión sobre Windows.",
        "Windows dejará de pedirte opinión.",
        &[&[r(User, r"SOFTWARE\Microsoft\Siuf\Rules", "NumberOfSIUFInPeriod", Number(0)),
            r(Machine, r"SOFTWARE\Policies\Microsoft\Windows\DataCollection", "DoNotShowFeedbackNotifications", Number(1))]]),
    setting("historial-actividad", Telemetry, "Historial de actividad",
        "Guarda qué aplicaciones y archivos usas.",
        "No podrás retomar actividades recientes en las aplicaciones que lo usan.",
        &[&[r(Machine, r"SOFTWARE\Policies\Microsoft\Windows\System", "PublishUserActivities", Number(0))]]),
    setting("busqueda-web", Telemetry, "Sugerencias web en la búsqueda",
        "Envía a internet lo que buscas en el menú Inicio.",
        "La búsqueda de Inicio solo encontrará lo que hay en tu equipo.",
        &[&[r(User, r"SOFTWARE\Policies\Microsoft\Windows\Explorer", "DisableSearchBoxSuggestions", Number(1))]]),
    setting("diagnostico-apps", Telemetry, "Diagnóstico entre aplicaciones",
        "Permite a unas aplicaciones ver datos de otras que están abiertas.",
        "Algunas herramientas de supervisión mostrarán menos información.",
        &[&[r(Machine, r"SOFTWARE\Microsoft\Windows\CurrentVersion\CapabilityAccessManager\ConsentStore\appDiagnostics", "Value", Text("Deny")),
            r(User, r"SOFTWARE\Microsoft\Windows\CurrentVersion\CapabilityAccessManager\ConsentStore\appDiagnostics", "Value", Text("Deny"))]]),

    // ---- AI features -----------------------------------------------------------------------
    service("WSAIFabricSvc", Ai, Low, "Servicio de IA de Windows",
        "Ofrece modelos de IA locales a Windows y a las aplicaciones.",
        "Las funciones que usan IA local no estarán disponibles."),
    setting("copilot", Ai, "Copilot de Windows",
        "Es el asistente de IA integrado en Windows.",
        "El Copilot integrado no se abrirá. Si tienes la aplicación, se desinstala aparte.",
        &[&[r(User, COPILOT, "TurnOffWindowsCopilot", Number(1)), r(Machine, COPILOT, "TurnOffWindowsCopilot", Number(1))]]),
    setting("recall", Ai, "Recall",
        "Guarda capturas de pantalla para buscar en tu actividad. Solo en equipos Copilot+.",
        "No podrás buscar en lo que viste antes.",
        &[&[r(Machine, WINDOWS_AI, "AllowRecallEnablement", Number(0)),
            r(Machine, WINDOWS_AI, "DisableAIDataAnalysis", Number(1)),
            r(User, WINDOWS_AI, "DisableAIDataAnalysis", Number(1))]]),
    setting("click-to-do", Ai, "Click to Do",
        "Propone acciones sobre el texto y las imágenes de la pantalla.",
        "No aparecerán esas acciones.",
        &[&[r(Machine, WINDOWS_AI, "DisableClickToDo", Number(1)), r(User, WINDOWS_AI, "DisableClickToDo", Number(1))]]),
    setting("agente-configuracion", Ai, "Agente de Configuración",
        "Busca y cambia ajustes con lenguaje natural.",
        "La búsqueda de Configuración volverá a ser la normal.",
        &[&[r(Machine, WINDOWS_AI, "DisableSettingsAgent", Number(1)), r(User, WINDOWS_AI, "DisableSettingsAgent", Number(1))]]),
    setting("agentes", Ai, "Agentes de IA",
        "Permite que agentes de IA actúen y se conecten a tus aplicaciones.",
        "Los agentes no podrán trabajar en este equipo.",
        &[&[r(Machine, WINDOWS_AI, "DisableAgentConnectors", Number(1)), r(User, WINDOWS_AI, "DisableAgentConnectors", Number(1))],
          &[r(Machine, WINDOWS_AI, "DisableAgentWorkspaces", Number(1)), r(User, WINDOWS_AI, "DisableAgentWorkspaces", Number(1))],
          &[r(Machine, WINDOWS_AI, "DisableRemoteAgentConnectors", Number(1)), r(User, WINDOWS_AI, "DisableRemoteAgentConnectors", Number(1))]]),
    setting("ia-apps", Ai, "Acceso de las aplicaciones a la IA",
        "Permite a las aplicaciones usar los modelos de IA de Windows.",
        "Las aplicaciones no podrán usar esos modelos.",
        &[&[r(Machine, APP_PRIVACY, "LetAppsAccessGenerativeAI", Number(2))],
          &[r(Machine, APP_PRIVACY, "LetAppsAccessSystemAIModels", Number(2))]]),
    setting("ia-paint", Ai, "IA de Paint",
        "Genera imágenes y rellena, borra o recorta con IA.",
        "Paint conservará solo las herramientas clásicas.",
        &[&[r(Machine, PAINT, "DisableCocreator", Number(1))],
          &[r(Machine, PAINT, "DisableImageCreator", Number(1))],
          &[r(Machine, PAINT, "DisableGenerativeFill", Number(1))],
          &[r(Machine, PAINT, "DisableGenerativeErase", Number(1))],
          &[r(Machine, PAINT, "DisableRemoveBackground", Number(1))]]),
    setting("ia-bloc", Ai, "IA del Bloc de notas",
        "Escribe, reescribe y resume textos.",
        "El Bloc de notas no ofrecerá esas opciones.",
        &[&[r(Machine, r"SOFTWARE\Policies\WindowsNotepad", "DisableAIFeatures", Number(1))]]),
    setting("ia-edge", Ai, "IA de Microsoft Edge",
        "Incluye Copilot, la redacción asistida y la búsqueda con IA en el historial.",
        "Edge no ofrecerá esas funciones. Mostrará que algunos ajustes están administrados.",
        &[&[r(Machine, EDGE, "CopilotPageContext", Number(0))],
          &[r(Machine, EDGE, "ComposeInlineEnabled", Number(0))],
          &[r(Machine, EDGE, "EdgeHistoryAISearchEnabled", Number(0))],
          &[r(Machine, EDGE, "NewTabPageBingChatEnabled", Number(0))],
          &[r(Machine, EDGE, "BuiltInAIAPIsEnabled", Number(0))],
          &[r(Machine, EDGE, "GenAILocalFoundationalModelSettings", Number(1))]]),
];

#[cfg(test)]
mod tests {
    use super::*;
    use std::collections::HashSet;

    #[test]
    fn identifiers_are_unique() {
        let mut seen = HashSet::new();
        for e in CATALOG {
            assert!(seen.insert(e.id), "repeated: {}", e.id);
        }
    }

    #[test]
    fn every_item_is_explained_and_has_a_mechanism() {
        for e in CATALOG {
            assert!(e.what_it_does.ends_with('.') && e.what_you_lose.ends_with('.'), "{}", e.id);
            match e.mechanism {
                Mechanism::Service(n) => assert!(!n.is_empty()),
                Mechanism::Tasks(t) => assert!(!t.is_empty() && t.iter().all(|t| t.starts_with('\\'))),
                Mechanism::Settings { groups, .. } => {
                    assert!(!groups.is_empty() && groups.iter().all(|g| !g.is_empty()), "{}", e.id);
                }
            }
        }
    }

    #[test]
    fn does_not_include_essential_services() {
        const ESSENTIAL: &[&str] = &[
            "RpcSs",
            "DcomLaunch",
            "RpcEptMapper",
            "SamSs",
            "LSM",
            "ProfSvc",
            "Power",
            "PlugPlay",
            "EventLog",
            "Schedule",
            "Winmgmt",
            "CryptSvc",
            "Dhcp",
            "Dnscache",
            "nsi",
            "BFE",
            "mpssvc",
            "WinDefend",
            "wscsvc",
            "wuauserv",
            "UsoSvc",
            "AppXSvc",
            "StateRepository",
            "UserManager",
            "BrokerInfrastructure",
        ];
        for e in CATALOG {
            if let Mechanism::Service(n) = e.mechanism {
                assert!(!ESSENTIAL.iter().any(|x| x.eq_ignore_ascii_case(n)), "essential: {n}");
            }
        }
    }
}
