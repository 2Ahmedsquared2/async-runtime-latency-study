#!/usr/bin/env bash
# Records the benchmark environment. Deliberately records NO account, instance, AMI, volume or bucket identifiers.
itype=$(curl -s -m 2 -H "X-aws-ec2-metadata-token: $(curl -s -m 2 -X PUT http://169.254.169.254/latest/api/token -H 'X-aws-ec2-metadata-token-ttl-seconds: 60')" http://169.254.169.254/latest/meta-data/instance-type || echo unknown)
region=$(curl -s -m 2 -H "X-aws-ec2-metadata-token: $(curl -s -m 2 -X PUT http://169.254.169.254/latest/api/token -H 'X-aws-ec2-metadata-token-ttl-seconds: 60')" http://169.254.169.254/latest/meta-data/placement/region || echo unknown)
[ -z "$itype" ] && itype=unknown; [ -z "$region" ] && region=unknown
label=${ENV_LABEL:-$([ "$itype" = unknown ] && echo "local, not AWS" || echo aws)}
python3 - "$itype" "$region" "$label" <<'PY'
import json,platform,subprocess,sys,os
def sh(c):
    try: return subprocess.check_output(c,shell=True,text=True,stderr=subprocess.DEVNULL).strip()
    except Exception: return None
print(json.dumps({
 "label":sys.argv[3],
 "instance_type":sys.argv[1],"region":sys.argv[2],"kernel":platform.release(),"arch":platform.machine(),
 "cpu_model":sh("lscpu | sed -n 's/^Model name:[ ]*//p'"),"nproc":os.cpu_count(),
 "smt":sh("cat /sys/devices/system/cpu/smt/active"),"governor":sh("cat /sys/devices/system/cpu/cpu0/cpufreq/scaling_governor"),
 "clocksource":sh("cat /sys/devices/system/clocksource/clocksource0/current_clocksource"),
 "rustc":sh("rustc -V"),"cargo_lock_sha256":sh("sha256sum Cargo.lock | cut -c1-64"),
 "git_commit":sh("git rev-parse HEAD"),"profile":"release lto=fat codegen-units=1",
 "pin":os.environ.get("PIN",""),"ours_core":os.environ.get("OURS_CORE",""),"runs":os.environ.get("RUNS","10"),"warmup_s":os.environ.get("WARMUP_S","5"),"measure_s":os.environ.get("MEASURE_S","30")},indent=1))
PY
