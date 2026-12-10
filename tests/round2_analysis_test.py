import csv,subprocess,tempfile,os,re
d=tempfile.mkdtemp(); f=d+"/i.csv"
with open(f,"w",newline="") as h:
    w=csv.writer(h); w.writerow("version label trial runtime workload rep settings p50_ns p99_ns p999_ns count host commit file".split())
    for lb,base in(("aws-unpinned",10000),("aws-pinned",5000)):
        for r in range(10): w.writerow(["v1",lb,"tokio-base","tokio-knob","spawn",r,"",base,base+r*100,base*2,50000,"h","c","f"])
o=subprocess.run(["python3","scripts/round2_analysis.py",f,"--reps","10","--workloads","spawn"],capture_output=True,text=True).stdout
a=[l for l in o.splitlines() if "| aws-unpinned |" in l and "tokio-base" in l][0]
b=[l for l in o.splitlines() if "| aws-pinned |" in l and "tokio-base" in l][0]
assert "ok" in a and "ok" in b and "10.4" in a and "5.5" in b, o
print("OK-py")
