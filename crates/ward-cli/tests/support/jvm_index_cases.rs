//! #1406: sequences of edits of a Java project, a Kotlin project and a project with both, each
//! step with the files the index of the class models parses after it and the findings of the whole
//! project. Every finding that changes comes from what another file declares.
use crate::edited_project::Edit;

/// One step of a sequence: its edits, how many files the run after them parses for the index, how
/// many of those have no stored entry because they do not parse, and the findings of the project.
pub struct Step {
    pub name: &'static str,
    pub edits: Vec<Edit>,
    pub parsed: usize,
    pub broken: usize,
    pub found: &'static [&'static str],
}

/// A project, the findings before any edit, and the steps.
pub struct Sequence {
    pub project: &'static str,
    pub files: &'static [(&'static str, &'static str)],
    pub found: &'static [&'static str],
    pub steps: Vec<Step>,
}

impl Sequence {
    /// The paths of the project after `edits` are applied to `present`.
    pub fn follow(present: &mut Vec<&'static str>, edits: &[Edit]) {
        for edit in edits {
            match edit {
                Edit::Write(path, _) if !present.contains(path) => present.push(path),
                Edit::Write(..) | Edit::Prepend(..) => {}
                Edit::Rename(from, to) => {
                    present.retain(|path| path != from);
                    present.push(to);
                }
                Edit::Remove(removed) => present.retain(|path| path != removed),
            }
        }
    }
}

/// The rules of the three projects: each of their findings needs a type, a supertype or an annotation
/// that the index gives, apart from the syntax error of a broken file.
pub const RULES: &str = "java.close-resource\", \"java.check-return-value\", \"java.pass-nullable\", \"java.big-decimal-equals\", \"kotlin.ignored-return-value\", \"kotlin.avoid-referential-equality";

fn step(name: &'static str, edits: Vec<Edit>, parsed: usize, found: &'static [&'static str]) -> Step {
    Step { name, edits, parsed, broken: 0, found }
}

fn unchanged(found: &'static [&'static str]) -> Step {
    step("unchanged", Vec::new(), 0, found)
}

fn write(path: &'static str, text: &'static str) -> Edit {
    Edit::Write(path, text)
}

// The Java project.
const USE: &str = "src/main/java/shop/Use.java";
const HOLDER: &str = "src/main/java/shop/Holder.java";
const PLAIN: &str = "src/main/java/shop/Plain.java";
const REPO: &str = "src/main/java/lib/Repo.java";
const RES: &str = "src/main/java/lib/Res.java";
const TOOLS: &str = "src/main/java/lib/Tools.java";
const COPY: &str = "src/main/java/other/Copy.java";
const CALLER: &str = "src/main/java/nulls/Caller.java";
const INFO: &str = "src/main/java/nulls/package-info.java";

const USE_TEXT: &str = "package shop;\n\nimport lib.*;\n\npublic class Use {\n    void run(Repo repo) {\n        Res res = new Res();\n        repo.save();\n    }\n}\n";
const HOLDER_TEXT: &str = "package shop;\n\nimport lib.*;\n\npublic class Holder {\n    Res held;\n}\n";
const PLAIN_TEXT: &str = "package shop;\n\npublic class Plain {\n    int size() {\n        return 1;\n    }\n}\n";
const REPO_TEXT: &str = "package lib;\n\nimport javax.annotation.CheckReturnValue;\n\npublic class Repo {\n    @CheckReturnValue\n    public int save() {\n        return 1;\n    }\n}\n";
const REPO_BODY: &str = "package lib;\n\nimport javax.annotation.CheckReturnValue;\n\npublic class Repo {\n    @CheckReturnValue\n    public int save() {\n        int size = 2;\n        return size;\n    }\n}\n";
const REPO_RENAMED: &str = "package lib;\n\nimport javax.annotation.CheckReturnValue;\n\npublic class Repo {\n    @CheckReturnValue\n    public int store() {\n        return 1;\n    }\n}\n";
const REPO_BROKEN: &str = "package lib;\n\nimport javax.annotation.CheckReturnValue;\n\npublic class Repo {\n    @CheckReturnValue\n    public int save() {\n        return 1;\n    }\n\n";
const REPO_REPAIRED: &str = "package lib;\n\nimport javax.annotation.CheckReturnValue;\n\npublic class Repo {\n    @CheckReturnValue\n    public int save() {\n        return 3;\n    }\n}\n";
const REPO_UNCHECKED: &str = "package lib;\n\npublic class Repo {\n    public int save() {\n        return 1;\n    }\n}\n";
const RES_TEXT: &str = "package lib;\n\npublic class Res implements java.io.Closeable {\n    public void close() {\n    }\n}\n";
const RES_GONE: &str = "package lib;\n\nclass Spare {\n}\n";
const TOOLS_TEXT: &str = "package lib;\n\nclass Tools {\n}\n";
const TOOLS_WITH_RES: &str = "package lib;\n\nclass Tools {\n}\n\nclass Res implements java.io.Closeable {\n    public void close() {\n    }\n}\n";
const TOOLS_WITH_PLAIN_RES: &str = "package lib;\n\nclass Tools {\n}\n\nclass Res {\n}\n";
const CALLER_TEXT: &str = "package nulls;\n\nclass Caller {\n    int run() {\n        return length(null);\n    }\n\n    int length(String text) {\n        return text.length();\n    }\n}\n";
const INFO_TEXT: &str = "package nulls;\n";
const INFO_MARKED: &str = "@org.jspecify.annotations.NullMarked\npackage nulls;\n";
const INFO_UNMARKED: &str = "// no default\npackage nulls;\n";

