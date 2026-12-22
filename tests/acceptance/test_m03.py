"""M03 bounded real parser and compiler acceptance."""
import unittest
from tools import m01, m03


class ProtocolTests(unittest.TestCase):
    def case(self,name):
        result=m01.command(['cargo','test','-p','nitro-protocol','--test','stream','--locked','--offline',name,'--','--exact'])
        self.assertIn('1 passed; 0 failed; 0 ignored',result['stdout'])
        print(result['stdout'])

    def test_all_byte_splits(self):
        self.case('every_byte_split_and_batched_records')
        self.assertEqual(len(m03.smoke()['records']),3)

    def test_rejections_and_deduplication(self):
        self.case('truncated_invalid_duplicate_and_conflicting_records')

    def test_record_and_depth_limits(self):
        self.case('size_and_depth_boundaries')

    def test_10000_seeded_malformed_records(self):
        self.case('seeded_malformed_10000_zero_commits')

    def test_real_compiler_and_recipes(self):
        self.case('compiled_recipes_run_on_real_kernel_without_source_injection')
