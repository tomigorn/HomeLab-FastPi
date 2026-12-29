#!/usr/bin/env python3
"""Nightly LAN port inventory: nmap scan diffed against a reviewed baseline.

  network_scan.py scan                      scan, write metrics and last-scan.json
  network_scan.py new                       list open ports not in the baseline
  network_scan.py accept --all              take every open port of the last scan into the baseline
  network_scan.py accept <device> <port>... take single ports (as printed by `new`)

The baseline and scan results hold MACs and device names, so they live in /var/lib/network-scan (private), never in the repo.
"""
import json
import re
import os
import subprocess
import sys
import tempfile
import time
import xml.etree.ElementTree as ET
from pathlib import Path

SUBNET = "192.168.1.0/24"
STATE = Path(os.environ.get("NETWORK_SCAN_STATE", "/var/lib/network-scan"))
TEXTFILE = Path(os.environ.get("NETWORK_SCAN_TEXTFILE", "/var/lib/node-exporter/textfile/network_scan.prom"))
BASELINE = STATE / "baseline.json"
LAST = STATE / "last-scan.json"


def _hosts(xml_text):
    for host in ET.fromstring(xml_text).iter("host"):
        status = host.find("status")
        if status is None or status.get("state") != "up":
            continue
        ip = mac = None
        for a in host.findall("address"):
            if a.get("addrtype") == "ipv4":
                ip = a.get("addr")
            elif a.get("addrtype") == "mac":
                mac = a.get("addr", "").lower()
        if ip:
            yield host, ip, mac


def parse_nmap_xml(discovery_xml, ports_xml):
    """Devices from an nmap -sn run plus a port run: {key: {"ip", "ports"}}; key is the MAC, or ip:<addr> without one (fastpi itself)."""
    devices = {}
    for _, ip, mac in _hosts(discovery_xml):
        devices[mac or f"ip:{ip}"] = {"ip": ip, "ports": []}
    by_ip = {d["ip"]: k for k, d in devices.items()}
    for host, ip, mac in _hosts(ports_xml):
        key = by_ip.get(ip) or mac or f"ip:{ip}"
        dev = devices.setdefault(key, {"ip": ip, "ports": []})
        for p in host.iter("port"):
            st = p.find("state")
            if st is not None and st.get("state") == "open":
                dev["ports"].append(f"{p.get('protocol')}/{p.get('portid')}")
        dev["ports"] = sorted(set(dev["ports"]), key=lambda s: (s.split("/")[0], int(s.split("/")[1])))
    return devices


def personal(device):
    """A private (random) MAC: a phone or laptop, whose ports are not ours to manage; NetAlertX alerts on the device itself."""
    return device[1:2] in "26ae" and device[2:3] == ":"


def diff(devices, baseline):
    """Open ports of fixed devices not in the baseline: [(device, ip, port)]. A baselined port that closed is not an alert."""
    known = baseline.get("ports", {})
    return [(k, d["ip"], p) for k, d in sorted(devices.items()) if not personal(k) for p in d["ports"] if p not in known.get(k, [])]


def accept(baseline, devices, selection):
    """Baseline with the selected (device, port) pairs added; selection None = every open port of the scan."""
    ports = {k: list(v) for k, v in baseline.get("ports", {}).items()}
    if selection is None:
        for k, d in devices.items():
            ports[k] = sorted(set(ports.get(k, [])) | set(d["ports"]), key=lambda s: (s.split("/")[0], int(s.split("/")[1])))
    else:
        for k, p in selection:
            ports[k] = sorted(set(ports.get(k, [])) | {p}, key=lambda s: (s.split("/")[0], int(s.split("/")[1])))
    return {**baseline, "ports": ports}


