import json
import math
import unittest
from pathlib import Path

from speaker_cabinet import acoustic_core


VECTORS_PATH = (
    Path(__file__).resolve().parents[3] / "acoustic-core" / "vectors.json"
)


class ContractVectorTests(unittest.TestCase):
    def test_shared_golden_vectors(self):
        document = json.loads(VECTORS_PATH.read_text(encoding="utf-8"))
        vectors = document["vectors"]
        self.assertTrue(vectors)
        self.assertEqual(len({vector["id"] for vector in vectors}), len(vectors))

        for vector in vectors:
            with self.subTest(vector=vector["id"]):
                function = getattr(acoustic_core, vector["function"])
                actual = function(**vector["args"])
                expected = vector["expected"]
                tolerance = vector["abs_tol"]
                self.assertTrue(math.isfinite(actual))
                self.assertLessEqual(abs(actual - expected), tolerance)


if __name__ == "__main__":
    unittest.main()