// The Kotlin project.
const KUSE: &str = "src/main/kotlin/shop/Use.kt";
const KHOLDER: &str = "src/main/kotlin/lib/Holder.kt";
const KPLAIN: &str = "src/main/kotlin/shop/Plain.kt";
const KREPO: &str = "src/main/kotlin/lib/Repo.kt";
const KRES: &str = "src/main/kotlin/lib/Res.kt";
const KTOOLS: &str = "src/main/kotlin/lib/Tools.kt";
const KCOPY: &str = "src/main/kotlin/other/Copy.kt";

const KUSE_TEXT: &str = "package shop\n\nimport lib.Repo\nimport lib.Res\n\nclass Use {\n    fun run(repo: Repo, a: Any) {\n        repo.label() === a\n        Res().name() === a\n    }\n}\n";
/// `Use.kt` with a star import; the empty line keeps the lines of the findings.
const KSTAR_TEXT: &str = "package shop\n\nimport lib.*\n\n\nclass Use {\n    fun run(repo: Repo, a: Any) {\n        repo.label() === a\n        Res().name() === a\n    }\n}\n";
const KHOLDER_TEXT: &str = "package lib\n\nclass Holder {\n    var held: Res? = null\n}\n";
const KPLAIN_TEXT: &str = "package shop\n\nclass Plain {\n    fun size(): Int = 1\n}\n";
const KREPO_TEXT: &str = "package lib\n\nclass Repo {\n    fun label(): String = \"x\"\n}\n";
const KREPO_BODY: &str = "package lib\n\nclass Repo {\n    fun label(): String = \"y\"\n}\n";
const KREPO_RENAMED: &str = "package lib\n\nclass Repo {\n    fun title(): String = \"x\"\n}\n";
const KREPO_NUMBER: &str = "package lib\n\nclass Repo {\n    fun label(): Int = 1\n}\n";
const KREPO_BROKEN: &str = "package lib\n\nclass Repo {\n    fun label(): String = \"x\"\n\n";
const KREPO_REPAIRED: &str = "package lib\n\nclass Repo {\n    fun label(): String = \"z\"\n}\n";
const KRES_TEXT: &str = "package lib\n\nclass Res {\n    fun name(): String = \"x\"\n}\n";
const KRES_GONE: &str = "package lib\n\nclass Spare\n";
const KTOOLS_TEXT: &str = "package lib\n\nclass Tools\n";
const KTOOLS_WITH_RES: &str = "package lib\n\nclass Tools\n\nclass Res {\n    fun name(): String = \"x\"\n}\n";
const KTOOLS_WITH_NUMBERED_RES: &str = "package lib\n\nclass Tools\n\nclass Res {\n    fun name(): Int = 1\n}\n";

// The project with both: `Use.java` reads the Kotlin `Res` and `Store`, `Run.kt` the Java `Repo`.
const RUN: &str = "src/main/kotlin/shop/Run.kt";
const KEEPER: &str = "src/main/kotlin/lib/Keeper.kt";
const STORE: &str = "src/main/kotlin/lib/Store.kt";

