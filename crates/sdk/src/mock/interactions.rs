//! Synthetic state for gestures, tab actions, auto-hide and split view.
//! Private windows always get stock behavior.
use super::MockHost;
use crate::{
    auto_hide::{AutoHideObservation, AutoHidePolicy, AutoHideSession},
    gestures::GesturePolicy,
    invalid,
    policy_presets::PolicyPresets,
    split_view::SplitViewPolicy,
    tab_actions::TabActionPolicy,
    SdkError, ValidatedMod,
};

impl MockHost {
    fn public_policy<'a, P>(
        &'a self,
        private: bool,
        fixed: impl Fn(&'a ValidatedMod) -> Option<&'a P>,
        presets: impl Fn(&'a ValidatedMod) -> Option<&'a PolicyPresets<P>>,
    ) -> Option<&'a P> {
        let package = self.active.as_ref().filter(|_| !private)?;
        match presets(package) {
            Some(presets) => presets.resolve(&self.form_values),
            None => fixed(package),
        }
    }

    pub fn gestures(&self, private: bool) -> Option<&GesturePolicy> {
        self.public_policy(
            private,
            ValidatedMod::gestures,
            ValidatedMod::gestures_presets,
        )
    }

    pub fn tab_actions(&self, private: bool) -> Option<&TabActionPolicy> {
        self.public_policy(
            private,
            ValidatedMod::tab_actions,
            ValidatedMod::tab_actions_presets,
        )
    }

    pub fn auto_hide(&self, private: bool) -> Option<&AutoHidePolicy> {
        self.public_policy(
            private,
            ValidatedMod::auto_hide,
            ValidatedMod::auto_hide_presets,
        )
    }

    pub fn split_view(&self, private: bool) -> Option<&SplitViewPolicy> {
        self.public_policy(
            private,
            ValidatedMod::split_view,
            ValidatedMod::split_view_presets,
        )
    }

    /// Feed one observation to the synthetic public window.
    /// Returns whether the bars are visible.
    pub fn observe_auto_hide(
        &mut self,
        observation: &AutoHideObservation,
    ) -> Result<bool, SdkError> {
        self.auto_hide
            .as_mut()
            .ok_or_else(|| invalid("MOD_DISABLED: no auto-hide policy"))?
            .observe(observation)
    }

    /// A new package or changed setting starts again with visible bars.
    pub(super) fn reset_auto_hide(&mut self) {
        self.auto_hide = self.auto_hide(false).map(AutoHideSession::new);
    }
}
