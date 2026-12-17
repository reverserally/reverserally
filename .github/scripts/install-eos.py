"""Install only the release platform's runtime from Epic's pinned PC SDK ZIP."""
import hashlib
import json
import os
from pathlib import Path
import shutil
import sys
import tempfile
from urllib.parse import urlsplit
from urllib.request import urlopen
from zipfile import ZipFile

ROOT = Path(__file__).resolve().parents[2] / "third_party/eos"
FILES = {
    "windows-x64": ["SDK/Bin/EOSSDK-Win64-Shipping.dll", "SDK/Bin/x64/xaudio2_9redist.dll"],
    "linux-x64": ["SDK/Bin/libEOSSDK-Linux-Shipping.so"],
}


def install(stream, platform, root=ROOT):
    manifest = json.loads((root / "manifest.json").read_text())
    if hashlib.file_digest(stream, "sha256").hexdigest() != manifest["archive_sha256"]:
        raise ValueError(f"Expected the original {manifest['archive_name']} archive")
    with ZipFile(stream) as archive:
        for name in [*FILES[platform], "ThirdPartyNotices/ThirdPartySoftwareNotice.txt"]:
            matches = [p for p in archive.namelist() if p == name or p.endswith("/" + name)]
            if len(matches) != 1:
                raise ValueError(f"Expected one SDK file for {name}")
            dest = root / name
            dest.parent.mkdir(parents=True, exist_ok=True)
            with archive.open(matches[0]) as source, dest.open("xb") as target:
                shutil.copyfileobj(source, target)


if __name__ == "__main__":
    if len(sys.argv) not in (2, 3) or sys.argv[1] not in FILES:
        sys.exit("Usage: install-eos.py windows-x64|linux-x64 [original.zip]")
    if len(sys.argv) == 3:
        with open(sys.argv[2], "rb") as sdk:
            install(sdk, sys.argv[1])
    else:
        url = os.environ.get("EOS_SDK_URL", "")
        if urlsplit(url).scheme != "https":
            sys.exit("Set EOS_SDK_URL to a private HTTPS download of the original SDK ZIP")
        with tempfile.TemporaryFile() as sdk:
            try:
                with urlopen(url, timeout=120) as source:
                    shutil.copyfileobj(source, sdk)
            except OSError:
                sys.exit("Could not retrieve EOS SDK. Check EOS_SDK_URL and its expiry.")
            sdk.seek(0)
            install(sdk, sys.argv[1])
