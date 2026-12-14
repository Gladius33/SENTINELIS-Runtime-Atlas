//! Typed append-only audit primitives.
//!
//! The module gives `Event`, `Result`, `Evidence`, and `ObservedGraph` native,
//! strongly typed representations. Construction validates identifiers and evidence
//! digests up front; [`crate::audit::AuditLedger`] then enforces append-only ordering per mission.

use std::collections::BTreeSet;

const MAX_ID_LEN: usize = 256;
const MAX_KIND_LEN: usize = 128;
const MAX_TEXT_LEN: usize = 16_384;
const SHA256_HEX_LEN: usize = 64;

/// Validation failure for native audit material.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum AuditError {
    /// A stable identifier is empty or exceeds its bound.
    Identifier,
    /// A semantic kind/name is empty or exceeds its bound.
    Kind,
    /// Human-readable content exceeds its bound.
    Text,
    /// Evidence digest is not exactly one lowercase SHA-256 hexadecimal digest.
    Digest,
    /// A graph contains duplicate node identifiers.
    DuplicateNode,
    /// A graph edge references a node absent from the same observation.
    UnknownNode,
    /// A ledger entry reuses an existing sequence number or goes backwards.
    Sequence,
    /// A ledger entry predates the latest accepted entry.
    Timestamp,
    /// A ledger entry belongs to a different mission than the ledger.
    Mission,
}

fn valid_bounded(value: &str, max_len: usize) -> bool {
    let value = value.trim();
    !value.is_empty() && value.len() <= max_len
}

fn validate_id(value: &str) -> std::result::Result<(), AuditError> {
    if valid_bounded(value, MAX_ID_LEN) {
        Ok(())
    } else {
        Err(AuditError::Identifier)
    }
}

fn validate_kind(value: &str) -> std::result::Result<(), AuditError> {
    if valid_bounded(value, MAX_KIND_LEN) {
        Ok(())
    } else {
        Err(AuditError::Kind)
    }
}

fn validate_text(value: &str) -> std::result::Result<(), AuditError> {
    if value.len() <= MAX_TEXT_LEN {
        Ok(())
    } else {
        Err(AuditError::Text)
    }
}

fn valid_sha256(value: &str) -> bool {
    value.len() == SHA256_HEX_LEN
        && value
            .bytes()
            .all(|byte| byte.is_ascii_digit() || (b'a'..=b'f').contains(&byte))
}

/// Immutable event observed during a mission.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct Event {
    name: String,
    detail: String,
}

impl Event {
    /// Build one validated event.
    ///
    /// # Errors
    /// Returns [`AuditError`] when the name or detail violates native bounds.
    pub fn new(name: &str, detail: &str) -> std::result::Result<Self, AuditError> {
        validate_kind(name)?;
        validate_text(detail)?;
        Ok(Self {
            name: name.trim().to_owned(),
            detail: detail.to_owned(),
        })
    }

    /// Stable semantic event name.
    #[must_use]
    pub fn name(&self) -> &str {
        &self.name
    }

    /// Human-readable event detail.
    #[must_use]
    pub fn detail(&self) -> &str {
        &self.detail
    }
}

/// Native result state.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum ResultStatus {
    /// Operation completed successfully.
    Success,
    /// Operation completed with a failure.
    Failed,
    /// Operation reached a bounded timeout.
    Timeout,
    /// Operation was cancelled by policy or operator action.
    Cancelled,
}

/// Immutable result produced by an action or mission step.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct Result {
    action: String,
    status: ResultStatus,
    summary: String,
}

impl Result {
    /// Build one validated result.
    ///
    /// # Errors
    /// Returns [`AuditError`] when action or summary violates native bounds.
    pub fn new(
        action: &str,
        status: ResultStatus,
        summary: &str,
    ) -> std::result::Result<Self, AuditError> {
        validate_kind(action)?;
        validate_text(summary)?;
        Ok(Self {
            action: action.trim().to_owned(),
            status,
            summary: summary.to_owned(),
        })
    }

    /// Stable action identifier.
    #[must_use]
    pub fn action(&self) -> &str {
        &self.action
    }

    /// Terminal result status.
    #[must_use]
    pub const fn status(&self) -> ResultStatus {
        self.status
    }

    /// Human-readable summary.
    #[must_use]
    pub fn summary(&self) -> &str {
        &self.summary
    }
}

/// Immutable evidence reference; secret payloads are never stored here.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct Evidence {
    kind: String,
    locator: String,
    sha256: String,
}

impl Evidence {
    /// Build a validated evidence reference.
    ///
    /// `locator` is an opaque local/object-store reference, never secret content.
    ///
    /// # Errors
    /// Returns [`AuditError`] for invalid bounds or a non-canonical digest.
    pub fn new(kind: &str, locator: &str, sha256: &str) -> std::result::Result<Self, AuditError> {
        validate_kind(kind)?;
        validate_id(locator)?;
        if !valid_sha256(sha256) {
            return Err(AuditError::Digest);
        }
        Ok(Self {
            kind: kind.trim().to_owned(),
            locator: locator.trim().to_owned(),
            sha256: sha256.to_owned(),
        })
    }

