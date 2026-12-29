#!/usr/bin/env bash
# Launcher of rounds 1 to 5, of the comparison between runtimes (cmp), and of throughput (tput), detached. Verbs:
#   plan (default)  print plan and cost; touches nothing
#   launch          start HOSTS instances (needs CONFIRM_LAUNCH=yes AND Ahmed's approval, AWS-1), write state, return
#   status          instance states, per-host DONE, budget summed across hosts; over budget -> teardown
#   collect         download every host block (s3://BUCKET/RUN_ID/host-<i>/) into results/round<ROUND>/RUN_ID/ (cmp: results/comparison/); an incomplete one goes to partial-host-<i>/ (exit 2);
#                   the number of hosts launched goes to hosts_launched there
#   teardown        terminate every instance tagged with RUN_ID
# Each host is one block: it runs the full randomized trial matrix and uploads under host-<i>.
# Env: AWS_REGION (launch, and teardown with no state file; a run keeps the region in its state file, and that one wins),
#      INSTANCE_PROFILE, RESULTS_BUCKET (best in AWS_REGION, see below), INSTANCE_TYPE (c7i.2xlarge, tput c7i.4xlarge; no other type is launched, in any round), HOURLY_USD (PLACEHOLDER 0.357, tput 0.714),
#      BUDGET_USD (15, total across hosts; registered 15 in rounds 3 to 5 and 20 in cmp; above 50 is refused in every round, whatever the page says), HOSTS (1), RUNS (10), RUST_VERSION (1.88.0), STATE_DIR (.round2), RUN_ID (status/collect/teardown)
#      ROUND (2; 1 = configs/round1/screening.trials, 3, 4 and 5 = configs/round<N>/trials, cmp = configs/comparison/trials, tput = configs/throughput/),
#      rounds 3, 4, 5 and cmp have registered numbers instead of the defaults here (registered, below; HOURLY_USD is one: 0.357), and a trials file that
#      scripts/round3_trials.py (round 3), scripts/finetune_trials.py (4, 5, cmp) must pass; with cmp and tput, host i gets SEED+i, so each host has its own order
#      ROUND1_REPORT, ROUND2_REPORT (launch of round 3 only): the committed VERDICTS.md of each round, as a path in the repository. The trials file and
#      configs/round3/decisions.md must be what scripts/round3_trials.py make writes from them
#      ROUND3_RUN (launch of round 4), ROUND4_RUN (launch of round 5): the folder of the run before it, collected and with its report; the trials file and
#      decisions.md must be what scripts/finetune_trials.py writes from it and the trials files of the rounds before (docs/feedback-rounds.md).
#      ROUND5_RUN (launch of cmp): the folder of the run of round 5, collected and with its report. The trials file and decisions.md beside it
#      must be what scripts/finetune_trials.py make-comparison --round5-run writes (scripts/finetune_trials.py check comparison checks the file) from it. Its run ids start art2-rcmp- (the host role uploads only under art2-r*).
#      cmp registers HOSTS 3 and BUDGET_USD 20, and needs configs/comparison/aa.trials (the A/A twins, written beside the trials file) as well.
#      ROUND=tput: TPUT_STAGE=t0|t1 and WORKLOADS one of echo64r, echo4kr. Trials configs/throughput/t0.trials or t1.trials. Registered: c7i.4xlarge,
#      HOSTS 2, BUDGET_USD 1.50 (t0) or 10 (t1), RUNS 5 (t0) or 10 (t1). Run ids art2-rtput-. plan: 40 s per mst run (t0, cal), 86 s per full run (t1). t1 needs a line for
#      the workload in configs/throughput/ladder. TPUT_STAGE=nagle (A20): nagle.trials, RUNS 20, BUDGET_USD 10, 92 s a run, else as t1. TPUT_STAGE=rounds (A23): rounds.trials, RUNS 20, BUDGET_USD 10, else as t0. TPUT_STAGE=rt2 (A22): rt2.trials, RUNS 20, BUDGET_USD 12.50, else as t1.
#      TPUT_STAGE=floor (docs/floor-profile.md): exploratory, on no registration page; floor.trials, echo64r only, RUNS 20, BUDGET_USD 8, as t0 and then 80 minutes for counts and profiles. TPUT_STAGE=cal (A14, before T0): t0.trials, WORKLOADS="echo64r echo4kr", HOSTS 1, RUNS 1, BUDGET_USD 0.55.
#      TPUT_STAGE=options (A26): options.trials, echo64r only, RUNS 20, BUDGET_USD 14, 95 s a run, else as nagle. A repeat needs SEED=3 or more.
#      TPUT_STAGE=joined (A28): joined.trials at five fixed rates, echo64r only, HOSTS 2, RUNS 20, BUDGET_USD 4, SEED 3 (hosts 3 and 4), 28 s a run, 151 minutes a host.
#      No other number of these is taken; another SEED of 3 or more is a DEVIATION line. launch prints the commit.
#      ROUND=rt2 (A22): RT2_STAGE=latency (RUNS 15, BUDGET_USD 16.90) or t2o (tick to order; RUNS 20, BUDGET_USD 8), HOSTS 3, both phases. Trials configs/rt2/<stage>.trials
#      and <stage>-aa.trials, checked by scripts/rt2_trials.py. Other numbers, times and workloads are DEVIATION lines, as in cmp. Run ids art2-rrt2-.
#      RT2_STAGE=rivals (A25): RUNS 15, BUDGET_USD 18.50, HOSTS 3, both phases. Refused when a host would have fewer than 30 minutes to spare. A repeat needs SEED=4 or more, a third launch 7 or more (only the first of the two is checked). launch prints the commit.
#      RT2_STAGE=helpers (A29): RUNS 30, BUDGET_USD 6, HOSTS 3, both phases, spawn wake echo64. Minutes to spare, SEED and commit as in rivals. launch needs scripts/helpers_verdict.py in the commit.
#      RT2_STAGE=p1 (docs/p1-registration.md): five hosts, each with type, prices, seed and minutes from configs/rt2/p1.hosts. RUNS 16, BUDGET_USD 46, us-east-1. No other number and no other region is taken.
#      launch needs its commit and the five it builds on main, and is refused after another launch of P1 unless the page has a dated line for that one (p1_first). Run ids art2-rp1-.
#      collect takes a host for finished when DONE begins with exit=0 and it sent each pass of its line in the table, or with exit=8 (its sweep ended itself in time) and it sent
#      the pass it was in and any before that. If that was the ordinary pass, it has no quiet pass, and scripts/p1_verdict.py counts it as lost. collect names the hosts that are not finished.
#      ROUND=order (exploratory, docs/order-burst.md): configs/order-burst/trials and idle-on.trials, c7i.4xlarge, HOSTS 2, RUNS 20, SEED 3, BUDGET_USD 20, MAX_RUN_MIN 730, one phase, no reboot. No other number is taken.
#      Three parts (scripts/order_run.sh): idle-on.trials with the idle states on, then plain and plain-held, then the rest. Each host stops after plain and plain-held when plain is not within its limit, and status then ends the other one (exit 4). Run ids art2-rorder-.
#      ROUND=timers (docs/many-timers.md): exploratory, on no registration page. HOSTS 2, one phase, RUNS 20 (BUDGET_USD 4) or, for the one repeat, 40 (6); no other
#      number and no other budget. The trials are in scripts/timers_run.sh. plan: 300 s a round. Run ids art2-rtimers-.
#      ROUND=wake (docs/remote-wake.md): exploratory, one build of rt2. configs/remote-wake/trials through scripts/wake_run.sh, c7i.4xlarge, HOSTS 2, one phase, RUNS 20,
#      BUDGET_USD 12. No other number is taken. Host i gets SEED+i; a repeat needs SEED=3 or more, so that no seed comes twice. Run ids art2-rwake-.
#      ROUND=next: the passes of configs/screening-next/passes (label|trials file|WORKLOADS|settings; docs/screening-next-registration.md).
#      HOSTS defaults to 2, MEASURE_S_timer1ms to 30, and there is one phase and no reboot: PHASES=2 is refused. plan prints one PASS line
#      per pass and the estimate, and is refused when the estimate does not fit MAX_RUN_MIN. launch: CONFIRM_LAUNCH=yes ROUND=next, after plan
#      PHASES (2; 1 = unpinned only, no reboot), MAX_RUN_MIN (on-box deadline, at most the budget's),
#      GIT_SHA (HEAD; must be on a branch of the repository the host clones, which must also be origin here), RETRY_S (10, whole seconds between teardown tries)
#      AWS_REGION, INSTANCE_PROFILE and RESULTS_BUCKET can also come from .env.aws (gitignored), one NAME=value per line, no quotes;
#      it may also hold AWS_ACCOUNT_ID, HOST_ADDRESSES and INSTANCE_IDS, which are not used here, and no other name. AWS_ENV_FILE names another file
#      passed to the host when set: MEASURE_S, MEASURE_S_timer1ms, MEASURE_S_timer100us (refused in ROUND=rt2 and order), WARMUP_S, WORKLOADS, SEED, and REPS_wake (ROUND=rt2 RT2_STAGE=main WORKLOADS=wake only)
#      RT2_STAGE=main and TPUT_STAGE=main are the round of A27, three launches: WORKLOADS=wake ($2.17), then the other five latency tests ($5.46) and the
#      throughput ($3.97), $11.60 together. The last two need WAKE_ANSWER, the file with "go on" that scripts/rt2_before_after.py --first wrote about the first
# A bucket in another region than AWS_REGION: the host and collect then rely on the aws CLI following S3's redirect to the
# bucket's region. Its fallback is HeadBucket, which the write-only role of the host may not call, so uploads can fail; the
# STARTED upload shows that before anything is built. Transfer between regions costs money. Not tested on AWS.
set -euo pipefail
cd "$(dirname "$0")/.."
VERB=${1:-plan}
TYPE=c7i.2xlarge RATE=0.357; [ "${ROUND:-}" != tput ] || TYPE=c7i.4xlarge RATE=0.714   # the registered type and its rate; tput: A14, twice the 2xlarge rate, a PLACEHOLDER until priced
case ${ROUND:-} in order|wake) TYPE=c7i.4xlarge RATE=0.714 ;; esac
INSTANCE_TYPE=${INSTANCE_TYPE:-$TYPE}   # another type is refused in every round, rounds 3, 4, 5 and cmp at the "one type, one rate" check in plan and launch below
case "$VERB:${ROUND:-2}" in plan:cmp|launch:cmp|plan:rt2|launch:rt2|plan:tput|launch:tput|plan:order|launch:order|plan:timers|launch:timers|plan:wake|launch:wake) ;; *) BUDGET_USD=${BUDGET_USD:-15} ;; esac   # plan and launch of cmp take 20, tput 0.55, 1.50 or 10, from `registered` below
# A number of the registration: used when NAME is not set, and named (after the checks below) when NAME is set to something else.
# A launch stops at such a line unless the registration page names it (as_registered).
DEVIATIONS=""
registered() { [ -n "${!1:-}" ] || printf -v "$1" %s "$2"; [ "${!1}" = "$2" ] || DEVIATIONS="${DEVIATIONS}DEVIATION from the registration, round $ROUND: $1=${!1} (registered: $2)"$'\n'; }
case "$VERB:${ROUND:-2}" in plan:[345]|launch:[345]|plan:cmp|launch:cmp)
  n=10; [ "$ROUND" != cmp ] || n=30
  h=2; b=15; [ "$ROUND" != cmp ] || { h=3; b=20; }   # cmp: 3 hosts (the A/A twins), $20 for the ~14.5 h forecast; rounds 3 to 5: $15. Another budget is a DEVIATION line
  registered BUDGET_USD $b
  registered RUNS $n; registered PHASES 2; registered HOSTS $h; registered WORKLOADS "spawn wake timer1ms echo64"; registered WARMUP_S 1
  registered MEASURE_S 10; registered MEASURE_S_timer1ms 30; registered MEASURE_S_timer100us 150; registered SEED 1; registered INSTANCE_TYPE c7i.2xlarge
  registered HOURLY_USD 0.357 ;;   # a hand-typed higher rate is a DEVIATION line; a lower one and another type are refused below, whatever the page says. The rate sets the deadline (MAX_RUN_MIN) and the budget guard: 0.05 would run ~120 h, ~$128 at the real rate
