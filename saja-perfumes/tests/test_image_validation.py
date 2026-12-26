import unittest

from server import detect_image_extension


class ImageSignatureTests(unittest.TestCase):
    def test_detects_jpeg_png_and_webp_signatures(self):
        self.assertEqual(detect_image_extension(b"\\xff\\xd8\\xff\\xe0"), "jpg")
        self.assertEqual(detect_image_extension(b"\\x89PNG\\r\\n\\x1a\\n"), "png")
        self.assertEqual(detect_image_extension(b"RIFF\\x00\\x00\\x00\\x00WEBP"), "webp")

    def test_rejects_unknown_or_mislabeled_file_content(self):
        self.assertIsNone(detect_image_extension(b"not an image"))
        self.assertIsNone(detect_image_extension(b"GIF89a"))


if __name__ == "__main__":
    unittest.main()
