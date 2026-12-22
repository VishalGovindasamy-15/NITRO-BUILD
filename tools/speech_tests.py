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