    /// Semantic evidence kind.
    #[must_use]
    pub fn kind(&self) -> &str {
        &self.kind
    }

    /// Opaque evidence locator.
    #[must_use]
    pub fn locator(&self) -> &str {
        &self.locator
    }

    /// Canonical lowercase SHA-256 digest.
    #[must_use]
    pub fn sha256(&self) -> &str {
        &self.sha256
    }
}

/// One observed subject/object node.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct ObservedNode {
    id: String,
    kind: String,
}

impl ObservedNode {
    /// Build a validated observed node.
    ///
    /// # Errors
    /// Returns [`AuditError`] for invalid identifiers or kinds.
    pub fn new(id: &str, kind: &str) -> std::result::Result<Self, AuditError> {
        validate_id(id)?;
        validate_kind(kind)?;
        Ok(Self {
            id: id.trim().to_owned(),
            kind: kind.trim().to_owned(),
        })
    }

    /// Stable node identifier inside one mission.
    #[must_use]
    pub fn id(&self) -> &str {
        &self.id
    }

    /// Semantic node kind.
    #[must_use]
    pub fn kind(&self) -> &str {
        &self.kind
    }
}

/// One directed observed relation.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct ObservedEdge {
    from: String,
    to: String,
    relation: String,
}

impl ObservedEdge {
    /// Build a validated edge. Endpoint existence is checked by [`ObservedGraph::new`].
    ///
    /// # Errors
    /// Returns [`AuditError`] for invalid identifiers or relation kind.
    pub fn new(from: &str, to: &str, relation: &str) -> std::result::Result<Self, AuditError> {
        validate_id(from)?;
        validate_id(to)?;
        validate_kind(relation)?;
        Ok(Self {
            from: from.trim().to_owned(),
            to: to.trim().to_owned(),
            relation: relation.trim().to_owned(),
        })
    }

    /// Source node identifier.
    #[must_use]
    pub fn from(&self) -> &str {
        &self.from
    }

    /// Destination node identifier.
    #[must_use]
    pub fn to(&self) -> &str {
        &self.to
    }

    /// Semantic relation kind.
    #[must_use]
    pub fn relation(&self) -> &str {
        &self.relation
    }
}

/// Validated graph observation attached to an audit entry.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct ObservedGraph {
    nodes: Vec<ObservedNode>,
    edges: Vec<ObservedEdge>,
}

impl ObservedGraph {
    /// Validate and construct an observed graph.
    ///
    /// # Errors
    /// Returns [`AuditError::DuplicateNode`] for duplicate node identifiers or
    /// [`AuditError::UnknownNode`] when an edge endpoint is missing.
    pub fn new(
        nodes: Vec<ObservedNode>,
        edges: Vec<ObservedEdge>,
    ) -> std::result::Result<Self, AuditError> {
        let mut known = BTreeSet::new();
        for node in &nodes {
            if !known.insert(node.id.as_str()) {
                return Err(AuditError::DuplicateNode);
            }
        }
        for edge in &edges {
            if !known.contains(edge.from.as_str()) || !known.contains(edge.to.as_str()) {
                return Err(AuditError::UnknownNode);
            }
        }
        Ok(Self { nodes, edges })
    }

    /// Nodes in deterministic observation order.
    #[must_use]
    pub fn nodes(&self) -> &[ObservedNode] {
        &self.nodes
    }

    /// Directed relations in deterministic observation order.
    #[must_use]
    pub fn edges(&self) -> &[ObservedEdge] {
        &self.edges
    }
}

/// Native audit payload variants.
#[derive(Debug, Clone, PartialEq, Eq)]
pub enum AuditPayload {
    /// Mission event.
    Event(Event),
    /// Action/step result.
    Result(Result),
    /// Evidence reference.
    Evidence(Evidence),
    /// Graph observation.
    ObservedGraph(ObservedGraph),
}

/// One immutable, ordered audit entry.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct AuditEntry {
    mission_id: String,
    sequence: u64,
    occurred_at: u64,
    payload: AuditPayload,
}

impl AuditEntry {
    /// Build one audit entry before append-only ledger validation.
    ///
    /// # Errors
    /// Returns [`AuditError`] for an invalid mission identifier or zero sequence.
    pub fn new(
        mission_id: &str,
        sequence: u64,
        occurred_at: u64,
        payload: AuditPayload,
    ) -> std::result::Result<Self, AuditError> {
        validate_id(mission_id)?;
        if sequence == 0 {
            return Err(AuditError::Sequence);
        }
        Ok(Self {
            mission_id: mission_id.trim().to_owned(),
            sequence,
            occurred_at,
            payload,
        })
    }

    /// Mission identifier owning this entry.
    #[must_use]
    pub fn mission_id(&self) -> &str {
        &self.mission_id
    }

    /// Strictly increasing per-mission sequence.
    #[must_use]
    pub const fn sequence(&self) -> u64 {
        self.sequence
    }

