use wys_test::{fixtures_root, run_dir};

#[test]
fn gate1() {
    run_dir(&fixtures_root().join("gate1"));
}
