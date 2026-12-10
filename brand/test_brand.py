import re
import unittest
import xml.etree.ElementTree as ET
import math

from fontTools.pens.pointInsidePen import PointInsidePen
from fontTools.pens.recordingPen import RecordingPen
from fontTools.pens.transformPen import TransformPen
from fontTools.svgLib.path import parse_path

import build


class ListeningFoldTests(unittest.TestCase):
    def test_inlined_glyphs_have_unique_resolvable_masks(self):
        body = build.glyph("#FFFCF0", "#AF3029") + build.glyph("#DBAA91", "#D14D41")
        root = ET.fromstring("<svg>" + body + "</svg>")
        ids = [node.get("id") for node in root.iter() if node.get("id")]
        self.assertEqual(len(ids), len(set(ids)))
        for reference in re.findall(r"url\(#([^)]+)\)", body):
            self.assertIn(reference, ids)

    def test_clearance_and_tinted_opacity_do_not_paint_over_the_dot(self):
        root = ET.fromstring("<svg>" + build.glyph("#D6D4CC", "#F4F2EA", .82) + "</svg>")
        shape = root.find(".//rect")
        mask = root.find(".//mask")
        self.assertEqual(shape.get("mask"), f"url(#{mask.get('id')})")
        self.assertEqual(float(shape.get("opacity")), .82)
        hole = mask[-1]
        self.assertEqual(hole.get("fill"), "black")
        self.assertGreater(float(hole.get("r")), build.DOT_RADIUS)
        dot = root.find("./g/circle")
        self.assertEqual(dot.get("fill"), "#F4F2EA")
        self.assertIsNone(dot.get("opacity"))

    def test_paper_seat_stays_inside_the_approved_contour(self):
        outline = RecordingPen()
        parse_path(build.OUTER, TransformPen(outline, build.TRANSFORM))
        for angle in range(360):
            theta = math.radians(angle)
            point = (
                build.DOT_X + build.SEAT_RADIUS * math.cos(theta),
                build.DOT_Y + build.SEAT_RADIUS * math.sin(theta),
            )
            pen = PointInsidePen(None, point)
            outline.replay(pen)
            self.assertTrue(pen.getResult(), f"seat changes the contour at {angle} degrees")


if __name__ == "__main__":
    unittest.main()
