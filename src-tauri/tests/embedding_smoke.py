"""Run with the configured embedding Python and FFmpeg to exercise the worker protocol."""

import json
import math
from pathlib import Path
import struct
import subprocess
import sys
from tempfile import TemporaryDirectory
import unittest
import wave

from PIL import Image


class EmbeddingTest(unittest.TestCase):
    def test_cross_modal_search(self):
        with TemporaryDirectory() as directory:
            root = Path(directory)
            Image.new("RGB", (256, 192), "red").save(root / "image.png")
            with wave.open(str(root / "audio.wav"), "wb") as stream:
                stream.setparams((1, 2, 16000, 0, "NONE", ""))
                stream.writeframes(b"".join(
                    struct.pack("<h", int(10000 * math.sin(i * 2 * math.pi * 440 / 16000)))
                    for i in range(16000)
                ))
            subprocess.run(["ffmpeg", "-loglevel", "error", "-f", "lavfi", "-i",
                            "color=c=red:s=256x192:d=2", "-pix_fmt", "yuv420p",
                            str(root / "video.mp4")], check=True)
            requests = [
                ("query", "How do I repair a leaking sink?"),
                ("text", "Replace the worn washer to stop a dripping water tap."),
                ("text", "The orchestra will perform a piano concerto."),
                ("image", str(root / "image.png")), ("audio", str(root / "audio.wav")),
                ("video", str(root / "video.mp4")),
            ]
            worker = Path(__file__).resolve().parents[1] / "src" / "embedding_worker.py"
            payload = "".join(json.dumps(dict(kind=k, value=v, title="Example")) + "\n"
                              for k, v in requests)
            run = subprocess.run([sys.executable, "-X", "utf8", str(worker)],
                                 input=payload, capture_output=True, text=True, encoding="utf-8",
                                 check=True, timeout=600)
            ready, *rows = map(json.loads, run.stdout.splitlines())
            self.assertTrue(ready.get("ready"), ready)
            self.assertEqual(len(rows), len(requests))
            for (kind, _), row in zip(requests, rows):
                self.assertNotIn("error", row, kind)
                self.assertEqual(len(row["vector"]), 256)
                self.assertAlmostEqual(sum(x*x for x in row["vector"]), 1, places=2)
            query, relevant, unrelated = [row["vector"] for row in rows[:3]]
            self.assertGreater(sum(x*y for x, y in zip(query, relevant)),
                               sum(x*y for x, y in zip(query, unrelated)))


if __name__ == "__main__":
    unittest.main()
