import io
import json
import subprocess
import sys
import time
from threading import Lock
from pathlib import Path
from types import SimpleNamespace

import cv2
import numpy as np
from PIL import Image, ImageOps

from .vendor import sticker_geometry as geometry
from .gaussian import build_gaussian_sticker
from .process import Recorder


_segment_lock = Lock()


# How much the learned-depth (or silhouette) relief is raised; 1.0 was the
# SAM 3D sample height, which felt flat on the diary page.
RELIEF_SCALE = 1.3

def normalized_image(raw: bytes, *, sticker=False):
    try:
        image = Image.open(io.BytesIO(raw))
        if sticker and (image.format != 'PNG' or getattr(image, 'is_animated', False)):
            raise ValueError('스티커는 정지 PNG 사진만 올릴 수 있어요.')
        if image.width * image.height > 24_000_000:
            raise ValueError('사진은 2,400만 화소 이하로 올려 주세요.')
        image = ImageOps.exif_transpose(image).convert('RGBA')
        image.thumbnail((1600, 1600), Image.Resampling.LANCZOS)
        if min(image.size) < 32:
            raise ValueError('사진의 가로·세로는 32px 이상이어야 합니다.')
        return image
    except (OSError, Image.DecompressionBombError) as error:
        raise ValueError('읽을 수 없는 사진입니다. PNG, JPEG 또는 WebP 파일을 선택해 주세요.') from error


def cutout(source, image, segmenter, options):
    alpha = np.asarray(image.getchannel('A'), dtype=np.float64) / 255
    segmentation = 'image-alpha'
    if options['background'] == 'keep':
        alpha = np.ones(alpha.shape)
        segmentation = 'full-photo'
    elif np.all(alpha > .99):
        bounds = options.get('box')
        # The whole image is a search area, not the object's bounding box.
        with _segment_lock:
            source_alpha = segmenter.mask(source, None if bounds == [0, 0, 1, 1] else bounds)
        alpha = np.asarray(Image.fromarray(source_alpha.astype('float32')).resize(
            image.size, Image.Resampling.BOX), dtype=np.float64)
        segmentation = 'sam2.1-' + ('directml' if 'DmlExecutionProvider' in segmenter.session.get_providers() else 'cpu')
    if np.count_nonzero(alpha > .5) < 80:
        raise ValueError('분리된 굿즈가 너무 작아요. 다른 사진이나 굿즈를 감싸는 영역을 다시 그려 주세요.')
    return alpha, segmentation


def preview_image(source, segmenter, bounds):
    image = source.copy()
    image.thumbnail((640, 640), Image.Resampling.LANCZOS)
    alpha, _ = cutout(source, image, segmenter, {'background': 'auto', 'box': bounds})
    image.putalpha(Image.fromarray(np.rint(alpha * 255).astype('uint8')))
    output = io.BytesIO()
    image.save(output, 'PNG')
    return output.getvalue()


