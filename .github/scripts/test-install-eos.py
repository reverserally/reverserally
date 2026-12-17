"""Exercise SDK selection without access to Epic's archive or credentials."""
import hashlib
import io
import json
from pathlib import Path
import runpy
import tempfile
import unittest
from zipfile import ZipFile

sdk = runpy.run_path(str(Path(__file__).with_name("install-eos.py")))


class Installer(unittest.TestCase):
    def test_only_the_requested_runtime_and_notice_are_installed(self):
        notice = "ThirdPartyNotices/ThirdPartySoftwareNotice.txt"
        stream = io.BytesIO()
        with ZipFile(stream, "w") as archive:
            for files in sdk["FILES"].values():
                for name in files:
                    archive.writestr("distribution/" + name, b"runtime")
            archive.writestr("distribution/" + notice, b"terms")
            archive.writestr("distribution/SDK/Tools/tool", b"private")

        for platform, files in sdk["FILES"].items():
            with self.subTest(platform=platform), tempfile.TemporaryDirectory() as folder:
                root = Path(folder)
                (root / "manifest.json").write_text(json.dumps({
                    "archive_name": "sdk.zip",
                    "archive_sha256": hashlib.sha256(stream.getvalue()).hexdigest(),
                }))
                with self.assertRaisesRegex(ValueError, "original"):
                    sdk["install"](io.BytesIO(b"changed"), platform, root)
                self.assertEqual(len(list(root.iterdir())), 1)
                stream.seek(0)
                sdk["install"](stream, platform, root)
                actual = {p.relative_to(root).as_posix() for p in root.rglob("*") if p.is_file()}
                self.assertEqual(actual, {"manifest.json", notice, *files})
                self.assertEqual((root / notice).read_bytes(), b"terms")


if __name__ == "__main__":
    unittest.main()
