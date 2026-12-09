use super::{GroupAction, GroupId, GroupIntent, Tab, TabGroupModel, TabGroupPolicy, TabId};

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum DropTarget {
    Tab(TabId),
    Group(GroupId),
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum DropEdge {
    Before,
    After,
}

/// A same-window hit supplied by native hit testing. A member hit is in
/// the secondary row. For gaps, use the closest primary or member edge.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum DragHit {
    PrimaryCenter(DropTarget),
    PrimaryEdge(DropTarget, DropEdge),
    MemberEdge(TabId, DropEdge),
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct DragSample {
    pub source: TabId,
    pub hit: DragHit,
    pub at_ms: u64,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum DragFeedback {
    Stock,
    Reorder,
    Pending,
    Armed,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum GroupDrop {
    Stock,
    KeepGroup,
    Apply(GroupIntent),
}

/// One capture per strip and gesture. Cancel on modifier, pointer capture
/// loss, leaving the strip, a cross-window drag or capability revocation.
#[derive(Debug, Default)]
pub struct GroupDrag {
    candidate: Option<Candidate>,
}

#[derive(Debug)]
struct Candidate {
    action: GroupAction,
    since: u64,
    last: u64,
}

impl GroupDrag {
    pub fn cancel(&mut self) {
        self.candidate = None;
    }

    pub fn observe(
        &mut self,
        policy: &TabGroupPolicy,
        model: &TabGroupModel,
        sample: DragSample,
    ) -> DragFeedback {
        let action = policy.drop_action(model, sample);
        let (Some(drag), Some(action)) = (&policy.drag, action) else {
            self.cancel();
            return DragFeedback::Stock;
        };
        if !matches!(sample.hit, DragHit::PrimaryCenter(_)) {
            self.cancel();
            return DragFeedback::Reorder;
        }
        debug_assert!(matches!(
            action,
            GroupAction::Create { .. } | GroupAction::MoveTo { .. }
        ));

        let candidate = self.candidate.get_or_insert(Candidate {
            action,
            since: sample.at_ms,
            last: sample.at_ms,
        });
        if candidate.action != action || sample.at_ms < candidate.last {
            *candidate = Candidate {
                action,
                since: sample.at_ms,
                last: sample.at_ms,
            };
        }
        candidate.last = sample.at_ms;
        if sample.at_ms - candidate.since >= u64::from(drag.dwell_ms) {
            DragFeedback::Armed
        } else {
            DragFeedback::Pending
        }
    }

    /// Re-evaluate against the release snapshot. A new center hit cannot
    /// group tabs. The intent expires as soon as the model revision changes.
    pub fn release(
        &mut self,
        policy: &TabGroupPolicy,
        model: &TabGroupModel,
        sample: DragSample,
    ) -> GroupDrop {
        let feedback = self.observe(policy, model, sample);
        self.cancel();
        match (feedback, policy.drop_action(model, sample)) {
            (DragFeedback::Armed | DragFeedback::Reorder, Some(action)) => {
                GroupDrop::Apply(model.intent(action))
            }
            (DragFeedback::Pending, Some(GroupAction::MoveTo { .. }))
                if model
                    .tab(sample.source)
                    .is_some_and(|tab| tab.group.is_some()) =>
            {
                GroupDrop::KeepGroup
            }
            _ => GroupDrop::Stock,
        }
    }
}

impl TabGroupPolicy {
    fn drop_action(&self, model: &TabGroupModel, sample: DragSample) -> Option<GroupAction> {
        let drag = self.drag.as_ref()?;
        if self.validate().is_err() || !model.interactive() {
            return None;
        }
        let source = model.tab(sample.source).filter(|tab| tab.movable())?;
        if source.id != model.active {
            return None;
        }
        if let Some(group) = source.group {
            if model.group(group)?.collapsed || !model.members(group).all(Tab::movable) {
                return None;
            }
        }
        let dissolve_previous = drag.dissolve_unnamed_singleton
            && source
                .group
                .and_then(|id| model.group(id))
                .is_some_and(|group| {
                    !group.named && !group.saved && model.members(group.id).count() == 2
                });
        match sample.hit {
            DragHit::PrimaryCenter(DropTarget::Tab(id)) if source.group.is_none() => {
                let target = eligible_target(model, source, id)?;
                (self.max_members() >= 2 && target.group.is_none()).then_some(GroupAction::Create {
                    source: source.id,
                    target: id,
                })
            }
            DragHit::PrimaryCenter(DropTarget::Group(id)) if Some(id) != source.group => {
                model.group(id)?;
                (model.members(id).count() < self.max_members()
                    && model.members(id).all(Tab::movable))
                .then_some(GroupAction::MoveTo {
                    source: source.id,
                    group: id,
                    dissolve_previous,
                })
            }
            DragHit::MemberEdge(id, edge) if drag.reorder_members => {
                let target = eligible_target(model, source, id)?;
                let group = source.group?;
                (Some(group) == target.group && !model.group(group)?.collapsed).then_some(
                    GroupAction::Reorder {
                        source: source.id,
                        target: id,
                        edge,
                    },
                )
            }
            DragHit::PrimaryEdge(anchor, edge) if drag.unstack_to_primary => {
                let group = source.group?;
                match anchor {
                    DropTarget::Tab(id) if eligible_target(model, source, id)?.group.is_none() => {}
                    DropTarget::Group(id)
                        if group != id
                            && model.group(id).is_some()
                            && model.members(id).all(Tab::movable) => {}
                    _ => return None,
                }
                Some(GroupAction::Remove {
                    source: source.id,
                    anchor,
                    edge,
                    dissolve_previous,
                })
            }
            _ => None,
        }
    }
}

fn eligible_target(model: &TabGroupModel, source: Tab, target: TabId) -> Option<Tab> {
    model
        .tab(target)
        .filter(|tab| tab.id != source.id && tab.movable())
}
