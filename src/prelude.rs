use std::collections::HashSet;

const DECLARATIONS: [&str; 4] = ["fn", "struct", "enum", "trait"];

#[derive(Default)]
struct Uses<'a> {
    names: HashSet<&'a str>,
    members: HashSet<&'a str>,
}

impl<'a> Uses<'a> {
    fn record(&mut self, rust: &'a str) {
        let mut rest = rust;
        let mut previous = None;
        while let Some(first) = rest.chars().next() {
            let end = rest.find(|c| !in_name(c)).unwrap_or(rest.len());
            if end == 0 {
                previous = Some(first);
                rest = &rest[first.len_utf8()..];
                continue;
            }
            let (name, after) = rest.split_at(end);
            self.names.insert(name);
            if matches!(previous, Some('.' | ':')) {
                self.members.insert(name);
            }
            previous = None;
            rest = after;
        }
    }
}

struct Item<'a> {
    rust: &'a str,
    names: Vec<&'a str>,
    methods: Vec<&'a str>,
}

impl<'a> Item<'a> {
    fn new(rust: &'a str) -> Self {
        let names: Vec<_> = identifiers(rust).collect();
        let declared: Vec<_> = names
            .windows(2)
            .filter(|pair| DECLARATIONS.contains(&pair[0]))
            .map(|pair| pair[1])
            .collect();
        if rust.starts_with("impl") {
            let header = rust.lines().next().unwrap_or_default();
            return Self {
                rust,
                names: identifiers(header)
                    .filter(|name| name.starts_with("_Ngbl"))
                    .collect(),
                methods: if header.contains(" for ") {
                    Vec::new()
                } else {
                    declared
                },
            };
        }
        let (names, methods) = declared.split_at(declared.len().min(1));
        Self {
            rust,
            names: names.to_vec(),
            methods: methods.to_vec(),
        }
    }

    fn is_needed(&self, uses: &Uses<'_>) -> bool {
        let named = self.names.iter().all(|name| uses.names.contains(name));
        let called = self.methods.iter().any(|name| uses.members.contains(name));
        if self.rust.starts_with("impl") {
            named && (called || self.methods.is_empty())
        } else {
            named || called
        }
    }
}

pub(crate) fn required(prelude: &str, body: &str) -> String {
    let mut uses = Uses::default();
    uses.record(body);
    let mut items: Vec<_> = prelude
        .split("\n\n")
        .map(|rust| (Item::new(rust), false))
        .collect();
    loop {
        let mut changed = false;
        for (item, kept) in &mut items {
            if !*kept && item.is_needed(&uses) {
                *kept = true;
                changed = true;
                uses.record(item.rust);
            }
        }
        if !changed {
            break;
        }
    }
    let kept: Vec<_> = items
        .iter()
        .filter(|(_, kept)| *kept)
        .map(|(item, _)| item.rust)
        .collect();
    let mut rust = kept.join("\n\n");
    if !rust.ends_with('\n') {
        rust.push('\n');
    }
    rust
}

fn identifiers(rust: &str) -> impl Iterator<Item = &str> {
    rust.split(|c| !in_name(c)).filter(|name| !name.is_empty())
}

fn in_name(c: char) -> bool {
    c.is_alphanumeric() || c == '_'
}

#[cfg(test)]
mod tests {
    use super::required;

    const PRELUDE: &str = "use std::fmt;\n\n\
        fn _ngbl_first() {\n    _ngbl_second()\n}\n\n\
        fn _ngbl_second() {}\n\n\
        trait _NgblField {\n    fn field(&self);\n}\n\n\
        impl _NgblField for i64 {\n    fn field(&self) { _ngbl_quote() }\n}\n\n\
        #[derive(Clone)]\nstruct _NgblPair;\n\n\
        impl _NgblPair {\n    fn left(&self) {}\n}\n\n\
        fn _ngbl_quote() {}\n";

    #[test]
    fn omits_unused_helpers_and_keeps_imports() {
        assert_eq!(required(PRELUDE, "fn main() {}"), "use std::fmt;\n");
    }

    #[test]
    fn keeps_helpers_that_other_helpers_use() {
        assert_eq!(
            required(PRELUDE, "_ngbl_first()"),
            "use std::fmt;\n\nfn _ngbl_first() {\n    _ngbl_second()\n}\n\nfn _ngbl_second() {}\n"
        );
    }

    #[test]
    fn keeps_a_trait_and_its_implementations_when_only_a_method_is_named() {
        let rust = required(PRELUDE, "value.field()");
        assert!(rust.contains("trait _NgblField"));
        assert!(rust.contains("impl _NgblField for i64"));
        assert!(rust.contains("fn _ngbl_quote"));
        assert!(!rust.contains("_NgblPair"));
    }

    #[test]
    fn keeps_a_type_with_its_attributes_and_methods() {
        assert_eq!(
            required(PRELUDE, "_NgblPair.left()"),
            "use std::fmt;\n\n#[derive(Clone)]\nstruct _NgblPair;\n\nimpl _NgblPair {\n    fn left(&self) {}\n}\n"
        );
    }

    #[test]
    fn keeps_every_helper_when_all_are_used() {
        assert_eq!(
            required(PRELUDE, "_ngbl_first _NgblField _NgblPair.left()"),
            PRELUDE
        );
    }

    #[test]
    fn omits_methods_that_the_program_only_mentions_in_text() {
        assert_eq!(
            required(PRELUDE, "_NgblPair \"left field\""),
            "use std::fmt;\n\n#[derive(Clone)]\nstruct _NgblPair;\n"
        );
    }

    #[test]
    fn omits_a_trait_implementation_for_an_unused_type() {
        let prelude =
            format!("{PRELUDE}\nimpl _NgblField for _NgblPair {{\n    fn field(&self) {{}}\n}}\n");
        let header = "impl _NgblField for _NgblPair";
        assert!(!required(&prelude, "value.field()").contains(header));
        assert!(required(&prelude, "_NgblPair.field()").contains(header));
    }
}
