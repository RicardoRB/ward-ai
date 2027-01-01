//! `identifier-underscore` and `span-instead-of-readonly-span` on small sources: what the class around a
//! member and the other uses of a method name decide.
use super::common;
use super::project::with_project_types;
use super::size_checks::reported;
use ward_analysis_api::domain::ir::{AnalysisLanguage, SourceUnit};
use ward_lang_csharp::domain::types::ProjectSettings;

/// The names that `identifier-underscore` reports on `source`.
fn underscored(source: &str) -> Vec<String> {
    reported("ward:csharp/identifier-underscore", source)
        .into_iter()
        .filter_map(|found| found.split('\'').nth(1).map(str::to_owned))
        .collect()
}

#[test]
fn an_underscore_is_reported_only_where_the_member_and_every_type_around_it_are_visible() {
    let source = "
public class Shown {
  public void a_b() { }
  public void c_d() { }
  private void e_f() { }
  public class Deeper {
    [Obsolete]
    public void g_h() { }
  }
  private class Held {
    public void i_j() { }
    public void k_l() { }
  }
}
internal class Kept {
  public void m_n() { }
  public void o_p() { }
}
public interface IShown {
  void q_r();
  [Obsolete] void s_t();
  private void u_v() { }
}
";
    let mut found = underscored(source);
    found.sort();
    assert_eq!(found, ["a_b", "c_d", "g_h", "q_r", "s_t"]);
}

/// The lines on which `span-instead-of-readonly-span` reports `source`, in a project for .NET 8.
fn read_only_lines(source: &str) -> Vec<usize> {
    let id = "ward:csharp/span-instead-of-readonly-span";
    let rule = common::rules().into_iter().find(|rule| rule.id() == id).expect("the rule");
    let units = [SourceUnit::new("a.cs", AnalysisLanguage::CSharp, source).expect("unit")];
    let engine = common::engine();
    let settings = ProjectSettings { target_frameworks: vec!["net8.0".to_owned()], ..ProjectSettings::default() };
    let supports = with_project_types(&engine.1, &units, vec![settings]);
    let result = engine.0.run(&units, &supports, std::slice::from_ref(&rule));
    assert!(result.execution_errors().is_empty() && result.not_run().is_empty(), "{id} did not run");
    result.findings().iter().map(|finding| finding.line().unwrap_or(0)).collect()
}

#[test]
fn a_method_used_as_a_delegate_is_silent_and_one_that_is_only_called_is_reported() {
    let source = "using System;
public class Parser {
  private static int Handed(Span<int> data) => data.Length;
  private static int Called(Span<int> data) => data.Length;
  private static int Chained(Span<int> data) => data.Length;
  private static int Own(Span<int> data) => data.Length;
  public void Run(Span<int> values) {
    Called(values);
    this.Chained(values).ToString();
    Keep(Handed);
    Own(Own);
  }
  private static void Keep(Func<Span<int>, int> reader) { }
}
";
    assert_eq!(read_only_lines(source), [4, 5]);
}
