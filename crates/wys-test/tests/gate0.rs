use wys_test::{fixtures_root, run_dir};

#[test]
fn harness() {
    run_dir(&fixtures_root().join("gate0"));
}
