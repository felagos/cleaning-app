//! Catalog of items that can be disabled: how the status of each one is read. Their
//! names and explanations are in the translations, under `catalog.<id>`.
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

const fn service(id: &'static str, category: Category, risk: Risk) -> CatalogItem {
    CatalogItem { id, category, risk, mechanism: Mechanism::Service(id) }
}

const fn tasks(id: &'static str, risk: Risk, paths: &'static [&'static str]) -> CatalogItem {
    CatalogItem { id, category: Telemetry, risk, mechanism: Mechanism::Tasks(paths) }
}

const fn setting(id: &'static str, category: Category, groups: &'static [&'static [Rule]]) -> CatalogItem {
    CatalogItem { id, category, risk: Low, mechanism: Mechanism::Settings { groups, absent_means_disabled: false } }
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
    service("StiSvc", Services, Low),
    service("TrkWks", Services, Low),
    service("MapsBroker", Services, Low),
    service("RetailDemo", Services, Low),
    service("WalletService", Services, Low),
    service("SEMgrSvc", Services, Low),
    service("WpcMonSvc", Services, Low),
    service("SmsRouter", Services, Low),
    service("WwanSvc", Services, Low),
    service("autotimesvc", Services, Low),
    service("RemoteRegistry", Services, Low),
    service("SNMPTrap", Services, Low),
    service("PeerDistSvc", Services, Low),
    service("workfolderssvc", Services, Low),
    service("wisvc", Services, Low),
    service("AssignedAccessManagerSvc", Services, Low),
    service("PushToInstall", Services, Low),
    service("PhoneSvc", Services, Medium),
    service("Spooler", Services, Medium),
    service("lfsvc", Services, Medium),
    service("WbioSrvc", Services, Medium),
    service("SCardSvr", Services, Medium),
    service("icssvc", Services, Medium),
    service("TermService", Services, Medium),
    service("WinRM", Services, Medium),
    service("CscService", Services, Medium),
    service("XblAuthManager", Services, Medium),
    service("XblGameSave", Services, Medium),
    service("XboxNetApiSvc", Services, Medium),

    // ---- Telemetry -------------------------------------------------------------------------
    service("DiagTrack", Telemetry, Low),
    service("wuqisvc", Telemetry, Low),
    service("WerSvc", Telemetry, Low),
    service("whesvc", Telemetry, Medium),
    service("InventorySvc", Telemetry, Medium),
    service("dmwappushservice", Telemetry, Medium),
    tasks("tareas-ceip", Low,
        &[r"\Microsoft\Windows\Customer Experience Improvement Program\Consolidator",
          r"\Microsoft\Windows\Customer Experience Improvement Program\UsbCeip"]),
    tasks("tareas-comentarios", Low,
        &[r"\Microsoft\Windows\Feedback\Siuf\DmClient",
          r"\Microsoft\Windows\Feedback\Siuf\DmClientOnScenarioDownload"]),
    tasks("tareas-errores", Low,
        &[r"\Microsoft\Windows\Windows Error Reporting\QueueReporting"]),
    tasks("tareas-energia", Low,
        &[r"\Microsoft\Windows\Sustainability\SustainabilityTelemetry"]),
    tasks("tareas-censo", Medium,
        &[r"\Microsoft\Windows\Device Information\Device",
          r"\Microsoft\Windows\Device Information\Device User"]),
    tasks("tareas-compatibilidad", Medium,
        &[r"\Microsoft\Windows\Application Experience\Microsoft Compatibility Appraiser",
          r"\Microsoft\Windows\Application Experience\Microsoft Compatibility Appraiser Exp",
          r"\Microsoft\Windows\Application Experience\MareBackup"]),
    tasks("tareas-uso", Medium,
        &[r"\Microsoft\Windows\Flighting\FeatureConfig\UsageDataReporting",
          r"\Microsoft\Windows\Flighting\FeatureConfig\UsageDataFlushing",
          r"\Microsoft\Windows\Flighting\FeatureConfig\UsageDataReceiver"]),
    setting("nivel-diagnostico", Telemetry,
        &[&[r(Machine, r"SOFTWARE\Policies\Microsoft\Windows\DataCollection", "AllowTelemetry", Number(0)),
            r(Machine, r"SOFTWARE\Policies\Microsoft\Windows\DataCollection", "AllowTelemetry", Number(1)),
            r(Machine, r"SOFTWARE\Microsoft\Windows\CurrentVersion\Policies\DataCollection", "AllowTelemetry", Number(0)),
            r(Machine, r"SOFTWARE\Microsoft\Windows\CurrentVersion\Policies\DataCollection", "AllowTelemetry", Number(1))]]),
    setting("id-publicidad", Telemetry,
        &[&[r(User, r"SOFTWARE\Microsoft\Windows\CurrentVersion\AdvertisingInfo", "Enabled", Number(0)),
            r(Machine, r"SOFTWARE\Policies\Microsoft\Windows\AdvertisingInfo", "DisabledByGroupPolicy", Number(1))]]),
    setting("experiencias-personalizadas", Telemetry,
        &[&[r(User, r"SOFTWARE\Microsoft\Windows\CurrentVersion\Privacy", "TailoredExperiencesWithDiagnosticDataEnabled", Number(0))]]),
    setting("datos-escritura", Telemetry,
        &[&[r(User, r"SOFTWARE\Microsoft\Input\TIPC", "Enabled", Number(0))]]),
    setting("diccionario-personal", Telemetry,
        &[&[r(User, TYPING, "RestrictImplicitInkCollection", Number(1))],
          &[r(User, TYPING, "RestrictImplicitTextCollection", Number(1))]]),
    CatalogItem {
        id: "voz-en-linea",
        category: Telemetry,
        risk: Low,
        mechanism: Mechanism::Settings {
            groups: &[&[r(User, r"SOFTWARE\Microsoft\Speech_OneCore\Settings\OnlineSpeechPrivacy", "HasAccepted", Number(0))]],
            absent_means_disabled: true,
        },
    },
    setting("apps-abiertas", Telemetry,
        &[&[r(User, r"SOFTWARE\Microsoft\Windows\CurrentVersion\Explorer\Advanced", "Start_TrackProgs", Number(0))]]),
    setting("comentarios", Telemetry,
        &[&[r(User, r"SOFTWARE\Microsoft\Siuf\Rules", "NumberOfSIUFInPeriod", Number(0)),
            r(Machine, r"SOFTWARE\Policies\Microsoft\Windows\DataCollection", "DoNotShowFeedbackNotifications", Number(1))]]),
    setting("historial-actividad", Telemetry,
        &[&[r(Machine, r"SOFTWARE\Policies\Microsoft\Windows\System", "PublishUserActivities", Number(0))]]),
    setting("busqueda-web", Telemetry,
        &[&[r(User, r"SOFTWARE\Policies\Microsoft\Windows\Explorer", "DisableSearchBoxSuggestions", Number(1))]]),
    setting("diagnostico-apps", Telemetry,
        &[&[r(Machine, r"SOFTWARE\Microsoft\Windows\CurrentVersion\CapabilityAccessManager\ConsentStore\appDiagnostics", "Value", Text("Deny")),
            r(User, r"SOFTWARE\Microsoft\Windows\CurrentVersion\CapabilityAccessManager\ConsentStore\appDiagnostics", "Value", Text("Deny"))]]),

    // ---- AI features -----------------------------------------------------------------------
    service("WSAIFabricSvc", Ai, Low),
    setting("copilot", Ai,
        &[&[r(User, COPILOT, "TurnOffWindowsCopilot", Number(1)), r(Machine, COPILOT, "TurnOffWindowsCopilot", Number(1))]]),
    setting("recall", Ai,
        &[&[r(Machine, WINDOWS_AI, "AllowRecallEnablement", Number(0)),
            r(Machine, WINDOWS_AI, "DisableAIDataAnalysis", Number(1)),
            r(User, WINDOWS_AI, "DisableAIDataAnalysis", Number(1))]]),
    setting("click-to-do", Ai,
        &[&[r(Machine, WINDOWS_AI, "DisableClickToDo", Number(1)), r(User, WINDOWS_AI, "DisableClickToDo", Number(1))]]),
    setting("agente-configuracion", Ai,
        &[&[r(Machine, WINDOWS_AI, "DisableSettingsAgent", Number(1)), r(User, WINDOWS_AI, "DisableSettingsAgent", Number(1))]]),
    setting("agentes", Ai,
        &[&[r(Machine, WINDOWS_AI, "DisableAgentConnectors", Number(1)), r(User, WINDOWS_AI, "DisableAgentConnectors", Number(1))],
          &[r(Machine, WINDOWS_AI, "DisableAgentWorkspaces", Number(1)), r(User, WINDOWS_AI, "DisableAgentWorkspaces", Number(1))],
          &[r(Machine, WINDOWS_AI, "DisableRemoteAgentConnectors", Number(1)), r(User, WINDOWS_AI, "DisableRemoteAgentConnectors", Number(1))]]),
    setting("ia-apps", Ai,
        &[&[r(Machine, APP_PRIVACY, "LetAppsAccessGenerativeAI", Number(2))],
          &[r(Machine, APP_PRIVACY, "LetAppsAccessSystemAIModels", Number(2))]]),
    setting("ia-paint", Ai,
        &[&[r(Machine, PAINT, "DisableCocreator", Number(1))],
          &[r(Machine, PAINT, "DisableImageCreator", Number(1))],
          &[r(Machine, PAINT, "DisableGenerativeFill", Number(1))],
          &[r(Machine, PAINT, "DisableGenerativeErase", Number(1))],
          &[r(Machine, PAINT, "DisableRemoveBackground", Number(1))]]),
    setting("ia-bloc", Ai,
        &[&[r(Machine, r"SOFTWARE\Policies\WindowsNotepad", "DisableAIFeatures", Number(1))]]),
    setting("ia-edge", Ai,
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