esac
REST="spawn timer1ms echo64 t2o-steady t2o-burst"   # A27: the tests of the second latency launch, as in scripts/rt2_before_after.py
# P1 (docs/p1-registration.md): its hosts differ, so type, prices, seed and minutes come from the table, and any other number is refused, whatever a page says
p1_stage() { [ "${ROUND:-}:${RT2_STAGE:-}" = rt2:p1 ]; }
p1_no() { echo "REFUSED: RT2_STAGE=p1: $1" >&2; exit 1; }
case "$VERB:${ROUND:-2}:${RT2_STAGE:-}" in plan:rt2:p1|launch:rt2:p1)
  [ "${BASH_VERSINFO[0]}" -ge 4 ] || p1_no "bash 4 or newer is needed: P1 is not tested with 3.2, the /bin/bash of macOS"
  for v in SEED HOURLY_USD MAX_RUN_MIN; do [ -z "${!v:-}" ] || p1_no "$v comes from configs/rt2/p1.hosts"; done
  [ "$INSTANCE_TYPE" = $TYPE ] || p1_no "INSTANCE_TYPE comes from configs/rt2/p1.hosts"
  for v in MEASURE_S_timer100us REPS_wake; do [ -z "${!v:-}" ] || p1_no "$v is not used"; done
  registered BUDGET_USD 46; registered RUNS 16; registered PHASES 2; registered HOSTS 5; registered WORKLOADS "spawn wake timer1ms echo64"; registered WARMUP_S 1
  registered MEASURE_S 10; registered MEASURE_S_timer1ms 30; registered RUST_VERSION 1.88.0
  [ -z "$DEVIATIONS" ] || { printf %s "$DEVIATIONS" >&2; p1_no "no other number is taken"; } ;;
plan:rt2:*|launch:rt2:*)   # A22
  case ${RT2_STAGE:-} in latency) n=15 b=16.90 w="spawn wake timer1ms echo64" ;; t2o) n=20 b=8 w="t2o-steady t2o-burst" ;;
    main) n=12; case ${WORKLOADS:-} in wake) b=2.17; registered REPS_wake 24 ;; "$REST") b=5.46 ;;   # A27: A24's numbers, 24 repeats of wake, and wake in a launch before the others
        *) echo "REFUSED: RT2_STAGE=main has two launches: WORKLOADS=wake, and after its answer WORKLOADS=\"$REST\"; not '${WORKLOADS:-}'" >&2; exit 1 ;; esac; w=$WORKLOADS ;;
    rivals) n=15 b=18.50 w="spawn wake timer1ms echo64" ;;   # A25
    helpers) n=30 b=6.00 w="spawn wake echo64" ;;   # A29
    *) echo "REFUSED: ROUND=rt2: RT2_STAGE=${RT2_STAGE:-} is not latency, t2o, main, rivals or helpers, nor p1" >&2; exit 1 ;; esac
  [ -z "${MEASURE_S_timer100us:-}" ] || { echo "REFUSED: ROUND=rt2: MEASURE_S_timer100us is set, and no stage has that test" >&2; exit 1; }
  # The first launch of either stage gives its hosts the seeds 1, 2 and 3
  case $RT2_STAGE:${SEED:-} in rivals:[0123]|helpers:[0123]) echo "REFUSED: ROUND=rt2: SEED=$SEED gives a host an order of runs that the first launch had (its hosts have 1, 2 and 3); a repeat takes 4 or more" >&2; exit 1 ;; esac
  case $RT2_STAGE in main|rivals|helpers) registered RUST_VERSION 1.88.0 ;; esac
  registered BUDGET_USD $b; registered RUNS $n; registered PHASES 2; registered HOSTS 3; registered WORKLOADS "$w"; registered WARMUP_S 1; registered MEASURE_S 10
  registered MEASURE_S_timer1ms 30; registered SEED "$(case $RT2_STAGE in (rivals|helpers) echo "${SEED:-1}" ;; (*) echo 1 ;; esac)"; registered INSTANCE_TYPE c7i.2xlarge; registered HOURLY_USD 0.357 ;;
esac
# order: not registered (exploratory), so no page can allow another number: order_ready refuses every one
case "$VERB:${ROUND:-2}" in plan:order|launch:order)
  registered BUDGET_USD 20; registered RUNS 20; registered PHASES 1; registered HOSTS 2; registered WORKLOADS "order-calm order-alone-10 order-alone-200 order-alone-64x10 order-alone-32x200 order-burst-8x10 order-burst-64x10 order-burst-32x200"
  registered WARMUP_S 1; registered MEASURE_S 11; registered SEED 3;   # the first run had 1 and 2
  registered INSTANCE_TYPE $TYPE; registered HOURLY_USD $RATE ;;
esac
# tput: HOSTS 2, BUDGET_USD 1.50 (t0) or 10 (t1), RUNS 5 (t0) or 10 (t1; 20 is a DEVIATION the registration page must name, with BUDGET_USD 20), one phase, c7i.4xlarge; cal: 1 host, $0.55, 1 run
case "$VERB:${ROUND:-2}" in plan:tput|launch:tput)
  n=5 h=2 b=1.50; case ${TPUT_STAGE:-} in t1) n=10 b=10; [ "${RUNS:-}" != 20 ] || b=20 ;; nagle|rounds) n=20 b=10 ;; rt2) n=20 b=12.50 ;; floor) n=20 b=8 ;; options) n=20 b=14 ;; joined) n=20 b=4; registered SEED 3 ;; cal) n=1 h=1 b=0.55 ;; esac
  [ "${TPUT_STAGE:-}" != main ] || { n=20; b=3.97; registered RUST_VERSION 1.88.0; registered SEED 1; }   # A27; A24 had 3.75. Its scorer takes seeds 1 and 2 only
  registered BUDGET_USD $b; registered RUNS $n; registered PHASES 1; registered HOSTS $h
  registered INSTANCE_TYPE $TYPE; registered HOURLY_USD $RATE ;;
esac
# timers and wake: only what is not set; fixed_ready refuses anything else
case "$VERB:${ROUND:-2}" in plan:timers|launch:timers|plan:wake|launch:wake)
  RUNS=${RUNS:-20}; HOSTS=${HOSTS:-2}; PHASES=${PHASES:-1}; case $ROUND:$RUNS in wake:*) CAP=12 ;; timers:40) CAP=6 ;; *) CAP=4 ;; esac; BUDGET_USD=${BUDGET_USD:-$CAP} ;;
esac
# next: the passes of configs/screening-next/passes, two hosts and the 30 s timer unless said otherwise
if [ "${ROUND:-}" = next ]; then HOSTS=${HOSTS:-2}; MEASURE_S_timer1ms=${MEASURE_S_timer1ms:-30}; fi
[ "${ROUND:-}:${RT2_STAGE:-}:${WORKLOADS:-}" = rt2:main:wake ] || REPS_wake=   # no other launch has repeats of its own for one test
RUNS=${RUNS:-10}; HOSTS=${HOSTS:-1}; STATE_DIR=${STATE_DIR:-.round2}; RETRY_S=${RETRY_S:-10}
# These values reach a root shell on the host through user-data: accept only the characters each one needs.
check() { local LC_ALL=C; [[ "${!1}" =~ ^$2$ ]] || { case $1 in RESULTS_BUCKET|AWS_REGION) echo "bad $1" >&2 ;; *) echo "bad $1: '${!1}'" >&2 ;; esac; exit 64; }; }   # those two can come from the private file
use_region() { [ -n "${AWS_REGION:-}" ] || return 0; check AWS_REGION '[a-z0-9-]{1,40}'; export AWS_REGION; }
# Private AWS values from a file of KEY=VALUE lines. The file is never run, a name set in the environment wins, and no
# message prints a value or a name that is not known, because output ends up in logs.
env_file() { local LC_ALL=C f=${AWS_ENV_FILE:-.env.aws} line k v n=0 seen=" " skip='^[[:space:]]*(#|$)'
  bad_file() { echo "REFUSED: AWS env file: $1" >&2; exit 64; }
  [ -e "$f" ] || [ -n "${AWS_ENV_FILE:-}" ] || return 0
  [ -r "$f" ] && [ ! -d "$f" ] || bad_file "cannot be read"
  # Credentials by name, also in a comment or in another format, or by shape: a key id, or 40 and more characters of base64.
  if grep -Eiq "(access_?key|secret|session_?token|security_?token)[a-z_]*[\"'[:space:]]*[=:]" "$f" ||
     grep -Eq '(^|[^A-Z0-9])(AKIA|ASIA)[A-Z0-9]{16}|[A-Za-z0-9/+]{40}' "$f"; then
    bad_file "it holds an access key, secret key or session token; take it out, credentials come from the AWS profile"
  fi
  while IFS= read -r line || [ -n "$line" ]; do
    n=$((n+1)); line=${line%$'\r'}; [[ ! "$line" =~ $skip ]] || continue
    k=${line%%=*}; v=${line#*=}
    case $k in
      AWS_REGION|INSTANCE_PROFILE|RESULTS_BUCKET|AWS_ACCOUNT_ID|HOST_ADDRESSES|INSTANCE_IDS) [ "$k" != "$line" ] || bad_file "line $n is not KEY=VALUE" ;;
      *) bad_file "line $n is not KEY=VALUE with a known name" ;;
    esac
    [[ "$seen" != *" $k "* ]] || bad_file "line $n gives $k again"
    seen="$seen$k "
    case $k in AWS_ACCOUNT_ID|HOST_ADDRESSES|INSTANCE_IDS) continue ;; esac   # kept there for people, not used here
    [[ "$v" =~ ^[A-Za-z0-9._+=,@-]*$ ]] || bad_file "line $n: $k has a character that is not allowed (no quotes, no spaces)"
    [ -z "$v" ] || [ -n "${!k+set}" ] || export "$k=$v"
  done < "$f"; }
env_file
check RETRY_S '[1-9][0-9]{0,2}'   # a sleep that fails would run the teardown tries with no wait between them
# The state file is read as data, never run: only the keys the launcher writes, one KEY=VALUE per line, blanks trimmed and one pair of quotes taken off.
# Any other line (a command, a comment) is skipped and the last line of a key wins. A RUN_ID line must be the run asked for.
# START, HOSTS, HOURLY_USD, BUDGET_USD and RESULTS_BUCKET are cleared first, so a line the file lacks stays empty (whatever the environment or the defaults said) and status counts it against the run. Older state files have no ROUND, PHASES or region: the region is then the environment's.
load_state() { : "${RUN_ID:?set RUN_ID}"; check RUN_ID '[A-Za-z0-9_-]+'; f="$STATE_DIR/$RUN_ID.state"; [ -f "$f" ] || { echo "no state $f" >&2; exit 1; }
  local LC_ALL=C _l _k _v; ROUND=2; PHASES=2; STATE_REGION=""
  for _k in START HOSTS HOURLY_USD BUDGET_USD RESULTS_BUCKET; do printf -v "$_k" %s ''; done   # always: the defaults above (HOSTS=1, BUDGET_USD=15) are for plan and launch, not for a run already started
  while IFS= read -r _l || [ -n "$_l" ]; do
    _l=${_l%$'\r'}; _l=${_l#"${_l%%[![:space:]]*}"}; _k=${_l%%=*}; _v=${_l#*=}; [ "$_k" != "$_l" ] || continue
    _v=${_v#"${_v%%[![:space:]]*}"}; _v=${_v%"${_v##*[![:space:]]}"}
    if [[ $_v =~ ^\"(.*)\"$ || $_v =~ ^\'(.*)\'$ ]]; then _v=${BASH_REMATCH[1]}; _v=${_v#"${_v%%[![:space:]]*}"}; _v=${_v%"${_v##*[![:space:]]}"}; fi
    case $_k in
      RUN_ID) [ "$_v" = "$RUN_ID" ] || { echo "REFUSED: $f names the run '$_v', not $RUN_ID" >&2; exit 64; } ;;
      START|HOSTS|HOURLY_USD|BUDGET_USD|RESULTS_BUCKET|AWS_REGION|ROUND|PHASES|RT2_STAGE) printf -v "$_k" '%s' "$_v"; [ "$_k" != AWS_REGION ] || STATE_REGION=$_v ;;
    esac
  done < "$f"
  use_region; }
# A run of P1 is in us-east-1 (p1_ready). $1 is the region that its state file names, and that one wins. Without one it is us-east-1, and another given
# one is refused, not shown: the answer there would be "nothing running" with five hosts up.
p1_region() { [[ $RUN_ID == art2-rp1-* ]] && [ -z "$1" ] || return 0
  [ "${AWS_REGION:-us-east-1}" = us-east-1 ] || { echo "REFUSED: $RUN_ID is a run of P1, which is in us-east-1 only, and AWS_REGION is another region" >&2; exit 64; }
  export AWS_REGION=us-east-1; }
# EC2 filter values take * and ?: let through only a run-id written below.
check_run_id() { check RUN_ID 'art2-(r[1-5]|rcmp|rnext|rrt2|rp1|rtput|rorder|rtimers|rwake)-[0-9]+-[0-9]+'; }   # rnext, rcmp and rtput, not next, cmp and tput: the host role may upload only under art2-r*
# ROUND -> DIR (results/<DIR>, also the version column), TRIALS, and the round in the run id. round2_user_data.sh has the same table.
round_files() { check ROUND '([1-5]|cmp|next|rt2|tput|order|timers|wake)'; DIR=round$ROUND; TRIALS=configs/round$ROUND/trials; RID=r$ROUND
  case $ROUND in 1) TRIALS=configs/round1/screening.trials ;; cmp) DIR=comparison; TRIALS=configs/comparison/trials; AA=configs/comparison/aa.trials; RID=rcmp ;;
    rt2) DIR=rt2-${RT2_STAGE:-latency}; TRIALS=configs/rt2/${RT2_STAGE:-latency}.trials; AA=configs/rt2/${RT2_STAGE:-latency}-aa.trials; RID=rrt2; ! p1_stage || RID=rp1 ;;
    next) DIR=screening-next; TRIALS=configs/screening-next/passes; RID=rnext ;;
    order) DIR=order-burst; TRIALS=configs/order-burst/trials; RID=rorder ;;
    timers) DIR=many-timers; TRIALS=scripts/timers_run.sh; RID=rtimers ;;
    wake) DIR=remote-wake; TRIALS=configs/remote-wake/trials; RID=rwake ;;
    tput) DIR=throughput; RID=rtput; TRIALS=configs/throughput/${TPUT_STAGE:-t0}.trials; [ "${TPUT_STAGE:-}" != cal ] || TRIALS=configs/throughput/t0.trials ;; esac
  # rounds 3, 4, 5 and cmp: the script that writes the trials file, its verb, what its check is told (KIND, then CHECK_MORE), and the decisions list
  DECISIONS=configs/$DIR/decisions.md; MAKER=scripts/finetune_trials.py MAKE=make-round$ROUND KIND=round$ROUND CHECK_MORE=(--round3-trials configs/round3/trials)
  case $ROUND in 3) MAKER=scripts/round3_trials.py MAKE=make KIND="" CHECK_MORE=() ;; 5) CHECK_MORE+=(--round4-trials configs/round4/trials) ;;
    cmp) MAKER=scripts/finetune_trials.py MAKE=make-comparison KIND=comparison CHECK_MORE=() ;; rt2) MAKER=scripts/rt2_trials.py MAKE=make KIND=${RT2_STAGE:-latency} CHECK_MORE=() ;; esac
  CHECKER=$MAKER; }
