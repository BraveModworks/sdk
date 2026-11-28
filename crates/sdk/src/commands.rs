//! Declarative host commands. No executable handlers, arbitrary labels, or native access.
use super::{invalid, SdkError, ValidatedMod};
use serde::{Deserialize, Serialize};
use std::{
    collections::BTreeSet,
    sync::atomic::{AtomicU64, Ordering},
};

pub const MAX_COMMANDS: usize = 8;
static NEXT_SESSION: AtomicU64 = AtomicU64::new(0);

#[derive(Debug, Clone, Copy, PartialEq, Eq, PartialOrd, Ord, Deserialize, Serialize)]
#[serde(rename_all = "camelCase")]
pub enum CommandAction {
    ZoomIn,
    ZoomOut,
    ResetZoom,
    ToggleBookmarkBar,
    OpenFind,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq, PartialOrd, Ord, Deserialize, Serialize)]
#[serde(rename_all = "camelCase")]
pub enum Placement {
    Toolbar,
    ChromeContextMenu,
    Sidebar,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq, PartialOrd, Ord, Deserialize, Serialize)]
#[serde(deny_unknown_fields)]
pub struct CommandButton {
    pub action: CommandAction,
    pub placement: Placement,
}

#[derive(Debug, Clone, PartialEq, Eq, Deserialize, Serialize)]
#[serde(rename_all = "camelCase", deny_unknown_fields)]
pub struct CommandPolicy {
    pub schema_version: u32,
    pub buttons: Vec<CommandButton>,
}

impl CommandPolicy {
    pub(crate) fn validate(self) -> Result<Self, SdkError> {
        if self.schema_version != 1 || self.buttons.is_empty() || self.buttons.len() > MAX_COMMANDS
        {
            return Err(invalid("invalid command schema or button count"));
        }
        // The separate sidebar manifest cannot be impersonated by a command
        // package. Only a validated sidebar may supply sidebar placements.
        if self
            .buttons
            .iter()
            .any(|button| button.placement == Placement::Sidebar)
        {
            return Err(invalid("sidebar placement requires a sidebar package"));
        }
        let unique: BTreeSet<_> = self.buttons.iter().copied().collect();
        if unique.len() != self.buttons.len() {
            return Err(invalid("duplicate command and placement"));
        }
        Ok(self)
    }
}

/// Opaque process-local lifetime identity. Not guest-controlled or serialized.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct SessionToken(u64);

/// Trusted synthetic UI input. Real adapters must attest the window, active
/// target generation, visible button, enabled command and originating gesture.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct Activation {
    pub session: SessionToken,
    pub window: u64,
    pub target_generation: u64,
    pub event_id: u64,
    pub button: CommandButton,
    pub private: bool,
    pub user_gesture: bool,
    pub native_enabled: bool,
}

/// A host-only session bound to one package, public window and current target.
/// Returned actions are typed intents, not native command IDs or execution.
#[derive(Debug)]
pub struct CommandSession {
    buttons: Vec<CommandButton>,
    token: SessionToken,
    window: u64,
    target_generation: u64,
    last_event: u64,
    revoked: bool,
}

impl CommandSession {
    /// A manifest is not consent. Callers must independently grant the exact
    /// validated package and bind it to a trusted non-private window.
    pub fn new(
        package: &ValidatedMod,
        window: u64,
        target_generation: u64,
        private: bool,
        granted: bool,
    ) -> Result<Self, SdkError> {
        let policy = package
            .commands()
            .ok_or_else(|| invalid("not a command package"))?;
        Self::from_buttons(
            policy.buttons.clone(),
            window,
            target_generation,
            private,
            granted,
        )
    }

    // Only validated, fixed-entry policy constructors may use this helper.
    // A static text-only sidebar is allowed to have no command buttons.
    pub(super) fn from_buttons(
        buttons: Vec<CommandButton>,
        window: u64,
        target_generation: u64,
        private: bool,
        granted: bool,
    ) -> Result<Self, SdkError> {
        if !granted
            || private
            || window == 0
            || target_generation == 0
            || buttons.len() > MAX_COMMANDS
        {
            return Err(invalid("command grant or scope missing"));
        }
        let previous = NEXT_SESSION
            .try_update(Ordering::Relaxed, Ordering::Relaxed, |v| v.checked_add(1))
            .map_err(|_| invalid("command session identity exhausted"))?;
        Ok(Self {
            buttons,
            token: SessionToken(previous + 1),
            window,
            target_generation,
            last_event: 0,
            revoked: false,
        })
    }

    pub(super) fn is_active(&self) -> bool {
        !self.revoked
    }

    pub fn token(&self) -> SessionToken {
        self.token
    }

    /// Host updates the active target on navigation, tab selection or UI
    /// reconstruction. Stale callbacks for the old target are then refused.
    pub fn advance_target(&mut self, generation: u64) -> Result<(), SdkError> {
        if self.revoked || generation <= self.target_generation {
            return Err(invalid("stale or revoked command target"));
        }
        self.target_generation = generation;
        Ok(())
    }

    /// One intent per fresh trusted activation; no work queue or callback.
    pub fn activate(&mut self, event: Activation) -> Result<CommandAction, SdkError> {
        if self.revoked
            || event.session != self.token
            || event.window != self.window
            || event.target_generation != self.target_generation
            || event.event_id <= self.last_event
        {
            return Err(invalid("stale or out-of-scope command activation"));
        }
        // Consume even a refused current-scope activation; a replay cannot
        // turn a denied event into an accepted action.
        self.last_event = event.event_id;
        if event.private
            || !event.user_gesture
            || !event.native_enabled
            || !self.buttons.contains(&event.button)
        {
            return Err(invalid("command activation refused"));
        }
        Ok(event.button.action)
    }

    /// Closing the window, disabling the mod or revoking consent is terminal.
    pub fn revoke(&mut self) {
        self.revoked = true;
    }
}
