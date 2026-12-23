#!/usr/bin/env python3
"""Tests for network_scan.py's pure functions (nmap XML is faked).

Run: python3 test_network_scan.py
"""
import sys
from pathlib import Path

sys.path.insert(0, str(Path(__file__).parent))
from network_scan import accept, diff, parse_nmap_xml, render_metrics  # noqa: E402

DISCOVERY = """<?xml version="1.0"?>
<nmaprun>
<host><status state="up"/><address addr="192.168.1.2" addrtype="ipv4"/></host>
<host><status state="up"/><address addr="192.168.1.50" addrtype="ipv4"/>
<address addr="AA:BB:CC:00:00:50" addrtype="mac" vendor="Acme"/></host>
<host><status state="up"/><address addr="192.168.1.60" addrtype="ipv4"/>
<address addr="AA:BB:CC:00:00:60" addrtype="mac"/></host>
<host><status state="down"/><address addr="192.168.1.70" addrtype="ipv4"/></host>
</nmaprun>"""

PORTS = """<?xml version="1.0"?>
<nmaprun>
<host><status state="up"/><address addr="192.168.1.2" addrtype="ipv4"/>
<ports>
<port protocol="tcp" portid="22"><state state="open"/></port>
<port protocol="tcp" portid="443"><state state="open"/></port>
<port protocol="tcp" portid="9999"><state state="filtered"/></port>
</ports></host>
<host><status state="up"/><address addr="192.168.1.50" addrtype="ipv4"/>
<address addr="AA:BB:CC:00:00:50" addrtype="mac"/>
<ports><port protocol="tcp" portid="8080"><state state="open"/></port></ports></host>
<host><status state="up"/><address addr="192.168.1.60" addrtype="ipv4"/>
<address addr="AA:BB:CC:00:00:60" addrtype="mac"/></host>
</nmaprun>"""

FAILS = 0


def check(name, got, want):
    global FAILS
    if got == want:
        print(f"ok   {name}")
    else:
        FAILS += 1
        print(f"FAIL {name}\n     got:  {got!r}\n     want: {want!r}")


def scan():
    return parse_nmap_xml(DISCOVERY, PORTS)


def test_parse():
    s = scan()
    check("parse: up hosts only", sorted(s), ["aa:bb:cc:00:00:50", "aa:bb:cc:00:00:60", "ip:192.168.1.2"])
    check("parse: device keyed by MAC, IP kept", s["aa:bb:cc:00:00:50"]["ip"], "192.168.1.50")
    check("parse: only open ports", s["ip:192.168.1.2"]["ports"], ["tcp/22", "tcp/443"])
    check("parse: host without open ports", s["aa:bb:cc:00:00:60"]["ports"], [])


def test_diff():
    base = {"ports": {"ip:192.168.1.2": ["tcp/22", "tcp/443"]}}
    new = diff(scan(), base)
    check("diff: new port on a device alerts", new, [("aa:bb:cc:00:00:50", "192.168.1.50", "tcp/8080")])
    base["ports"]["aa:bb:cc:00:00:50"] = ["tcp/8080"]
    check("diff: baselined ports give nothing", diff(scan(), base), [])
    check("diff: a closed baselined port is not an alert", diff(scan(), {"ports": {"ip:192.168.1.2": ["tcp/22", "tcp/443", "tcp/25"], "aa:bb:cc:00:00:50": ["tcp/8080"]}}), [])


def test_phone_sync_port():
    phone = {"82:00:00:00:00:32": {"ip": "192.168.1.32", "ports": ["tcp/62078"]}}
    check("sync port of a phone with a private MAC is expected", diff(phone, {}), [])
    check("another port on the phone is new", diff({"82:00:00:00:00:32": {"ip": "192.168.1.32", "ports": ["tcp/22", "tcp/62078"]}}, {}), [("82:00:00:00:00:32", "192.168.1.32", "tcp/22")])
    check("sync port with a vendor MAC is new", diff({"cc:00:00:00:00:32": {"ip": "192.168.1.32", "ports": ["tcp/62078"]}}, {}), [("cc:00:00:00:00:32", "192.168.1.32", "tcp/62078")])
    check("sync port without a MAC is new", diff({"ip:192.168.1.2": {"ip": "192.168.1.2", "ports": ["tcp/62078"]}}, {}), [("ip:192.168.1.2", "192.168.1.2", "tcp/62078")])


def test_metrics():
    new = [("aa:bb:cc:00:00:50", "192.168.1.50", "tcp/8080")]
    text = render_metrics(scan(), new, 1000.0, 12.5)
    check("metrics: new port sample = 1", 'network_scan_new_port{device="aa:bb:cc:00:00:50",ip="192.168.1.50",port="tcp/8080"} 1' in text, True)
    check("metrics: count", "network_scan_new_ports 1" in text, True)
    check("metrics: hosts up", "network_scan_hosts_up 3" in text, True)
    check("metrics: success timestamp", "network_scan_last_success_timestamp_seconds 1000" in text, True)
    clean = render_metrics(scan(), [], 1000.0, 12.5)
    check("metrics: nothing new = 0", "network_scan_new_ports 0" in clean and "network_scan_new_port{" not in clean, True)


def test_accept():
    base = {"ports": {"ip:192.168.1.2": ["tcp/22"]}}
    out = accept(base, scan(), [("ip:192.168.1.2", "tcp/443")])
    check("accept: one port", out["ports"]["ip:192.168.1.2"], ["tcp/22", "tcp/443"])
    check("accept: others untouched", "aa:bb:cc:00:00:50" in out["ports"], False)
    everything = accept({"ports": {}}, scan(), None)
    check("accept all: every open port", everything["ports"], {"ip:192.168.1.2": ["tcp/22", "tcp/443"], "aa:bb:cc:00:00:50": ["tcp/8080"], "aa:bb:cc:00:00:60": []})
    check("accept all: then nothing new", diff(scan(), everything), [])


if __name__ == "__main__":
    for t in (test_parse, test_diff, test_phone_sync_port, test_metrics, test_accept):
        try:
            t()
        except Exception as e:  # a missing function counts as a failure, not a crash
            FAILS += 1
            print(f"FAIL {t.__name__}: {type(e).__name__}: {e}")
    print(f"{'PASS' if not FAILS else 'FAILED'}: {FAILS} failed")
    sys.exit(1 if FAILS else 0)