const MUSE_TEXT: &str = "package shop;\n\nimport lib.*;\n\npublic class Use {\n    void run(Store store) {\n        Res res = new Res();\n        boolean same = store.amount().equals(store.amount());\n    }\n}\n";
const RUN_TEXT: &str = "package shop\n\nimport lib.Repo\n\nclass Run {\n    fun run(repo: Repo, a: Any) {\n        repo.save()\n        repo.title() === a\n    }\n}\n";
const KEEPER_TEXT: &str = "package lib\n\nclass Keeper {\n    var held: Repo? = null\n}\n";
const STORE_TEXT: &str = "package lib\n\nclass Store {\n    fun amount(): java.math.BigDecimal = java.math.BigDecimal.ONE\n}\n";
const STORE_RENAMED: &str = "package lib\n\nclass Store {\n    fun price(): java.math.BigDecimal = java.math.BigDecimal.ONE\n}\n";
const STORE_BROKEN: &str = "package lib\n\nclass Store {\n    fun amount(): java.math.BigDecimal = java.math.BigDecimal.ONE\n\n";
const STORE_REPAIRED: &str = "package lib\n\nclass Store {\n    fun amount(): java.math.BigDecimal = java.math.BigDecimal.TEN\n}\n";
const MRES_TEXT: &str = "package lib\n\nclass Res : java.io.Closeable {\n    override fun close() {}\n}\n";
const MREPO_TEXT: &str = "package lib;\n\nimport javax.annotation.CheckReturnValue;\n\npublic class Repo {\n    @CheckReturnValue\n    public int save() {\n        return 1;\n    }\n\n    public String title() {\n        return \"x\";\n    }\n}\n";
const MREPO_BODY: &str = "package lib;\n\nimport javax.annotation.CheckReturnValue;\n\npublic class Repo {\n    @CheckReturnValue\n    public int save() {\n        return 2;\n    }\n\n    public String title() {\n        return \"y\";\n    }\n}\n";
const MREPO_RENAMED: &str = "package lib;\n\nimport javax.annotation.CheckReturnValue;\n\npublic class Repo {\n    @CheckReturnValue\n    public int save() {\n        return 1;\n    }\n\n    public String heading() {\n        return \"x\";\n    }\n}\n";
const MREPO_BROKEN: &str = "package lib;\n\nimport javax.annotation.CheckReturnValue;\n\npublic class Repo {\n    @CheckReturnValue\n    public int save() {\n        return 1;\n    }\n\n    public String title() {\n        return \"x\";\n    }\n\n";
const MREPO_REPAIRED: &str = "package lib;\n\nimport javax.annotation.CheckReturnValue;\n\npublic class Repo {\n    @CheckReturnValue\n    public int save() {\n        return 3;\n    }\n\n    public String title() {\n        return \"z\";\n    }\n}\n";
const MCOPY_TEXT: &str = "package lib\n\nclass Repo {\n    fun save(): Int = 1\n    fun title(): Int = 1\n}\n";

const JAVA: &[(&str, &str)] = &[(USE, USE_TEXT), (HOLDER, HOLDER_TEXT), (PLAIN, PLAIN_TEXT), (REPO, REPO_TEXT), (RES, RES_TEXT)];
const KOTLIN: &[(&str, &str)] = &[(KUSE, KUSE_TEXT), (KHOLDER, KHOLDER_TEXT), (KPLAIN, KPLAIN_TEXT), (KREPO, KREPO_TEXT), (KRES, KRES_TEXT)];
const BOTH: &[(&str, &str)] = &[(USE, MUSE_TEXT), (HOLDER, HOLDER_TEXT), (RUN, RUN_TEXT), (KEEPER, KEEPER_TEXT), (REPO, MREPO_TEXT), (KRES, MRES_TEXT), (STORE, STORE_TEXT)];