# Rounds 3, 4 and cmp: the trials file is written after the rounds before it are read, and the report needs its contrasts.
trials_ready() { local why name="round $ROUND" py=$MAKER chk=$CHECKER after="the rounds before it"; [ "$ROUND" != 3 ] || after="rounds 1 and 2"; [ "$ROUND" != cmp ] || name="the comparison (cmp)"
  no() { echo "REFUSED: $1" >&2; exit 1; }
  [ -f "$TRIALS" ] || no "$name has no trials file yet: write it with $py after $after are read ($TRIALS)"
  why=$(awk -F'|' '/^# contrast: / {sub(/^# contrast: /, ""); c[++k]=$0; next} $1=="" || /^#/ {next} {on[$1]; n++}
    END{ if(!n) {print "no active trial"; exit}
      if(!k) {print "no line \"# contrast: <trial>|<reference trial>\", which the report needs"; exit}
      for(i=1;i<=k;i++) { if(split(c[i],p,"|")!=2) {print "a contrast that is not <trial>|<reference trial>: " c[i]; exit}
        for(j=1;j<=2;j++) if(!(p[j] in on)) {print "a contrast with a name that is not an active trial: " p[j]; exit} } }' "$TRIALS")
  [ -z "$why" ] || no "$TRIALS has $why"
  [ "$ROUND" != cmp ] || [ -f "$AA" ] || no "$name has no $AA yet: $py $MAKE writes it beside $TRIALS"
  [ -f $chk ] || no "$chk is not there, and it has to check $TRIALS"
  python3 $chk check $KIND "$TRIALS" ${CHECK_MORE[@]+"${CHECK_MORE[@]}"} >&2 || no "$chk does not pass $TRIALS"; }
# Rounds 3, 4 and cmp, before the first aws call. The host measures the files of GIT_SHA, not the ones checked above, so each one that
# decides what is measured is the same here and there. Then the page of that commit has every DEVIATION line as a line of its own.
as_registered() { local f v n runs page=docs/round3-registration.md line more=($DECISIONS); FROM=()
  if [ "$ROUND" = 3 ]; then
    for v in ROUND1_REPORT ROUND2_REPORT; do [ -n "${!v:-}" ] || no "set $v to the path of the committed VERDICTS.md of that round"; done
    more+=("$ROUND1_REPORT" "$ROUND2_REPORT")
    FROM=(--round1-report "$ROUND1_REPORT" --round1-trials configs/round1/screening.trials --round2-report "$ROUND2_REPORT" --round2-trials configs/round2/trials)
  elif [ "$ROUND" != cmp ]; then   # 4 and 5: the run of the round before it, and the trials files that run measured
    v=ROUND$((ROUND-1))_RUN; [ -n "${!v:-}" ] || no "set $v to the folder of that run"
    FROM=(--round3-trials configs/round3/trials --round$((ROUND-1))-run "${!v}"); more+=($MAKER scripts/round4_trials.py configs/round3/trials)
    [ "$ROUND" = 4 ] || { FROM+=(--round4-trials configs/round4/trials); more+=(configs/round4/trials); }
  else   # cmp: the run of round 5 (compio's last round); the other runtimes' final setups come from the decisions lists of rounds 3 to 5
    v=ROUND5_RUN; [ -n "${!v:-}" ] || no "set $v to the folder of that run"
    FROM=(--round5-run "${!v}"); more+=($MAKER scripts/round4_trials.py configs/round3/trials configs/round4/trials configs/round5/trials)
    for f in configs/round{3,4,5}/decisions.md; do   # read only where there is one, here or in GIT_SHA
      if [ -e "$f" ] || git cat-file -e "$GIT_SHA:$f" 2>/dev/null; then more+=("$f"); fi; done
    # configs/screening-next/finals.md is looked up first; with it, the trials files of that folder are read for the trials it names (make-comparison hashes them into decisions.md)
    if [ -e configs/screening-next/finals.md ] || git cat-file -e "$GIT_SHA:configs/screening-next/finals.md" 2>/dev/null; then
      more+=(configs/screening-next/finals.md configs/screening-next/*.trials); fi
  fi
  [ "$ROUND" != cmp ] || more+=("$AA")
  for f in "$TRIALS" configs/round1/screening.trials configs/round2/trials configs/round3/incompatible scripts/round3_trials.py scripts/round2_verdict.py \
    scripts/round2_user_data.sh scripts/round2_launch.sh $page ${more[@]+"${more[@]}"}; do
    git show "$GIT_SHA:$f" 2>/dev/null | cmp -s - "$f" || { echo "REFUSED: $f is not the one in $GIT_SHA; commit and push it" >&2; exit 1; }
  done
  while IFS= read -r line; do
    [ -z "$line" ] || grep -qxF -- "$line" $page || { echo "REFUSED: $page does not name this: $line" >&2; exit 1; }
  done <<<"$DEVIATIONS"
  made_again; }
# The script that made the trials file runs again on the same reports or runs, and only the "Made by" line may differ. Text after the decisions
# list of round 3 is taken, because the registration adds numbers there. A subshell, so that its trap leaves the one of the launch alone.
made_again() ( py="$MAKER $MAKE"; by=$MAKER; [ "$ROUND" = 3 ] || by=$py; d=$(mktemp -d "${TMPDIR:-/tmp}/made.XXXXXX"); trap 'rm -rf "$d"' EXIT
  made_by() { LC_ALL=C sed 's|^\([#-]\) Made by '"$by"' at commit .*$|\1 Made by|' "$1"; }
  python3 $py ${FROM[@]+"${FROM[@]}"} --out "$d/trials" --decisions "$d/decisions" >&2 || no "$py does not take these reports"
  [ -f "$d/trials" ] && [ -f "$d/decisions" ] || no "$py writes no trials file from these reports"
  made_by "$d/trials" > "$d/want"; made_by "$TRIALS" > "$d/have"
  diff "$d/have" "$d/want" >&2 || no "$TRIALS is not what $py writes from these reports"
  made_by "$d/decisions" > "$d/want"; made_by $DECISIONS | awk -v n="$(wc -l < "$d/want")" -v r="$ROUND" 'r!="3" || NR<=n' > "$d/have"
  diff "$d/have" "$d/want" >&2 || no "$DECISIONS is not what $py writes from these reports" )
ids_by_tag() { aws ec2 describe-instances --filters "Name=tag:run-id,Values=$RUN_ID" \
  "Name=instance-state-name,Values=pending,running,stopping,stopped" --query 'Reservations[].Instances[].InstanceId' --output text; }
# Every message names the region: "nothing running" in the wrong one leaves the hosts running and paid for.
teardown() { local where=${AWS_REGION:-the AWS default region}
  ids=$(ids_by_tag) || { echo "DISCOVERY FAILED for run-id $RUN_ID in $where: cannot confirm teardown" >&2; return 1; }
  [ -n "$ids" ] && [ "$ids" != None ] || { echo "nothing running for $RUN_ID in $where"; return 0; }
  terminate $ids && echo "terminated $RUN_ID in $where"; }
# One id per call: EC2 refuses a whole call when it does not know one of the ids yet.
terminate() { local left="$*" id next
  for _ in 1 2 3 4 5; do
    next=""; for id in $left; do aws ec2 terminate-instances --instance-ids "$id" >/dev/null || next="$next $id"; done
    left=$next; [ -n "$left" ] || return 0; sleep "$RETRY_S"
  done
  echo "TERMINATE FAILED for run-id $RUN_ID:$left; end it by hand" >&2; return 1; }
# After a failed launch: end the ids we have, then look for a host whose id never came back. Tags show up late in
# EC2, so every lookup is made, also after one that found nothing.
# Nothing may stop this: not a second Ctrl-C, and not the message below when Ctrl-C has also ended the `tee` it goes to.
# The aws calls inherit the ignored signals.
undo_launch() { trap '' INT TERM HUP PIPE; local bad=0 ids looked
  echo "launch failed: tearing down $RUN_ID" >&2
  [ -z "$IDS" ] || terminate $IDS || bad=1
  for _ in 1 2 3 4 5; do
    looked=0; if ids=$(ids_by_tag); then looked=1; [ -z "$ids" ] || [ "$ids" = None ] || terminate $ids || bad=1; fi
    sleep "$RETRY_S"
  done
  [ $looked = 1 ] || { echo "TEARDOWN UNCONFIRMED for run-id $RUN_ID: the last tag lookup failed; check the console" >&2; bad=1; }
  return $bad; }
# B2: the host clones a fixed URL and checks GIT_SHA out, so it must be on a branch there now (asked of that URL itself:
# a local origin/* ref can outlive its branch). Also makes it the full SHA, which the host compares with.
on_origin() { local want=${GIT_SHA:-HEAD} url origin tips tip
  [ -e .git ] || { echo "REFUSED: not a git checkout, cannot check that the host can get the commit" >&2; exit 1; }
  url=$(sed -n 's/^ *git clone \(https:[^ ]*\) .*/\1/p' scripts/round2_user_data.sh)
  [[ "$url" =~ ^https://github\.com/[A-Za-z0-9._/-]+$ ]] || { echo "REFUSED: cannot read the clone URL in scripts/round2_user_data.sh" >&2; exit 1; }
  origin=$(git config --get remote.origin.url) || origin=""; origin=${origin%/}; origin=${origin%.git}
  case "$origin" in
    "$url"|"git@github.com:${url#https://github.com/}"|"ssh://git@github.com/${url#https://github.com/}") ;;
    *) echo "REFUSED: origin is not $url, which the host clones" >&2; exit 1 ;;   # does not print origin: it can hold a token
  esac
  GIT_SHA=$(git rev-parse --verify --quiet "$want^{commit}") || { echo "REFUSED: no commit $want in this checkout" >&2; exit 1; }
  tips=$(git ls-remote --heads "$url") || { echo "REFUSED: cannot read the branches of $url" >&2; exit 1; }
  while read -r tip _; do ! git merge-base --is-ancestor "$GIT_SHA" "$tip" 2>/dev/null || return 0; done <<<"$tips"
  echo "REFUSED: $GIT_SHA is on no branch of origin that this checkout knows; push it, or git fetch origin" >&2; exit 1; }
# A24, the stage main of rt2 and of tput: two commits of rt2 on one host. The commits stand in the script that builds them and nowhere else, and no setting changes them.
pair_stage() { case ${ROUND:-}:${RT2_STAGE:-}:${TPUT_STAGE:-} in rt2:main:*|tput:*:main) ;; *) return 1 ;; esac; }
pair_commits() { local LC_ALL=C c f=scripts/before_after_build.sh
  BEFORE=$(sed -n 's/^before=//p' $f) && AFTER=$(sed -n 's/^after=//p' $f) || { echo "REFUSED: $f cannot be read" >&2; exit 1; }
  for c in "$BEFORE" "$AFTER"; do [[ "$c" =~ ^[0-9a-f]{40}$ ]] || { echo "REFUSED: $f names no whole commit for before or for after: '$c'" >&2; exit 1; }; done
  [ "$BEFORE" != "$AFTER" ] || { echo "REFUSED: $f: before and after are the same commit" >&2; exit 1; }; }
