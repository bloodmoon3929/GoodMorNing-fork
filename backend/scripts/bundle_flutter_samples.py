"""Bundle the repository's barcode catalog for Flutter Web."""
from pathlib import Path
from shutil import copyfile

root = Path(__file__).resolve().parents[2]  # repository root
copyfile(root / 'backend/server/goods/barcode_products.json', root / 'frontend/assets/samples/barcodes.json')
