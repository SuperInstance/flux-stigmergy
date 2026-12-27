/// Types of stigmergic traces agents can leave in the shared environment.
#[derive(Debug, Clone, PartialEq, Eq)]
///
/// The crate attaches no behaviour to the variant; it is a label for
/// [`crate::SharedEnvironment::by_type`] and [`crate::environment::Stats`].
pub enum TraceType {
    /// General information.
    Info,
    /// A hazard or alert.
    Warning,
    /// A claim on a resource or task.
    Claim,
    /// A step on a path (see [`Waypoint`]).
    Waypoint,
    /// A boundary marker.
    Boundary,
}

/// A single trace deposited by an agent.
#[derive(Debug, Clone)]
pub struct Trace {
    /// Depositing agent.
    pub author_id: u16,
    /// Lookup key; matched exactly by `read`, by prefix by `read_all`.
    pub key: String,
    /// Payload, opaque to the crate.
    pub value: String,
    /// Deposit time in caller-chosen seconds; decay starts here.
    pub timestamp: u64,
    /// Strength in `0..=1000` (constructors, `modify` and `decay` cap at
    /// 1000; a direct field write is capped at the next `decay`).
    pub strength: u32,
    /// Times returned by `read`/`read_all` (saturating).
    pub reads: u32,
    /// Label.
    pub trace_type: TraceType,
    pub(crate) decay: DecayState,
}

/// What `SharedEnvironment::decay` last computed for a trace.
#[derive(Debug, Clone)]
pub(crate) struct DecayState {
    /// Time the trace was last decayed to.
    pub(crate) at: u64,
    /// Strength with its fraction kept, so small steps do not add up to loss.
    pub(crate) exact: f64,
    /// Reads already turned into a boost.
    pub(crate) reads: u32,
}

impl Trace {
    /// A trace with `reads = 0` and `strength = strength.min(1000)`.
    pub fn new(
        author_id: u16,
        key: impl Into<String>,
        value: impl Into<String>,
        timestamp: u64,
        strength: u32,
        trace_type: TraceType,
    ) -> Self {
        let strength = strength.min(1000);
        Self {
            author_id,
            key: key.into(),
            value: value.into(),
            timestamp,
            strength,
            reads: 0,
            trace_type,
            decay: DecayState {
                at: timestamp,
                exact: f64::from(strength),
                reads: 0,
            },
        }
    }
}

/// A list of positions in a slice of traces.
///
/// Positions are not stable ids: after `erase`, `gc` or `decay` removes a
/// trace, the positions of later traces change.
#[derive(Debug, Clone)]
pub struct Waypoint {
    /// Positions into a trace slice, in visiting order.
    pub path: Vec<usize>,
    /// Agent that built the path.
    pub builder_id: u16,
}

impl Waypoint {
    /// An empty path.
    pub fn new(builder_id: u16) -> Self {
        Self {
            path: Vec::new(),
            builder_id,
        }
    }

    /// Build a waypoint from a list of trace indices.
    pub fn from_trace_ids(builder_id: u16, indices: Vec<usize>) -> Self {
        Self {
            path: indices,
            builder_id,
        }
    }

    /// The traces at each position of `path`, in order; out-of-range
    /// positions are skipped silently (so the result may be shorter than
    /// `path`). Pass [`crate::SharedEnvironment::traces`] to follow
    /// positions returned by `deposit`.
    pub fn follow<'a>(&self, traces: &'a [Trace]) -> Vec<&'a Trace> {
        self.path.iter().filter_map(|&i| traces.get(i)).collect()
    }
}
