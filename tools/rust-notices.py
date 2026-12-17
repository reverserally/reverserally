"""Write the selected target's registry notices from locked cargo metadata on stdin."""
from collections import defaultdict
import json
from pathlib import Path
import re
import sys

# These archives omit their upstream license. Keep each file at the Cargo release's
# .cargo_vcs_info.json revision. An upgrade must revisit the corresponding notice.
EXTRA = {
    # DioxusLabs/taffy 639f0acdd20f914f847abffbeaa903d66cae4882, LICENSE.md
    "taffy-0.10.1",
    # DoumanAsh/clipboard-win 3b27cf2bfd1adcfa6e0264eb51c1025ddaf0f342, LICENSE
    "clipboard-win-5.4.1",
}


def notices(packages):
    texts = defaultdict(list)
    for pkg in sorted(packages, key=lambda p: (p["name"], p["version"])):
        if not pkg["source"]:
            continue
        name = f"{pkg['name']}-{pkg['version']}"
        terms = pkg["license"] or "see license file"
        label = f"{name} ({terms})"
        root = Path(pkg["manifest_path"]).parent
        files = set()
        for item in root.iterdir():
            if re.match(r"^(licen[cs]e|copying|notice|copyright|unlicense)", item.name, re.I):
                if item.is_dir():
                    files.update(f for f in item.rglob("*") if f.is_file())
                else:
                    files.add(item)
        if pkg["license_file"]:
            files.add(root / pkg["license_file"])
        if name in EXTRA:
            files.add(Path(__file__).resolve().parents[1] / "third_party/rust" / (name + ".txt"))
        if not files:
            if "Apache-2.0" in terms:
                files.add(crate_root(packages, "serde") / "LICENSE-APACHE")
            elif terms == "MIT-0":
                files.add(crate_root(packages, "encase") / "LICENSE")
            elif terms == "CC0-1.0":
                texts["https://creativecommons.org/publicdomain/zero/1.0/"].append(label)
                continue
            else:
                raise ValueError(f"Review missing notice for {label}")
        for path in sorted(files):
            text = path.read_text(encoding="utf-8-sig").strip()
            if text and label not in texts[text]:
                texts[text].append(label)
    if not texts:
        raise ValueError("No registry dependencies found")
    for text, crates in texts.items():
        yield "\n".join(crates) + "\n\n" + text


def crate_root(packages, name):
    return next(Path(p["manifest_path"]).parent for p in packages if p["name"] == name)


if __name__ == "__main__":
    packages = json.load(sys.stdin.buffer)["packages"]
    output = Path(sys.argv[1])
    output.parent.mkdir(parents=True, exist_ok=True)
    heading = "Rust dependency notices (including build and test dependencies)\n\n"
    output.write_text(heading + "\n\n====\n\n".join(notices(packages)) + "\n", encoding="utf-8", newline="\n")
