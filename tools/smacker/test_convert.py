import copy
import tempfile
from pathlib import Path
import unittest
from unittest.mock import patch

import convert


class ImportTests(unittest.TestCase):
    def test_source_output_overlap_is_refused(self):
        root = Path(tempfile.gettempdir()).resolve()
        for source, output in [(root, root), (root, root / "child"), (root / "child", root)]:
            with self.assertRaises(ValueError):
                convert.check_paths(source, output)
        convert.check_paths(root / "game", root / "cache")

    def test_discovery_is_case_insensitive_recursive_and_excludes_shp(self):
        with tempfile.TemporaryDirectory() as temp:
            root = Path(temp)
            (root / "nested").mkdir()
            for name in ["DOOR.smk", "BUTTON.SHP", "nested/Bet1Brf1.SMK"]:
                (root / name).write_bytes(b"test")
            self.assertEqual([p.name for p in convert.discover(root, ["*brf*.smk"])], ["Bet1Brf1.SMK"])
            self.assertEqual(len(convert.discover(root, ["*.smk"])), 2)

    def test_validation_preserves_frames_tracks_timing_and_only_pads_odd_sizes(self):
        source = {"streams": [dict(codec_type="video", codec_name="smackvideo", width=61, height=79,
                                   nb_read_frames="50", duration="3.55", r_frame_rate="1000/71"),
                              dict(codec_type="audio", codec_name="smackaudio")]}
        dest = copy.deepcopy(source)
        dest["streams"][0].update(codec_name="h264", width=62, height=80)
        convert.validate(source, dest)
        for field, value in [("nb_read_frames", "49"), ("width", 64), ("duration", "4.0")]:
            changed = copy.deepcopy(dest)
            changed["streams"][0][field] = value
            with self.assertRaises(ValueError):
                convert.validate(source, changed)
        with self.assertRaises(ValueError):
            convert.validate(source, {"streams": dest["streams"][:1]})

    def test_corrupt_cached_output_cannot_be_reported_as_success(self):
        with tempfile.TemporaryDirectory() as temp:
            root = Path(temp)
            source, output = root / "source", root / "output"
            source.mkdir(); output.mkdir()
            path = source / "clip.smk"
            path.write_bytes(b"original")
            asset = output / "clip.mp4"
            asset.write_bytes(b"valid")
            prior = {"status": "ok", "signature": {"source_sha256": convert.digest(path),
                "profile": convert.PROFILE, "tools": {}, "sheets": False, "extract_audio": False},
                "assets": [{"path": "clip.mp4", "sha256": convert.digest(asset)}]}
            result = convert.import_one(path, source, output, "ffmpeg", "ffprobe", {}, prior, False, False)
            self.assertTrue(result["cached"])
            asset.write_bytes(b"corrupt")
            with patch.object(convert, "probe", side_effect=RuntimeError("must reimport")):
                with self.assertRaisesRegex(RuntimeError, "must reimport"):
                    convert.import_one(path, source, output, "ffmpeg", "ffprobe", {}, prior, False, False)


if __name__ == "__main__":
    unittest.main()