const J_BOTH: &[&str] = &["java/check-return-value Use.java:8", "java/close-resource Use.java:7"];
const J_RETURN: &[&str] = &["java/check-return-value Use.java:8"];
const J_CLOSE: &[&str] = &["java/close-resource Use.java:7"];
const K_BOTH: &[&str] = &["kotlin/avoid-referential-equality Use.kt:8", "kotlin/avoid-referential-equality Use.kt:9"];
/// The finding of the call of `Repo` alone, and of the call of `Res` alone.
const K_REPO: &[&str] = &["kotlin/avoid-referential-equality Use.kt:8"];
const K_RES: &[&str] = &["kotlin/avoid-referential-equality Use.kt:9"];
const M_ALL: &[&str] = &["java/big-decimal-equals Use.java:8", "java/close-resource Use.java:7", "kotlin/avoid-referential-equality Run.kt:8", "kotlin/ignored-return-value Run.kt:7"];
/// Without what the Java `Repo` gives: its `title`, or all of it.
const M_NO_TITLE: &[&str] = &["java/big-decimal-equals Use.java:8", "java/close-resource Use.java:7", "kotlin/ignored-return-value Run.kt:7"];
const M_JAVA: &[&str] = &["java/big-decimal-equals Use.java:8", "java/close-resource Use.java:7"];
/// Without what the Kotlin `Res`, and the Kotlin `Store`, give.
const M_NO_CLOSE: &[&str] = &["java/big-decimal-equals Use.java:8", "kotlin/avoid-referential-equality Run.kt:8", "kotlin/ignored-return-value Run.kt:7"];
const M_NO_LABEL: &[&str] = &["java/close-resource Use.java:7", "kotlin/avoid-referential-equality Run.kt:8", "kotlin/ignored-return-value Run.kt:7"];

/// Unchanged, a comment, a method body, and a method renamed in the file another one calls it in.
pub fn edits_of_one_file() -> Vec<Sequence> {
    vec![
        Sequence {
            project: "java",
            files: JAVA,
            found: J_BOTH,
            steps: vec![
                unchanged(J_BOTH),
                step("comment", vec![Edit::Prepend(REPO, "// a note\n")], 1, J_BOTH),
                step("body", vec![write(REPO, REPO_BODY)], 1, J_BOTH),
                step("rename", vec![write(REPO, REPO_RENAMED)], 1, J_CLOSE),
                unchanged(J_CLOSE),
                step("name back, in a new text", vec![write(REPO, REPO_REPAIRED)], 1, J_BOTH),
            ],
        },
        Sequence {
            project: "kotlin",
            files: KOTLIN,
            found: K_BOTH,
            steps: vec![
                unchanged(K_BOTH),
                step("comment", vec![Edit::Prepend(KREPO, "// a note\n")], 1, K_BOTH),
                step("body", vec![write(KREPO, KREPO_BODY)], 1, K_BOTH),
                step("rename", vec![write(KREPO, KREPO_RENAMED)], 1, K_RES),
                unchanged(K_RES),
                step("name back, in a new text", vec![write(KREPO, KREPO_REPAIRED)], 1, K_BOTH),
            ],
        },
        Sequence {
            project: "both",
            files: BOTH,
            found: M_ALL,
            steps: vec![
                unchanged(M_ALL),
                step("comment in Java", vec![Edit::Prepend(REPO, "// a note\n")], 1, M_ALL),
                step("comment in Kotlin", vec![Edit::Prepend(STORE, "// a note\n")], 1, M_ALL),
                step("body in Java, read by Kotlin", vec![write(REPO, MREPO_BODY)], 1, M_ALL),
                step("rename in Java, read by Kotlin", vec![write(REPO, MREPO_RENAMED)], 1, M_NO_TITLE),
                step("name back in Java", vec![write(REPO, MREPO_REPAIRED)], 1, M_ALL),
                step("rename in Kotlin, read by Java", vec![write(STORE, STORE_RENAMED)], 1, M_NO_LABEL),
                step("name back in Kotlin", vec![write(STORE, STORE_REPAIRED)], 1, M_ALL),
            ],
        },
    ]
}

