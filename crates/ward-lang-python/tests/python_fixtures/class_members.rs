//! The members of classes read by name, on the shapes where a name is not one class.
use super::common::positions;

// `Twice` is declared twice (the members of both are one), `Outer.Inner` is nested, `Local` sits
// in a function, and the functions are async and decorated.
const SOURCE: &str = "\
from typing import final


class Twice:
    limit = 1

    def limit(self):
        pass

    @property
    def size(self):
        pass

    @final
    def sealed(self):
        pass

    async def fetch(self):
        pass


class Twice:
    def __init__(self):
        self.fetch = 1

    def fetch(self):
        pass


class Child(Twice):
    def size(self):
        pass

    def sealed(self):
        pass

    async def fetch(self):
        pass

    @final
    def limit(self):
        pass


class Outer:
    class Inner:
        flag: int = 0

        def flag(self):
            pass

        @final
        def stop(self):
            pass

    class Deeper(Inner):
        @property
        def stop(self):
            pass


def build():
    class Local(Child):
        def __init__(self):
            self.run = None
            Outer.__init__(self)
            Child.__init__(self)

        @staticmethod
        def run():
            pass

        async def limit(self):
            pass

    return Local


class Plain(Outer):
    def __init__(self):
        Outer.__init__(self)
        Twice.__init__(self)
        object.__init__(self)
";

// The last method of a name wins, over both classes of one name.
const LAST_WINS: &str = "\
class Again:
    @property
    def value(self):
        pass


class Again:
    def value(self):
        pass


class Same(Again):
    def value(self):
        pass


class Other(Again):
    @property
    def value(self):
        pass
";

// A class whose name is not read (it starts with a letter outside ASCII) has the empty name, which
// module-level functions and assignments share.
const NO_NAME: &str = "\
run = 1


def run():
    pass


class Été:
    def set_up(self):
        self.stop = None

    def stop(self):
        pass
";

fn found(rule: &str) -> Vec<(usize, usize)> {
    positions(rule, SOURCE)
}

#[test]
fn an_attribute_hides_a_method_unless_two_classes_share_the_name() {
    assert_eq!(found("method-hidden"), vec![(49, 9), (70, 9)]);
}

#[test]
fn an_override_that_changes_between_property_and_method_is_reported() {
    assert_eq!(found("invalid-overridden-method"), vec![(31, 5), (58, 9)]);
}

#[test]
fn an_override_of_a_final_method_of_a_base_in_the_file_is_reported() {
    assert_eq!(found("overridden-final-method"), vec![(34, 5), (58, 9), (73, 15)]);
}

#[test]
fn an_init_call_of_a_class_that_is_no_base_is_reported() {
    assert_eq!(found("non-parent-init-called"), vec![(66, 13), (82, 9)]);
}

#[test]
fn the_last_method_of_a_name_decides_what_an_override_clashes_with() {
    assert_eq!(positions("invalid-overridden-method", LAST_WINS), vec![(19, 5)]);
}

#[test]
fn a_class_with_an_unread_name_shares_its_members_with_module_level_definitions() {
    assert_eq!(positions("method-hidden", NO_NAME), vec![(4, 1), (12, 5)]);
}
