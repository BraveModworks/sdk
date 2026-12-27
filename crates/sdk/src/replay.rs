//! Strict, deterministic synthetic lifecycle and settings fixtures.
use super::{
    actions::{BrowserAction, InputContext},
    auto_hide::{AutoHideObservation, AutoHidePolicy},
    gestures::{GestureInput, GesturePolicy},
    sidebar::{SidebarOpen, SidebarPolicy},
    split_view::{SplitArea, SplitViewPolicy, Tile},
    tab_actions::{TabActionPolicy, TabDecision, TabInput},
};
use super::{
    invalid, parse, CommandPolicy, FileChooserPolicy, Layout, MockHost, SdkError, SettingValue,
    ThemePolicy, ToolbarPolicy, ValidatedMod,
};
use serde::Deserialize;

#[derive(Deserialize)]
#[serde(rename_all = "camelCase", deny_unknown_fields)]
struct Fixture {
    schema_version: u32,
    steps: Vec<Step>,
}

#[derive(Deserialize)]
#[serde(tag = "op", rename_all = "camelCase", deny_unknown_fields)]
enum Step {
    Enable {},
    Disable {},
    Set {
        key: String,
        value: SettingValue,
    },
    SetForm {
        key: String,
        value: serde_json::Value,
    },
    ResetForm {
        key: String,
    },
    AssertSetting {
        key: String,
        value: SettingValue,
    },
    AssertLayout {
        layout: Layout,
    },
    AssertFileChooser {
        enabled: bool,
    },
    AssertChooserPolicy {
        policy: FileChooserPolicy,
    },
    AssertToolbar {
        policy: ToolbarPolicy,
    },
    AssertToolbarStock {},
    AssertTheme {
        policy: ThemePolicy,
    },
    AssertThemeStock {
        private: bool,
        #[serde(rename = "accessibilityOverride")]
        accessibility_override: bool,
    },
    AssertCommands {
        policy: CommandPolicy,
    },
    AssertCommandsStock {},
    OpenSidebar {},
    CloseSidebar {},
    AssertSidebar {
        policy: SidebarPolicy,
    },
    AssertSidebarStock {
        private: bool,
    },
    AssertGestures {
        policy: GesturePolicy,
    },
    AssertGesturesStock {
        private: bool,
    },
    AssertGestureAction {
        input: GestureInput,
        #[serde(deserialize_with = "nullable")]
        action: Option<BrowserAction>,
    },
    AssertTabActions {
        policy: TabActionPolicy,
    },
    AssertTabActionsStock {
        private: bool,
    },
    AssertTabDecision {
        input: TabInput,
        #[serde(deserialize_with = "nullable")]
        decision: Option<TabDecision>,
    },
    AssertAutoHide {
        policy: AutoHidePolicy,
    },
    AssertAutoHideStock {
        private: bool,
    },
    ObserveAutoHide {
        observation: AutoHideObservation,
        visible: bool,
    },
    AssertSplitView {
        policy: SplitViewPolicy,
    },
    AssertSplitViewStock {
        private: bool,
    },
    AssertSplitTiles {
        area: SplitArea,
        tabs: u8,
        #[serde(deserialize_with = "nullable")]
        tiles: Option<Vec<Tile>>,
    },
    AssertSplitSwap {
        tabs: u8,
        from: u8,
        to: u8,
        #[serde(deserialize_with = "nullable")]
        order: Option<Vec<u8>>,
    },
}

/// The field must be present; `null` asserts that stock behavior is kept.
fn nullable<'de, D: serde::Deserializer<'de>, T: Deserialize<'de>>(
    deserializer: D,
) -> Result<Option<T>, D::Error> {
    Option::deserialize(deserializer)
}

/// Fixtures replay an ordinary click in a public window that the page ignores.
const PUBLIC_INPUT: InputContext = InputContext {
    private: false,
    user_gesture: true,
    used_by_page: false,
};

fn expect(condition: bool, message: &'static str) -> Result<(), SdkError> {
    if condition {
        Ok(())
    } else {
        Err(invalid(message))
    }
}

/// Behavior checks need an active policy, so a disabled mod can't pass them.
fn active<P>(policy: Option<P>) -> Result<P, SdkError> {
    policy.ok_or_else(|| invalid("MOD_DISABLED: no matching active policy"))
}

