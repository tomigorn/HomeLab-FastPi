#!/usr/bin/env python3
"""
embedded_cover() must not hand ffmpeg a picture it cannot decode.

Real case (Schachnovelle, 2026-12-17): every MP3 carried an ID3 APIC frame
marked image/jpeg with no JPEG data. The extracted cover.jpg broke the merge
("No JPEG data found in image", nothing written) on every attempt.

Needs ffmpeg. Run: ./tests/test_embedded_cover.py
"""
import importlib.util
import os
import struct
import subprocess
import sys
import tempfile

HERE = os.path.dirname(os.path.dirname(os.path.abspath(__file__)))
spec = importlib.util.spec_from_file_location("merge_book", os.path.join(HERE, "merge-book.py"))
mb = importlib.util.module_from_spec(spec)
spec.loader.exec_module(mb)


def id3_with_apic(pic):
    body = b"\x00" + b"image/jpeg\x00" + b"\x03" + b"\x00" + pic
    frame = b"APIC" + struct.pack(">I", len(body)) + b"\x00\x00" + body
    size = len(frame)
    syncsafe = bytes([(size >> 21) & 0x7F, (size >> 14) & 0x7F, (size >> 7) & 0x7F, size & 0x7F])
    return b"ID3\x03\x00\x00" + syncsafe + frame


def mp3(dirpath, pic):
    raw = os.path.join(dirpath, "raw.mp3")
    subprocess.run([mb.FFMPEG, "-v", "error", "-y", "-f", "lavfi", "-i", "sine=d=2", "-c:a", "libmp3lame", raw], check=True)
    out = os.path.join(dirpath, "book.mp3")
    with open(out, "wb") as fh:
        fh.write(id3_with_apic(pic) + open(raw, "rb").read())
    return out


def real_jpeg(dirpath):
    p = os.path.join(dirpath, "c.jpg")
    subprocess.run([mb.FFMPEG, "-v", "error", "-y", "-f", "lavfi", "-i", "color=red:s=64x64", "-frames:v", "1", p], check=True)
    return open(p, "rb").read()


def main():
    fails = 0
    with tempfile.TemporaryDirectory() as d:
        good = mp3(d, real_jpeg(d))
        dest = os.path.join(d, "cover-good.jpg")
        if mb.embedded_cover(good, dest) != dest:
            print("FAIL valid embedded JPEG not extracted"); fails += 1
        bad = os.path.join(d, "bad")
        os.mkdir(bad)
        broken = mp3(bad, b"\x00" * 16)
        dest = os.path.join(bad, "cover-bad.jpg")
        if mb.embedded_cover(broken, dest) is not None:
            print("FAIL undecodable embedded picture returned as cover"); fails += 1
        if os.path.exists(dest):
            print("FAIL undecodable cover left on disk"); fails += 1
    print("OK" if not fails else f"{fails} failure(s)")
    sys.exit(1 if fails else 0)


if __name__ == "__main__":
    main()
