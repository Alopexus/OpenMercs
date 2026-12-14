"""Offline Android ELF gate tests, independent of NDK and release inputs."""
import importlib.util
import io
from pathlib import Path
import tempfile
import unittest
import zipfile


ANDROID = Path(__file__).resolve().parents[1] / "android"
spec = importlib.util.spec_from_file_location("check_libc", ANDROID / "check_libc.py")
gate = importlib.util.module_from_spec(spec)
spec.loader.exec_module(gate)

CLEAN = b"""  Machine: AArch64
  0x0000000000000001 (NEEDED) Shared library: [libc.so]
Symbol table '.dynsym' contains 2 entries:
     0: 0000000000000000 0 NOTYPE LOCAL DEFAULT UND
     1: 0000000000000000 0 FUNC GLOBAL DEFAULT UND getauxval@LIBC
Symbol table '.symtab' contains 2 entries:
     0: 0000000000000000 0 NOTYPE LOCAL DEFAULT UND
     1: 0000000000000020 4 FUNC LOCAL HIDDEN 11 app_init
"""


class AndroidLinkageTests(unittest.TestCase):
    def test_import_is_valid(self):
        gate.require_dynamic(gate.parse(CLEAN))

    def test_missing_exact_dynamic_dependency(self):
        with self.assertRaises(ValueError):
            gate.require_dynamic(gate.parse(CLEAN.replace(b"libc.so", b"libc.so.1")))

    def test_static_definitions_fail_even_with_libc_dependency(self):
        for symbol in gate.BIONIC:
            with self.subTest(symbol=symbol), self.assertRaises(ValueError):
                gate.require_dynamic(gate.parse(CLEAN.replace(b"app_init", symbol.encode())))
        with self.assertRaises(ValueError):
            gate.require_dynamic(gate.parse(CLEAN.replace(b"UND getauxval", b"11 getauxval")))

    def test_stripped_incomplete_and_wrong_architecture_fail(self):
        for data in (CLEAN.split(b"Symbol table '.symtab'")[0],
                     CLEAN.replace(b"2 entries", b"4 entries"),
                     CLEAN.replace(b"AArch64", b"x86-64"), b""):
            with self.assertRaises(ValueError):
                gate.parse(data)

    def test_reject_alternate_payload_before_tool(self):
        apk = io.BytesIO()
        with zipfile.ZipFile(apk, "w") as archive:
            archive.writestr(gate.MAIN, b"unexpected")
        with tempfile.TemporaryDirectory() as folder:
            path = Path(folder) / "libmain.so"
            path.write_bytes(b"expected")
            with self.assertRaisesRegex(ValueError, "differs"):
                gate.check(apk, path, None)
        with zipfile.ZipFile(apk, "a") as archive:
            archive.writestr("lib/x86/libmain.so", b"other")
        with self.assertRaisesRegex(ValueError, "exactly one"):
            gate.apk_library(apk)

    def test_all_packagers_check_aligned_input_before_signing(self):
        common = (ANDROID / 'apk-common.ps1').read_text(encoding='utf8')
        debug = (ANDROID / 'build-apk.ps1').read_text(encoding='utf8')
        review = (ANDROID / 'review-apk.ps1').read_text(encoding='utf8')
        stable = (ANDROID / 'distribution-apk.ps1').read_text(encoding='utf8')
        for script in (common, debug):
            check = script.index('python -I "$PSScriptRoot/check_libc.py" $aligned --source ')
            self.assertIn("'Android libc linkage'", script[check:])
        self.assertLess(common.index("Assert-Tool zipalign"), common.index('check_libc.py'))
        self.assertLess(debug.index('check_libc.py'), debug.index('apksigner.bat" sign'))
        self.assertLess(review.index('New-UnsignedApk'), review.index('apksigner.bat" sign'))
        self.assertIn('New-UnsignedApk -Mode Stable', stable)
        self.assertNotIn('PackagingSmokeOnly', stable)
        self.assertNotIn('apksigner', stable)
