import unittest
import numpy as np
from tools.speech import Session, recognizer, normalize


class SpeechTests(unittest.TestCase):
    @classmethod
    def setUpClass(cls):
        cls.model=recognizer()

    def test_units(self):
        self.assertEqual(normalize('one point two five meters'),'1.25 m')
        self.assertEqual(normalize('eight by five by two inches'),'8 by 5 by 2 in')
        self.assertEqual(normalize('zero point zero five millimeters'),'0.05 mm')

    def test_coordinates(self):
        self.assertEqual(normalize('centered at zero zero forty five millimeters'),'centered at (0, 0, 45) mm')
        self.assertEqual(normalize('centered at thirty zero zero millimeters'),'centered at (30, 0, 0) mm')
        self.assertEqual(normalize('centered at zero zero one hundred five millimeters'),'centered at (0, 0, 105) mm')

    def test_silence(self):
        session=Session(self.model)
        for _ in range(20):
            self.assertFalse(session.feed(np.zeros(1600,dtype=np.float32))['text'])
        self.assertEqual(session.finish()['text'],'')

    def test_bad_sample(self):
        with self.assertRaises(ValueError):
            Session(self.model).feed(np.array([np.nan],dtype=np.float32))

    def test_final_once(self):
        session=Session(self.model)
        session.finish()
        with self.assertRaises(ValueError):
            session.finish()

class CorrectionTests(unittest.TestCase):
    def test_correction(self):
        self.assertEqual(normalize('two metres long. Actually, make it one and a half metres.'),'2 m long. actually, make it 1.5 m.')
    def test_resumed_speech_invalidates_snapshot(self):
        from tools.early import EarlyTranscriber
        from concurrent.futures import Future
        def start(pcm):
            f=Future()
            f.set_result('old')
            return f
        tracker=EarlyTranscriber(start,16000)
        loud=np.full(4800,8000,dtype='<i2').tobytes()
        silent=bytes(len(loud))
        tracker.feed(loud+silent,loud+silent)
        self.assertTrue(tracker._valid)
        tracker.feed(loud,loud+silent+loud)
        self.assertIsNone(tracker.take())
    def test_joined_first_size(self):
        self.assertEqual(normalize('a box called plate240 by 120 by 15 mm'),'a box called plate 240 by 120 by 15 mm')
        self.assertEqual(normalize('a box called plate2 240 by 120 by 15 mm'),'a box called plate2 240 by 120 by 15 mm')
    def test_compact_dimensions(self):
        self.assertEqual(normalize('800x60x900mm'),'800 by 60 by 900 mm')
        self.assertIn('[check coordinates]',normalize('centered at 0060mm'))
        self.assertIn('[check coordinates]',normalize('centered at 5 53 mm'))
    def test_ambiguous_coordinates(self):
        self.assertIn('[check coordinates]',normalize('centered at 0045 mm.'))
        self.assertEqual(normalize('0.5" tall'),'0.5 in tall')