/// A class added, removed and added again: only its file and the files whose declarations name it
/// are parsed.
pub fn a_class_added_and_removed() -> Vec<Sequence> {
    vec![
        Sequence {
            project: "java",
            files: &[(USE, USE_TEXT), (HOLDER, HOLDER_TEXT), (PLAIN, PLAIN_TEXT), (REPO, REPO_TEXT)],
            found: J_RETURN,
            steps: vec![
                // The new file and `Holder`, whose field names the class.
                step("added", vec![write(RES, RES_TEXT)], 2, J_BOTH),
                step("removed", vec![Edit::Remove(RES)], 1, J_RETURN),
                // The entry of the added file is still stored.
                step("added again", vec![write(RES, RES_TEXT)], 1, J_BOTH),
            ],
        },
        Sequence {
            project: "kotlin",
            files: &[(KUSE, KUSE_TEXT), (KHOLDER, KHOLDER_TEXT), (KPLAIN, KPLAIN_TEXT), (KREPO, KREPO_TEXT)],
            found: K_REPO,
            steps: vec![
                step("added", vec![write(KRES, KRES_TEXT)], 2, K_BOTH),
                step("removed", vec![Edit::Remove(KRES)], 1, K_REPO),
                step("added again", vec![write(KRES, KRES_TEXT)], 1, K_BOTH),
            ],
        },
        Sequence {
            project: "kotlin, through a star import",
            files: &[(KUSE, KSTAR_TEXT), (KHOLDER, KHOLDER_TEXT), (KPLAIN, KPLAIN_TEXT), (KREPO, KREPO_TEXT)],
            found: K_REPO,
            steps: vec![
                step("added", vec![write(KRES, KRES_TEXT)], 2, K_BOTH),
                step("removed", vec![Edit::Remove(KRES)], 1, K_REPO),
                step("added again", vec![write(KRES, KRES_TEXT)], 1, K_BOTH),
            ],
        },
        Sequence {
            project: "both, a Kotlin class that Java reads",
            files: &[(USE, MUSE_TEXT), (HOLDER, HOLDER_TEXT), (RUN, RUN_TEXT), (KEEPER, KEEPER_TEXT), (REPO, MREPO_TEXT), (STORE, STORE_TEXT)],
            found: M_NO_CLOSE,
            steps: vec![
                step("added", vec![write(KRES, MRES_TEXT)], 2, M_ALL),
                step("removed", vec![Edit::Remove(KRES)], 1, M_NO_CLOSE),
                step("added again", vec![write(KRES, MRES_TEXT)], 1, M_ALL),
            ],
        },
        Sequence {
            project: "both, a Java class that Kotlin reads",
            files: &[(USE, MUSE_TEXT), (HOLDER, HOLDER_TEXT), (RUN, RUN_TEXT), (KEEPER, KEEPER_TEXT), (KRES, MRES_TEXT), (STORE, STORE_TEXT)],
            found: M_JAVA,
            steps: vec![
                // The new file, and `Keeper` and `Run`, whose field and parameter name the class.
                step("added", vec![write(REPO, MREPO_TEXT)], 3, M_ALL),
                step("removed", vec![Edit::Remove(REPO)], 2, M_JAVA),
                step("added again", vec![write(REPO, MREPO_TEXT)], 2, M_ALL),
            ],
        },
    ]
}

/// A class moved to another file, and moved again with another declaration.
pub fn a_class_moved_between_files() -> Vec<Sequence> {
    vec![
        Sequence {
            project: "java",
            files: &[(USE, USE_TEXT), (HOLDER, HOLDER_TEXT), (REPO, REPO_TEXT), (RES, RES_TEXT), (TOOLS, TOOLS_TEXT)],
            found: J_BOTH,
            steps: vec![
                step("moved", vec![write(RES, RES_GONE), write(TOOLS, TOOLS_WITH_RES)], 2, J_BOTH),
                step("no longer closeable", vec![write(TOOLS, TOOLS_WITH_PLAIN_RES)], 1, J_RETURN),
                // Both texts have a stored entry.
                step("moved back", vec![write(RES, RES_TEXT), write(TOOLS, TOOLS_TEXT)], 0, J_BOTH),
            ],
        },
        Sequence {
            project: "kotlin",
            files: &[(KUSE, KUSE_TEXT), (KHOLDER, KHOLDER_TEXT), (KREPO, KREPO_TEXT), (KRES, KRES_TEXT), (KTOOLS, KTOOLS_TEXT)],
            found: K_BOTH,
            steps: vec![
                step("moved", vec![write(KRES, KRES_GONE), write(KTOOLS, KTOOLS_WITH_RES)], 2, K_BOTH),
                step("another result type", vec![write(KTOOLS, KTOOLS_WITH_NUMBERED_RES)], 1, K_REPO),
                step("moved back", vec![write(KRES, KRES_TEXT), write(KTOOLS, KTOOLS_TEXT)], 0, K_BOTH),
            ],
        },
        Sequence {
            project: "both, from Kotlin to Java",
            files: BOTH,
            found: M_ALL,
            steps: vec![
                step("moved", vec![Edit::Remove(KRES), write(RES, RES_TEXT)], 1, M_ALL),
                step("removed", vec![Edit::Remove(RES)], 1, M_NO_CLOSE),
                step("moved back", vec![write(KRES, MRES_TEXT)], 1, M_ALL),
            ],
        },
    ]
}

