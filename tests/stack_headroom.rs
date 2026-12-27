use std::env;
use std::hint::black_box;
use std::process::Command;
use std::ptr;
use std::thread;

use langible::compile;

const KIBIBYTE: usize = 1024;
const GUARDED_KIBIBYTES: usize = KIBIBYTE;
const PROBE_KIBIBYTES: usize = 8 * KIBIBYTE;
const RESOLUTION_KIBIBYTES: usize = 4;
const EXCESSIVE_LEVELS: usize = 140;
const PROBED_CASE: &str = "LANGIBLE_STACK_CASE";
const PROBED_KIBIBYTES: &str = "LANGIBLE_STACK_KIBIBYTES";

struct Nesting {
    name: &'static str,
    prefix: &'static str,
    opening: &'static str,
    middle: &'static str,
    closing: &'static str,
    deepest: usize,
}

const NESTINGS: &[Nesting] = &[
    Nesting {
        name: "if blocks",
        prefix: "",
        opening: "if true\n",
        middle: "show 1\n",
        closing: "end if\n",
        deepest: 127,
    },
    Nesting {
        name: "else blocks",
        prefix: "",
        opening: "if true\nelse\n",
        middle: "show 1\n",
        closing: "end if\n",
        deepest: 127,
    },
    Nesting {
        name: "while blocks",
        prefix: "",
        opening: "while true\n",
        middle: "show 1\n",
        closing: "end while\n",
        deepest: 127,
    },
    Nesting {
        name: "repeat blocks",
        prefix: "",
        opening: "repeat 2 times\n",
        middle: "show 1\n",
        closing: "end repeat\n",
        deepest: 127,
    },
    Nesting {
        name: "for each blocks",
        prefix: "",
        opening: "for each n# in [1]\n",
        middle: "show 1\n",
        closing: "end for\n",
        deepest: 127,
    },
    Nesting {
        name: "try blocks",
        prefix: "record Low\nscore: Integer\nend record\nfunction f(n: Integer) returns Integer or fails with Low\n return n\nend function\n",
        opening: "try f(1) as n#\n",
        middle: "show 1\n",
        closing: "otherwise\nend try\n",
        deepest: 127,
    },
    Nesting {
        name: "otherwise blocks",
        prefix: "record Low\nscore: Integer\nend record\nfunction f(n: Integer) returns Integer or fails with Low\n return n\nend function\n",
        opening: "try f(1) as n\notherwise\n",
        middle: "show 1\n",
        closing: "end try\n",
        deepest: 127,
    },
    Nesting {
        name: "try expressions",
        prefix: "record Low\nscore: Integer\nend record\nfunction f(n: Integer) returns Integer or fails with Low\n return n\nend function\nshow ",
        opening: "try f(",
        middle: "1",
        closing: ") otherwise 0",
        deepest: 127,
    },
    Nesting {
        name: "try fallbacks",
        prefix: "record Low\nscore: Integer\nend record\nfunction f(n: Integer) returns Integer or fails with Low\n return n\nend function\nshow ",
        opening: "try f(1) otherwise ",
        middle: "1",
        closing: "",
        deepest: 127,
    },
    Nesting {
        name: "calls",
        prefix: "function f(n: Integer) returns Integer\n return n\nend function\nshow ",
        opening: "f(",
        middle: "1",
        closing: ")",
        deepest: 127,
    },
    Nesting {
        name: "changing calls",
        prefix: "function f(n: Integer, change m: List of Integer) returns Integer\n return n\nend function\nvar m = [1]\nshow ",
        opening: "f(",
        middle: "1",
        closing: ", change m)",
        deepest: 127,
    },
    Nesting {
        name: "giving calls",
        prefix: "resource record T\nn: Integer\nend record\nfunction f(give t: T) returns T\n return t\nend function\nlet x = ",
        opening: "f(",
        middle: "T(n: 1)",
        closing: ")",
        deepest: 126,
    },
    Nesting {
        name: "resource fallbacks",
        prefix: "resource record T\nn: Integer\nend record\nrecord Low\nscore: Integer\nend record\nfunction f(give t: T) returns T or fails with Low\n return t\nend function\nlet x = ",
        opening: "try f(T(n: 1)) otherwise ",
        middle: "T(n: 1)",
        closing: "",
        deepest: 126,
    },
    Nesting {
        name: "resource blocks",
        prefix: "resource record T\nn: Integer\nend record\n",
        opening: "if true\nlet t# = T(n: 1)\nlet v# = look t#\n",
        middle: "show 1\n",
        closing: "end if\n",
        deepest: 126,
    },
    Nesting {
        name: "resource loops",
        prefix: "resource record T\nn: Integer\nend record\nvar t = T(n: 1)\n",
        opening: "while n of t > 0\nlet t# = give t\nset t to give t#\n",
        middle: "show 1\n",
        closing: "end while\n",
        deepest: 126,
    },
    Nesting {
        name: "quotients",
        prefix: "show ",
        opening: "quotient(1, ",
        middle: "1",
        closing: ")",
        deepest: 127,
    },
    Nesting {
        name: "not",
        prefix: "show ",
        opening: "not ",
        middle: "true",
        closing: "",
        deepest: 127,
    },
    Nesting {
        name: "negations",
        prefix: "show ",
        opening: "- ",
        middle: "1",
        closing: "",
        deepest: 127,
    },
    Nesting {
        name: "parentheses",
        prefix: "show ",
        opening: "(",
        middle: "1",
        closing: ")",
        deepest: 127,
    },
    Nesting {
        name: "sums",
        prefix: "show ",
        opening: "",
        middle: "1",
        closing: " + 1",
        deepest: 127,
    },
    Nesting {
        name: "grouped sums",
        prefix: "show ",
        opening: "1 + (",
        middle: "1",
        closing: ")",
        deepest: 63,
    },
    Nesting {
        name: "grouped equality",
        prefix: "show ",
        opening: "true is (",
        middle: "true",
        closing: ")",
        deepest: 63,
    },
    Nesting {
        name: "lists",
        prefix: "show ",
        opening: "[",
        middle: "1",
        closing: "]",
        deepest: 127,
    },
    Nesting {
        name: "list reads",
        prefix: "show ",
        opening: "item at position ",
        middle: "1",
        closing: " in [1]",
        deepest: 126,
    },
    Nesting {
        name: "list appends",
        prefix: "show ",
        opening: "",
        middle: "[1]",
        closing: " adding 1",
        deepest: 126,
    },
    Nesting {
        name: "list removals",
        prefix: "show ",
        opening: "",
        middle: "[1]",
        closing: " removing last item",
        deepest: 126,
    },
    Nesting {
        name: "dictionaries",
        prefix: "show ",
        opening: "dictionary 1 to ",
        middle: "0",
        closing: " end",
        deepest: 127,
    },
    Nesting {
        name: "lookups",
        prefix: "let d = dictionary 1 to 2 end\nshow ",
        opening: "lookup 1 in d otherwise ",
        middle: "0",
        closing: "",
        deepest: 127,
    },
    Nesting {
        name: "dictionary removals",
        prefix: "let d = dictionary 1 to 2 end\nshow ",
        opening: "",
        middle: "d",
        closing: " removing 1",
        deepest: 127,
    },
    Nesting {
        name: "dictionary changes",
        prefix: "let d = dictionary 1 to 2 end\nshow ",
        opening: "lookup 1 in d changing 1 to ",
        middle: "0",
        closing: " otherwise 0",
        deepest: 63,
    },
    Nesting {
        name: "memberships",
        prefix: "let d = dictionary 1 to 2 end\nshow ",
        opening: "d has key (",
        middle: "1",
        closing: ")",
        deepest: 63,
    },
    Nesting {
        name: "records",
        prefix: "record Box\nsize: Integer\nend record\nshow ",
        opening: "Box(size: ",
        middle: "1",
        closing: ")",
        deepest: 127,
    },
    Nesting {
        name: "fields",
        prefix: "record Box\nsize: Integer\nend record\nlet box = Box(size: 1)\nshow ",
        opening: "size of (",
        middle: "box",
        closing: ")",
        deepest: 63,
    },
    Nesting {
        name: "record fields",
        prefix: "record Box\nsize: Integer\nend record\nshow ",
        opening: "size of (Box(size: ",
        middle: "1",
        closing: "))",
        deepest: 42,
    },
    Nesting {
        name: "pipelines",
        prefix: "show ",
        opening: "from n in ",
        middle: "[1]",
        closing: "\nsort ascending\nend",
        deepest: 126,
    },
    Nesting {
        name: "pipeline stages",
        prefix: "show ",
        opening: "from n# in [1]\ntransform each item at position 1 in (",
        middle: "[1]",
        closing: ")\nend",
        deepest: 42,
    },
];