# 40 zeros stand for a commit that is not on main yet: plan takes them, launch does not.
unnamed() { [[ ! "$AFTER" =~ [1-9a-f] ]]; }
# After on_origin, which has checked the URL. A commit of another branch is not enough here: only what was merged is compared.
pair_on_main() {
  ! unnamed || { echo "REFUSED: after is a placeholder; put the merge commit in scripts/before_after_build.sh, scripts/rt2_before_after.py and the table of A27" >&2; exit 1; }
  on_main "$BEFORE" "$AFTER"; }
on_main() { local c url tip   # each commit given is on main of the repository that the host clones
  url=$(sed -n 's/^ *git clone \(https:[^ ]*\) .*/\1/p' scripts/round2_user_data.sh)
  tip=$(git ls-remote "$url" refs/heads/main) || { echo "REFUSED: cannot read main of $url" >&2; exit 1; }
  tip=${tip%%[[:space:]]*}
  for c; do
    git merge-base --is-ancestor "$c" "$tip" 2>/dev/null || { echo "REFUSED: $c is not on main of origin, as far as this checkout knows; git fetch origin, or name a merged commit" >&2; exit 1; }
  done; }
# The host builds these two binaries and no other (round2_user_data.sh); in ROUND=order the trials run a third, order_burst, and in ROUND=wake only remote_wake. In the stage main it builds the pair and no other.
unbuilt() { local a=release b=release-mimalloc; ! pair_stage || { a=release-before; b=release-after; }
  awk -F'|' -v round="$ROUND" -v a="target/$a/async-runtime-latency" -v b="target/$b/async-runtime-latency" '$1=="" || /^#/ {next} round=="order" && $2=="target/release/order_burst" {next}
  round=="wake" {a=b="target/release/remote_wake"} $2!=a && $2!=b {
  print "binary not built on the host, " $1 ": " $2; bad=1} END{exit bad*2}' "$1" >&2; }
# $1 workloads, $2 trials file or pipe -> "<trials, without those that a "# only:" line keeps out of all of them> <seconds per host>". Same cells as knob_sweep.sh (uring-fixed: echo only; the rules of a
# "# only:" line, and one that is nearly such a line, or a file without a run, is refused with status 2) and the same defaults as it and round2_user_data.sh. Added up at the end, because such a line may stand after its trial.
estimate() { awk -F'|' -v wls="$1" -v w="${WARMUP_S:-1}" -v m="${MEASURE_S:-10}" -v t1="${MEASURE_S_timer1ms:-240}" \
  -v t100="${MEASURE_S_timer100us:-150}" -v k=$((PHASES*RUNS)) -v kw=$((PHASES*${REPS_wake:-$RUNS})) 'function no(line, why) {print "REFUSED: " line ": " why > "/dev/stderr"; bad=1}
  # the workloads of one line, separated by commas, into only[trial, workload]; or what is wrong with them
  function read_list(trial, text,  q, l, i) {l=split(text,q,",")
    for(i=1;i<=l;i++) {if(q[i]=="") return "an empty name between its commas"; if((trial,q[i]) in only) return q[i] " is in it twice"
      if(!(q[i] in known)) return q[i] " is not one of the workloads of this run and no other known one"; if(q[i] ~ /^order-burst-/) burst=1; only[trial,q[i]]=1}
    return ""}
  function wanted(j, test) {return name[j] in scoped ? (name[j],test) in only : !(burst && test ~ /^order-burst-/)}
  function refuses(j, test) {return rt[j]=="uring-fixed" && test!="echo64" && test!="echo4k"}
  BEGIN{c=split(wls,wl," "); l=split(wls " spawn wake timer1ms echo64 order-burst-32x200",q," "); for(i=1;i<=l;i++) known[q[i]]=1}
  tolower($0) ~ /^#+[ \t]*only([^a-z]|$)/ {if($0 ~ /^# only: [^| \t]+[|][^| \t]+$/) scope[++o]=$0; else no($0, "not of the form \"# only: trial|workload,workload\""); next}
  $1=="" || /^#/ {next} {n++; name[n]=$1; rt[n]=$3; here[$1]=1}
  END{for(j=1;j<=o;j++) {split(substr(scope[j],9),p,"|")
      if(!(p[1] in here)) no(scope[j], p[1] " is not a trial of this file"); else if(p[1] in scoped) no(scope[j], p[1] " has such a line already")
      else {scoped[p[1]]=1; why=read_list(p[1],p[2]); if(why!="") no(scope[j], why)}}
    if(bad) exit 2
    for(j=1;j<=n;j++) {in_any=0; for(i=1;i<=c;i++) if(wanted(j,wl[i])) {in_any=1; if(refuses(j,wl[i])) continue; cells++
      s+=(wl[i]=="wake"?kw:k)*(w+(wl[i]=="timer1ms"?t1:wl[i]=="timer100us"?t100:wl[i]=="order-calm"&&m+0?5:m))}   # order-*: as in order_run.sh; with MEASURE_S=0 a run counts as its warm-up
      trials+=in_any}
    if(!cells) {print "REFUSED: no trial of this file runs in " wls > "/dev/stderr"; exit 2}
    printf "%d %d\n",trials,s}' "$2"; }
# ROUND=next: read configs/screening-next/passes (label|trials file|WORKLOADS|settings) into PASSLINES, PASSFILES, N and EST_S, and refuse anything else.
#   The rule for a line of the passes file is the same one in run_passes of scripts/round2_user_data.sh, which exits 64 before the first pass: blank only when empty, a comment only when
#   its first character is #, so a line that starts with white space is refused; label aws-[a-z0-9-]+; trials file configs/screening-next/[a-z0-9-]+.trials; WORKLOADS words of
#   spawn wake timer1ms echo64; settings words of TRIAL_GRACE_S=<1 to 4 digits> and TUNE_ONLY=idle. Change one place and you change the other.
read_passes() { local line label tf wl st nn ss word='(TRIAL_GRACE_S=[0-9]{1,4}|TUNE_ONLY=idle)' wlw='(spawn|wake|timer1ms|echo64)' labels=" " d=configs/screening-next; PASSLINES=(); PASSFILES=("$TRIALS"); N=0; EST_S=0
  bad() { echo "REFUSED: $TRIALS, $1: $line" >&2; exit 1; }
  [ -f "$TRIALS" ] || { echo "REFUSED: $TRIALS is not there" >&2; exit 1; }
  while IFS= read -r line || [ -n "$line" ]; do
    case $line in ''|'#'*) continue ;; esac
    [[ ! "$line" =~ ^[[:space:]] ]] || bad "a line that starts with white space (a comment starts with # in the first column)"
    [[ "$line" =~ ^[^|]*\|[^|]*\|[^|]*\|[^|]*$ ]] || bad "a line that is not label|trials file|WORKLOADS|settings"
    IFS='|' read -r label tf wl st <<<"$line"
    [[ "$label" =~ ^aws-[a-z0-9-]+$ && "$labels" != *" $label "* ]] || bad "a label that is not new, or not aws- and lower-case letters, digits and -"
    labels="$labels$label "
    [[ "$tf" =~ ^configs/screening-next/[a-z0-9-]+[.]trials$ && -f "$tf" ]] || bad "a trials file that is not a *.trials file of $d, as a path from the repository root"
    [[ "$wl" =~ ^$wlw( $wlw)*$ ]] || bad "WORKLOADS that are not words of spawn, wake, timer1ms and echo64, one space apart"
    [[ "$st" =~ ^($word( $word)*)?$ ]] || bad "a setting that is not TRIAL_GRACE_S=<seconds> or TUNE_ONLY=idle"
    unbuilt "$tf"; PASSFILES+=("$tf")
    read -r nn ss < <(estimate "$wl" "$tf"); N=$((N+nn)); EST_S=$((EST_S+ss))
    PASSLINES+=("PASS label=$label trials_file=$tf trials=$nn workloads=\"$wl\" settings=\"$st\" est_s=$ss")
  done < "$TRIALS"
  [ ${#PASSLINES[@]} -gt 0 ] || { echo "REFUSED: $TRIALS has no pass" >&2; exit 1; }; }
# ROUND=next, before the first aws call: the host measures the files of GIT_SHA, so each one that decides what is measured is the same here and there.
next_registered() { local f
  for f in "${PASSFILES[@]}" scripts/round2_user_data.sh scripts/round2_launch.sh scripts/knob_sweep.sh scripts/round2_host_tune.sh; do
    git show "$GIT_SHA:$f" 2>/dev/null | cmp -s - "$f" || { echo "REFUSED: $f is not the one in $GIT_SHA; commit and push it" >&2; exit 1; }
  done; }
# ROUND=tput: TPUT_STAGE t0|t1, WORKLOADS one of echo64r echo4kr; t1 needs a ladder line for that workload. cal takes both workloads at once.
tput_ready() { local h=2 b=1.50; [ "${TPUT_STAGE:-}" != t1 ] || { b=10; [ "$RUNS" != 20 ] || b=20; }   # A17: 20 runs take twice the time
  case ${TPUT_STAGE:-}:${WORKLOADS:-} in
    nagle:echo64r|nagle:echo4kr|rounds:echo64r|rounds:echo4kr) b=10 ;;
    rt2:echo64r|rt2:echo4kr) b=12.50 ;;
    main:echo64r) b=3.97 ;;
    main:*) echo "REFUSED: ROUND=tput: WORKLOADS=${WORKLOADS:-} is not echo64r, the one workload of the stage main" >&2; exit 1 ;;
    floor:echo64r) b=8 ;;
    floor:*) echo "REFUSED: ROUND=tput: WORKLOADS=${WORKLOADS:-} is not echo64r, the one workload of floor" >&2; exit 1 ;;
    options:echo64r) b=14
      case ${SEED:-} in [012]) echo "REFUSED: ROUND=tput: SEED=$SEED gives a host an order of runs that the first launch had (its hosts have 1 and 2); a repeat takes 3 or more" >&2; exit 1 ;; esac ;;
    options:*) echo "REFUSED: ROUND=tput: WORKLOADS=${WORKLOADS:-} is not echo64r, the one workload of the stage options" >&2; exit 1 ;;
    joined:echo64r) b=4; local v
      case ${SEED:-} in [012]) echo "REFUSED: ROUND=tput: SEED=$SEED gives a host an order of runs that an earlier launch had (A26's hosts have 1 and 2)" >&2; exit 1 ;; esac
      # nobody watches this launch: another number is refused here, and no page line allows it. 151 min is what $4 gives two hosts
      for v in RUNS=20 HOSTS=2 BUDGET_USD=4 HOURLY_USD=$RATE MAX_RUN_MIN=151; do local k=${v%%=*}
        [ "${!k:-${v#*=}}" = "${v#*=}" ] || { echo "REFUSED: ROUND=tput: $k=${!k} is not the registered ${v#*=}" >&2; exit 1; }; done ;;
    joined:*) echo "REFUSED: ROUND=tput: WORKLOADS=${WORKLOADS:-} is not echo64r, the one workload of the stage joined" >&2; exit 1 ;;
    t0:echo64r|t0:echo4kr|t1:echo64r|t1:echo4kr) ;;
    cal:"echo64r echo4kr") h=1 b=0.55 ;;
    t0:*|t1:*|nagle:*|rounds:*|rt2:*) echo "REFUSED: ROUND=tput: WORKLOADS=${WORKLOADS:-} is not echo64r or echo4kr" >&2; exit 1 ;;
    cal:*) echo "REFUSED: ROUND=tput: WORKLOADS=${WORKLOADS:-} is not \"echo64r echo4kr\", which cal needs" >&2; exit 1 ;;
    *) echo "REFUSED: ROUND=tput: TPUT_STAGE=${TPUT_STAGE:-} is not cal, t0, t1, nagle, rounds, rt2, floor, options, joined or main" >&2; exit 1 ;; esac
  # not DEVIATION lines: no line on the registration page starts another number of hosts or lifts the cap
  [ "$HOSTS" = $h ] || { echo "REFUSED: ROUND=tput: HOSTS=$HOSTS is not the registered $h" >&2; exit 1; }
  awk -v b="$BUDGET_USD" -v m=$b 'BEGIN{exit !(b<=m)}' || { echo "REFUSED: ROUND=tput: BUDGET_USD=$BUDGET_USD is above the registered $b" >&2; exit 1; }
  [ -f "$TRIALS" ] || { echo "REFUSED: ROUND=tput has no trials file yet: $TRIALS" >&2; exit 1; }
  case $TPUT_STAGE in t1|nagle|rt2|options) tput_ladder "$WORKLOADS" >/dev/null ;; esac
  [ "$TPUT_STAGE" != main ] || { tput_ladder "$WORKLOADS" >/dev/null
    python3 scripts/rt2_trials.py check tput-main "$TRIALS" >&2 || { echo "REFUSED: ROUND=tput: scripts/rt2_trials.py does not pass $TRIALS" >&2; exit 1; }; }
  [ "$TPUT_STAGE" != rt2 ] || python3 scripts/rt2_trials.py check tput "$TRIALS" >&2 || { echo "REFUSED: ROUND=tput: scripts/rt2_trials.py does not pass $TRIALS" >&2; exit 1; }; }
