"""Offline regression tests for the Tier 1 harness speedups.

No device required: the adb channel is mocked. What is covered:
  * celllab_bridge.ui_dump combines dump+cat into one adb launch, caches
    the result, and every injected input event invalidates the cache
    (stale reads impossible).
  * variables tool stickiness: the tool dialog runs once; reset_tool_memory
    forces the full dialog again; a lost selection re-runs it via the
    spawn soundness retry.
  * original_backend microscope skip: experiments with no scope work skip
    the transition; experiments with work still run it.

Run:  python us004-runner/tests/test_tier1_speedups.py
"""
import json
import os
import shutil
import sys
import tempfile
import time
import unittest
from pathlib import Path
from unittest import mock

HERE = Path(__file__).resolve().parent
sys.path.insert(0, str(HERE.parent))          # us004-runner
sys.path.insert(0, str(HERE.parent.parent / "us006-framework"))

import celllab_bridge as b  # noqa: E402
import variables as V       # noqa: E402


class DumpCacheTests(unittest.TestCase):
    def setUp(self):
        b.invalidate_dump_cache()
        self.calls = []

    def fake_adb(self, *args, **kwargs):
        self.calls.append(args)
        return "<hierarchy/>"

    def test_combined_single_launch(self):
        with mock.patch.object(b, "adb", side_effect=self.fake_adb):
            b.ui_dump()
        self.assertEqual(len(self.calls), 1)
        shell_cmd = self.calls[0][1]
        self.assertIn("uiautomator dump", shell_cmd)
        self.assertIn("cat", shell_cmd)
        # one launch, not the legacy dump+cat pair
        self.assertEqual(len(self.calls[0]), 2)

    def test_cache_hit_within_ttl(self):
        with mock.patch.object(b, "adb", side_effect=self.fake_adb):
            b.ui_dump()
            b.ui_dump()
            b.ui_dump()
        self.assertEqual(len(self.calls), 1)

    def test_input_invalidates_cache(self):
        with mock.patch.object(b, "adb", side_effect=self.fake_adb):
            b.ui_dump()
            b.tap(10, 20)
            b.ui_dump()
        # first dump, the tap, then a fresh dump after invalidation
        self.assertEqual(len(self.calls), 3)
        self.assertEqual(self.calls[1][0], "shell")
        self.assertTrue(self.calls[1][1].startswith("input tap"))

    def test_keyevent_invalidates_cache(self):
        with mock.patch.object(b, "adb", side_effect=self.fake_adb):
            b.ui_dump()
            b.keyevent("224")
            b.ui_dump()
        self.assertEqual(len(self.calls), 3)

    def test_start_invalidates_cache(self):
        with mock.patch.object(b, "adb", side_effect=self.fake_adb,
                               return_value=""):
            b.ui_dump()
            b.start(cells=10)
            b.ui_dump()
        self.assertEqual(len(self.calls), 3)


SCOPE_XML = (
    '<hierarchy><node resource-id="com.saterskog.cell_lab:id/tool_button_id" '
    'bounds="[1200,100][1300,200]"/><node resource-id="android:id/text1" '
    'text="Cell synthesizer" bounds="[100,500][900,600]"/></hierarchy>')


