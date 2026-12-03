"""Bundle the repository's barcode catalog for Flutter Web."""
from pathlib import Path
from shutil import copyfile

root = Path(__file__).resolve().parents[1]
copyfile(root / 'server/goods/barcode_products.json', root / 'app/assets/samples/barcodes.json')
