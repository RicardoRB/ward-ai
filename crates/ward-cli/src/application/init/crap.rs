//! The `crap` gate init offers: it runs no command, and it reads the coverage data of a gate that
//! must come before it.

use crate::domain::init::GateOption;

pub const CRAP: &str = "crap";

/// Why init does not offer the gate for a toolchain that cannot write its report.
pub const MANUAL_STEP: &str = "The crap gate is not available for this project: init cannot write its coverage report. Add a [checks.crap] table with uses = \"crap\" and a report path to ward.toml by hand.";

/// Where a toolchain places the gate: after `needs`, which writes the coverage data, and after
/// `also_after`, with `settings` on the gate.
pub struct Setup {
    pub needs: &'static str,
    pub also_after: &'static [&'static str],
    pub settings: Vec<(String, String)>,
}

/// The opt-in gate choice; it runs no command, so it is always available.
pub fn option() -> GateOption {
    GateOption::native(CRAP, "Reads the coverage report that init configures; it runs no command.")
}

/// `gates` with `crap` moved after the last of `needs` and `also_after`; a selection without
/// `crap` is returned as it is.
pub fn place(gates: Vec<GateOption>, setup: &Setup) -> Result<Vec<GateOption>, String> {
    let Some(at) = gates.iter().position(|gate| gate.id == CRAP) else { return Ok(gates) };
    let mut rest = gates;
    let crap = rest.remove(at);
    let index = |id: &str| rest.iter().position(|gate| gate.id == id);
    let Some(needed) = index(setup.needs) else {
        return Err(format!("The crap gate needs the '{}' gate, which produces its coverage data. Select both gates.", setup.needs));
    };
    let after = setup.also_after.iter().filter_map(|id| index(id)).fold(needed, usize::max) + 1;
    rest.insert(after, GateOption { settings: setup.settings.clone(), ..crap });
    Ok(rest)
}

#[cfg(test)]
mod tests {
    use super::*;

    fn ids(gates: &[GateOption]) -> Vec<&str> {
        gates.iter().map(|gate| gate.id.as_str()).collect()
    }

    #[test]
    fn crap_goes_after_the_gate_that_writes_its_data() {
        let setup = Setup { needs: "pytest", also_after: &["coverage"], settings: vec![("report".to_owned(), "r".to_owned())] };
        let gates = ["crap", "pytest", "coverage", "mypy"].map(|id| GateOption::native(id, "")).to_vec();
        let placed = place(gates, &setup).expect("placed");
        assert_eq!((ids(&placed), placed[2].settings.len()), (vec!["pytest", "coverage", "crap", "mypy"], 1));
        let missing = place(vec![GateOption::native(CRAP, "")], &setup).err();
        assert_eq!(missing.as_deref(), Some("The crap gate needs the 'pytest' gate, which produces its coverage data. Select both gates."));
    }
}
