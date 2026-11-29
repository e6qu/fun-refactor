"""Hosted rehearsal acceptance cannot discard resource limits or local admission."""
import copy
import unittest
from . import product_admission as admission, product_plan as plan


class ProductAdmissionTests(unittest.TestCase):
    def test_complete_rehearsal_keeps_reserve_and_rejects_missing_measurements(self):
        detail = dict(passed=True, complete_workflow=True, session_accounting=True,
                      independent_patch_replay=True, scripted_requests=2, scripted_errors=0)
        limits = plan.task_limits('clamp-proof', admission=True)
        resources = dict(exit_code=0, stop_reason=None, monitor_error=None, launch_error=None,
                         elapsed_seconds=30, sampled_aggregate_rss_bytes=1408 * 1024**2,
                         sampled_cpu_seconds=10, sampled_disk_growth_bytes=1000, transcript_bytes=1000,
                         limits=dict(wall_seconds=60, rss_bytes=1536 * 1024**2, cpu_seconds=25,
                                     disk_bytes=64 * 1024**2, transcript_bytes=128 * 1024))
        self.assertTrue(admission.accepted(detail, resources, limits))
        for key in resources:
            changed = copy.deepcopy(resources)
            del changed[key]
            with self.subTest(missing=key):
                self.assertFalse(admission.accepted(detail, changed, limits))
        for key, value in [('sampled_aggregate_rss_bytes', 1408 * 1024**2 + 1),
                           ('elapsed_seconds', 61), ('exit_code', False), ('sampled_cpu_seconds', float('nan'))]:
            self.assertFalse(admission.accepted(detail, {**resources, key: value}, limits))
        self.assertFalse(admission.accepted(detail, resources, plan.task_limits('utils-rename', admission=True)))
        self.assertFalse(admission.accepted({**detail, 'independent_patch_replay': False}, resources, limits))


if __name__ == '__main__':
    unittest.main()
