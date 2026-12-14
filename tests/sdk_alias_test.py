#!/usr/bin/env python3
"""Regression for SDK alias preservation and live native diagnostics, without SDK."""
import contextlib,io,os,subprocess,sys,tempfile,unittest
from pathlib import Path
from unittest.mock import patch
sys.path.insert(0,str(Path(__file__).resolve().parents[1]/"scripts"))
import prepare_rc as rc
class Tests(unittest.TestCase):
    def test_existing_alias_preserved(self):
        with tempfile.TemporaryDirectory() as d:
            base=Path(d);real=base/"SSD ext";real.mkdir()
            env=real/"qnxsdp-env.sh";env.write_text("test")
            alias=base/"QNX-Lab";alias.symlink_to(real,target_is_directory=True)
            lexical=alias/env.name
            self.assertEqual(rc.lexical_sdk_path(lexical),lexical)
            self.assertNotEqual(lexical,lexical.resolve())
            # A caller's temporary root may itself be aliased or contain spaces.
            with rc.sdk_source_path(lexical) as p:
                if not any(c.isspace() for c in str(lexical)):
                    self.assertEqual(p,lexical)
                self.assertFalse(any(c.isspace() for c in str(p)))
                self.assertTrue(p.samefile(env))
            with rc.sdk_source_path(env) as p:
                self.assertFalse(any(c.isspace() for c in str(p)))
                self.assertTrue(p.samefile(env))
                temporary=p.parent
            self.assertFalse(temporary.exists())
    def test_failure_logs_and_echoes_without_native_claim(self):
        with tempfile.TemporaryDirectory() as d:
            root=Path(d);real=root/"SDK with spaces";real.mkdir()
            sdk=real/"qnxsdp-env.sh";sdk.write_text('printf "SDK_SOURCE=%s\\n" "$1"\n')
            builder=root/"qnx/runtime";builder.mkdir(parents=True)
            (builder/"build.sh").write_text('printf "fake native error\\n" >&2\nexit 23\n')
            out=root/"reports";out.mkdir()
            buf=io.StringIO()
            with patch.object(rc,"ROOT",root),contextlib.redirect_stdout(buf):
                result=rc.build_native(sdk,out,os.environ.copy())
            self.assertIsNone(result)
            log=(out/"native-build.txt").read_text()
            self.assertIn("fake native error",log)
            self.assertIn("fake native error",buf.getvalue())
            self.assertNotIn("SDK with spaces",log)
if __name__=="__main__":unittest.main()