    /// UTC Unix occurrence timestamp.
    #[must_use]
    pub const fn occurred_at(&self) -> u64 {
        self.occurred_at
    }

    /// Typed immutable payload.
    #[must_use]
    pub const fn payload(&self) -> &AuditPayload {
        &self.payload
    }
}

/// Append-only mission audit ledger.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct AuditLedger {
    mission_id: String,
    entries: Vec<AuditEntry>,
}

impl AuditLedger {
    /// Create an empty mission ledger.
    ///
    /// # Errors
    /// Returns [`AuditError`] for an invalid mission identifier.
    pub fn new(mission_id: &str) -> std::result::Result<Self, AuditError> {
        validate_id(mission_id)?;
        Ok(Self {
            mission_id: mission_id.trim().to_owned(),
            entries: Vec::new(),
        })
    }

    /// Append one entry if mission, sequence, and timestamp remain monotonic.
    ///
    /// # Errors
    /// Returns [`AuditError`] and leaves the ledger unchanged on any invariant violation.
    pub fn append(&mut self, entry: AuditEntry) -> std::result::Result<(), AuditError> {
        if entry.mission_id != self.mission_id {
            return Err(AuditError::Mission);
        }
        if let Some(last) = self.entries.last() {
            if entry.sequence <= last.sequence {
                return Err(AuditError::Sequence);
            }
            if entry.occurred_at < last.occurred_at {
                return Err(AuditError::Timestamp);
            }
        }
        self.entries.push(entry);
        Ok(())
    }

    /// Immutable accepted entries in append order.
    #[must_use]
    pub fn entries(&self) -> &[AuditEntry] {
        &self.entries
    }
}

#[cfg(test)]
mod tests {
    use super::{
        AuditEntry, AuditError, AuditLedger, AuditPayload, Event, Evidence, ObservedEdge,
        ObservedGraph, ObservedNode, Result as MissionResult, ResultStatus,
    };

    const DIGEST: &str = "0123456789abcdef0123456789abcdef0123456789abcdef0123456789abcdef";

    #[test]
    fn typed_primitives_preserve_semantics_without_secret_payloads() {
        let event = Event::new("ssh.connected", "host key verified").expect("event");
        assert_eq!(event.name(), "ssh.connected");

        let result = MissionResult::new("inventory.os", ResultStatus::Success, "Debian detected")
            .expect("result");
        assert_eq!(result.status(), ResultStatus::Success);

        let evidence =
            Evidence::new("command.stdout", "evidence://mission/42/1", DIGEST).expect("evidence");
        assert_eq!(evidence.sha256(), DIGEST);
        assert_eq!(
            Evidence::new("command.stdout", "evidence://mission/42/1", "NOT-A-DIGEST"),
            Err(AuditError::Digest)
        );
    }

    #[test]
    fn observed_graph_rejects_duplicates_and_dangling_edges() {
        let host = ObservedNode::new("host:1", "host").expect("host");
        let service = ObservedNode::new("service:22", "service").expect("service");
        let edge = ObservedEdge::new("host:1", "service:22", "exposes").expect("edge");
        let graph = ObservedGraph::new(vec![host.clone(), service], vec![edge]).expect("graph");
        assert_eq!(graph.nodes().len(), 2);
        assert_eq!(graph.edges().len(), 1);

        assert_eq!(
            ObservedGraph::new(vec![host.clone(), host], vec![]),
            Err(AuditError::DuplicateNode)
        );
        let dangling = ObservedEdge::new("host:1", "missing", "exposes").expect("edge");
        assert_eq!(
            ObservedGraph::new(
                vec![ObservedNode::new("host:1", "host").expect("host")],
                vec![dangling]
            ),
            Err(AuditError::UnknownNode)
        );
    }

    #[test]
    fn ledger_is_fail_closed_for_mission_sequence_and_time_regressions() {
        let mut ledger = AuditLedger::new("mission-42").expect("ledger");
        let first = AuditEntry::new(
            "mission-42",
            1,
            1_800_000_000,
            AuditPayload::Event(Event::new("mission.started", "").expect("event")),
        )
        .expect("entry");
        ledger.append(first).expect("append");

        let old_sequence = AuditEntry::new(
            "mission-42",
            1,
            1_800_000_001,
            AuditPayload::Event(Event::new("mission.progress", "25%").expect("event")),
        )
        .expect("entry");
        assert_eq!(ledger.append(old_sequence), Err(AuditError::Sequence));

        let old_time = AuditEntry::new(
            "mission-42",
            2,
            1_799_999_999,
            AuditPayload::Event(Event::new("mission.progress", "50%").expect("event")),
        )
        .expect("entry");
        assert_eq!(ledger.append(old_time), Err(AuditError::Timestamp));

        let other_mission = AuditEntry::new(
            "mission-99",
            2,
            1_800_000_002,
            AuditPayload::Event(Event::new("mission.started", "").expect("event")),
        )
        .expect("entry");
        assert_eq!(ledger.append(other_mission), Err(AuditError::Mission));
        assert_eq!(ledger.entries().len(), 1);
    }
}
