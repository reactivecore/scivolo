use syntax::config::Config;

/// The settings of a unit's files that the phases read.
pub struct UnitOptions {
    /// `-Yexplicit-nulls`.
    pub explicit_nulls: bool,
    /// Not `-Xmixin-force-forwarders:false`.
    pub force_forwarders: bool,
    /// `Config::check_trees`: the lowered trees are checked (`tree_check`).
    pub check_trees: bool,
    /// Whether each file of the unit keeps capture-set annotations as types in TASTy, by index.
    pub compact_annotations: Vec<bool>,
    /// Whether each file of the unit is capture-checked, by index.
    pub capture_checked: Vec<bool>,
    /// The files another process compiles, by index, their bodies left out (ADR 0158).
    pub left_out: Vec<usize>,
}

impl Default for UnitOptions {
    fn default() -> Self {
        UnitOptions {
            explicit_nulls: false,
            force_forwarders: true,
            check_trees: false,
            compact_annotations: Vec::new(),
            capture_checked: Vec::new(),
            left_out: Vec::new(),
        }
    }
}

impl UnitOptions {
    /// Reads the settings of the files compiled under `cfgs` in order, whose command-line
    /// settings are the first one's.
    pub fn of(cfgs: &[Config]) -> Self {
        let cfg = cfgs.first().copied().unwrap_or_default();
        UnitOptions {
            explicit_nulls: cfg.explicit_nulls,
            force_forwarders: cfg.force_forwarders,
            check_trees: cfgs.iter().any(|c| c.check_trees),
            compact_annotations: cfgs.iter().map(|c| c.source_version.enables_compact_annotation()).collect(),
            capture_checked: capture_checked(cfgs),
            left_out: Vec::new(),
        }
    }
}

/// Tells for each file compiled under `cfgs` whether it is capture-checked.
pub fn capture_checked(cfgs: &[Config]) -> Vec<bool> {
    cfgs.iter().map(|c| c.features.capture_checking()).collect()
}
