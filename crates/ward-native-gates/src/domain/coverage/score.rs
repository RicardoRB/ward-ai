//! The CRAP score of a function: complexity² × (1 − coverage)³ + complexity.

/// Scores are shown in tenths: this many tenths make one unit.
const TENTHS_PER_UNIT: f64 = 10.0;
/// Half a tenth, added before rounding down so that a tie rounds up.
const HALF: f64 = 0.5;
/// Guards the tie of a score such as 0.25 against the error of the binary floating point value.
const TIE_GUARD: f64 = 1e-9;

#[derive(Debug, Clone, Copy, PartialEq)]
pub struct CrapScore {
    pub complexity: u32,
    pub coverage: Option<f64>,
    pub score: f64,
}

impl CrapScore {
    /// A function without coverage data scores its complexity, as a fully covered one does.
    pub fn of(complexity: u32, coverage: Option<f64>) -> CrapScore {
        let uncovered = 1.0 - coverage.unwrap_or(1.0);
        let weight = f64::from(complexity);
        CrapScore { complexity, coverage, score: weight * weight * uncovered * uncovered * uncovered + weight }
    }

    /// One decimal, half up, without a trailing zero.
    pub fn display(&self) -> String {
        let tenths = (self.score * TENTHS_PER_UNIT + HALF + TIE_GUARD).floor();
        let text = format!("{:.1}", tenths / TENTHS_PER_UNIT);
        text.strip_suffix(".0").map_or(text.clone(), str::to_owned)
    }

    pub fn coverage_display(&self) -> String {
        self.coverage.map_or_else(|| "no coverage data".to_owned(), |share| format!("{}%", (share * 100.0).round()))
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn a_covered_function_scores_its_complexity_and_an_uncovered_one_much_more() {
        assert_eq!(CrapScore::of(5, Some(1.0)).display(), "5");
        assert_eq!(CrapScore::of(5, None).display(), "5");
        assert_eq!(CrapScore::of(5, Some(0.0)).display(), "30");
        assert_eq!(CrapScore::of(4, Some(0.5)).display(), "6");
        assert_eq!(CrapScore::of(3, Some(0.75)).display(), "3.1");
        assert_eq!(CrapScore::of(20, Some(0.55)).display(), "56.5", "a tie that the binary value holds just below rounds up");
    }

    #[test]
    fn coverage_shows_as_a_whole_percent_or_as_missing() {
        assert_eq!(CrapScore::of(1, Some(0.666)).coverage_display(), "67%");
        assert_eq!(CrapScore::of(1, None).coverage_display(), "no coverage data");
    }
}
