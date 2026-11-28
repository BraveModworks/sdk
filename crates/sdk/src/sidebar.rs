//! Host-owned sidebar content and short-lived, explicitly opened panel sessions.
use super::{
    commands::{Activation, CommandAction, CommandButton, CommandSession, Placement, SessionToken},
    invalid, SdkError, ValidatedMod,
};
use serde::{Deserialize, Serialize};
use std::collections::BTreeSet;

const MAX_BLOCKS: usize = 12;
const MAX_TEXT_BYTES: usize = 1024;

#[derive(Debug, Clone, Copy, PartialEq, Eq, Deserialize, Serialize)]
#[serde(rename_all = "camelCase")]
pub enum Side {
    Left,
    Right,
}

#[derive(Debug, Clone, PartialEq, Eq, Deserialize, Serialize)]
#[serde(tag = "type", rename_all = "camelCase", deny_unknown_fields)]
pub enum Block {
    Heading { text: String },
    Text { text: String },
    Action { action: CommandAction },
}

#[derive(Debug, Clone, PartialEq, Eq, Deserialize, Serialize)]
#[serde(rename_all = "camelCase", deny_unknown_fields)]
pub struct SidebarPolicy {
    pub schema_version: u32,
    pub side: Side,
    pub width_px: u16,
    pub blocks: Vec<Block>,
}

// The host must render these as isolated literal text, never HTML, Markdown,
// links or credential prompts. Reject control, bidi-format and invisible
// separator characters at the author boundary as an additional precaution.
fn valid_text(value: &str, limit: usize) -> bool {
    !value.is_empty()
        && value.len() <= limit
        && value.trim() == value
        && !value.chars().any(|ch| {
            ch.is_control()
                || (ch.is_whitespace() && ch != ' ')
                || matches!(
                    ch,
                    '<' | '>' | '\u{00ad}' | '\u{061c}' | '\u{180e}'
                        | '\u{200b}'..='\u{200f}' | '\u{202a}'..='\u{202e}'
                        | '\u{2060}'..='\u{206f}' | '\u{feff}'
                )
        })
}

impl SidebarPolicy {
    pub(crate) fn validate(self) -> Result<Self, SdkError> {
        if self.schema_version != 1
            || !(220..=480).contains(&self.width_px)
            || self.blocks.is_empty()
            || self.blocks.len() > MAX_BLOCKS
        {
            return Err(invalid("invalid sidebar schema, width or block count"));
        }
        let mut text_bytes = 0;
        let mut actions = BTreeSet::new();
        for block in &self.blocks {
            match block {
                Block::Heading { text } if valid_text(text, 80) => text_bytes += text.len(),
                Block::Text { text } if valid_text(text, 256) => text_bytes += text.len(),
                Block::Action { action } if actions.insert(*action) => {}
                _ => return Err(invalid("invalid sidebar text or duplicate action")),
            }
        }
        if text_bytes > MAX_TEXT_BYTES {
            return Err(invalid("sidebar text budget exceeded"));
        }
        Ok(self)
    }

    fn buttons(&self) -> Vec<CommandButton> {
        self.blocks
            .iter()
            .filter_map(|block| match block {
                Block::Action { action } => Some(CommandButton {
                    action: *action,
                    placement: Placement::Sidebar,
                }),
                _ => None,
            })
            .collect()
    }
}

/// Only a trusted host supplies this scope. The package cannot open a panel.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct SidebarOpen {
    pub window: u64,
    pub target_generation: u64,
    pub private: bool,
    pub granted: bool,
    pub user_gesture: bool,
    pub slot_available: bool,
}

/// An open lifetime, not a browser handle or permission to execute native code.
/// Drop or close on disable, revocation, window close or loss of the host slot.
#[derive(Debug)]
pub struct SidebarSession {
    policy: SidebarPolicy,
    commands: CommandSession,
}

impl SidebarSession {
    pub fn open(package: &ValidatedMod, request: SidebarOpen) -> Result<Self, SdkError> {
        let policy = package
            .sidebar()
            .ok_or_else(|| invalid("not a fixed sidebar package"))?;
        Self::open_policy(policy, request)
    }

    // Only the synthetic host may pass a selected validated preset here.
    pub(crate) fn open_policy(
        policy: &SidebarPolicy,
        request: SidebarOpen,
    ) -> Result<Self, SdkError> {
        if !request.user_gesture || !request.slot_available {
            return Err(invalid(
                "sidebar requires a user gesture and free host slot",
            ));
        }
        let commands = CommandSession::from_buttons(
            policy.buttons(),
            request.window,
            request.target_generation,
            request.private,
            request.granted,
        )?;
        Ok(Self {
            policy: policy.clone(),
            commands,
        })
    }

    pub fn token(&self) -> SessionToken {
        self.commands.token()
    }

    pub fn visible_policy(&self, private: bool) -> Option<&SidebarPolicy> {
        if private || !self.commands.is_active() {
            None
        } else {
            Some(&self.policy)
        }
    }

    pub fn advance_target(&mut self, generation: u64) -> Result<(), SdkError> {
        self.commands.advance_target(generation)
    }

    /// A fresh, declared, enabled button gesture produces a typed intent only.
    pub fn activate(&mut self, event: Activation) -> Result<CommandAction, SdkError> {
        self.commands.activate(event)
    }

    /// Terminal; reopening requires a new lifetime and a new trusted gesture.
    pub fn close(&mut self) {
        self.commands.revoke();
    }
}
