// Runs the shell tests in tests/sh. Each one exits non-zero on failure.
use std::process::Command;

fn run(name: &str) {
    let out = Command::new("bash").arg(format!("tests/sh/{name}")).output().unwrap();
    assert!(out.status.success(), "{name} failed:\n{}\n{}",
        String::from_utf8_lossy(&out.stdout), String::from_utf8_lossy(&out.stderr));
}

// tests/round2_harness_test.sh is not in tests/sh. It runs from the repo root and leaves
// results/round2/r behind (a collect test writes there); remove it so the tree stays clean.
#[test] fn round2_harness() {
    let leftover = "results/round2/r";
    let _ = std::fs::remove_dir_all(leftover);
    let out = Command::new("bash").arg("tests/round2_harness_test.sh").output().unwrap();
    let _ = std::fs::remove_dir_all(leftover);
    assert!(out.status.success(), "round2_harness_test.sh failed:\n{}\n{}",
        String::from_utf8_lossy(&out.stdout), String::from_utf8_lossy(&out.stderr));
}

#[test] fn runner_order() { run("runner_order.sh"); }
#[test] fn runner_matrix_cells() { run("runner_matrix_cells.sh"); }
#[test] fn gate_runs_everything() { run("gate_runs_everything.sh"); }
#[test] fn env_capture_no_ids() { run("env_capture_no_ids.sh"); }
#[test] fn knob_sweep_index() { run("knob_sweep_index.sh"); }
#[test] fn knob_sweep_skip_and_status() { run("knob_sweep_skip_and_status.sh"); }
#[test] fn knob_sweep_missing_binary() { run("knob_sweep_missing_binary.sh"); }
#[test] fn round2_host_failures() { run("round2_host_failures.sh"); }
#[test] fn mini_summary() { run("mini_summary.sh"); }
#[test] fn mini_provenance() { run("mini_provenance.sh"); }
#[test] fn round2_launch_guards() { run("round2_launch_guards.sh"); }
#[test] fn no_addresses() { run("no_addresses.sh"); }
#[test] fn agents_md_sections() { run("agents_md_sections.sh"); }