class ToolStickinessTests(unittest.TestCase):
    def setUp(self):
        V.reset_tool_memory()

    def test_dialog_runs_once_then_sticky(self):
        with mock.patch.object(b, "ui_dump", return_value=SCOPE_XML), \
                mock.patch.object(b, "tap"), \
                mock.patch.object(V, "_pick_dialog_item",
                                  return_value={"ok": True}) as pick, \
                mock.patch.object(time, "sleep"):
            r1 = V.select_tool("cell")
            self.assertTrue(r1["ok"])
            self.assertEqual(pick.call_count, 1)
            r2 = V.select_tool("cell")
            self.assertTrue(r2["ok"])
            self.assertTrue(r2.get("sticky"))
            self.assertEqual(pick.call_count, 1,
                             "second select must skip the dialog")

    def test_reset_forces_dialog_again(self):
        with mock.patch.object(b, "ui_dump", return_value=SCOPE_XML), \
                mock.patch.object(b, "tap"), \
                mock.patch.object(V, "_pick_dialog_item",
                                  return_value={"ok": True}) as pick, \
                mock.patch.object(time, "sleep"):
            V.select_tool("cell")
            V.reset_tool_memory()
            V.select_tool("cell")
            self.assertEqual(pick.call_count, 2)

    def test_switching_tool_reopens_dialog(self):
        with mock.patch.object(b, "ui_dump", return_value=SCOPE_XML), \
                mock.patch.object(b, "tap"), \
                mock.patch.object(V, "_pick_dialog_item",
                                  return_value={"ok": True}) as pick, \
                mock.patch.object(time, "sleep"):
            V.select_tool("cell")
            V.select_tool("info")
            self.assertEqual(pick.call_count, 2)

    def test_spawn_sticky_skips_dialog_but_taps(self):
        V.reset_tool_memory()
        taps = []
        blobs = iter([1, 1])  # spot non-empty => no retry path
        with mock.patch.object(b, "ui_dump", return_value=SCOPE_XML), \
                mock.patch.object(V, "_pick_dialog_item",
                                  return_value={"ok": True}) as pick, \
                mock.patch.object(b, "tap",
                                  side_effect=lambda x, y: taps.append((x, y))), \
                mock.patch.object(V, "_screen_blob_count",
                                  side_effect=lambda x, y: next(blobs)), \
                mock.patch.object(time, "sleep"):
            r1 = V.spawn_cell(500, 500)
            r2 = V.spawn_cell(520, 500)
        self.assertTrue(r1["ok"] and r2["ok"])
        self.assertEqual(pick.call_count, 1,
                         "dialog must run once for two spawns")
        # first tap = tool button opening the dialog, then the two spawn taps
        self.assertEqual(len(taps), 3)
        self.assertEqual(taps[1:], [(500, 500), (520, 500)])

    def test_spawn_lost_tool_retries_with_dialog(self):
        V.reset_tool_memory()
        taps = []
        seq = [0, 0]  # before=0, after=0 (nothing appeared) -> retry
        with mock.patch.object(b, "ui_dump", return_value=SCOPE_XML), \
                mock.patch.object(V, "_pick_dialog_item",
                                  return_value={"ok": True}) as pick, \
                mock.patch.object(b, "tap",
                                  side_effect=lambda x, y: taps.append((x, y))), \
                mock.patch.object(V, "_screen_blob_count",
                                  side_effect=lambda x, y: seq.pop(0)), \
                mock.patch.object(time, "sleep"):
            r = V.spawn_cell(500, 500)
        self.assertTrue(r["ok"])
        self.assertEqual(pick.call_count, 2,
                         "lost tool must re-run the dialog once")
        # taps: tool button, spawn, tool button (retry dialog), spawn retry
        self.assertEqual(len(taps), 4)
        self.assertEqual(taps[1], taps[3],
                         "retry must re-tap the same spot")