# $1 workload -> the four rates, or refuse. A line is workload|rate,rate,rate,rate; comments and blanks are skipped.
tput_ladder() { local line rates=""
  [ -f configs/throughput/ladder ] || { echo "REFUSED: configs/throughput/ladder is not there" >&2; exit 1; }
  while IFS= read -r line || [ -n "$line" ]; do
    case $line in ''|'#'*) continue ;; esac
    [ "${line%%|*}" = "$1" ] || continue
    rates=${line#*|}; break
  done < configs/throughput/ladder
  [[ "$rates" =~ ^[1-9][0-9]*,[1-9][0-9]*,[1-9][0-9]*,[1-9][0-9]*$ ]] || { echo "REFUSED: configs/throughput/ladder has no line for $1" >&2; exit 1; }
  printf '%s\n' "$rates"; }
# $1 trials file, $2 seconds a run -> "<trials> <seconds per host>", over every workload of WORKLOADS
tput_estimate() { awk -F'|' -v k="$RUNS" -v s="$(($2*$(wc -w <<<"$WORKLOADS")))" '$1=="" || /^#/ {next} {n++} END{printf "%d %d\n", n, n*k*s}' "$1"; }
# ROUND=tput, before the first aws call: files of GIT_SHA, and every DEVIATION line on the registration page.
tput_registered() { local f line page=docs/round3-registration.md
  local a=""; case $TPUT_STAGE in nagle) a=A20 ;; rounds) a=A23 ;; rt2) a=A22 ;; main) a=A27 ;; options) a=A26 ;; joined) a=A28 ;; esac
  [ -z "$a" ] || grep -q "^## Amendment $a:" $page || { echo "REFUSED: $page has no Amendment $a, which TPUT_STAGE=$TPUT_STAGE needs" >&2; exit 1; }
  local more=(); [ "$TPUT_STAGE" != floor ] || more=(scripts/floor_run.sh scripts/floor_table.py scripts/perf_profile.sh scripts/perf_table.py scripts/one_launch.py)
  [ "$TPUT_STAGE" != options ] || more=(scripts/tput_verdict.py scripts/round2_verdict.py scripts/one_launch.py)
  [ "$TPUT_STAGE" != joined ] || more=(scripts/tput_fixed_verdict.py scripts/tput_verdict.py scripts/round2_verdict.py scripts/one_launch.py)
  for f in "$TRIALS" ${more[@]+"${more[@]}"} configs/throughput/ladder scripts/round2_tput_run.sh scripts/round2_user_data.sh scripts/round2_launch.sh scripts/round2_pick_cpus.sh $page; do
    git show "$GIT_SHA:$f" 2>/dev/null | cmp -s - "$f" || { echo "REFUSED: $f is not the one in $GIT_SHA; commit and push it" >&2; exit 1; }
  done
  # options and joined: the host builds GIT_SHA, so what is built must not be something else in this checkout, a new file included
  if [ "$TPUT_STAGE" = options ] || [ "$TPUT_STAGE" = joined ]; then local built=(src Cargo.toml Cargo.lock rust-toolchain.toml)
    git diff --quiet "$GIT_SHA" -- "${built[@]}" && [ -z "$(git ls-files --others --exclude-standard -- "${built[@]}")" ] ||
      { echo "REFUSED: src/ or a Cargo or toolchain file is not the one in $GIT_SHA; commit and push it" >&2; exit 1; }; fi
  while IFS= read -r line; do
    [ -z "$line" ] || grep -qxF -- "$line" $page || { echo "REFUSED: $page does not name this: $line" >&2; exit 1; }
  done <<<"$DEVIATIONS"; }
# A24, before the first aws call: the scripts that only the stage main uses, and what its scorer imports, are the ones of GIT_SHA too, for ROUND=rt2
# and for ROUND=tput. The two commits are the ones in the table of A27, the second run of A24's round (rt2_registered and tput_registered compare the page with GIT_SHA).
pair_registered() { local f named page=docs/round3-registration.md
  for f in scripts/before_after_build.sh scripts/built_from.sh scripts/rt2_before_after.py scripts/rt2_trials.py scripts/tput_verdict.py scripts/round2_verdict.py scripts/one_launch.py; do
    git show "$GIT_SHA:$f" 2>/dev/null | cmp -s - "$f" || { echo "REFUSED: $f is not the one in $GIT_SHA; commit and push it" >&2; exit 1; }
  done
  grep -q "^## Amendment A27:" $page || { echo "REFUSED: $page has no Amendment A27, which the stage main needs" >&2; exit 1; }
  named=$(awk -F'|' '/^## /{on=/^## Amendment A27:/} on && ($2==" `before` " || $2==" `after` ") {gsub(/[ `]/, "", $3); print $3}' $page)
  [ "$named" = "$BEFORE"$'\n'"$AFTER" ] || { echo "REFUSED: $BEFORE (before) and $AFTER (after) are not the two that Amendment A27 of $page names" >&2; exit 1; }
  [ "$ROUND:${WORKLOADS:-}" = rt2:wake ] || wake_answered; }
# A27, before the first aws call of its second and third launch: the scorer has judged the launch of wake and wrote "go on" (rt2_before_after.py --first). The
# file has to be about a launch of wake that was started from this STATE_DIR, on a commit from which GIT_SHA differs in docs/ only (a dated line on the page).
wake_answered() { local LC_ALL=C no="REFUSED: WAKE_ANSWER:" a id c
  [ -n "${WAKE_ANSWER:-}" ] && [ -f "$WAKE_ANSWER" ] && [ -r "$WAKE_ANSWER" ] || { echo "$no this launch needs the file that scripts/rt2_before_after.py --amendment A27 --first wrote for the launch of wake" >&2; exit 1; }
  a=$(cat "$WAKE_ANSWER")
  [[ "$a" =~ ^answer=(go\ on|stop|rehearsal)$'\n'run_id=(art2-rrt2-[0-9]+-[0-9]+|unknown)$'\n'commit=([0-9a-f]{40}|unknown)$ ]] || { echo "$no the file is not an answer of the scorer" >&2; exit 1; }
  id=${BASH_REMATCH[2]} c=${BASH_REMATCH[3]}
  [ "${BASH_REMATCH[1]}" = "go on" ] || { echo "$no the answer is ${BASH_REMATCH[1]}, not go on: nothing more of this round is launched" >&2; exit 1; }
  grep -qx "A27_LAUNCH=wake" "$STATE_DIR/$id.state" 2>/dev/null || { echo "$no $id is not a launch of wake that was started from here" >&2; exit 1; }
  git diff --quiet "$c" "$GIT_SHA" -- . ':(exclude)docs' 2>/dev/null || { echo "$no it is about commit $c, and $GIT_SHA differs from that in more than docs/, or this checkout does not know it" >&2; exit 1; }; }
# ROUND=rt2 (A22, A27 for the stage main, A25 for rivals and A29 for helpers). Not DEVIATION lines: no line on the registration page adds a host or lifts the cap.
rt2_ready() { local b=16.90; case $RT2_STAGE:$WORKLOADS in t2o:*) b=8 ;; main:wake) b=2.17 ;; main:*) b=5.46 ;; rivals:*) b=18.50 ;; helpers:*) b=6.00 ;; esac
  [ "$HOSTS" = 3 ] || { echo "REFUSED: ROUND=rt2: HOSTS=$HOSTS is not the registered 3" >&2; exit 1; }
  awk -v b="$BUDGET_USD" -v m=$b 'BEGIN{exit !(b<=m)}' || { echo "REFUSED: ROUND=rt2: BUDGET_USD=$BUDGET_USD is above the registered $b" >&2; exit 1; }; }
