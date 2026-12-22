"""Typed local inference, independent geometry and real client evidence."""
import os
import shutil
import unittest
from pathlib import Path
from tools import gate, m13a, model_trials, editor_smoke


class ModelTests(unittest.TestCase):
    @classmethod
    def setUpClass(cls):
        cls.out=Path(os.environ['NITRO_EVIDENCE_DIR'])/'model'
        cls.out.mkdir(parents=True)
        cls.card=m13a.card(cls.out)
        m13a.compare(cls.out)
        cls.browser=editor_smoke.run(True)
        shutil.copyfile(Path(cls.browser['directory'])/'model-clock.json',cls.out/'model-clock.json')
        model_trials.evaluate(cls.out)
        cls.trials=[gate.read_json(p) for p in cls.out.glob('*-*-*.json') if not p.name.startswith('dev-')]

    def test_build(self):
        self.assertEqual(m13a.smoke()['exit_code'],0)
        self.assertTrue((gate.ROOT/'target/release/examples/trial').is_file())

    def test_acceptance(self):
        scores=gate.read_json(self.out/'scores.json')
        self.assertEqual(len(scores),30)
        self.assertGreaterEqual(sum(n>=9 for n in scores.values()),27)
        direct=[t for t in self.trials if t['direct']]
        self.assertTrue(direct)
        for t in direct:
            self.assertTrue(t['correct'])
            self.assertEqual(t['chunks'],[])
        for t in self.trials:
            if t['expected']=='clarify':
                self.assertTrue(t['correct'])
            if isinstance(t.get('result'),dict):
                for layer in t['result']['scene']['objects'].values():
                    self.assertIn(layer['mesh_hash'],t['result']['meshes'])
                    self.assertIn('valid solid',layer['validation'])

    def test_measure(self):
        self.assertEqual(len(m13a.benchmark(self.out)['metrics']),3)
        samples=[t['resources'] for t in self.trials if 'resources' in t]
        self.assertEqual(len(samples),60)
        for sample in samples:
            self.assertGreater(sample['model_vram'],0)
            self.assertTrue(sample['resident_bytes'])
        dev=gate.read_json(self.out/'dev-0-0.json')
        self.assertGreater(dev['chunks'][-1][1]['load_duration'],0)
        self.assertGreater(dev['first_token_ms'],0)
        self.assertGreater(dev['first_step_ms'],0)

    def test_evidence(self):
        self.assertEqual(self.card['sha256'],m13a.WEIGHTS)
        self.assertGreater(self.card['bytes'],0)
        self.assertIn('Apache License',self.card['license'])
        self.assertTrue((gate.ROOT/'docs/decisions/0008-m13a-model.md').is_file())

    def test_host(self):
        self.assertEqual(self.browser['browser_stats']['expected'],1)
        self.assertIsNotNone(self.browser['host_exit_code'])
        for t in self.trials:
            self.assertEqual(t['payload']['model'],m13a.MODEL)
            self.assertTrue(t['payload']['stream'])

    def test_reuse(self):
        self.assertIn('DeskDive contributors',(gate.ROOT/'docs/licenses/DeskDive-MIT.txt').read_text())
        self.assertIn('127.0.0.1:11434',(gate.ROOT/'crates/host/src/model.rs').read_text())

    def test_protocol(self):
        self.assertEqual(len(self.trials),300)
        self.assertEqual(len(list(self.out.glob('dev-*.json'))),6)
        self.assertEqual({t['frozen_sha256'] for t in self.trials},{'f80b836dba1e322012f81782cf8cb4319ce27420dbda213c4f9c3725a54d1650'})
        for seed in range(23,33):
            self.assertEqual(sum(t['input']['seed']==seed for t in self.trials),30)