def render_metrics(devices, new, now, duration):
    lines = [
        "# HELP network_scan_new_port Open LAN port not in the reviewed baseline (1 per port).",
        "# TYPE network_scan_new_port gauge",
    ]
    lines += [f'network_scan_new_port{{device="{k}",ip="{ip}",port="{p}"}} 1' for k, ip, p in new]
    lines += [
        "# HELP network_scan_new_ports Open LAN ports not in the baseline.",
        "# TYPE network_scan_new_ports gauge",
        f"network_scan_new_ports {len(new)}",
        "# HELP network_scan_hosts_up LAN hosts that answered the last scan.",
        "# TYPE network_scan_hosts_up gauge",
        f"network_scan_hosts_up {len(devices)}",
        "# HELP network_scan_duration_seconds Duration of the last scan.",
        "# TYPE network_scan_duration_seconds gauge",
        f"network_scan_duration_seconds {duration:.1f}",
        "# HELP network_scan_last_success_timestamp_seconds End of the last successful scan.",
        "# TYPE network_scan_last_success_timestamp_seconds gauge",
        f"network_scan_last_success_timestamp_seconds {now:.0f}",
    ]
    return "\n".join(lines) + "\n"


def _write(path, text, mode=0o600):
    path.parent.mkdir(parents=True, exist_ok=True)
    fd, tmp = tempfile.mkstemp(dir=path.parent, prefix=f".{path.name}.")
    with os.fdopen(fd, "w") as f:
        f.write(text)
    os.chmod(tmp, mode)
    os.replace(tmp, path)


def _load(path, default):
    try:
        return json.loads(path.read_text())
    except FileNotFoundError:
        return default


def _nmap(*args):
    # --privileged: the unit grants CAP_NET_RAW/CAP_NET_ADMIN as ambient capabilities, nmap runs as pi
    return subprocess.run(["nmap", "--privileged", "-n", "-oX", "-", *args], check=True, capture_output=True, text=True, timeout=3000).stdout


def cmd_scan():
    start = time.time()
    disc = _nmap("-sn", "-PR", SUBNET)
    ips = [ip for _, ip, _ in _hosts(disc)]
    ports = _nmap("-sS", "--top-ports", "1000", "-T4", "--open", "--max-retries", "2", *ips) if ips else "<nmaprun/>"
    devices = parse_nmap_xml(disc, ports)
    new = diff(devices, _load(BASELINE, {"ports": {}}))
    now = time.time()
    _write(LAST, json.dumps({"time": now, "duration": now - start, "devices": devices}, indent=1, sort_keys=True))
    _write(TEXTFILE, render_metrics(devices, new, now, now - start), 0o644)
    print(f"{len(devices)} hosts up, {len(new)} open port(s) not in the baseline, {now - start:.0f} s")
    for k, ip, p in new:
        print(f"  new: {k} {ip} {p}")


def cmd_new():
    last = _load(LAST, None)
    if not last:
        sys.exit("no scan yet: network_scan.py scan")
    for k, ip, p in diff(last["devices"], _load(BASELINE, {"ports": {}})):
        print(f"{k} {p}    # {ip}")


PORT_ARG = re.compile(r"(tcp|udp)/\d+")


def accept_selection(args):
    """None for --all, else [(device, port)]: each device is followed by one or more ports (`<device> <port>... [<device> <port>...]`); anything else is a ValueError."""
    if args == ["--all"]:
        return None
    sel, dev, need = [], None, False
    for a in args:
        if PORT_ARG.fullmatch(a):
            if dev is None:
                raise ValueError(f"port {a} before any device")
            sel.append((dev, a)); need = False
        else:
            if need:
                raise ValueError(f"device {dev} has no port")
            dev, need = a, True
    if not sel or need:
        raise ValueError("every device needs at least one port")
    return sel


def cmd_accept(args):
    last = _load(LAST, None)
    if not last:
        sys.exit("no scan yet: network_scan.py scan")
    try:
        sel = accept_selection(args)
    except ValueError as e:
        sys.exit(f"{e}\nusage: network_scan.py accept --all | <device> <port>... [<device> <port>...]")
    base = accept(_load(BASELINE, {"ports": {}}), last["devices"], sel)
    _write(BASELINE, json.dumps(base, indent=1, sort_keys=True))
    new = diff(last["devices"], base)
    _write(TEXTFILE, render_metrics(last["devices"], new, last["time"], last.get("duration", 0)), 0o644)
    print(f"baseline updated, {len(new)} open port(s) still not in it")


if __name__ == "__main__":
    cmd = sys.argv[1] if len(sys.argv) > 1 else ""
    if cmd == "scan":
        cmd_scan()
    elif cmd == "new":
        cmd_new()
    elif cmd == "accept":
        cmd_accept(sys.argv[2:])
    else:
        sys.exit(__doc__)