impl Nesting {
    fn source(&self, levels: usize) -> String {
        let opening: String = (0..levels)
            .map(|level| self.opening.replace('#', &level.to_string()))
            .collect();
        format!(
            "{}{opening}{}{}",
            self.prefix,
            self.middle,
            self.closing.repeat(levels)
        )
    }

    fn compile(&self) {
        if let Err(error) = compile(&self.source(self.deepest)) {
            assert!(
                !error.to_string().contains("nesting"),
                "{}: {error}",
                self.name
            );
        }
        let error = compile(&self.source(EXCESSIVE_LEVELS))
            .err()
            .expect("excessive nesting");
        assert!(
            error.to_string().contains("nesting"),
            "{}: {error}",
            self.name
        );
    }

    fn fits(&self, kibibytes: usize) -> bool {
        Command::new(env::current_exe().expect("test executable"))
            .args(["--ignored", "--exact", "measures_minimal_stacks"])
            .env(PROBED_CASE, self.name)
            .env(PROBED_KIBIBYTES, kibibytes.to_string())
            .output()
            .expect("start a stack probe")
            .status
            .success()
    }

    fn minimal_kibibytes(&self) -> usize {
        let mut too_small = 0;
        let mut enough = PROBE_KIBIBYTES - RESOLUTION_KIBIBYTES;
        assert!(self.fits(enough), "{} failed with a large stack", self.name);
        while enough - too_small > RESOLUTION_KIBIBYTES {
            let middle = (too_small + enough) / 2;
            if self.fits(middle) {
                enough = middle;
            } else {
                too_small = middle;
            }
        }
        enough
    }
}