impl Step {
    fn apply(self, host: &mut MockHost, package: &ValidatedMod) -> Result<(), SdkError> {
        match self {
            Self::Enable {} => host.enable(package.clone()),
            Self::Disable {} => host.disable(package.id()),
            Self::Set { key, value } => host.set_setting(package.id(), &key, value),
            Self::SetForm { key, value } => {
                host.edit_form_setting(package.id(), &key, Some(&value))
            }
            Self::ResetForm { key } => host.edit_form_setting(package.id(), &key, None),
            Self::AssertSetting { key, value } => expect(
                host.setting(package.id(), &key)? == value,
                "setting assertion failed",
            ),
            Self::AssertLayout { layout } => {
                expect(host.layout() == layout, "layout assertion failed")
            }
            Self::AssertFileChooser { enabled } => expect(
                (package.file_chooser().is_some() || package.file_chooser_presets().is_some())
                    && host.file_chooser().is_some() == enabled,
                "file chooser assertion failed",
            ),
            Self::AssertChooserPolicy { policy } => expect(
                host.file_chooser() == Some(policy.validate()?),
                "chooser policy assertion failed",
            ),
            Self::AssertToolbar { policy } => expect(
                host.toolbar() == Some(policy.validate()?),
                "toolbar policy assertion failed",
            ),
            Self::AssertToolbarStock {} => {
                expect(host.toolbar().is_none(), "stock toolbar assertion failed")
            }
            Self::AssertTheme { policy } => expect(
                host.theme(false, false) == Some(policy.validate()?),
                "theme policy assertion failed",
            ),
            Self::AssertThemeStock {
                private,
                accessibility_override,
            } => expect(
                host.theme(private, accessibility_override).is_none(),
                "stock theme assertion failed",
            ),
            Self::AssertCommands { policy } => expect(
                host.commands() == Some(&policy.validate()?),
                "command policy assertion failed",
            ),
            Self::AssertCommandsStock {} => {
                expect(host.commands().is_none(), "stock commands assertion failed")
            }
            Self::OpenSidebar {} => host.open_sidebar(SidebarOpen {
                window: 1,
                target_generation: 1,
                private: false,
                granted: true,
                user_gesture: true,
                slot_available: true,
            }),
            Self::CloseSidebar {} => host.close_sidebar(),
            Self::AssertSidebar { policy } => expect(
                host.visible_sidebar(false) == Some(&policy.validate()?),
                "sidebar policy assertion failed",
            ),
            Self::AssertSidebarStock { private } => expect(
                host.visible_sidebar(private).is_none(),
                "stock sidebar assertion failed",
            ),
            Self::AssertGestures { policy } => expect(
                host.gestures(false) == Some(&policy.validate()?),
                "gesture policy assertion failed",
            ),
            Self::AssertGesturesStock { private } => expect(
                host.gestures(private).is_none(),
                "stock gestures assertion failed",
            ),
            Self::AssertGestureAction { input, action } => expect(
                active(host.gestures(false))?.resolve(PUBLIC_INPUT, &input) == action,
                "gesture action assertion failed",
            ),
            Self::AssertTabActions { policy } => expect(
                host.tab_actions(false) == Some(&policy.validate()?),
                "tab action policy assertion failed",
            ),
            Self::AssertTabActionsStock { private } => expect(
                host.tab_actions(private).is_none(),
                "stock tab actions assertion failed",
            ),
            Self::AssertTabDecision { input, decision } => expect(
                active(host.tab_actions(false))?.decide(PUBLIC_INPUT, input) == decision,
                "tab decision assertion failed",
            ),
            Self::AssertAutoHide { policy } => expect(
                host.auto_hide(false) == Some(&policy.validate()?),
                "auto-hide policy assertion failed",
            ),
            Self::AssertAutoHideStock { private } => expect(
                host.auto_hide(private).is_none(),
                "stock auto-hide assertion failed",
            ),
            Self::ObserveAutoHide {
                observation,
                visible,
            } => expect(
                host.observe_auto_hide(&observation)? == visible,
                "auto-hide visibility assertion failed",
            ),
            Self::AssertSplitView { policy } => expect(
                host.split_view(false) == Some(&policy.validate()?),
                "split view policy assertion failed",
            ),
            Self::AssertSplitViewStock { private } => expect(
                host.split_view(private).is_none(),
                "stock split view assertion failed",
            ),
            Self::AssertSplitTiles { area, tabs, tiles } => expect(
                active(host.split_view(false))?.plan(area, tabs) == tiles,
                "split tile assertion failed",
            ),
            Self::AssertSplitSwap {
                tabs,
                from,
                to,
                order,
            } => expect(
                active(host.split_view(false))?.swap(tabs, from, to) == order,
                "split swap assertion failed",
            ),
        }
    }
}

/// Replay a bounded fixture from fresh stock state; require a return to stock.
pub fn replay_fixture(package: &ValidatedMod, bytes: &[u8]) -> Result<usize, SdkError> {
    let fixture: Fixture = parse(bytes, "mock fixture")?;
    if fixture.schema_version != 1 || fixture.steps.is_empty() || fixture.steps.len() > 128 {
        return Err(invalid("unsupported mock fixture schema or step count"));
    }
    let mut host = MockHost::default();
    let mut lifecycle_completed = false;
    let count = fixture.steps.len();
    for (idx, step) in fixture.steps.into_iter().enumerate() {
        let disabled = matches!(&step, Step::Disable {});
        step.apply(&mut host, package)
            .map_err(|e| invalid(format!("fixture step {}: {e}", idx + 1)))?;
        lifecycle_completed |= disabled;
    }
    if !lifecycle_completed || !host.is_stock() {
        return Err(invalid(
            "fixture must exercise enable/disable and finish in stock state",
        ));
    }
    Ok(count)
}
