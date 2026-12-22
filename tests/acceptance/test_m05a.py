"""Release host and real Chromium acceptance for the in-memory editor."""
import json
from pathlib import Path
import struct
import unittest
from tools import gate, editor_smoke, m05a


class EditorTests(unittest.TestCase):
    @classmethod
    def setUpClass(cls):
        cls.result=editor_smoke.run()
        cls.directory=Path(cls.result['directory'])

    def test_browser_interaction(self):
        self.assertEqual(self.result['browser_stats']['expected'],4)
        self.assertEqual(self.result['browser_stats']['unexpected'],0)
        self.assertEqual(self.result['browser_stats']['skipped'],0)
        self.assertEqual(self.result['browser_stats']['flaky'],0)

    def test_viewport_sizes(self):
        for width,height in ((1440,900),(360,800)):
            data=(self.directory/f'editor-{width}.png').read_bytes()
            self.assertEqual(data[:8],b'\x89PNG\r\n\x1a\n')
            self.assertEqual(struct.unpack('>II',data[16:24]),(width,height))
            self.assertGreater(len(data),1000)

    def test_health_and_teardown(self):
        self.assertEqual(self.result['health'],{'status':'ok'})
        self.assertIsNotNone(self.result['host_exit_code'])

    def test_idle_memory(self):
        self.assertGreater(self.result['idle_rss_kib'],0)
        self.assertLess(self.result['idle_rss_kib']*1024,150_000_000)

    def test_distribution(self):
        result=m05a.benchmark()
        self.assertTrue(result['assets'])
        self.assertTrue(all(m['value']<m['threshold'] for m in result['metrics']))

    def test_axis_mapping(self):
        data=gate.read_json(self.directory/'scene-1440.json')
        top=data['scene']['objects']['top'];mesh=data['meshes'][top['mesh_hash']]
        size=[max(v[a] for v in mesh['positions'])-min(v[a] for v in mesh['positions']) for a in range(3)]
        for got,expected in zip(size,[1.4,.04,.8]):self.assertAlmostEqual(got,expected,places=6)
        self.assertEqual(top['transform'],[0.,0.,720.])

    def test_geometry_disposal(self):
        trace=gate.read_json(self.directory/'frame-trace.json')
        self.assertEqual(len(trace['trace']['edits']),30)
        self.assertLess(trace['p95_ms'],200)
        self.assertLessEqual(trace['trace']['geometryCount'],8)

    def test_host_transactions(self):
        self.assertEqual(m05a.smoke()['exit_code'],0)

    def test_pwa_local_assets(self):
        manifest=json.loads((gate.ROOT/'web/dist/manifest.webmanifest').read_text())
        self.assertEqual(manifest['start_url'],'/')
        self.assertEqual(manifest['display'],'standalone')
        self.assertTrue((gate.ROOT/'web/dist/icon.svg').is_file())
        self.assertNotIn('https://',(gate.ROOT/'web/dist/index.html').read_text())
