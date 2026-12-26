import json
import unittest

from server import render_product_seo


class ProductSeoRenderingTests(unittest.TestCase):
    def test_renders_product_specific_metadata_and_structured_data(self):
        template = """<!doctype html><html><head>
<title>Generic title</title>
<meta name="description" content="Generic description" />
<link rel="canonical" href="https://perfum.go.altare.global/product.html?id=saja-oud" />
<meta property="og:type" content="website" />
<meta property="og:title" content="Generic title" />
<meta property="og:description" content="Generic description" />
<meta property="og:url" content="https://perfum.go.altare.global/product.html?id=saja-oud" />
<meta property="og:image" content="https://perfum.go.altare.global/images/hero-oud.jpg" />
<meta name="twitter:title" content="Generic title" />
<meta name="twitter:description" content="Generic description" />
<meta name="twitter:image" content="https://perfum.go.altare.global/images/hero-oud.jpg" />
</head><body></body></html>"""
        product = {
            "name": "بتلة الغسق",
            "shortNotes": "ياسمين وورد",
            "description": "عطر زهري هادئ.",
            "image": "images/perfume-rose.jpg",
            "family": "زهري",
            "prices": {"50": 690, "100": 1120},
            "stock": 5,
        }

        rendered = render_product_seo(template, product, "white-petal")

        self.assertIn("<title>بتلة الغسق — سَجَى</title>", rendered)
        self.assertIn('content="https://perfum.go.altare.global/product.html?id=white-petal"', rendered)
        self.assertIn('content="ياسمين وورد عطر زهري هادئ."', rendered)
        self.assertIn('content="product"', rendered)
        schema_text = rendered.split('id="product-jsonld" type="application/ld+json">', 1)[1].split("</script>", 1)[0]
        schema = json.loads(schema_text)
        self.assertEqual(schema["name"], "بتلة الغسق")
        self.assertEqual(schema["offers"]["lowPrice"], 690)
        self.assertEqual(schema["offers"]["highPrice"], 1120)

    def test_escapes_product_text_before_inserting_it_into_html(self):
        template = '<html><head><title>Generic</title><meta name="description" content="Generic" /><link rel="canonical" href="x" /><meta property="og:type" content="website" /><meta property="og:title" content="x" /><meta property="og:description" content="x" /><meta property="og:url" content="x" /><meta property="og:image" content="x" /><meta name="twitter:title" content="x" /><meta name="twitter:description" content="x" /><meta name="twitter:image" content="x" /></head></html>'
        product = {"name": '<script>alert(1)</script>', "description": "Safe", "shortNotes": "", "image": "images/hero-oud.jpg", "prices": {}, "stock": 0}
        rendered = render_product_seo(template, product, "safe-id")
        self.assertNotIn("<script>alert(1)</script>", rendered)
        self.assertIn("&lt;script&gt;", rendered)


if __name__ == "__main__":
    unittest.main()
