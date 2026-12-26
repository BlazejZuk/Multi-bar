//! The checks on what the whole program shares (G, L and List in src/base.rs): who may read and change it at the same time.
#![allow(non_snake_case, non_upper_case_globals)]
use rb::common::*;
use std::panic::{catch_unwind, AssertUnwindSafe};

/// A mistake is written into the log, which goes to an empty folder instead of that of the person who runs the tests
fn ownFolder() {
    let dir = std::env::temp_dir().join("RustyBar shared data tests");
    std::fs::create_dir_all(&dir).unwrap();
    std::env::set_var("RUSTYBAR_HOME", &dir);
}
/// Only a version for tests stops there, the finished program writes it down and goes on
fn stops(what: impl FnOnce()) -> bool { !cfg!(debug_assertions) || catch_unwind(AssertUnwindSafe(what)).is_err() }

#[test]
fn manyMayReadOrOneMayChange() {
    ownFolder();
    static numbers: G<Vec<i32>> = G::new(Vec::new());
    numbers.get().push(1);
    {
        let (a, b) = (numbers.get(), numbers.get());
        assert_eq!((a.len(), b[0]), (1, 1));
        assert!(stops(|| numbers.get().push(2)), "changed while two read it");
        assert!(stops(|| numbers.set(vec![])), "replaced while two read it");
    }
    {
        let mut a = numbers.get();
        a.push(3);
        assert!(stops(|| { let _ = numbers.get().len(); }), "read while somebody changes it");
        a.push(4);
    }
    if cfg!(debug_assertions) { assert_eq!(numbers.copy(), [1, 3, 4]); }
    numbers.get().clear(); // everybody gave it back
    assert!(numbers.take().is_empty());
}

#[test]
fn aValueStaysInItsThread() {
    ownFolder();
    static count: G<i32> = G::new(0);
    count.set(1);
    assert!(std::thread::spawn(|| stops(|| count.set(2))).join().unwrap(), "another thread's value");
    // A thread that has ended leaves its values to the next one
    static left: G<i32> = G::new(0);
    std::thread::spawn(|| left.set(5)).join().unwrap();
    assert_eq!(left.v(), 5);
}

#[test]
fn whoReadsAListKeepsItAsItWas() {
    static words: List<WString> = List::new();
    for t in ["one", "two", "three"] { words.push(w(t)); }
    let before = words.all();
    for word in &before { // as when a window closes while the bars look through them
        if **word == "one" { words.remove(0); words.change(|t| *t == "two", |t| t.push('!' as u16)); }
    }
    assert_eq!(before.iter().map(|t| t.to_string()).collect::<Vec<_>>(), ["one", "two", "three"]);
    assert_eq!(words.all().iter().map(|t| t.to_string()).collect::<Vec<_>>(), ["two!", "three"]);
    assert!(words.find(|t| *t == "one").is_none() && words.at(2).is_none());
    assert_eq!(words.changeAt(7, |t| t.clear()), None);
    assert!(words.keep(|t| *t != "three"));
    assert!(!words.keep(|_| true));
    assert_eq!(words.len(), 1);
}

#[test]
fn whatIsTakenOutIsMadeAgain() {
    static made: L<Vec<i32>> = L::new(|| vec![7]);
    made.get().push(8);
    assert_eq!(made.take(), [7, 8]);
    assert_eq!(*made.get(), [7]);
}