# The hosts of P1 from configs/rt2/p1.hosts, which has to be the table at the end of its page -> P1_HOSTS, a line each. P1_EST and P1_LIMIT: USD an hour of all of them
# together, as estimated and at most. No 10% off as in the other rounds: the page gives a host 1,440 minutes, and that long at the limit prices has to fit the budget.
# The prices are those of us-east-1, so launch takes no other region, and plan none that is set. A run that is there keeps its own (status, collect, teardown).
p1_ready() { local tab line page=docs/p1-registration.md; P1_HOSTS=()
  [ "${AWS_REGION:-us-east-1}" = us-east-1 ] || p1_no "AWS_REGION is not us-east-1, and the prices of configs/rt2/p1.hosts are those of us-east-1"
  tab=$(scripts/p1_host.sh table) && [ "$tab" = "$(awk '/^## /{on=($0=="## The hosts, line by line")} on && /^[0-9]+[|]/' $page)" ] ||
    { echo "REFUSED: configs/rt2/p1.hosts is not the table at the end of $page" >&2; exit 1; }
  while IFS= read -r line; do   # the fields go into the lines that a root shell reads
    [[ "$line" =~ ^${#P1_HOSTS[@]}\|[a-z0-9]{2,8}[.][a-z0-9]{2,10}\|[0-9A-Z]{4,8}(\|0[.][0-9]{1,5}){2}\|[1-9][0-9]{0,4}\|1440\|ordinary,quiet\|(off|none)$ ]] ||
      p1_no "line ${#P1_HOSTS[@]} of configs/rt2/p1.hosts is not <index>|<type>|<CPU>|<USD>|<USD>|<seed>|1440|ordinary,quiet|<off or none>"
    [[ "$line" != *"|none" || "$line" == *"|c6a.2xlarge|7R13|"* ]] || p1_no "line ${#P1_HOSTS[@]} of configs/rt2/p1.hosts: only a c6a.2xlarge with a 7R13 can have none"
    P1_HOSTS+=("$line"); done <<<"$tab"
  [ ${#P1_HOSTS[@]} = "$HOSTS" ] || p1_no "configs/rt2/p1.hosts has ${#P1_HOSTS[@]} hosts and not the registered $HOSTS"
  read -r P1_EST P1_LIMIT < <(awk -F'|' '{e+=$4; l+=$5} END{printf "%.5f %.5f\n", e, l}' <<<"$tab")
  MAX_RUN_MIN=1440; P1_MOST=$(awk -v r="$P1_LIMIT" -v m=$MAX_RUN_MIN 'BEGIN{printf "%.2f", r*m/60}')
  awk -v r="$P1_LIMIT" -v m=$MAX_RUN_MIN -v b="$BUDGET_USD" 'BEGIN{exit !(r*m/60<=b)}' || p1_no "$HOSTS hosts can cost \$$P1_MOST by their deadline, more than \$$BUDGET_USD"; }
# Each run takes 2.11 s more than its warm-up and measuring, the six builds 25 minutes, and the order cell 30.
p1_plan() { local n s on os h i type cpu est lim seed min passes idle
  read -r n s < <(WARMUP_S=1 MEASURE_S=0 MEASURE_S_timer1ms=0 estimate "$WORKLOADS" "$TRIALS")
  read -r on os < <(PHASES=1 WARMUP_S=1 MEASURE_S=0 estimate order-burst-32x200 "$TRIALS")
  echo "PLAN run_id=$RUN_ID hosts=$HOSTS blocks=$RUNS passes=$PHASES limit=\$$(printf %.2f "$BUDGET_USD") total"
  for h in "${P1_HOSTS[@]}"; do IFS='|' read -r i type cpu est lim seed min passes idle <<<"$h"
    echo "HOST $i type=$type cpu=$cpu seed=$seed estimate=\$$est/h limit=\$$lim/h max_run_min=$min passes=$passes idle_states=$idle"; done
  awk -v f="$TRIALS" -v n=$((n+on)) -v s="$EST_S" -v k="$s" -v o="$os" -v r="$P1_EST" 'BEGIN{m=(s+k*2.11)/60+55
    printf "ESTIMATE trials_file=%s trials=%d runs_per_host=%d expected_min=%.0f with the builds and the order cell, est_cost_usd=%.2f\n", f, n, k+o, m, m/60*r}'
  echo "LIMIT at most \$$P1_MOST when all $HOSTS hosts run to their deadline at the limit prices, budget \$$(printf %.2f "$BUDGET_USD")"
  echo "DISK $P1_DISK_GB GB gp3 for each host, deleted with it: about \$0.26 for all $HOSTS in 24 hours, in neither sum above"; }
P1_DISK_GB=20   # the image has 8, of which 6.6 are free before the toolchain, six builds and the records of two passes
# What the hosts of P1 run and what will score them is what the launch commit has, and that commit and the five others they build are on main.
p1_registered() { local f commits
  for f in docs/p1-registration.md "$TRIALS" configs/rt2/p1.hosts scripts/{rt2_trials,p1_verdict,latency_tables,one_launch,round2_verdict,rt2_next_verdict,round2_unpack}.py \
    scripts/{p1_host,p1_build,built_from,knob_sweep,host_state,cpu_state,round2_host_tune,round2_pick_cpus,round2_user_data,round2_launch,round2_budget_guard}.sh; do
    git show "$GIT_SHA:$f" 2>/dev/null | cmp -s - "$f" || { echo "REFUSED: $f is not the one in $GIT_SHA; commit and push it" >&2; exit 1; }
  done
  same_source
  commits=$(scripts/p1_build.sh list | cut -d'|' -f2) && [ "$(grep -cxE '[0-9a-f]{40}' <<<"$commits")" = 5 ] || p1_no "scripts/p1_build.sh does not list five commits"
  on_main "$GIT_SHA" $commits; }
# One launch. Another one needs, for each run before it, a line on the page: "Added on <date>: another launch after <run id>, which had the seeds <five>.", and a table
# with none of those seeds. The runs before it are those of the state folder and of the bucket. Whatever cannot be read is a refusal, and so is a host of P1 that is up.
p1_first() { local up said n id line seed page=docs/p1-registration.md ids=() dir=$STATE_DIR seeds
  seeds=" $(printf '%s\n' "${P1_HOSTS[@]}" | cut -d'|' -f6 | tr '\n' ' ')"
  up=$(RUN_ID='art2-rp1-*' ids_by_tag) || p1_no "cannot tell whether hosts of another launch are up"
  [ -z "$up" ] || [ "$up" = None ] || p1_no "hosts of another launch are up; end them with teardown first"
  # --no-paginate: only the plain answer has KeyCount, which tells an empty bucket from an answer that cannot be read. With the delimiter it counts the run folders.
  said=$(aws s3api list-objects-v2 --bucket "$RESULTS_BUCKET" --prefix art2-rp1- --delimiter / --no-paginate \
    --query '[[to_string(KeyCount)], CommonPrefixes[].Prefix][]' --output text) || p1_no "the bucket cannot be listed, so an earlier launch cannot be ruled out"
  read -r n said <<<"$(tr '\t\n' '  ' <<<"$said")"
  for id in $said; do [ "$id" = None ] || ids+=("${id%/}"); done
  [[ $n =~ ^[0-9]{1,3}$ ]] && [ "$n" = ${#ids[@]} ] || p1_no "the listing of the bucket cannot be read, so an earlier launch cannot be ruled out"
  [ ! -e "$dir" ] || { [ -d "$dir" ] && [ -r "$dir" ] && [ -x "$dir" ]; } || p1_no "the state folder $dir cannot be read"
  for id in "$dir"/art2-rp1-*; do [ ! -e "$id" ] || { id=${id##*/}; ids+=("${id%.state}"); }; done
  for id in ${ids[@]+"${ids[@]}"}; do
    [[ $id =~ ^art2-rp1-[0-9]+-[0-9]+$ ]] || p1_no "an earlier launch left something that is no run id"
    line=$(grep -m1 -E "^Added on 20[0-9]{2}-[0-9]{2}-[0-9]{2}: another launch after $id, which had the seeds( [0-9]+){5}[.]" $page) ||
      p1_no "$id was launched before, and $page has no dated line for another launch after it"
    line=${line#*which had the seeds }
    for seed in ${line%%.*}; do
      [[ $seeds != *" $seed "* ]] || p1_no "another launch needs new seeds, and $id had $seed"; done
  done; }
# What collect asks of each host: its passes, from the table of this checkout.
p1_passes() { local tab n passes f=configs/rt2/p1.hosts; P1_PASSES=()
  p1_stage || p1_no "the state file of $RUN_ID is not one of P1"
  tab=$(scripts/p1_host.sh table) || p1_no "$f cannot be read"
  while IFS='|' read -r n _ _ _ _ _ _ passes _; do
    [ "$n" = ${#P1_PASSES[@]} ] && [[ $passes =~ ^(ordinary,quiet|ordinary|quiet)$ ]] || p1_no "line ${#P1_PASSES[@]} of $f has another index or no such passes"
    P1_PASSES+=("$passes"); done <<<"$tab"
  [ ${#P1_PASSES[@]} = "$HOSTS" ] || p1_no "$f has ${#P1_PASSES[@]} hosts, and $HOSTS were launched"; }
# Host $1, downloaded into $stg. Sets need, the files it has to have, and ok=0 when the first line of DONE does not say that it is finished.
# exit=8: its sweep ended itself before the deadline. What it has then is in results.tgz, which gets the name of its pass here, because round2_unpack.py takes phase*.tgz only.
p1_sent() { local first="" as=phase1
  need="DONE phase1.tgz phase2.tgz"; [ "${P1_PASSES[$1]}" != ordinary ] || need="DONE phase1.tgz"
  [ -f "$stg/DONE" ] || return 0   # collect says MISSING DONE
  IFS= read -r first < "$stg/DONE" || true
  case $first in
    exit=0) ;;
    exit=8) [ ! -e "$stg/phase1.tgz" ] || as=phase2
      if [ -s "$stg/results.tgz" ] && [ ! -e "$stg/phase2.tgz" ] && [[ " $need " == *" $as.tgz "* ]]; then
        mv "$stg/results.tgz" "$stg/$as.tgz"; need="DONE phase1.tgz $as.tgz"
        echo "host-$1: its sweep ended itself before the deadline (exit=8); results.tgz is $as.tgz here"
      else ok=0; echo "host-$1: exit=8, and its tarballs do not show in which pass" >&2; fi ;;
    exit=[0-9]|exit=[0-9][0-9]|exit=[0-9][0-9][0-9]) ok=0; echo "host-$1: DONE says $first" >&2 ;;
    *) ok=0; echo "host-$1: DONE does not begin with an exit status" >&2 ;;
  esac; }
# ROUND=order (docs/order-burst.md): exactly the numbers above, and the files of GIT_SHA.
order_ready() { [ -z "$DEVIATIONS" ] || { printf %s "$DEVIATIONS" >&2; echo "REFUSED: ROUND=order takes no other numbers" >&2; exit 1; }
  for v in "${!MEASURE_S_order_@}" MEASURE_S_timer1ms MEASURE_S_timer100us; do [ -z "${!v:-}" ] || { echo "REFUSED: ROUND=order: $v is fixed" >&2; exit 1; }; done
  # A shorter limit passes the check of the estimate and leaves no time for the build; the budget alone would give 756.
  MAX_RUN_MIN=${MAX_RUN_MIN:-730}; [ "$MAX_RUN_MIN" = 730 ] || { echo "REFUSED: ROUND=order: MAX_RUN_MIN is fixed" >&2; exit 1; }
  [ "$RUST_VERSION" = 1.88.0 ] || { echo "REFUSED: ROUND=order: RUST_VERSION is fixed" >&2; exit 1; }
  IDLE_ON=${TRIALS%/*}/idle-on.trials   # part A, as in order_run.sh
  for v in "$TRIALS" "$IDLE_ON"; do [ -f "$v" ] || { echo "REFUSED: $v is not there" >&2; exit 1; }; done; }
# $1 trials file or pipe -> A: seconds of part A; T: trials of $1; S: seconds of both. With WARMUP_S=1 MEASURE_S=0 they are runs. Not in a subshell: a refusal ends the plan.
order_estimate() { read -r _ A < <(estimate "order-calm order-alone-10" "$IDLE_ON"); read -r T S < <(estimate "$WLS" "$1"); S=$((A+S)); }
# What a run costs that stops after the first stage, measured the same way as the whole, and what a host needs for all: 2.1 s more for each run, and 30 minutes of build.
order_stages() { order_estimate <(scripts/order_run.sh first "$TRIALS")
  echo "STAGES idle states on, then first: trials=$T est_s_per_host=$S est_cost_usd=$(awk -v s="$S" -v h="$HOSTS" -v r="$HOURLY_USD" 'BEGIN{printf "%.2f",h*s/3600*r}'); the other $((N-T)) trials run only if plain is within 1.5 times its control"
  WARMUP_S=1 MEASURE_S=0 order_estimate "$TRIALS"
  echo "RUNS a host: $S, of these $A with the idle states on; expected_min=$(((EST_S + S*21/10 + 1800 + 59) / 60)) with the build, max_run_min=$MAX_RUN_MIN"; }
# One host that stops decides the run, because plain is not within its limit, had no queue or no figure, or because of its idle states or its order of runs. So the
# other one is not paid for any longer. Only when the first has sent everything (DONE)
# and the other has its own answer (STAGE1), or has ended.
order_stopped() { local i s d stop=0 wait=0
  for ((i=0; i<HOSTS; i++)); do
    s=$(aws s3 cp "s3://$RESULTS_BUCKET/$RUN_ID/host-$i/STAGE1" - 2>/dev/null) || s=""
    d=0; ! aws s3 ls "s3://$RESULTS_BUCKET/$RUN_ID/host-$i/DONE" >/dev/null 2>&1 || d=1
    echo "host-$i first stage: ${s:-no answer yet}"
    case $s in "stop: "*) stop=1; [ $d = 1 ] || wait=1 ;; "go on: "*) ;;
      *) if [ $d = 1 ]; then echo "WARNING: host-$i is done and has no readable answer of its first stage (STAGE1); see its DONE and FAILED. The other host goes on" >&2; else wait=1; fi ;; esac
  done
  [ $stop = 1 ] && [ $wait = 0 ] || return 0
  echo "stopped after the first stage: tearing down"; teardown; exit 4; }
order_committed() { local f
  for f in "$TRIALS" "$IDLE_ON" scripts/order_run.sh scripts/cpu_state.sh scripts/round2_host_tune.sh scripts/order_burst_table.py scripts/round2_verdict.py scripts/knob_sweep.sh scripts/round2_user_data.sh scripts/round2_launch.sh docs/order-burst.md; do
    git show "$GIT_SHA:$f" 2>/dev/null | cmp -s - "$f" || { echo "REFUSED: $f is not the one in $GIT_SHA; commit and push it" >&2; exit 1; }
  done; }
rt2_registered() { local f line more=() a=A22 page=docs/round3-registration.md
  ! pair_stage || a=A27
  case $RT2_STAGE in rivals) a=A25 ;; helpers) a=A29 more=(scripts/helpers_verdict.py) ;; esac   # A29: its rule is fixed before the run
  grep -q "^## Amendment $a:" $page || { echo "REFUSED: $page has no Amendment $a, which ROUND=rt2 RT2_STAGE=$RT2_STAGE needs" >&2; exit 1; }
  for f in "$TRIALS" "$AA" scripts/rt2_trials.py scripts/round2_verdict.py scripts/knob_sweep.sh scripts/round2_host_tune.sh scripts/round2_pick_cpus.sh scripts/round2_user_data.sh scripts/round2_launch.sh $page ${more[@]+"${more[@]}"}; do
    git show "$GIT_SHA:$f" 2>/dev/null | cmp -s - "$f" || { echo "REFUSED: $f is not the one in $GIT_SHA; commit and push it" >&2; exit 1; }
  done
  while IFS= read -r line; do
    [ -z "$line" ] || grep -qxF -- "$line" $page || { echo "REFUSED: $page does not name this: $line" >&2; exit 1; }
  done <<<"$DEVIATIONS"; }
# The stages rivals (A25) and helpers (A29): their hosts build what this checkout holds, and they need 30 minutes to spare
own_source() { case $ROUND:${RT2_STAGE:-} in rt2:rivals|rt2:helpers) ;; *) return 1 ;; esac; }
# A25 and A29: the hosts build GIT_SHA, so what is built must not be something else in this checkout, a new file included
same_source() { local built=(src Cargo.toml Cargo.lock rust-toolchain.toml)
  git diff --quiet "$GIT_SHA" -- "${built[@]}" && [ -z "$(git ls-files --others --exclude-standard -- "${built[@]}")" ] ||
    { echo "REFUSED: src/ or a Cargo or toolchain file is not the one in $GIT_SHA; commit and push it" >&2; exit 1; }; }
# ROUND=timers and ROUND=wake: another type and another rate are refused below, as in rounds 1, 2 and next
fixed_ready() { local v no="REFUSED: ROUND=$ROUND:" or=""; [ "$ROUND" != timers ] || or=", or 40 for the repeat"
  case $ROUND:$RUNS in timers:20) v=302 ;; timers:40|wake:20) v=453 ;; *) echo "$no RUNS=$RUNS is not 20$or" >&2; exit 1 ;; esac
  [ "$HOSTS" = 2 ] || { echo "$no HOSTS=$HOSTS is not 2" >&2; exit 1; }
  [ "$PHASES" = 1 ] || { echo "$no PHASES=$PHASES is not 1" >&2; exit 1; }
  # as in ROUND=order: a shorter limit leaves no time for the build, and a lower budget shortens it too. The minutes above are what the budgets allow.
  [ "$BUDGET_USD" = $CAP ] || { echo "$no BUDGET_USD=$BUDGET_USD is not $CAP" >&2; exit 1; }
  [ "${MAX_RUN_MIN:-$v}" = $v ] || { echo "$no MAX_RUN_MIN is fixed" >&2; exit 1; }
  [ "$RUST_VERSION" = 1.88.0 ] || { echo "$no RUST_VERSION is fixed" >&2; exit 1; }
  for v in WORKLOADS WARMUP_S MEASURE_S MEASURE_S_timer1ms MEASURE_S_timer100us; do
    [ -z "${!v:-}" ] || { echo "$no $v is fixed in scripts/${ROUND}_run.sh" >&2; exit 1; }
  done; }
fixed_committed() { local f more=(scripts/many_timers_table.py scripts/one_launch.py docs/many-timers.md)
  [ "$ROUND" = timers ] || more=("$TRIALS" scripts/knob_sweep.sh scripts/remote_wake_table.py docs/remote-wake.md)
  for f in scripts/${ROUND}_run.sh scripts/cpu_state.sh scripts/round2_verdict.py scripts/round2_user_data.sh scripts/round2_launch.sh scripts/round2_pick_cpus.sh "${more[@]}"; do
    git show "$GIT_SHA:$f" 2>/dev/null | cmp -s - "$f" || { echo "REFUSED: $f is not the one in $GIT_SHA; commit and push it" >&2; exit 1; }
  done; }
case "$VERB" in
  plan|launch)
    ROUND=${ROUND:-2}
    # next has one phase and no reboot: its passes run one after the other, so there is no second, pinned phase
    if [ "$ROUND" = next ]; then PHASES=${PHASES:-1}; [ "$PHASES" = 1 ] || { echo "REFUSED: ROUND=next has one phase; PHASES=$PHASES is not allowed" >&2; exit 1; }
    fi
    if [ "$ROUND" = tput ]; then PHASES=${PHASES:-1}; [ "$PHASES" = 1 ] || { echo "REFUSED: ROUND=tput has one phase; PHASES=$PHASES is not allowed" >&2; exit 1; }
    fi
    PHASES=${PHASES:-2}; POS='[1-9][0-9]{0,5}'; PASS=""
    round_files; check PHASES '[12]'; check RUNS "$POS"; check HOSTS "$POS"; RUST_VERSION=${RUST_VERSION:-1.88.0}
    [ "$ROUND" != tput ] || { tput_ready; PASS="$PASS TPUT_STAGE='$TPUT_STAGE'"; }
    [ "$ROUND" != rt2 ] || { if p1_stage; then p1_ready; else rt2_ready; fi; PASS="$PASS RT2_STAGE='$RT2_STAGE'"; }
    ! pair_stage || pair_commits
    [ "$ROUND" != order ] || order_ready
    case $ROUND in timers|wake) fixed_ready ;; esac
    for v in MEASURE_S MEASURE_S_timer1ms MEASURE_S_timer100us WARMUP_S WORKLOADS SEED REPS_wake; do
      [ -n "${!v:-}" ] || continue
      case $v in MEASURE_S*|REPS_*) check $v "$POS" ;; WORKLOADS) check $v '[a-z0-9 -]*[a-z0-9][a-z0-9 -]*' ;; *) check $v "(0|$POS)" ;; esac
      case $ROUND:$v in cmp:SEED|rt2:SEED|tput:SEED|order:SEED|timers:SEED|wake:SEED) ;; *) PASS="$PASS $v='${!v}'" ;; esac   # cmp and tput: one seed per host, below
    done
    # one type, one rate: another type has no registered rate, so no registration line can unlock it (rounds 1, 2 and next are refused below)
    case $ROUND in [3-5]|cmp|rt2|tput) [ "$INSTANCE_TYPE" = $TYPE ] || { echo "REFUSED: ROUND=$ROUND: INSTANCE_TYPE=$INSTANCE_TYPE is not the registered $TYPE" >&2; exit 1; } ;; esac
    printf %s "$DEVIATIONS" >&2
    if [ -z "${HOURLY_USD:-}" ]; then
      [ "$INSTANCE_TYPE" = $TYPE ] || { echo "set HOURLY_USD: the default rate is for $TYPE, not $INSTANCE_TYPE" >&2; exit 64; }
      HOURLY_USD=$RATE
    fi
    for v in BUDGET_USD HOURLY_USD; do check $v '[0-9]{1,6}([.][0-9]{1,6})?'; done   # awk reads "15 usd" as 15, and both go into the state file
    # a ceiling in every round, before any aws call, that no page line unlocks: the budget sets the deadline (MAX_RUN_MIN), and the largest registered one is 20 (cmp; Article 2 has $300 in all)
    awk -v b="$BUDGET_USD" 'BEGIN{exit !(b<=50)}' || { echo "REFUSED: ROUND=$ROUND: BUDGET_USD=$BUDGET_USD is above the ceiling of 50; no registration line unlocks it" >&2; exit 1; }
    # a lower rate than the registered one stretches the deadline (MAX_RUN_MIN) and the budget guard: at 0.000001 the guard never trips. A rate deviation may only go up, in every round, whatever the page says
    awk -v r="$HOURLY_USD" -v m=$RATE 'BEGIN{exit !(r>=m)}' || { echo "REFUSED: ROUND=$ROUND: HOURLY_USD=$HOURLY_USD is below the registered $RATE; a lower rate would stretch the deadline and the budget guard" >&2; exit 1; }
    # the type and the rate set the cost, the deadline and the budget guard. Rounds 3, 4, 5 and cmp refuse another type above and register the rate
    # (a rate deviation needs the registration page); rounds 1, 2 and next have no such page, so any other type or rate is refused, before any aws call
    case $ROUND in [3-5]|cmp|rt2|tput|order) ;; *)
      [ "$INSTANCE_TYPE" = $TYPE ] || { echo "REFUSED: ROUND=$ROUND: INSTANCE_TYPE=$INSTANCE_TYPE is not the registered $TYPE" >&2; exit 1; }
      [ "$HOURLY_USD" = $RATE ] || { echo "REFUSED: ROUND=$ROUND: HOURLY_USD=$HOURLY_USD is not the registered $RATE" >&2; exit 1; } ;; esac
    CAP_MIN=$(awk -v b="$BUDGET_USD" -v r="$HOURLY_USD" -v h="$HOSTS" 'BEGIN{printf "%d", b*54/(r*h)}')   # 60 min/h less 10% headroom, all hosts
    ! p1_stage || CAP_MIN=$MAX_RUN_MIN   # p1_ready has held it to the budget, at the price of each host
    MAX_HOURS=$((CAP_MIN/60)); MAX_RUN_MIN=${MAX_RUN_MIN:-$CAP_MIN}
    if [ "$MAX_RUN_MIN" != "$CAP_MIN" ]; then
      check MAX_RUN_MIN "$POS"
      [ "$MAX_RUN_MIN" -ge 10 ] && [ "$MAX_RUN_MIN" -le "$CAP_MIN" ] || { echo "bad MAX_RUN_MIN: $MAX_RUN_MIN (10 to $CAP_MIN, the budget's limit)" >&2; exit 64; }
    fi
    case $ROUND in [12]|next|tput|order|timers|wake) ;; *) trials_ready ;; esac
    WLS=${WORKLOADS:-spawn wake timer1ms echo64}
    if [ "$ROUND" = next ]; then read_passes; WLS="per pass"
    elif [ "$ROUND" = timers ]; then N=7 EST_S=$((RUNS*300)); WLS=$(echo timers-{100,1000,10000}-{usual,mixed})   # three rounds took 904 s on a CI machine
    elif [ "$ROUND" = wake ]; then unbuilt "$TRIALS"; WLS=$(echo {ring4,pairs2,pair1,pair1-busy,fanin}-{idle,expected,burst,peak})   # as in wake_run.sh, and the times too
      read -r N EST_S < <(WARMUP_S=0.5 MEASURE_S=3 estimate "$WLS" "$TRIALS")
    elif [ "$ROUND" = tput ]; then unbuilt "$TRIALS"; sec=40; case $TPUT_STAGE in t1|rt2|main) sec=86 ;; nagle) sec=92 ;; options) sec=95 ;; joined) sec=28 ;; esac
      read -r N EST_S < <(tput_estimate "$TRIALS" "$sec"); WLS=$WORKLOADS
      [ "$TPUT_STAGE" != floor ] || EST_S=$((EST_S+4800))   # counts and profiles after the runs, scripts/floor_run.sh: 2160 s of measuring, and at worst 45 s of perf script for each of the 48 profiles
    elif [ "$ROUND" = order ]; then unbuilt "$IDLE_ON"; unbuilt "$TRIALS"; order_estimate "$TRIALS"; N=$T EST_S=$S
    else p1_stage || unbuilt "$TRIALS"; read -r N EST_S < <(estimate "$WLS" "$TRIALS"); fi   # P1: p1_build.sh holds the trials to its six builds
    EST_USD=$(awk -v s="$EST_S" -v h="$HOSTS" -v r="$HOURLY_USD" 'BEGIN{printf "%.2f",h*s/3600*r}')
    # A host that reaches its deadline loses the whole stage. main, from the file times of A24: 2.0 s more for each run of rt2 (tput's 86 s hold it) and 3.5 minutes until both versions are built.
    # rivals, from those of A22's latency stage: 2.2115 s more for each run, and 179 s for the build and the reboot. helpers: the same, and 30 minutes more for the builds.
    HOST_MIN=""; if pair_stage || own_source; then
      read -r _ n < <(WARMUP_S=1 MEASURE_S=0 MEASURE_S_timer1ms=0 estimate "$WLS" "$TRIALS"); [ "$ROUND" = rt2 ] || n=0
      if pair_stage; then HOST_MIN=$(( (EST_S + n*21/10 + 300 + 59) / 60 )); else HOST_S=$((EST_S + n*22115/10000 + 179)); [ "$RT2_STAGE" != helpers ] || HOST_S=$((HOST_S + 1800)); HOST_MIN=$(( (HOST_S + 59) / 60 )); fi
      [ $((HOST_MIN + 30)) -le "$MAX_RUN_MIN" ] || { echo "REFUSED: a host needs about $HOST_MIN min with its builds, and fewer than 30 are left before the deadline of $MAX_RUN_MIN min" >&2; exit 1; }; fi
    RUN_ID="art2-$RID-$(date +%s)-$$"
    TAGS="Key=project,Value=art2},{Key=round,Value=$ROUND},{Key=run-id,Value=$RUN_ID},{Key=auto-terminate,Value=true"
    if p1_stage; then p1_plan; HOURLY_USD=$P1_LIMIT; else   # P1: the state file gets the price of all five together, and status counts it once
    echo "PLAN run_id=$RUN_ID type=$INSTANCE_TYPE hosts=$HOSTS rate=\$$HOURLY_USD/h/host (PLACEHOLDER until priced) cap=\$$BUDGET_USD total max_hours=$MAX_HOURS runs/cell=$RUNS"
    echo "ESTIMATE trials_file=$TRIALS trials=$N workloads=\"$WLS\" reps=$RUNS${REPS_wake:+ REPS_wake=$REPS_wake} phases=$PHASES est_s_per_host=$EST_S est_cost_usd=$EST_USD (lower bound: builds and per-run overhead not counted) max_run_min=$MAX_RUN_MIN"; fi
    [ -z "$HOST_MIN" ] || echo "HOST TIME expected_min=$HOST_MIN with the builds, max_run_min=$MAX_RUN_MIN"
    [ "$ROUND:${RT2_STAGE:-}" != rt2:helpers ] || awk -v n="$n" -v s="$HOST_S" -v h="$HOSTS" -v r="$HOURLY_USD" -v b="$BUDGET_USD" 'BEGIN{printf "RUNS a host: %d; expected cost $%.2f with the builds, limit $%.2f\n", n, h*s/3600*r, b}'
    ! pair_stage || { echo "PAIR before=$BEFORE after=$AFTER"; ! unnamed || echo "NOT READY: after is a placeholder, and launch refuses it"; }
    [ "$ROUND" != next ] || { printf '%s\n' "${PASSLINES[@]}"
      [ "$EST_S" -lt $((MAX_RUN_MIN*60)) ] || { echo "REFUSED: $EST_S s of measuring does not fit the on-box deadline of $MAX_RUN_MIN min; lower RUNS or MEASURE_S*, or raise MAX_RUN_MIN or the budget" >&2; exit 1; }; }
    [ "$EST_S" -lt $((MAX_RUN_MIN*60)) ] || echo "WARNING: the estimate is longer than the on-box deadline; the run will be cut off" >&2
    [ "$ROUND" != order ] || order_stages
    echo "TAGS {$TAGS}"
    if [ "$VERB" = plan ] || [ "${CONFIRM_LAUNCH:-no}" != yes ]; then echo "DRY RUN: nothing launched (verb launch + CONFIRM_LAUNCH=yes after Ahmed approves)"; exit 0; fi
    : "${AWS_REGION:?}"; : "${INSTANCE_PROFILE:?}"; : "${RESULTS_BUCKET:?}"
    [ "$CAP_MIN" -ge 10 ] || { echo "REFUSED: budget too small for $HOSTS host(s): $CAP_MIN min each" >&2; exit 1; }
    [ "$EST_S" -lt $((MAX_RUN_MIN*60)) ] || { echo "REFUSED: $EST_S s of measuring does not fit the on-box deadline of $MAX_RUN_MIN min; lower RUNS or MEASURE_S*, or raise MAX_RUN_MIN or the budget" >&2; exit 1; }
    on_origin
    ! pair_stage || { pair_on_main; pair_registered; }
    case $ROUND in [12]) ;; next) next_registered ;; rt2) if p1_stage; then p1_registered; else rt2_registered; fi ;; order) order_committed ;; timers|wake) fixed_committed ;; tput) tput_registered ;; *) as_registered ;; esac
    ! own_source || same_source
    use_region; check GIT_SHA '[0-9a-f]{1,40}'; check RUST_VERSION '[0-9]+([.][0-9]+){1,2}'; check RESULTS_BUCKET '[a-z0-9.-]{1,63}'
    ! p1_stage || p1_first
    AMI=$(aws ssm get-parameter --name /aws/service/ami-amazon-linux-latest/al2023-ami-kernel-default-x86_64 --query Parameter.Value --output text)
    mkdir -p "$STATE_DIR"; IDS=""; UD=""
    # the state file is written once all hosts are up: when that fails they are ended again, and what they sent by then counts as a launch (p1_first)
    ! p1_stage || { try=$(mktemp "$STATE_DIR/.try.XXXXXX") && rm "$try"; } || p1_no "the state folder $STATE_DIR cannot be written"
    trap 'undo_launch || true; [ -z "$UD" ] || rm -f "$UD"' EXIT  # removed once every host is up, so reaching it means the launch failed or was killed
    for ((i=0; i<HOSTS; i++)); do
      S=""; case $ROUND in cmp|rt2|tput|order|timers|wake) S=" SEED='$((${SEED:-1}+i))'" ;; esac
      host_type=$INSTANCE_TYPE; DISK=()
      if p1_stage; then IFS='|' read -r _ host_type _ _ _ seed _ <<<"${P1_HOSTS[i]}"; S=" SEED='$seed'"
        DISK=(--block-device-mappings "DeviceName=/dev/xvda,Ebs={VolumeSize=$P1_DISK_GB,VolumeType=gp3,DeleteOnTermination=true}"); fi   # /dev/xvda: the root disk of this image
      UD=$(mktemp "${TMPDIR:-/tmp}/user-data.XXXXXX"); { echo "#!/bin/bash"; echo "export RUN_ID=$RUN_ID RUNS=$RUNS GIT_SHA=$GIT_SHA RESULTS_BUCKET=$RESULTS_BUCKET MAX_RUN_MIN=$MAX_RUN_MIN RUST_VERSION=$RUST_VERSION HOST_INDEX=$i ROUND=$ROUND PHASES=$PHASES$PASS$S"; tail -n +2 scripts/round2_user_data.sh; } > "$UD"
      id=$(aws ec2 run-instances --image-id "$AMI" --instance-type "$host_type" --instance-initiated-shutdown-behavior terminate \
        ${DISK[@]+"${DISK[@]}"} --metadata-options HttpTokens=required --iam-instance-profile Name="$INSTANCE_PROFILE" \
        --tag-specifications "ResourceType=instance,Tags=[{$TAGS},{Key=host-index,Value=$i}]" \
        --user-data "file://$UD" --query 'Instances[0].InstanceId' --output text)
      [ -n "$id" ] && [ "$id" != None ] || { echo "host $i: run-instances gave no id" >&2; exit 1; }
      IDS="$IDS $id"; rm -f "$UD"
    done
    printf "RUN_ID=%s\nSTART=%s\nHOSTS=%s\nHOURLY_USD='%s'\nBUDGET_USD='%s'\nRESULTS_BUCKET=%s\nAWS_REGION=%s\nROUND=%s\nPHASES=%s\n" \
      "$RUN_ID" "$(date +%s)" "$HOSTS" "$HOURLY_USD" "$BUDGET_USD" "$RESULTS_BUCKET" "$AWS_REGION" "$ROUND" "$PHASES" > "$STATE_DIR/$RUN_ID.state"
    [ "$ROUND" != rt2 ] || echo "RT2_STAGE=$RT2_STAGE" >> "$STATE_DIR/$RUN_ID.state"   # collect: the results folder of the stage
    [ "$ROUND:${RT2_STAGE:-}:${WORKLOADS:-}" != rt2:main:wake ] || echo "A27_LAUNCH=wake" >> "$STATE_DIR/$RUN_ID.state"   # wake_answered
    trap - EXIT
    case "$ROUND:${RT2_STAGE:-}:${TPUT_STAGE:-}" in rt2:rivals:*|rt2:helpers:*|rt2:p1:*|tput:*:options|tput:*:joined|order:*) echo "commit $GIT_SHA" ;; esac
    echo "launched $HOSTS host(s) run_id=$RUN_ID; next: RUN_ID=$RUN_ID $0 status|collect|teardown" ;;
  status)
    load_state; check_run_id; p1_region "$STATE_REGION"
    # Nothing here may refuse: a refusal would also stop the teardown below. A value that is not what it should be counts toward the teardown, never toward leaving the run up.
    # The rate must look like a number (awk would compare 'abc' as text) and is at least the registered one (0.714 for a tput, order or wake run id, else 0.357); the budget is at most the launcher's ceiling of 50, and 0 if it is no number.
    num='^[0-9]{1,6}([.][0-9]{1,6})?$'; now_s=$(date +%s); unreadable=0
    # P1: its hosts have different prices, so HOURLY_USD is the sum of all five at their limit prices, never under 1.911, and it is counted once.
    RATE=0.357; case $RUN_ID in art2-rtput-*|art2-rorder-*|art2-rwake-*) RATE=0.714 ;; art2-rp1-*) RATE=1.911 ;; esac
    [[ $HOURLY_USD =~ $num ]] && awk -v r="$HOURLY_USD" -v m=$RATE 'BEGIN{exit !(r>=m)}' || HOURLY_USD=$RATE
    if [[ $BUDGET_USD =~ $num ]]; then awk -v b="$BUDGET_USD" 'BEGIN{exit !(b<=50)}' || BUDGET_USD=50; else BUDGET_USD=0; fi
    [[ $START =~ ^[0-9]{1,12}$ ]] && [ "$((10#$START))" -le "$now_s" ] || unreadable=1
    [[ $HOSTS =~ ^[1-9][0-9]{0,5}$ ]] || { unreadable=1; HOSTS=0; }   # also keeps the loop below from reading HOSTS as arithmetic
    aws ec2 describe-instances --filters "Name=tag:run-id,Values=$RUN_ID" \
      --query 'Reservations[].Instances[].[Tags[?Key==`host-index`]|[0].Value,State.Name]' --output text
    done_n=0; for ((i=0; i<HOSTS; i++)); do aws s3 ls "s3://$RESULTS_BUCKET/$RUN_ID/host-$i/DONE" >/dev/null 2>&1 && done_n=$((done_n+1)); done
    echo "done_hosts=$done_n/$HOSTS"
    [ $unreadable = 0 ] || { echo "state: START or HOSTS is not usable: counted as over budget"; echo "budget hit: tearing down"; teardown; exit 3; }
    [[ $RUN_ID != art2-rorder-* ]] || order_stopped
    [[ $RUN_ID != art2-rp1-* ]] || HOSTS=1
    scripts/round2_budget_guard.sh "$START" "$HOURLY_USD" "$BUDGET_USD" "$now_s" "$HOSTS" || { echo "budget hit: tearing down"; teardown; exit 3; } ;;
  collect)
    load_state; check HOSTS '[1-9][0-9]{0,5}'; check RESULTS_BUCKET '[a-z0-9.-]{1,63}'; round_files
    P1=""; [[ $RUN_ID != art2-rp1-* ]] || { P1=1; p1_passes; }   # before anything is fetched or written
    out="results/$DIR/$RUN_ID"; mkdir -p "$out"; miss=0 left=""
    echo "$HOSTS" > "$out/hosts_launched"   # a host that uploaded nothing leaves no folder: round2_verdict.py and round2_all.sh read this count
    need="DONE phase1.tgz phase2.tgz"; [ "$PHASES" != 1 ] || need="DONE phase1.tgz"
    for ((i=0; i<HOSTS; i++)); do
      stg="$out/.staging-host-$i"; rm -rf "$stg"; mkdir -p "$stg"
      if ! aws s3 cp --recursive "s3://$RESULTS_BUCKET/$RUN_ID/host-$i/" "$stg/" >/dev/null; then echo "host-$i: DOWNLOAD FAILED" >&2; miss=1 left="$left host-$i"; rm -rf "$stg"; continue; fi
      ok=1; [ -z "$P1" ] || p1_sent "$i"
      for f in $need; do [ -s "$stg/$f" ] || [ "$f" = DONE -a -f "$stg/$f" ] || { echo "host-$i: MISSING $f" >&2; ok=0; }; done
      part="$out/partial-host-$i"   # not host-<i>: an incomplete host must not be read as a finished one
      if [ $ok = 1 ]; then rm -rf "$out/host-$i" "$part"; mv "$stg" "$out/host-$i"; continue; fi
      miss=1 left="$left host-$i"; [ -n "$(ls -A "$stg")" ] || { rm -rf "$stg"; continue; }
      rm -rf "$part"; mv "$stg" "$part"; echo "host-$i: incomplete, kept in $part" >&2
      [ ! -s "$part/results.tgz" ] || echo "host-$i: a phase failed; its results so far are in results.tgz, its exit status in DONE" >&2
    done
    echo "collected into $out"
    if [ -n "$P1" ]; then
      if [ $miss = 0 ]; then echo "complete: all $HOSTS hosts are finished; next: python3 scripts/round2_unpack.py $out"; else echo "NOT COMPLETE:$left" >&2; fi
    fi
    exit $((miss*2)) ;;
  teardown)
    : "${RUN_ID:?set RUN_ID}"; check_run_id; f="$STATE_DIR/$RUN_ID.state" r=""
    if [ -f "$f" ]; then r=$(sed -n 's/^AWS_REGION=//p' "$f"); AWS_REGION=${r:-${AWS_REGION:-}}; fi   # only this line: teardown must not depend on the rest
    p1_region "$r"
    [ -n "${AWS_REGION:-}" ] || { echo "set AWS_REGION: no state file names the region of $RUN_ID" >&2; exit 64; }
    use_region; teardown ;;
  *) echo "usage: $0 [plan|launch|status|collect|teardown]" >&2; exit 64 ;;
esac
