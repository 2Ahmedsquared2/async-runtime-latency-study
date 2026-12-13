// Runs the shell tests in tests/sh. Each one exits non-zero on failure.
use std::process::Command;

fn run(name: &str) {
    let out = Command::new("bash").arg(format!("tests/sh/{name}")).output().unwrap();
    assert!(out.status.success(), "{name} failed:\n{}\n{}",
        String::from_utf8_lossy(&out.stdout), String::from_utf8_lossy(&out.stderr));
}

#[test] fn runner_order() { run("runner_order.sh"); }
#[test] fn runner_matrix_cells() { run("runner_matrix_cells.sh"); }
#[test] fn env_capture_no_ids() { run("env_capture_no_ids.sh"); }
#[test] fn aws_run_terminates() { run("aws_run_terminates.sh"); }
#[test] fn knob_sweep_index() { run("knob_sweep_index.sh"); }
#[test] fn knob_sweep_skip_and_status() { run("knob_sweep_skip_and_status.sh"); }
#[test] fn knob_sweep_missing_binary() { run("knob_sweep_missing_binary.sh"); }
#[test] fn mini_summary() { run("mini_summary.sh"); }
#[test] fn mini_provenance() { run("mini_provenance.sh"); }