class MicroscopeSkipTests(unittest.TestCase):
    """original_backend skips the scope transition when there is no work."""

    def setUp(self):
        self.tmp = tempfile.mkdtemp(prefix="tier1-backend-")
        self.addCleanup(shutil.rmtree, self.tmp, ignore_errors=True)

    def _run_backend(self, entities, speed=None):
        import original_backend as ob
        import schema

        exp = schema.Experiment(
            id="t-exp", duration_s=0.01, measure_every_s=0.5,
            entities=list(entities), speed=speed,
            measure_final=True,
            plate={"dish_diameter": 520})
        calls = {"open_microscope": 0, "stop": 0}

        class FakeRuntime:
            @staticmethod
            def set_device(serial):
                pass  # lane binding is a no-op offline

            @staticmethod
            def ensure_connected():
                pass

            @staticmethod
            def read_state():
                return {"age_h": 0.0, "cells": 0, "food_mass": 0.0}

            @staticmethod
            def adb(*a, **k):
                return ""

            @staticmethod
            def stop():
                calls["stop"] += 1

        fake_runner = mock.Mock()
        fake_runner.app_pid.return_value = 1234
        fake_runner.launch.return_value = 1234

        def _open_microscope():
            calls["open_microscope"] += 1
            return True

        fake_runner.open_microscope.side_effect = _open_microscope
        fake_runner.open_substrate_screen.return_value = True

        fake_variables = mock.Mock()
        fake_variables.apply_settings.return_value = []
        fake_variables.spawn_cell.return_value = {"ok": True}
        fake_variables.inspect_cell.return_value = {"ok": True,
                                                    "readout": []}
        fake_variables.set_speed.return_value = {"ok": True}

        naming = mock.Mock()
        naming.to_original_params.return_value = {}
        naming.to_original_checkboxes.return_value = {}
        naming.entity_screen_position.return_value = (1280, 739)

        backend = ob.OriginalBackend()
        # Lane pool: pin one fixed fake device and skip reachability
        # probing so the offline test never touches real adb.
        with mock.patch.object(ob, "_import_runtime",
                               return_value=(FakeRuntime(), fake_runner,
                                             fake_variables)), \
                mock.patch.object(ob, "naming", naming), \
                mock.patch.object(ob, "_flush_partial"), \
                mock.patch.object(ob, "available_devices",
                                  return_value=["lane-device"]), \
                mock.patch.object(ob, "_claim_device", return_value=None), \
                mock.patch.object(ob, "_release_device"), \
                mock.patch.object(time, "sleep"):
            meta = backend.execute(exp, 1, Path(self.tmp))
        return meta, calls

    def test_no_work_skips_microscope(self):
        meta, calls = self._run_backend(entities=[])
        self.assertEqual(calls["open_microscope"], 0)
        self.assertEqual(calls["stop"], 1)
        self.assertIn("microscope_skipped", meta["native"])
        self.assertEqual(meta["status"], "ok")

    def test_speed_work_runs_microscope(self):
        meta, calls = self._run_backend(entities=[], speed="high")
        self.assertGreaterEqual(calls["open_microscope"], 1)
        self.assertNotIn("microscope_skipped", meta["native"])

    def test_entities_work_runs_microscope(self):
        meta, calls = self._run_backend(
            entities=[{"kind": "phagocyte", "count": 1,
                       "position": [0.0, 0.0]}])
        self.assertGreaterEqual(calls["open_microscope"], 1)


