use std::fs;
use std::process::Command;
use std::sync::atomic::{AtomicU64, Ordering};

static NEXT_FILE: AtomicU64 = AtomicU64::new(0);

const BREADTH_FIRST: &str = include_str!("../examples/breadth-first-search.ngbl");
const DEPTH_FIRST: &str = include_str!("../examples/depth-first-search.ngbl");
const TREE: &str = include_str!("../examples/tree-traversal.ngbl");

fn run(example: &str, extra: &str, stdout: &str, stderr: &str) {
    let path = std::env::temp_dir().join(format!(
        "langible-traversal-{}-{}.ngbl",
        std::process::id(),
        NEXT_FILE.fetch_add(1, Ordering::Relaxed)
    ));
    fs::File::create_new(&path).expect("exclusive source path");
    fs::write(&path, format!("{example}\n{extra}")).expect("write source");
    let output = Command::new(env!("CARGO_BIN_EXE_langible"))
        .env("LANGIBLE_NO_CACHE", "1")
        .arg("run")
        .arg(&path)
        .env("RUST_BACKTRACE", "1")
        .output()
        .expect("run compiler");
    fs::remove_file(path).expect("clean up source");
    assert_eq!(String::from_utf8_lossy(&output.stderr), stderr, "{extra}");
    assert_eq!(output.status.code(), Some(i32::from(!stderr.is_empty())));
    assert_eq!(String::from_utf8_lossy(&output.stdout), stdout, "{extra}");
}

fn chain(length: usize) -> String {
    let entries: Vec<String> = (1..length)
        .map(|node| format!("{node} to [{}]", node + 1))
        .collect();
    format!("dictionary {} end", entries.join(", "))
}

#[test]
fn breadth_first_search_reports_the_fewest_steps_to_each_reachable_place() {
    run(
        BREADTH_FIRST,
        "",
        "{1 to 0, 2 to 1, 3 to 1, 4 to 2, 5 to 3}\n",
        "",
    );
}

#[test]
fn breadth_first_search_prefers_a_shortcut_found_after_a_longer_path() {
    run(
        BREADTH_FIRST,
        "show steps_from(1, dictionary 1 to [2, 4], 2 to [3], 3 to [4], 4 to [5] end)",
        "{1 to 0, 2 to 1, 3 to 1, 4 to 2, 5 to 3}\n{1 to 0, 2 to 1, 4 to 1, 3 to 2, 5 to 2}\n",
        "",
    );
}

#[test]
fn breadth_first_search_handles_cycles_repeated_links_and_isolated_places() {
    run(
        BREADTH_FIRST,
        "show steps_from(1, dictionary 1 to [1, 2, 2], 2 to [1] end)\nshow steps_from(6, roads)\nshow steps_from(9, empty Dictionary of Integer to List of Integer)",
        "{1 to 0, 2 to 1, 3 to 1, 4 to 2, 5 to 3}\n{1 to 0, 2 to 1}\n{6 to 0}\n{9 to 0}\n",
        "",
    );
}

#[test]
fn depth_first_search_follows_each_branch_in_listed_order() {
    run(
        DEPTH_FIRST,
        "",
        "{1 to 1, 2 to 2, 4 to 3, 3 to 4, 5 to 5}\n",
        "",
    );
}

#[test]
fn depth_first_search_handles_cycles_repeated_links_and_isolated_places() {
    run(
        DEPTH_FIRST,
        "show visit_order(1, dictionary 1 to [1, 2, 2], 2 to [1] end)\nshow visit_order(6, roads)\nshow visit_order(9, empty Dictionary of Integer to List of Integer)",
        "{1 to 1, 2 to 2, 4 to 3, 3 to 4, 5 to 5}\n{1 to 1, 2 to 2}\n{6 to 1}\n{9 to 1}\n",
        "",
    );
}

#[test]
fn a_stack_traverses_paths_longer_than_the_recursion_limit() {
    run(
        DEPTH_FIRST,
        &format!(
            "show lookup 200 in visit_order(1, {}) otherwise 0",
            chain(200)
        ),
        "{1 to 1, 2 to 2, 4 to 3, 3 to 4, 5 to 5}\n200\n",
        "",
    );
}

#[test]
fn tree_traversal_totals_sizes_and_measures_depth_for_any_subtree() {
    run(
        TREE,
        "show total_size(2, sizes, subfolders)\nshow levels(2, subfolders)\nshow total_size(5, sizes, subfolders)\nshow levels(5, subfolders)",
        "100\n3\n70\n2\n40\n1\n",
        "",
    );
}

#[test]
fn recursive_tree_traversal_stops_at_the_call_depth_limit() {
    run(
        TREE,
        &format!("show levels(1, {})", chain(128)),
        "100\n3\n128\n",
        "",
    );

    let call = "levels(subfolder, subfolders)";
    let (line, column) = TREE
        .lines()
        .enumerate()
        .find_map(|(index, text)| text.find(call).map(|offset| (index + 1, offset + 1)))
        .expect("the example calls levels recursively");
    run(
        TREE,
        &format!("show levels(1, {})", chain(129)),
        "100\n3\n",
        &format!("runtime error at {line}:{column}: function call depth exceeds 128\n"),
    );
}
