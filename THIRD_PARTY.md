# Sources and notices

- Goods retrieval reference: [bloodmoon3929/goodmorning](https://github.com/bloodmoon3929/goodmorning), commit `988904c48a912137aaa668a381d07328df9335c0`. The Coupang HMAC request/response schema and official-shop selectors, robots handling, delay and separate-process Scrapy/Playwright architecture informed `server/goods`. The initial AI embedding directories were placeholders; the local embedding worker is implemented here.
- EmbeddingGemma 2: [google/embeddinggemma-2](https://huggingface.co/google/embeddinggemma-2), Apache-2.0, revision `f9972ac22e696a105c482202646979e33e4b5a1e`. [Official multimodal usage](https://gemma.ai/models/embeddinggemma/multimodal/). Original model card/license metadata are downloaded with weights locally; weights are excluded from Git/Pages.
- Naver Shopping Search API retirement: [official notice](https://developers.naver.com/notice/article/32530). Naver is manual product-link association only; no retired endpoint or access-control bypass is used. Coupang uses the Partners API when local credentials are supplied.

- Polaroid captions: **나눔손글씨 꽃내음 / NanumGgocNaeEum**, original unmodified TTF from NAVER CLOVA's official [font catalog](https://clova.ai/handwriting/list.html) and `https://clova.ai/static/font.json` (font ID 12). SHA-256: `c83012ac5cdd539c4c2bf6eb2fd2fc7b9ca15935cb2ed957a8a13b5c6a0ab61c`. Copyright NAVER / NAVER Cultural Foundation; SIL Open Font License 1.1. The official copyright notice and full license are bundled in `server/reference/fonts/LICENSE-Nanum.txt` and copied alongside the font in the deployed web app. [Official license](https://help.naver.com/service/30016/contents/18088?lang=ko&osType=PC).

- Original UI reference and sample photos: [goodmorning-prototype-demo](https://github.com/mokma18/goodmorning-prototype-demo/tree/f1b5e6e446fec37681a5ac60e94f2543193e3d70). The two photographs in `app/assets/samples` were previously extracted from its previews and retain their original provenance.
- Static sticker samples: [goodmorning-3d](https://github.com/bloodmoon3929/goodmorning-3d/tree/81a739fe91b9bbc378519e8f9826a094e71ba61d). The three thumbnails in `app/assets/samples` are bundled directly.
- Sticker geometry: https://github.com/bloodmoon3929/goodmorning-3d, `pipeline/sticker.py`. The CPU map, mesh and GLB functions are copied into `server/vendor/sticker_geometry.py`; its header identifies the source commit. The original CUDA rendering and SAM 3D inference paths are not used for new uploaded photos.
- Three.js and its addons: upstream goodmorning-3d `viewer/vendor`, MIT. The license is retained in `server/scene/vendor/LICENSE-three.txt`.
- Spark: upstream viewer vendor, MIT. Its license is retained alongside it; diary rendering uses the GLB surface.
- SAM 2.1: https://github.com/facebookresearch/sam2 (Apache-2.0).
- Depth: Ultralytics YOLO26n-depth, the published ONNX file from https://github.com/ultralytics/assets/releases/tag/v8.4.0 (`yolo26n-depth.onnx`, SHA-256 `6583ec12521a7e75eacb209db63393158c7e0e772cda9fdad8c8c0fe74af2a1e`). Its metadata states the AGPL-3.0 License (https://ultralytics.com/license); Ultralytics also offers an Enterprise License. The weights are downloaded locally by `scripts/setup_models.py` and are not committed. Serving stickers made with this model over a network falls under the AGPL-3.0 terms for the model, so check the license before public operation.
- SAM 2.1 ONNX conversion: https://huggingface.co/onnx-community/sam2.1-hiera-tiny-ONNX, revision `814a066640debee5a91e70aa401fb8e17e030503`. Model weights are downloaded locally and are not committed.
- Flutter / Dart packages: see `app/pubspec.lock` and the Flutter dependency licenses exposed by their respective packages.
- Python runtime packages: see `server/requirements-windows-lock.txt`.
- Database: PostgreSQL 17 (PostgreSQL License) with the pgvector extension 0.8.7 (PostgreSQL License), run from the Docker image `pgvector/pgvector:0.8.7-pg17` (https://github.com/pgvector/pgvector). Python access uses psycopg 3 and psycopg-pool (LGPL-3.0, unmodified, installed from PyPI) and pgvector-python (MIT).

This repository does not replace or relicense the upstream projects. Their notices and applicable license terms remain with their components. Refer to the linked source repositories for terms covering original artwork, examples and model weights.


네이버 로그인 버튼: NAVER 공식 한국어 Light green narrow H48 PNG를 수정 없이 사용합니다. NAVER 상표 및 로그인 버튼 사용 가이드를 따릅니다. 출처: https://developers.naver.com/docs/login/bi/bi.md (2026-11-27 다운로드).

- Goods input uses [ZXing Browser 0.1.5](https://github.com/zxing-js/browser) (MIT) and [Tesseract.js 6.0.1](https://github.com/naptha/tesseract.js) (Apache-2.0). The browser downloads these libraries when used and processes the selected photo locally. Seed GTIN entries cite the corresponding [Pokémon catalog](https://www.apppokemon.com/info/20210319/list.pdf) or [AmiAmi listing](https://www.amiami.com/eng/detail/?gcode=FIGURE-039039).
- Unregistered barcodes use the [UPCitemdb Explorer API](https://www.upcitemdb.com/wp/docs/main/development/plan/). The app displays the matched product title and links to UPCitemdb. [API terms of service](https://devs.upcitemdb.com/termsofservice)
- Flutter display assets copied from the supplied `goodmorning/frontend` reference include the GoodMorNing logo, photocard and login illustrations, and Fluent Emoji navigation icons (MIT, license at `app/assets/emoji/LICENSE.txt`). Pretendard is bundled under the SIL Open Font License 1.1 with its notice at `app/assets/fonts/LICENSE-Pretendard.txt`.
