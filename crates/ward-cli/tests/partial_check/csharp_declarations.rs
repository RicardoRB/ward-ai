//! #1406: the check after an edit of a C# file that uses a declaration of another file, or makes
//! one, analyses that file alone and reports for it what the full check reports.

use crate::edited_project::Edit;
use crate::project::{check, project, step};

const ORDER: &str = "using System;\n\nnamespace Shop;\n\n[Serializable]\npublic class Order\n{\n    private Item first;\n}\n";
const ITEM: &str = "namespace Shop;\n\npublic class Item\n{\n}\n";
const MARKED_ITEM: &str = "namespace Shop;\n\n[System.Serializable]\npublic class Item\n{\n}\n";

#[test]
fn the_check_after_an_edit_reads_the_stored_declarations_of_the_other_csharp_files() {
    let project = project("**/*.cs", "preset = \"none\"\ninclude = [\"csharp.non-serializable-field\"]", "", &[("Order.cs", ORDER), ("Item.cs", ITEM)]);
    assert_eq!(check(&project, &[]).findings.len(), 1);

    // The file that uses a declaration, after its declarer changed without a check of its own.
    let (user, _) = step(&project, &[Edit::Write("Item.cs", MARKED_ITEM), Edit::Prepend("Order.cs", "// a note\n")], &["Order.cs"], "the user of a type");
    assert_eq!((user.analysed, user.findings.len()), (1, 0), "{user:?}");

    let (declarer, full) = step(&project, &[Edit::Write("Item.cs", ITEM), Edit::Prepend("Item.cs", "// unmarked again\n")], &["Item.cs"], "the declarer of a type");
    assert_eq!((declarer.analysed, declarer.findings.len(), full.findings.len()), (1, 0, 1), "{declarer:?}");

    let global = [Edit::Write("Item.cs", "namespace Other;\n\n[System.Serializable]\npublic class Item\n{\n}\n"), Edit::Write("Globals.cs", "global using Other;\n")];
    let (_, full) = step(&project, &global, &["Item.cs", "Globals.cs"], "a type moved behind a global using");
    assert_eq!(full.findings.len(), 0, "{full:?}");

    let (broken, _) = step(&project, &[Edit::Write("Item.cs", "namespace Other;\n\npublic class Item {{{ )\n")], &["Item.cs"], "a file that stops parsing");
    assert!(broken.rules().contains("syntax"), "{broken:?}");
    let repaired = [Edit::Write("Item.cs", ITEM), Edit::Prepend("Item.cs", "// repaired\n")];
    let (_, full) = step(&project, &repaired, &["Item.cs"], "the file repaired");
    assert_eq!(full.findings.len(), 1, "{full:?}");
}