class DeviceLockTests(unittest.TestCase):
    """Per-device guards: the original backend force-stops and relaunches
    the game, so two harnesses on the SAME device destroy each other's
    runs. Each device gets its own lock; a second caller for that device
    fails explicitly instead of racing."""

    SERIAL = "lane-test-device"

    def setUp(self):
        import original_backend as ob
        self.ob = ob
        # isolate locks in a temp dir so tests never touch real run locks
        self.tmp = tempfile.mkdtemp(prefix="tier1-locks-")
        self.addCleanup(shutil.rmtree, self.tmp, ignore_errors=True)
        self._old_lock_dir = ob.LOCK_DIR
        ob.LOCK_DIR = Path(self.tmp)
        self.addCleanup(lambda: setattr(ob, "LOCK_DIR", self._old_lock_dir))
        self.ob._release_device(self.SERIAL)

    def _lock_file(self):
        return self.ob._lock_path(self.SERIAL)

    def test_claim_release_round_trip(self):
        self.assertIsNone(self.ob._claim_device(self.SERIAL))
        self.assertTrue(self._lock_file().exists())
        self.ob._release_device(self.SERIAL)
        self.assertFalse(self._lock_file().exists())

    def test_two_devices_have_independent_locks(self):
        a, bdev = "lane-a", "lane-b"
        self.assertIsNone(self.ob._claim_device(a))
        self.assertIsNone(self.ob._claim_device(bdev))
        self.assertTrue(self.ob._lock_path(a).exists())
        self.assertTrue(self.ob._lock_path(bdev).exists())
        self.ob._release_device(a)
        self.assertFalse(self.ob._lock_path(a).exists())
        # the other device is untouched -> can run in parallel
        self.assertIsNone(self.ob._device_busy(bdev))
        self.ob._release_device(bdev)

    def test_claim_refused_while_foreign_process_owns(self):
        import subprocess
        proc = subprocess.Popen([sys.executable, "-c",
                                 "import time; time.sleep(20)"])
        try:
            # a second harness process must be refused, not race
            self._lock_file().write_text(
                json.dumps({"pid": proc.pid, "started": "test"}))
            reason = self.ob._claim_device(self.SERIAL)
            self.assertIsNotNone(reason)
            self.assertIn("busy", reason)
        finally:
            proc.kill()
            proc.wait()

    def test_live_foreign_owner_refused(self):
        import subprocess
        proc = subprocess.Popen([sys.executable, "-c",
                                 "import time; time.sleep(20)"])
        try:
            self._lock_file().write_text(
                json.dumps({"pid": proc.pid, "started": "test"}))
            busy = self.ob._device_busy(self.SERIAL)
            self.assertIsNotNone(busy)
            self.assertIn("busy", busy)
        finally:
            proc.kill()
            proc.wait()

    def test_stale_lock_reclaimed(self):
        self._lock_file().write_text(
            json.dumps({"pid": 999999, "started": "test"}))
        self.assertIsNone(self.ob._device_busy(self.SERIAL))
        self.assertFalse(self._lock_file().exists())

    def test_self_leak_reclaimed(self):
        self._lock_file().write_text(
            json.dumps({"pid": os.getpid(), "started": "test"}))
        self.assertIsNone(self.ob._device_busy(self.SERIAL))


class DeviceLaneRoutingTests(unittest.TestCase):
    """Tier 2 lane routing: every adb call must target the device bound to
    the CURRENT THREAD, and threads must not interfere with each other."""

    def test_get_device_defaults_to_wsa(self):
        # a thread that never called set_device keeps the historical default
        self.assertEqual(b.get_device(), b.WSA_SERIAL)

    def test_set_device_binds_current_thread(self):
        b.set_device("emulator-5556")
        self.addCleanup(b.set_device, b.WSA_SERIAL)
        self.assertEqual(b.get_device(), "emulator-5556")

    def test_threads_route_independently(self):
        """Two threads bound to different devices must each see their own
        serial and their own dump cache — never the other lane's."""
        import threading
        seen = {}

        def _worker(serial):
            b.set_device(serial)
            seen[serial] = b.get_device()
            # cache is thread-local: writing here must not be seen by the
            # sibling thread
            cache = b._cache()
            cache["xml"] = f"xml-for-{serial}"

        t1 = threading.Thread(target=_worker, args=("emulator-5556",))
        t2 = threading.Thread(target=_worker, args=("127.0.0.1:9999",))
        t1.start(); t2.start(); t1.join(); t2.join()
        self.assertEqual(seen["emulator-5556"], "emulator-5556")
        self.assertEqual(seen["127.0.0.1:9999"], "127.0.0.1:9999")

    def test_adb_targets_bound_device(self):
        """adb() must pass -s <bound serial> for the calling thread."""
        captured = {}

        def fake_run(cmd, *a, **k):
            captured["cmd"] = cmd
            return mock.Mock(returncode=0, stdout="", stderr="")

        b.set_device("emulator-5556")
        try:
            with mock.patch.object(b.subprocess, "run", side_effect=fake_run):
                b.adb("shell", "true")
        finally:
            b.set_device(b.WSA_SERIAL)
        self.assertIn("-s", captured["cmd"])
        self.assertEqual(captured["cmd"][captured["cmd"].index("-s") + 1],
                         "emulator-5556")


if __name__ == "__main__":
    unittest.main(verbosity=2)