/// Two files that declare one class: the one at the layout path wins, until it is deleted.
pub fn two_files_that_declare_one_class() -> Vec<Sequence> {
    vec![
        Sequence {
            project: "java",
            files: JAVA,
            found: J_BOTH,
            steps: vec![
                step("a second declaration", vec![write(COPY, REPO_UNCHECKED)], 1, J_BOTH),
                step("the winner edited", vec![write(REPO, REPO_RENAMED)], 1, J_CLOSE),
                step("the winner as before", vec![write(REPO, REPO_TEXT)], 0, J_BOTH),
                step("the winner deleted", vec![Edit::Remove(REPO)], 0, J_CLOSE),
                step("the winner restored", vec![write(REPO, REPO_TEXT)], 0, J_BOTH),
            ],
        },
        Sequence {
            project: "kotlin",
            files: KOTLIN,
            found: K_BOTH,
            steps: vec![
                step("a second declaration", vec![write(KCOPY, KREPO_NUMBER)], 1, K_BOTH),
                step("the winner edited", vec![write(KREPO, KREPO_RENAMED)], 1, K_RES),
                step("the winner as before", vec![write(KREPO, KREPO_TEXT)], 0, K_BOTH),
                step("the winner deleted", vec![Edit::Remove(KREPO)], 0, K_RES),
                step("the winner restored", vec![write(KREPO, KREPO_TEXT)], 0, K_BOTH),
            ],
        },
        Sequence {
            project: "both, the Java file wins over the Kotlin one",
            files: BOTH,
            found: M_ALL,
            steps: vec![
                step("a second declaration", vec![write(KREPO, MCOPY_TEXT)], 1, M_ALL),
                step("the winner edited", vec![write(REPO, MREPO_RENAMED)], 1, M_NO_TITLE),
                step("the winner as before", vec![write(REPO, MREPO_TEXT)], 0, M_ALL),
                step("the winner deleted", vec![Edit::Remove(REPO)], 0, M_JAVA),
                step("the winner restored", vec![write(REPO, MREPO_TEXT)], 0, M_ALL),
            ],
        },
    ]
}

const J_NULL: &[&str] = &["java/check-return-value Use.java:8", "java/close-resource Use.java:7", "java/pass-nullable Caller.java:5"];
const M_NULL: &[&str] = &["java/big-decimal-equals Use.java:8", "java/close-resource Use.java:7", "java/pass-nullable Caller.java:5", "kotlin/avoid-referential-equality Run.kt:8", "kotlin/ignored-return-value Run.kt:7"];

fn package_info_steps(plain: &'static [&'static str], marked: &'static [&'static str]) -> Vec<Step> {
    vec![
        step("marked", vec![write(INFO, INFO_MARKED)], 1, marked),
        unchanged(marked),
        step("unmarked", vec![write(INFO, INFO_UNMARKED)], 1, plain),
        step("marked as before", vec![write(INFO, INFO_MARKED)], 0, marked),
        step("removed", vec![Edit::Remove(INFO)], 0, plain),
    ]
}

/// A `package-info.java` that marks its package: the index parses it alone, and the finding of the
/// other file of the package follows.
pub fn an_edited_package_info() -> Vec<Sequence> {
    vec![
        Sequence {
            project: "java",
            files: &[(USE, USE_TEXT), (REPO, REPO_TEXT), (RES, RES_TEXT), (CALLER, CALLER_TEXT), (INFO, INFO_TEXT)],
            found: J_BOTH,
            steps: package_info_steps(J_BOTH, J_NULL),
        },
        Sequence {
            project: "both",
            files: &[(USE, MUSE_TEXT), (RUN, RUN_TEXT), (REPO, MREPO_TEXT), (KRES, MRES_TEXT), (STORE, STORE_TEXT), (CALLER, CALLER_TEXT), (INFO, INFO_TEXT)],
            found: M_ALL,
            steps: package_info_steps(M_ALL, M_NULL),
        },
    ]
}

