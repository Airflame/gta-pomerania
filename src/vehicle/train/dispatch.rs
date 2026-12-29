//! Who may run where: each edge of the track graph a train stands on, or may run on next, belongs
//! to that train until its back has passed it. A train takes the line up to its next hold all at
//! once or not at all, and only while nobody comes the other way over the line from there to the
//! next place where trains pass each other, and no other train is to stand on the way there. So trains never
//! head for each other on a single track, but follow each other along it, and each is sure to get
//! to where it can be passed. Nor may a train go where it would then wait for a train that waits,
//! perhaps by way of others, for it: such a ring of trains would never move again.
//!
//! The line goes to whoever asks first, but a train that has waited long only for others to go by
//! has its turn before more of them do.

use crate::world::railway::Step;
use serde::{Deserialize, Serialize};
use std::collections::HashMap;

/// The line a train asks for.
#[derive(Clone, Default, PartialEq, Debug, Serialize, Deserialize)]
pub struct Claim {
    /// up to its next hold: this becomes the train's own
    pub taken: Vec<Step>,
    /// from there to the next place where trains pass: nobody may come the other way over it
    pub beyond: Vec<Step>,
    /// where it stands there (nothing if it leaves the map instead)
    pub place: Vec<Step>,
}

impl Claim {
    /// Is a train that stands on `resting`, for all one knows for good, in the way?
    fn is_blocked_by(&self, resting: &[Step]) -> bool {
        let on_the_way = |step: &Step| self.taken.iter().chain(&self.beyond).chain(&self.place).any(|needed| needed.edge == step.edge);
        resting.iter().any(on_the_way)
    }

    /// Do two trains asking for these need the same track?
    fn conflicts_with(&self, other: &Claim) -> bool {
        self.is_blocked_by(&other.taken) || self.is_blocked_by(&other.beyond) || self.is_blocked_by(&other.place)
    }
}

/// Where a train can be passed next, and what it asks for from there.
#[derive(Clone, Default, PartialEq, Debug, Serialize, Deserialize)]
pub struct Plan {
    /// what it stands on there, headed the way it leaves (nothing if it leaves the map instead)
    pub resting: Vec<Step>,
    pub next: Claim,
}

/// What a train asked for in vain.
#[derive(Clone, PartialEq, Debug, Serialize, Deserialize)]
struct Request {
    claim: Claim,
    plan: Plan,
    /// how long it has been standing waiting for it, s
    waited: f32,
}

/// A train that has waited this much longer than another goes first, s.
const PATIENCE: f32 = 90.0;

#[derive(Clone, Default, PartialEq, Debug, Serialize, Deserialize)]
pub struct Dispatch {
    /// by reserved edge: the train it belongs to, and whether that runs over it from its start
    owners: HashMap<u32, (usize, bool)>,
    /// by train
    plans: Vec<Plan>,
    /// by the train that waits for them
    requests: HashMap<usize, Request>,
}

impl Dispatch {
    /// Gives `train` the line of `claim` if no other train is in the way and it does not get
    /// stuck at the end of it, where it follows `plan`. Returns whether it did. The train has stood
    /// waiting for this for `waited` seconds; where it could be passed (`yields`), it lets those go
    /// first who have waited much longer.
    pub fn try_reserve(&mut self, train: usize, claim: Claim, plan: Plan, waited: f32, yields: bool) -> bool {
        let owned = |step: &Step| self.owners.get(&step.edge).filter(|(owner, _)| *owner != train);
        let in_the_way = claim.taken.iter().any(|step| owned(step).is_some()) || claim.beyond.iter().any(|step| owned(step).is_some_and(|(_, forward)| *forward != step.forward));
        if in_the_way || self.waits_for_good(train, &claim, &plan) || (yields && self.is_overtaking(train, &claim, waited)) {
            self.requests.insert(train, Request { claim, plan, waited });
            return false;
        }
        self.reserve(train, &claim.taken, plan);
        true
    }

    /// Is `train` held up by more than trains on the move, which will clear the line by themselves?
    fn waits_for_good(&self, train: usize, claim: &Claim, plan: &Plan) -> bool {
        self.plans.iter().enumerate().any(|(other, its_plan)| other != train && claim.is_blocked_by(&its_plan.resting)) || self.gets_stuck(train, plan)
    }

    /// Would `train`, going now, keep one waiting that has waited much longer and could go once the
    /// line is clear?
    fn is_overtaking(&self, train: usize, claim: &Claim, waited: f32) -> bool {
        self.requests
            .iter()
            .any(|(other, request)| *other != train && request.waited > waited + PATIENCE && claim.conflicts_with(&request.claim) && !self.waits_for_good(*other, &request.claim, &request.plan))
    }

    /// Gives `train` all of `steps`, whoever had them.
    pub fn reserve(&mut self, train: usize, steps: &[Step], plan: Plan) {
        for step in steps {
            self.owners.insert(step.edge, (train, step.forward));
        }
        if self.plans.len() <= train {
            self.plans.resize(train + 1, Plan::default());
        }
        self.plans[train] = plan;
        self.requests.remove(&train);
    }

    /// Would `train`, following `plan`, end up waiting for a train that waits for it?
    fn gets_stuck(&self, train: usize, plan: &Plan) -> bool {
        let mut reached = vec![false; self.plans.len()];
        let mut waiting = vec![&plan.next];
        while let Some(next) = waiting.pop() {
            for (other, its_plan) in self.plans.iter().enumerate() {
                if other != train && !reached[other] && next.is_blocked_by(&its_plan.resting) {
                    if its_plan.next.is_blocked_by(&plan.resting) {
                        return true;
                    }
                    reached[other] = true;
                    waiting.push(&its_plan.next);
                }
            }
        }
        false
    }

    /// Frees `edge` if it belongs to `train`.
    pub fn release(&mut self, train: usize, edge: u32) {
        if self.owners.get(&edge).is_some_and(|(owner, _)| *owner == train) {
            self.owners.remove(&edge);
        }
    }

    pub fn release_all(&mut self, train: usize) {
        self.owners.retain(|_, (owner, _)| *owner != train);
        self.requests.remove(&train);
        if let Some(plan) = self.plans.get_mut(train) {
            *plan = Plan::default();
        }
    }

    #[cfg(test)]
    pub fn owner(&self, edge: u32) -> Option<usize> {
        self.owners.get(&edge).map(|(owner, _)| *owner)
    }
}
