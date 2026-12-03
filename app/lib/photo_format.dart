import 'dart:typed_data';

bool isPng(Uint8List bytes) =>
    bytes.length >= 8 &&
    ByteData.sublistView(bytes).getUint32(0) == 0x89504e47 &&
    ByteData.sublistView(bytes).getUint32(4) == 0x0d0a1a0a;

bool isGif(Uint8List bytes) =>
    bytes.length >= 10 &&
    (String.fromCharCodes(bytes.take(6)) == 'GIF87a' ||
        String.fromCharCodes(bytes.take(6)) == 'GIF89a');