def generate(image_path, output, segmenter, options, progress, estimator=None):
    """SAM 2 cutout -> YOLO image depth -> depth-based relief mesh -> glossy GLB.

    Each stage writes an image to process/ as it ends (see process.py).
    Depth is inferred by YOLO, not by Gaussian Splatting. The Gaussian helper
    only smooths the already-built maps and exports auxiliary PLY/SPLAT files.
    Without the depth model the relief falls back to the silhouette distance.
    """
    output = Path(output)
    image = Image.open(image_path).convert('RGBA')
    # Keep source detail for SAM2; reduce only after segmentation for the mesh.
    source = image.copy()
    image.thumbnail((640, 640), Image.Resampling.LANCZOS)
    rgba = np.asarray(image, dtype=np.float64) / 255
    record = Recorder(output)
    record.photo(image, options.get('box') if options['background'] != 'keep' else None)
    seconds, clock = {}, time.perf_counter()

    def lap(name):
        nonlocal clock
        now = time.perf_counter()
        seconds[name] = round(now - clock, 3)
        clock = now

    progress(15, '사진에서 굿즈를 분리하고 있어요')
    alpha, segmentation = cutout(source, image, segmenter, options)
    record.segment(image, alpha)
    lap('segment')
    depth = None
    depth_source = 'silhouette-distance'
    if estimator is not None and estimator.ready():
        progress(35, '굿즈의 깊이를 추정하고 있어요')
        # Learned single-photo depth in meters: nearer parts of the goods rise higher.
        depth = estimator.depth(image)
        depth_source = 'yolo26n-depth-' + estimator.provider()
        record.depth(depth, alpha)
        lap('depth')
    progress(50, '흰 테두리와 볼록한 표면을 만들고 있어요')
    L = max(image.size)
    pad = round(L * .13)
    alpha = np.pad(alpha, pad)
    color = np.pad(rgba[..., :3], ((pad, pad), (pad, pad), (0, 0)))
    if depth is None:
        # Geometric silhouette distance makes a smooth dome; it is not learned 3D depth.
        distance = cv2.distanceTransform((alpha > .5).astype('uint8'), cv2.DIST_L2, 5)
        depth = 1.0 - distance / max(float(distance.max()), 1.0)
    else:
        depth = np.pad(depth, pad, mode='edge')
    # Learned depth gets the relief of the SAM 3D sample stickers (goodmorning-3d): 8.5% of the
    # goods' own long side, not of the whole photo, so a small object is not over-inflated.
    relief = .038
    if depth_source != 'silhouette-distance':
        ys, xs = np.nonzero(alpha > .5)
        relief = .085 * max(np.ptp(ys) + 1, np.ptp(xs) + 1) / L
    # Users found the bulge too shallow: raise the depth relief by RELIEF_SCALE.
    args = SimpleNamespace(border=.035, smooth=.05, round=.04, base=.03, relief=relief * RELIEF_SCALE, fade=.06)
    maps = geometry.crop_to(geometry.make_maps(color * alpha[..., None], alpha, depth, L, args), 8)
    if not np.all(np.isfinite(maps['height'])):
        raise ValueError('표면을 계산하지 못했습니다. 다른 사진을 선택해 주세요.')
    gaussian_info = build_gaussian_sticker(maps, output)
    record.height(maps)
    lap('relief')
    texture = np.clip(np.dstack([maps['color'], maps['alpha']]) * 255, 0, 255).round().astype('uint8')
    png = io.BytesIO()
    Image.fromarray(texture).save(png, 'PNG')
    mesh = geometry.build_mesh(maps, 4, .06)
    progress(80, '유광 스티커를 내 보물함에 저장하고 있어요')
    geometry.write_glb(output / 'sticker.glb', mesh, png.getvalue(), options['name'], .32, .028)
    # Give the 2D diary thumbnail the same raised edge as the mesh. Keep the
    # GLB's texture unlit so its own 3D material receives light normally.
    dy, dx = np.gradient(maps['height'])
    shading = np.clip(-.24 * dx - .34 * dy, -.26, .22)
    rgb = texture[..., :3].astype(np.float64)
    rgb *= (1 + np.minimum(shading, 0))[..., None]
    rgb += (255 - rgb) * np.maximum(shading, 0)[..., None]
    preview_texture = np.dstack([rgb.round().astype('uint8'), texture[..., 3]])
    thumb = Image.fromarray(preview_texture)
    thumb.thumbnail((420, 420), Image.Resampling.LANCZOS)
    thumb.save(output / 'sticker.png')
    # Keep screen-space normal components aligned with the sticker thumbnail.
    normals = Recorder.normals(maps['height'])
    normal_map = Image.fromarray(np.clip((normals + 1) * 127.5, 0, 255).round().astype('uint8'), 'RGB')
    normal_map.resize(thumb.size, Image.Resampling.BILINEAR).save(output / 'normal.png')
    record.sticker(maps)
    record.compose()
    lap('sticker')
    info = {'pipeline_version': 'sam2-opaque-mask-v3', 'engine': 'sam2-gaussian', 'reconstruction': 'yolo-depth-relief' if depth_source.startswith('yolo26n-depth-') else 'silhouette-relief', 'segmentation': segmentation,
            'depth': depth_source, 'process': {'image': 'process.jpg', 'stages': record.stages, 'seconds': seconds},
            'gaussians': gaussian_info,
            'vertices': len(mesh['pos']), 'triangles': len(mesh['idx']) // 3, 'max_height_mm': mesh['max_height_mm'],
            'size_m': mesh['size_m'], 'source': 'goodmorning-3d/pipeline/sticker.py'}
    (output / 'sticker.json').write_text(json.dumps(info, ensure_ascii=False, indent=2), encoding='utf-8')
    return info