fn address<T>(value: &T) -> usize {
    ptr::from_ref(value).addr()
}

fn descend(target: usize, action: &dyn Fn()) {
    let block = black_box([0_u8; KIBIBYTE]);
    if address(&block) > target {
        descend(target, action);
    } else {
        action();
    }
    black_box(&block);
}

fn probe(kibibytes: usize, nesting: &'static Nesting) {
    thread::Builder::new()
        .name(String::from(nesting.name))
        .stack_size(PROBE_KIBIBYTES * KIBIBYTE)
        .spawn(move || {
            let start = 0_u8;
            let used = (PROBE_KIBIBYTES - kibibytes) * KIBIBYTE;
            descend(address(&start) - used, &|| nesting.compile());
        })
        .expect("start a probe thread")
        .join()
        .expect("compile nested source");
}

#[test]
fn nested_programs_compile_with_a_reduced_stack() {
    for nesting in NESTINGS {
        thread::Builder::new()
            .name(String::from(nesting.name))
            .stack_size(GUARDED_KIBIBYTES * KIBIBYTE)
            .spawn(|| nesting.compile())
            .expect("start a thread with a reduced stack")
            .join()
            .expect("compile nested source");
    }
}

#[test]
#[ignore = "measurement, not a check; see docs/development/testing.md"]
fn measures_minimal_stacks() {
    if let Ok(name) = env::var(PROBED_CASE) {
        let nesting = NESTINGS
            .iter()
            .find(|nesting| nesting.name == name)
            .expect("known nesting case");
        let kibibytes = env::var(PROBED_KIBIBYTES)
            .expect("probe size")
            .parse()
            .expect("probe size in KiB");
        probe(kibibytes, nesting);
        return;
    }
    let workers = thread::available_parallelism().map_or(1, usize::from);
    for group in NESTINGS.chunks(workers) {
        let measured: Vec<_> = thread::scope(|scope| {
            let probes: Vec<_> = group
                .iter()
                .map(|nesting| scope.spawn(|| nesting.minimal_kibibytes()))
                .collect();
            probes
                .into_iter()
                .map(|probe| probe.join().expect("measure one nesting"))
                .collect()
        });
        for (nesting, kibibytes) in group.iter().zip(measured) {
            println!("{:<20} {kibibytes:>5} KiB", nesting.name);
        }
    }
}
