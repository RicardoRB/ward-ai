//! Direct cases of the inconsistent-synchronization check: counts, thresholds and the classes it
//! cannot read.

use ward_analysis_api::domain::ir::{AnalysisLanguage, SourceUnit};
use ward_analysis_api::domain::port::LanguageFrontend;
use ward_analysis_engine::domain::check::RuleCheck;
use ward_frontend::infrastructure::java::JavaFrontend;
use ward_lang_jvm::domain::checks::concurrency::lazy_init_and_wait::unsynchronized_static_formatter;
use ward_lang_jvm::domain::checks::concurrency::inconsistent_sync::inconsistent_sync;
use ward_lang_jvm::domain::checks::finder_checks::FindCheck;

/// `field:percent` of each report for the source `text`.
fn reports(text: &str) -> Vec<String> {
    let unit = SourceUnit::new("A.java", AnalysisLanguage::Java, text).expect("unit");
    let tree = JavaFrontend.parse(&unit).tree;
    FindCheck::new("{value}:{max}".to_owned(), inconsistent_sync())
        .matches(&tree, &unit)
        .into_iter()
        .map(|hit| hit.message)
        .collect()
}

const BASE: &str = "class A {\n  private int n;\n\
    synchronized void set(int x) { n = x; }\n\
    synchronized void add() { n++; }\n\
    synchronized int get2() { return n + 1; }\n";

fn with(extra: &str) -> Vec<String> {
    reports(&format!("{BASE}{extra}\n}}\n"))
}

#[test]
fn a_mostly_locked_field_with_an_unlocked_write_is_reported_with_the_percentage() {
    // locked: write, read+write, read = 4 accesses; unlocked: 1 write => 4 * 100 / 5 = 80
    assert_eq!(with("void bad() { n = 5; }"), vec!["n:80"]);
}

#[test]
fn a_field_that_is_only_locked_or_only_read_unlocked_in_a_getter_is_not_reported() {
    assert!(with("").is_empty());
    assert!(with("int get() { return n; }").is_empty());
}

#[test]
fn many_unlocked_accesses_drop_the_share_below_half() {
    let unlocked = "void a() { n = 1; } void b() { n = 2; } void c() { n = 3; } void d() { n = 4; }\
        void e() { n = 5; } void f() { n = 6; }";
    assert!(with(unlocked).is_empty());
}

#[test]
fn an_unlocked_null_check_is_counted_in_the_percentage() {
    // locked: 2; unlocked: 1 write and 1 null check, which counts again in the divisor
    let text = "class A {\n  private Object o;\n\
        synchronized void set(Object x) { o = x; }\n\
        synchronized Object read() { return o; }\n\
        void bad() { o = null; }\n\
        boolean none() { return o == null; }\n}\n";
    assert_eq!(reports(text), vec!["o:40"]);
}

#[test]
fn a_lock_on_this_inside_a_method_counts_as_locked() {
    let text = "class A {\n  private int n;\n\
        void a() { synchronized (this) { n = 1; } }\n\
        void b() { synchronized (this) { n++; } }\n\
        int c() { return n; }\n\
        void d() { n = 2; }\n}\n";
    assert_eq!(reports(text), vec!["n:60"]);
}

#[test]
fn fields_that_cannot_be_inconsistent_are_left_out() {
    assert_eq!(with("void bad() { n = 5; }").len(), 1);
    for modifier in ["public", "volatile", "final", "static"] {
        let text = BASE.replace("private int n;", &format!("{modifier} int n = 0;"));
        assert!(reports(&format!("{text}void bad() {{ n = 5; }}\n}}\n")).is_empty(), "{modifier}");
    }
    let guarded = BASE.replace("private int n;", "@GuardedBy(\"this\") private int n;");
    assert!(reports(&format!("{guarded}void bad() {{ n = 5; }}\n}}\n")).is_empty());
}

#[test]
fn classes_the_check_cannot_read_are_left_out() {
    let bad = "void bad() { n = 5; }";
    let marked = format!("@NotThreadSafe {BASE}{bad}\n}}\n");
    assert!(reports(&marked).is_empty());
    assert!(reports(&format!("{BASE}{bad}\n}}\n").replace("class A", "class A extends HttpServlet")).is_empty());
    assert!(with("void set(int a) { n = a; } void bad() { n = 5; } void set(String b) { }").is_empty());
    assert!(with("void bad() { n = 5; synchronized (make()) { } }").is_empty());
    assert!(with("void bad() { try { } finally { n = 5; } }").is_empty());
}

#[test]
fn private_static_formatters_are_each_judged_by_their_own_uses() {
    let source = "class Sample {
    private static final DateFormat LOCKED = new SimpleDateFormat();
    private static final DateFormat OPEN = new SimpleDateFormat();
    private static final DateFormat HANDED = new SimpleDateFormat();
    private static final DateFormat REFERRED = new SimpleDateFormat();
    String a(Date d) { synchronized (LOCKED) { return Sample.LOCKED.format(d); } }
    String b(Date d) { return OPEN.format(d); }
    void c() { synchronized (HANDED) { take(HANDED); } }
    void e(List<Date> d) { synchronized (REFERRED) { d.forEach(REFERRED::format); } }
}
";
    let unit = SourceUnit::new("Sample.java", AnalysisLanguage::Java, source).expect("unit");
    let tree = JavaFrontend.parse(&unit).tree;
    let lines: Vec<usize> = unsynchronized_static_formatter()(&tree, &unit).iter().map(|hit| hit.span.start_line()).collect();
    assert_eq!(vec![3, 4, 5], lines);
}
