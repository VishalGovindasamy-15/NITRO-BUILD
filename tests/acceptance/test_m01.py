"""Real kernel, adapter, unit and export acceptance; no fixture-only substitutions."""
import re
import unittest
from tools import gate, m01


class GeometryTests(unittest.TestCase):
    def test_upstream_suites(self):
        result=m01.command(['cargo','test','--manifest-path','.cache/sculta/Cargo.toml','-p','sculta-core','-p','sculta-lang','--locked','--offline','--no-fail-fast'])
        summaries=re.findall(r'test result: ok\. (\d+) passed; (\d+) failed; (\d+) ignored;',result['stdout'])
        self.assertTrue(summaries)
        self.assertGreater(sum(int(x[0]) for x in summaries),0)
        self.assertTrue(all(int(f)==0 and int(i)==0 for _,f,i in summaries))
        print(result['stdout'])

    def rust_case(self,name):
        result=m01.command(['cargo','test','-p','nitro-geometry','--test','adapter','--locked','--offline',name,'--','--exact'])
        self.assertIn('1 passed; 0 failed; 0 ignored',result['stdout'])

    def test_block_and_hole(self):
        self.rust_case('block_and_centered_through_hole')

    def test_rollback(self):
        self.rust_case('failed_edits_leave_geometry_and_units_unchanged')

    def test_units_and_orientation(self):
        self.rust_case('independent_sessions_and_render_coordinates')

    def test_glb_dimensions(self):
        self.rust_case('glb_preserves_dimensions_without_double_axis_conversion')

    def test_pinned_source(self):
        self.assertEqual(m01.provenance()['license'],'GPL-3.0-or-later')

    def test_real_probe(self):
        result=m01.smoke()
        self.assertEqual(result['result']['inspection']['genus'],1)
