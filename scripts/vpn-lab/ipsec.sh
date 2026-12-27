#!/bin/bash
set -eu
[[ -e /run/fixture-isolated ]]
mount -t tmpfs tmpfs /run
mkdir -p /run/{xl2tpd,ppp,lock}
mount --bind /tmp/server.secrets /etc/ipsec.secrets
ipsec start --conf /tmp/server.conf --nofork > /tmp/server.log 2>&1 &
python3 -I - <<'PY'
import subprocess,time
for _ in range(100):
    if b'lab:' in subprocess.run(['ipsec','statusall'],capture_output=True).stdout:break
    time.sleep(.05)
else:
    raise RuntimeError('No lab IPsec service')
PY
if [[ -f /tmp/lns.conf ]];then
    xl2tpd -D -c /tmp/lns.conf >/tmp/lns.log 2>&1 &
    python3 -I - <<'PY'
import subprocess,time
for _ in range(70):
 if b":1701" in subprocess.check_output(["ss","-lun"]):break
 time.sleep(.04)
else:raise RuntimeError("LNS did not listen")
PY
fi
touch /tmp/ready
wait
