# OCR models (committed copies)

The two models Scan & OCR uses, unmodified:

| File | SHA-256 |
|---|---|
| `text-detection.rten` | `f15cfb56bd02c4bf478a20343986504a1f01e1665c2b3a0ad66340f054b1b5ca` |
| `text-recognition.rten` | `e484866d4cce403175bd8d00b128feb08ab42e208de30e42cd9889d8f1735a6e` |

Ocrs text detection and recognition models by Robert Knight
(<https://github.com/robertknight/ocrs-models>; model card
<https://huggingface.co/robertknight/ocrs>), trained on HierText. Licence: CC-BY-SA-4.0, full text
in `CC-BY-SA-4.0.txt`. Their entries in `ATTRIBUTION.toml` are the `[[fetched]]` ones of
`kind = "model"`.

Why they are here: upstream PdfCraft downloads them at packaging time from the address in
`ATTRIBUTION.toml`. In December 2026 that address began answering "Access Denied", which failed
every packaging run. `cargo xtask models` now copies these files (after checking the hashes above)
before it tries the network, so builds need no download for them. The copies were taken from
PDFKraft's own build-3 package, where the same bytes had been bundled.

`assets/models/` (git-ignored) is still where the app and the tests look at development time;
`cargo xtask models` fills it from here.