const M_BROKEN: &[&str] = &["java/big-decimal-equals Use.java:8", "java/close-resource Use.java:7", "syntax Repo.java:13"];
const M_STORE_BROKEN: &[&str] = &["java/close-resource Use.java:7", "kotlin/avoid-referential-equality Run.kt:8", "kotlin/ignored-return-value Run.kt:7", "syntax Store.kt:6"];
const J_BROKEN: &[&str] = &["java/close-resource Use.java:7", "syntax Repo.java:9"];
const K_BROKEN: &[&str] = &["kotlin/avoid-referential-equality Use.kt:9", "syntax Repo.kt:6"];

/// A file that stops parsing and its repair: its findings while broken, the files parsed by the run
/// that breaks it and by the run that repairs it.
struct Breaking {
    path: &'static str,
    text: &'static str,
    repaired: &'static str,
    while_broken: &'static [&'static str],
    parsed: usize,
}

fn breaking(Breaking { path, text, repaired, while_broken, parsed }: Breaking, found: &'static [&'static str]) -> Vec<Step> {
    vec![
        Step { name: "broken", edits: vec![write(path, text)], parsed, broken: 1, found: while_broken },
        // Only the broken file has no stored entry.
        Step { name: "still broken", edits: Vec::new(), parsed: 1, broken: 1, found: while_broken },
        step("repaired", vec![write(path, repaired)], parsed, found),
        unchanged(found),
    ]
}

/// A file that stops parsing is parsed in every run, and its entry is stored once it parses again.
/// What the parser recovers of a file with no closing brace decides which findings stay, and
/// whether the files that name its class are parsed with it.
pub fn a_file_that_stops_parsing_and_is_repaired() -> Vec<Sequence> {
    // Neither parser recovers the class from the file, so `Use`, which names it, is parsed too.
    let java = Breaking { path: REPO, text: REPO_BROKEN, repaired: REPO_REPAIRED, while_broken: J_BROKEN, parsed: 2 };
    let kotlin = Breaking { path: KREPO, text: KREPO_BROKEN, repaired: KREPO_REPAIRED, while_broken: K_BROKEN, parsed: 2 };
    let mixed_java = Breaking { path: REPO, text: MREPO_BROKEN, repaired: MREPO_REPAIRED, while_broken: M_BROKEN, parsed: 3 };
    let mixed_kotlin = Breaking { path: STORE, text: STORE_BROKEN, repaired: STORE_REPAIRED, while_broken: M_STORE_BROKEN, parsed: 2 };
    vec![
        Sequence { project: "java", files: JAVA, found: J_BOTH, steps: breaking(java, J_BOTH) },
        Sequence { project: "kotlin", files: KOTLIN, found: K_BOTH, steps: breaking(kotlin, K_BOTH) },
        Sequence { project: "both, a Java file", files: BOTH, found: M_ALL, steps: breaking(mixed_java, M_ALL) },
        Sequence { project: "both, a Kotlin file", files: BOTH, found: M_ALL, steps: breaking(mixed_kotlin, M_ALL) },
    ]
}

/// The findings `found` of a report as `language/rule File:line`, sorted.
pub fn named(found: &[serde_json::Value]) -> Vec<String> {
    let mut named: Vec<String> = found
        .iter()
        .map(|finding| {
            let rule = finding["rule"].as_str().expect("rule").trim_start_matches("ward:");
            let file = finding["file"].as_str().expect("file").rsplit(['/', '\\']).next().expect("name");
            format!("{rule} {file}:{}", finding["line"])
        })
        .collect();
    named.sort();
    named
}

/// The files the index parsed and those it knows, from the one `event=jvm-types` line of `log`.
pub fn index_counts(log: &str, step: &str) -> (usize, usize) {
    let lines: Vec<&str> = log.lines().filter(|line| line.contains("event=jvm-types ")).collect();
    assert_eq!(lines.len(), 1, "{step}: one index is built for both languages: {log}");
    let count = |key: &str| -> usize { lines[0].split(key).nth(1).and_then(|rest| rest.split_whitespace().next()).and_then(|count| count.parse().ok()).unwrap_or_else(|| panic!("{step}: {key} {}", lines[0])) };
    let (files, parsed, cached) = (count(" files="), count(" parsed="), count(" cached="));
    assert_eq!(parsed + cached, files, "{step}: {}", lines[0]);
    (parsed, files)
}
