"""tests/run.py itself: how many processes, and at what priority. And support.py's wait for
a test's background jobs."""

import os
import subprocess
import sys
import time
import unittest

from support import setUpModule, tearDownModule, wait_for_jobs, ROOT  # a temp folder for each module

import run


class RunnerTest(unittest.TestCase):
    def test_one_process_per_cpu_by_default(self):
        self.assertEqual(run.JOBS, os.cpu_count() or 1)

    @unittest.skipUnless(hasattr(os, "nice"), "no nice here")
    def test_a_pool_process_lowers_its_priority(self):
        code = ("import os, sys; sys.path.insert(0, sys.argv[1]); import run; "
                "before = os.nice(0); run.lower_priority(); print(os.nice(0) - before)")
        p = subprocess.run([sys.executable, "-c", code, str(ROOT / "tests")],
                           text=True, capture_output=True, check=True)
        self.assertEqual(int(p.stdout), min(run.NICE, 19 - os.nice(0)))


class JobsTest(unittest.TestCase):
    def job(self, secs):
        """What a bp command leaves running: a process with the write end of the test's pipe."""
        running, held = os.pipe()
        p = subprocess.Popen(["sleep", str(secs)], pass_fds=(held,))
        self.addCleanup(p.wait)
        self.addCleanup(p.kill)
        return p, running, held

    def test_a_tests_folder_goes_only_once_its_jobs_have_ended(self):
        p, running, held = self.job(0.5)
        start = time.monotonic()
        wait_for_jobs(self, running, held)
        self.assertGreaterEqual(time.monotonic() - start, 0.3)
        self.assertEqual(p.wait(5), 0)

    def test_a_job_that_never_ends_fails_its_test(self):
        _, running, held = self.job(60)
        with self.assertRaisesRegex(AssertionError, "is still running after 0.2s"):
            wait_for_jobs(self, running, held, secs=0.2)
